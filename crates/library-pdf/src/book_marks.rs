//! Marks in a book (EPUB) (spec 5.1). A book has no pages of its own: a page is what fits on one at
//! the size its text is shown at. So a mark there keeps the chapter it is in and which of its
//! characters it is on, and where that is on the pages is worked out for each layout: here, by the
//! text of the pages, which has the same words in the same order however the lines break.
//!
//! White space and hyphens don't count, for the lines make them. What a chapter's words can't be
//! counted by (a table that lays its cells out otherwise at another size, or loses some at the
//! page's edge) is found by the words the mark is on, which it keeps too.

use crate::markup::{self, Layer};
use crate::of_engine;
use crate::space::PageSpace;
use lanti_library::annotate::{CONTEXT_CHARS, rect_json, set_place};
use lanti_library::look::{self, Passage};
use lanti_library::{Annotation, Json, MarkKind, Result};
use reader_core::text::is_cjk;
use reader_core::{CancelToken, DocLocation, Document, FormatId, Point, Size, TextPage};
use reader_ops::edit::annots::{Markup, NOTE, Shape};
use reader_ops::edit::turned;
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use unicode_normalization::UnicodeNormalization;

/// Between a note's icon and the line it stands beside, and the least it is from the page's edge.
const NOTE_GAP: f64 = 4.0;
const NOTE_EDGE: f64 = 2.0;
/// How much lower each further note beside one line is.
const NOTE_STEP: f64 = 7.0;

/// How many of a page's characters are read for the context a mark keeps: spaces that the lines make
/// become one, or none.
const AROUND: usize = 2 * CONTEXT_CHARS;

/// The keys that say where a mark is, on a page or in a book.
const WHERE: [&str; 6] = ["page", "chapter", "at", "quads", "rect", "turn"];

/// Whether a document's marks are kept by its text, not its pages.
pub fn by_text(doc: &Document) -> bool {
    doc.format() == FormatId::Epub
}

/// A document opened a moment ago with all its pages known: a long book first has those of its first
/// chapters.
pub fn settled(doc: Document) -> Result<Document> {
    let all = doc.settle_pagination(&CancelToken::new()).map_err(of_engine)?;
    Ok(all.unwrap_or(doc))
}

/// Some of a book's text: the characters `from` to `to` of a chapter ([`Annotation::at`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Place {
    /// From 1, in the reading order. One of a book with fixed pages is a page.
    pub chapter: u32,
    pub from: usize,
    pub to: usize,
}

impl Place {
    /// Where mark `a` is said to be, whether or not its words are there.
    pub fn of(a: &Annotation) -> Option<Place> {
        let (from, to) = a.at()?;
        Some(Place { chapter: u32::try_from(a.chapter()?).ok()?, from: usize::try_from(from).ok()?, to: usize::try_from(to).ok()? })
    }

    fn empty(&self) -> bool {
        self.from == self.to
    }
}

/// A book's text in one layout. Each chapter is read when it is first asked about: about 0.7 ms a
/// page.
pub struct BookText {
    doc: Document,
    /// The chapter each page is in.
    chapters: Vec<u32>,
    read: Mutex<HashMap<u32, Arc<Chapter>>>,
}

struct Chapter {
    first: usize,
    /// How many characters of the chapter are before each of its pages, and after the last.
    before: Vec<usize>,
    /// Those that count.
    text: Vec<char>,
    plain: OnceLock<Plain>,
}

/// Text to compare by: letters apart from their accents, ligatures as letters, straight quotes, no
/// dashes, and no capitals, which a book's style may make of any words (a heading's). Each with the
/// character it is of.
#[derive(Default)]
struct Plain {
    chars: Vec<char>,
    of: Vec<usize>,
}

pub(crate) fn counts(c: char) -> bool {
    !c.is_whitespace() && !matches!(c, '-' | '\u{AD}' | '\u{2010}' | '\u{2011}')
}

/// Characters as [`Plain`] has them, but for capitals.
fn plain(text: impl Iterator<Item = char>) -> impl Iterator<Item = char> {
    text.nfkd().filter_map(|c| match c {
        '\u{2018}'..='\u{201B}' => Some('\''),
        '\u{201C}'..='\u{201F}' => Some('"'),
        '\u{2012}'..='\u{2015}' | '\u{2212}' | '\u{200B}'..='\u{200F}' | '\u{2060}' | '\u{FEFF}' => None,
        c => Some(c).filter(|c| counts(*c)),
    })
}

impl Plain {
    fn of(text: impl Iterator<Item = char>) -> Plain {
        let mut out = Plain::default();
        for (i, c) in text.enumerate() {
            for c in plain(c.to_lowercase()) {
                out.chars.push(c);
                out.of.push(i);
            }
        }
        out
    }

    fn word(a: &Annotation, key: &str) -> Vec<char> {
        Plain::of(a.get(key).and_then(Json::as_str).unwrap_or("").chars()).chars
    }

    /// Where the text's character `i` is here.
    fn index(&self, i: usize) -> usize {
        self.of.partition_point(|of| *of < i)
    }

    /// Where these words are, as the text's characters.
    fn find(&self, words: &[char]) -> Vec<Range<usize>> {
        let Some(first) = words.first() else { return Vec::new() };
        let starts = self.chars.iter().enumerate().filter(|(_, c)| *c == first).map(|(i, _)| i);
        starts.filter(|&i| self.chars.get(i..).is_some_and(|rest| rest.starts_with(words))).filter_map(|i| Some(*self.of.get(i)?..self.of.get(i + words.len() - 1)? + 1)).collect()
    }
}

impl Chapter {
    fn plain(&self) -> &Plain {
        self.plain.get_or_init(|| Plain::of(self.text.iter().copied()))
    }

    /// Whether what a mark has as the text around it is around `at`.
    fn has_around(&self, at: &Range<usize>, before: &[char], after: &[char]) -> bool {
        let p = self.plain();
        let (head, tail) = (p.chars.get(..p.index(at.start)), p.chars.get(p.index(at.end)..));
        head.is_some_and(|t| t.ends_with(before)) && tail.is_some_and(|t| t.starts_with(after))
    }
}

/// How a mark's words are in a book that may not be the one it was made in.
pub(crate) struct Matches {
    pub all: Vec<Place>,
    pub in_context: Vec<Place>,
}

impl Matches {
    /// The one place they can be.
    pub(crate) fn one(&self) -> Option<Place> {
        match (self.in_context.as_slice(), self.all.as_slice()) {
            ([one], _) | ([], [one]) => Some(*one),
            _ => None,
        }
    }
}

impl BookText {
    /// The text of `doc`, whose pages are all known ([`settled`]).
    pub fn of(doc: &Document) -> BookText {
        let chapter = |page| match doc.anchor_at(page, None) {
            DocLocation::Flow { spine, .. } => spine.saturating_add(1),
            _ => u32::try_from(page).unwrap_or(u32::MAX).saturating_add(1),
        };
        BookText { chapters: (0..doc.page_count()).map(chapter).collect(), doc: doc.clone(), read: Mutex::default() }
    }

    /// The layout it is the text of.
    pub fn document(&self) -> &Document {
        &self.doc
    }

    /// The pages chapter `n` is on.
    fn pages(&self, n: u32) -> Range<usize> {
        self.chapters.partition_point(|c| *c < n)..self.chapters.partition_point(|c| *c <= n)
    }

    /// The first of them, from 0.
    pub fn first_page(&self, n: u32) -> Option<usize> {
        let pages = self.pages(n);
        (!pages.is_empty()).then_some(pages.start)
    }

    /// The chapter page `page` is in was read, so what is there is known at once.
    pub fn knows(&self, page: usize) -> bool {
        self.chapters.get(page).is_none_or(|n| self.read.lock().unwrap_or_else(PoisonError::into_inner).contains_key(n))
    }

    /// Reads it, on a thread, before it is asked about.
    pub fn read_ahead(&self, page: usize) {
        if let Some(n) = self.chapters.get(page) {
            self.chapter(*n);
        }
    }

    /// A page that can't be read has no text: it isn't shown either.
    fn page(&self, page: usize) -> Arc<TextPage> {
        self.doc.text_page_transient(page).unwrap_or_else(|_| Arc::new(TextPage::empty(page, self.doc.page_size(page).unwrap_or(Size::new(0.0, 0.0)))))
    }

    /// `None`: the book has no such chapter.
    fn chapter(&self, n: u32) -> Option<Arc<Chapter>> {
        let pages = self.pages(n);
        if pages.is_empty() {
            return None;
        }
        if let Some(c) = self.read.lock().unwrap_or_else(PoisonError::into_inner).get(&n) {
            return Some(Arc::clone(c));
        }
        let (mut before, mut text) = (vec![0], Vec::new());
        for page in pages.clone() {
            text.extend(self.page(page).chars.iter().map(|c| c.c).filter(|c| counts(*c)));
            before.push(text.len());
        }
        let c = Arc::new(Chapter { first: pages.start, before, text, plain: OnceLock::new() });
        self.read.lock().unwrap_or_else(PoisonError::into_inner).insert(n, Arc::clone(&c));
        Some(c)
    }

    /// The text before character `index` of a page: its chapter, and how much of it.
    fn offset(&self, tp: &TextPage, index: usize) -> Option<(u32, usize)> {
        let n = *self.chapters.get(tp.page)?;
        let c = self.chapter(n)?;
        let on_page = tp.chars.iter().take(index).filter(|c| counts(c.c)).count();
        Some((n, c.before.get(tp.page - c.first)? + on_page))
    }

    /// What is selected from character `from` of a page to character `to` of another, for each chapter
    /// it is in. (Pages from 0.)
    pub fn between(&self, from: (usize, usize), to: (usize, usize)) -> Vec<Place> {
        let (Some(from), Some(to)) = (self.offset(&self.page(from.0), from.1), self.offset(&self.page(to.0), to.1)) else { return Vec::new() };
        let of = |n: u32| Place { chapter: n, from: if n == from.0 { from.1 } else { 0 }, to: if n == to.0 { to.1 } else { self.chapter(n).map_or(0, |c| c.text.len()) } };
        (from.0..=to.0).map(of).filter(|p| p.from < p.to).collect()
    }

    /// The text under rectangles on a page, as [`markup::text_under`] takes it.
    pub fn under(&self, page: usize, rects: &[[f64; 4]]) -> Option<Place> {
        let tp = self.page(page);
        let inside = |p: Point| {
            let (x, y) = (f64::from(p.x), f64::from(p.y));
            rects.iter().any(|r| x >= r[0].min(r[2]) - 0.5 && x <= r[0].max(r[2]) + 0.5 && y >= r[1].min(r[3]) - 0.5 && y <= r[1].max(r[3]) + 0.5)
        };
        let under = |c: &reader_core::text::TextChar| {
            let b = c.quad.bbox();
            counts(c.c) && inside(Point::new((b.x0 + b.x1) / 2.0, (b.y0 + b.y1) / 2.0))
        };
        let (first, last) = (tp.chars.iter().position(under)?, tp.chars.iter().rposition(under)?);
        let ((chapter, from), (_, to)) = (self.offset(&tp, first)?, self.offset(&tp, last + 1)?);
        Some(Place { chapter, from, to })
    }

    /// Where a note put down at `at` on a page stands: before the character nearest to it.
    pub fn near(&self, page: usize, at: [f64; 2]) -> Option<Place> {
        let tp = self.page(page);
        #[expect(clippy::cast_possible_truncation, reason = "a place on a page")]
        let near = tp.char_near(Point::new(at[0] as f32, at[1] as f32)).map_or(0, |i| {
            // A space has no place of its own; the next character can be on another line.
            let line = tp.line_of(i).and_then(|l| tp.lines.get(l)).map_or(i..i, |l| l.chars.clone());
            let real = |i: &usize| tp.chars.get(*i).is_some_and(|c| counts(c.c));
            (line.start..=i).rev().find(real).or_else(|| (i..line.end).find(real)).unwrap_or(i)
        });
        let (chapter, from) = self.offset(&tp, near)?;
        Some(Place { chapter, from, to: from })
    }

    /// The pages `place` is on, and which characters there.
    fn pieces(&self, place: Place) -> Vec<(Arc<TextPage>, Range<usize>)> {
        let Some(c) = self.chapter(place.chapter) else { return Vec::new() };
        // Of page `k` of the chapter, how many characters are before character `i` of it.
        let index = |tp: &TextPage, n: usize| tp.chars.iter().enumerate().filter(|(_, c)| counts(c.c)).nth(n).map(|(i, _)| i);
        let pages = c.before.windows(2).enumerate().filter_map(|(k, w)| if let [a, b] = w { Some((k, *a, *b)) } else { None });
        if place.empty() {
            let last = c.before.len().saturating_sub(2);
            let (k, start) = pages.clone().find(|(_, _, end)| place.from < *end).map_or_else(|| (last, c.before.get(last).copied().unwrap_or(0)), |(k, start, _)| (k, start));
            let tp = self.page(c.first + k);
            let i = index(&tp, place.from.saturating_sub(start)).unwrap_or(tp.chars.len());
            return vec![(tp, i..i)];
        }
        let on = pages.filter(|(_, start, end)| place.from < *end && place.to > *start);
        on.filter_map(|(k, start, end)| {
            let tp = self.page(c.first + k);
            let from = index(&tp, place.from.max(start) - start)?;
            // One that goes on over the page takes the hyphen its last word is broken by.
            let to = if place.to > end { tp.chars.len() } else { index(&tp, place.to - start - 1)? + 1 };
            Some((tp, from..to))
        })
        .collect()
    }

    /// The text at `place` and around it, as a mark there keeps it.
    pub fn passage(&self, place: Place) -> Passage {
        let pieces = self.pieces(place);
        let pages = self.pages(place.chapter);
        let mut out = Passage::default();
        for (tp, r) in &pieces {
            join(&mut out.quote, tp, r.clone());
        }
        out.quote.truncate(out.quote.trim_end().len());
        if let Some((tp, r)) = pieces.first() {
            let mut page = tp.page;
            out.before = tp.as_searched(r.start.saturating_sub(AROUND)..r.start);
            while out.before.chars().count() < CONTEXT_CHARS && page > pages.start {
                page -= 1;
                let tp = self.page(page);
                let (n, mut more) = (tp.chars.len(), String::new());
                join(&mut more, &tp, n.saturating_sub(AROUND)..n);
                out.before = spaced(more, &out.before, ends_in_hyphen(&tp, n));
            }
            out.before = last_chars(&out.before, CONTEXT_CHARS);
        }
        if let Some((tp, r)) = pieces.last() {
            let (mut page, n) = (tp.page, tp.chars.len());
            out.after = tp.as_searched(r.end..(r.end + AROUND).min(n));
            let mut cut = ends_in_hyphen(tp, n);
            while out.after.chars().count() < CONTEXT_CHARS && page + 1 < pages.end {
                page += 1;
                let tp = self.page(page);
                let n = tp.chars.len();
                out.after = spaced(std::mem::take(&mut out.after), &tp.as_searched(0..AROUND.min(n)), cut);
                cut = ends_in_hyphen(&tp, n);
            }
            out.after = out.after.chars().take(CONTEXT_CHARS).collect();
        }
        out
    }

    /// Mark `a` is at `place`: that, and the words there.
    pub fn put(&self, a: &mut Annotation, place: Place) {
        // `cfi`: where another program had it, until the book was there.
        for key in WHERE.iter().chain(&["quote", "before", "after", "cfi"]) {
            a.unset(key);
        }
        a.set("chapter", Json::num(place.chapter));
        a.set("at", Json::Arr(vec![Json::num(place.from), Json::num(place.to)]));
        let p = self.passage(place);
        if place.empty() {
            a.set("before", Json::Str(p.before));
            a.set("after", Json::Str(p.after));
        } else {
            look::set_quote(a, p);
        }
    }

    /// Where mark `a` says it is, when its words are there.
    pub(crate) fn stands(&self, a: &Annotation) -> Option<Place> {
        let place = Place::of(a)?;
        let c = self.chapter(place.chapter)?;
        let (quote, before, after) = (Plain::word(a, "quote"), Plain::word(a, "before"), Plain::word(a, "after"));
        let same = if place.empty() {
            // One that has words, or none around it where there are some, never had a place: it was only
            // said to be somewhere in the chapter.
            quote.is_empty() && (c.text.is_empty() || !before.is_empty() || !after.is_empty()) && c.has_around(&(place.from..place.to), &before, &after)
        } else {
            Plain::of(c.text.get(place.from..place.to)?.iter().copied()).chars == quote
        };
        same.then_some(place)
    }

    /// Whether `words` are what is at `place`.
    pub(crate) fn reads(&self, place: Place, words: &str) -> bool {
        let here = self.chapter(place.chapter);
        here.as_ref().and_then(|c| c.text.get(place.from..place.to)).is_some_and(|t| Plain::of(t.iter().copied()).chars == Plain::of(words.chars()).chars)
    }

    /// Where the words of mark `a` are in these chapters. Those of a note put down by hand are the
    /// ones around it.
    pub(crate) fn matches(&self, a: &Annotation, chapters: impl Iterator<Item = u32>) -> Matches {
        let (quote, before, after) = (Plain::word(a, "quote"), Plain::word(a, "before"), Plain::word(a, "after"));
        let mut out = Matches { all: Vec::new(), in_context: Vec::new() };
        for (chapter, c) in chapters.filter_map(|n| Some((n, self.chapter(n)?))) {
            if quote.is_empty() {
                let around = [before.as_slice(), after.as_slice()].concat();
                for r in c.plain().find(&around) {
                    let at = c.plain().index(r.start) + before.len();
                    let from = c.plain().of.get(at).copied().unwrap_or(c.text.len());
                    out.all.push(Place { chapter, from, to: from });
                }
                continue;
            }
            for r in c.plain().find(&quote) {
                let place = Place { chapter, from: r.start, to: r.end };
                out.all.push(place);
                if c.has_around(&r, &before, &after) {
                    out.in_context.push(place);
                }
            }
        }
        out
    }

    /// Every chapter, in order.
    pub(crate) fn all_chapters(&self) -> impl Iterator<Item = u32> + '_ {
        let mut last = 0;
        self.chapters.iter().copied().filter(move |c| std::mem::replace(&mut last, *c) != *c)
    }

    /// Where mark `a` is in this layout.
    pub fn find(&self, a: &Annotation) -> Option<Place> {
        if let Some(place) = self.stands(a) {
            return Some(place);
        }
        let chapter = u32::try_from(a.chapter()?).ok()?;
        let found = self.matches(a, std::iter::once(chapter));
        let from = usize::try_from(a.at()?.0).ok()?;
        let near = || found.in_context.iter().min_by_key(|p| p.from.abs_diff(from)).copied();
        found.one().or_else(near).or_else(|| {
            // A note put down by hand is on no words: one a little off is of more use than none.
            let n = self.chapter(chapter)?.text.len();
            let by_hand = Plain::word(a, "quote").is_empty();
            by_hand.then(|| Place { chapter, from: from.min(n), to: from.min(n) })
        })
    }

    /// Every place these words are in the book, in order, whatever lines and pages they run over.
    /// Accents must match, as in a PDF ([`crate::quote::find`]). Capitals tell places apart where they
    /// can: a heading's can be its style's, so that nobody has them in its words.
    pub fn find_words(&self, words: &str) -> Vec<Place> {
        let (given, words) = (plain(words.chars()).collect::<Vec<_>>(), Plain::of(words.chars()).chars);
        let (mut out, mut same) = (Vec::new(), Vec::new());
        for (chapter, c) in self.all_chapters().filter_map(|n| Some((n, self.chapter(n)?))) {
            for r in c.plain().find(&words) {
                let place = Place { chapter, from: r.start, to: r.end };
                out.push(place);
                if c.text.get(r).is_some_and(|t| plain(t.iter().copied()).eq(given.iter().copied())) {
                    same.push(place);
                }
            }
        }
        if same.is_empty() { out } else { same }
    }

    /// Of the places in a chapter where these words are, the one nearest to character `at`.
    pub(crate) fn nearest(&self, chapter: u32, words: &str, at: usize) -> Option<Place> {
        let words = Plain::of(words.chars()).chars;
        let found = self.chapter(chapter)?.plain().find(&words);
        found.into_iter().min_by_key(|r| r.start.abs_diff(at)).map(|r| Place { chapter, from: r.start, to: r.end })
    }

    /// Which character of a chapter each of `written`'s is, its text as the book has it: `None` of what
    /// isn't shown. What is shown besides (a list's numbers, a picture's words) is passed over.
    pub(crate) fn of_written(&self, chapter: u32, written: &[char]) -> Vec<Option<usize>> {
        let mut out = vec![None; written.len()];
        let Some(chapter) = self.chapter(chapter) else { return out };
        let (own, here) = (Plain::of(written.iter().copied()), chapter.plain());
        for (i, j) in crate::align::pairs(&own.chars, &here.chars) {
            if let (Some(i), Some(j)) = (own.of.get(i), here.of.get(j))
                && let Some(at @ None) = out.get_mut(*i)
            {
                *at = Some(*j);
            }
        }
        out
    }

    /// Where the line `place` starts on is, as the layout's own places are ([`Document::locate`]), and
    /// the page that is, from 0.
    pub fn location(&self, place: Place) -> Option<(DocLocation, usize)> {
        let (tp, r) = self.pieces(Place { to: place.from, ..place }).into_iter().next()?;
        let top = tp.line_of(r.start).and_then(|l| tp.lines.get(l)).map(|l| l.bbox.y0);
        Some((self.doc.anchor_at(tp.page, top), tp.page))
    }

    /// The first page `place` is on, from 0.
    pub fn page_of(&self, place: Place) -> Option<usize> {
        let c = self.chapter(place.chapter)?;
        let k = c.before.iter().skip(1).position(|end| place.from < *end).unwrap_or_else(|| c.before.len().saturating_sub(2));
        Some(c.first + k)
    }

    /// The marks of `file` in `list` as marks on this layout's pages, which the rest of this crate
    /// draws and changes: one on several pages is one record for each, under the one id, in order.
    /// What isn't in this layout, or whose place isn't known, is left out.
    pub fn on_pages(&self, list: &[Annotation], file: &str) -> Vec<Annotation> {
        let mut out = Vec::new();
        let mut beside: HashMap<(usize, usize), f64> = HashMap::new();
        // A chapter at a time: each is laid out when it is come to, and only a few are kept.
        let mut list: Vec<&Annotation> = list.iter().filter(|a| a.file() == Some(file) && !a.unlocated()).collect();
        list.sort_by_key(|a| (a.chapter(), a.at()));
        for a in list {
            let Some(kind) = a.kind().filter(|k| k.takes_quote()) else { continue };
            let Some(place) = self.find(a) else { continue };
            let pieces = self.pieces(place);
            let pieces = if kind == MarkKind::Note { pieces.into_iter().take(1).collect() } else { pieces };
            for (tp, r) in pieces {
                let space = PageSpace::of(&self.doc, tp.page);
                let mut piece = a.clone();
                for key in WHERE {
                    piece.unset(key);
                }
                piece.set("page", Json::num(tp.page + 1));
                if kind == MarkKind::Note {
                    let (line, at) = note_at(&tp, r.start);
                    let lower = beside.entry((tp.page, line)).and_modify(|n| *n += NOTE_STEP).or_insert(0.0);
                    let q = space.quad([at[0], at[1] + *lower, at[0] + NOTE, at[1] + *lower + NOTE]);
                    piece.set("rect", rect_json([q[0], q[1], q[2], q[5]]));
                } else {
                    let rects: Vec<[f64; 4]> = tp.range_rects(r).iter().filter(|r| r.width() > 0.5).map(|r| [r.x0, r.y0, r.x1, r.y1].map(f64::from)).collect();
                    if rects.is_empty() {
                        continue;
                    }
                    set_place(&mut piece, &rects.iter().map(|r| space.quad(*r)).collect::<Vec<_>>(), &turned::under(&tp, &rects));
                }
                out.push(piece);
            }
        }
        out
    }

    /// [`BookText::on_pages`] of `list`, when `marks` is what it gave of `before`: only the chapters
    /// where something is otherwise are gone through again.
    pub fn on_pages_after(&self, list: &[Annotation], file: &str, before: &[Annotation], marks: &[Annotation]) -> Vec<Annotation> {
        let by_id = |list: &'_ [Annotation]| list.iter().filter_map(|a| Some((a.id()?.to_string(), a.clone()))).collect::<HashMap<_, _>>();
        let (was, now) = (by_id(before), by_id(list));
        let other = was.iter().filter(|(id, a)| now.get(*id) != Some(a)).chain(now.iter().filter(|(id, a)| was.get(*id) != Some(a)));
        let other: HashSet<Option<u64>> = other.map(|(_, a)| a.chapter()).collect();
        let (again, same): (Vec<&Annotation>, Vec<&Annotation>) = list.iter().partition(|a| other.contains(&a.chapter()));
        let same: HashSet<&str> = same.iter().filter_map(|a| a.id()).collect();
        let mut out: Vec<Annotation> = marks.iter().filter(|a| a.id().is_some_and(|id| same.contains(id))).cloned().collect();
        out.extend(self.on_pages(&again.into_iter().cloned().collect::<Vec<_>>(), file));
        out.sort_by_key(Annotation::page);
        out
    }

    /// Where a mark the tools made on page `page` is: what is under it, or what a note is beside.
    pub fn of_shape(&self, page: usize, shape: &Shape) -> Option<Place> {
        match shape {
            Shape::Highlight(rs) | Shape::Underline(rs) | Shape::Squiggly(rs) | Shape::StrikeOut(rs) => self.under(page, rs),
            Shape::Note(at) => self.near(page, *at),
            _ => None,
        }
    }

    /// A new record for a mark at `place`, as [`markup::record`] makes one of a PDF's.
    pub fn record(&self, file: &str, place: Place, m: &Markup, created: &str) -> Annotation {
        let page = self.page_of(place).unwrap_or(0);
        let mut a = markup::record(file, page, m, &PageSpace::of(&self.doc, page), None, created);
        self.put(&mut a, place);
        a
    }

    /// Record `a`, one of whose [`BookText::on_pages`] is `piece`, when that was made into `now`: the
    /// end dragged there, the icon moved, or its look and words changed.
    pub fn changed(&self, a: &Annotation, piece: &Annotation, now: &Markup) -> Annotation {
        let Some(page) = piece.page().and_then(|p| usize::try_from(p.checked_sub(1)?).ok()) else { return a.clone() };
        let (mut after, mut out) = (piece.clone(), a.clone());
        markup::update(&mut after, now, &PageSpace::of(&self.doc, page));
        for (key, _) in piece.fields.iter().chain(&after.fields).filter(|(k, _)| !WHERE.contains(&k.as_str())) {
            match after.get(key) {
                Some(v) if piece.get(key) != Some(v) => out.set(key, v.clone()),
                None => out.unset(key),
                _ => {}
            }
        }
        if ["quads", "rect"].iter().all(|k| after.get(k) == piece.get(k)) {
            return out;
        }
        let moved = match &now.shape {
            // By the middle of its icon: that is beside the line, not at its corner.
            Shape::Note(at) => self.near(page, [at[0] + NOTE / 2.0, at[1] + NOTE / 2.0]),
            shape => self.of_shape(page, shape).map(|on| {
                let Some(was) = self.find(a) else { return on };
                let pages = self.pieces(was);
                let is = |p: Option<&(Arc<TextPage>, Range<usize>)>| p.is_none_or(|(tp, _)| tp.page == page);
                Place { from: if is(pages.first()) { on.from } else { was.from }, to: if is(pages.last()) { on.to } else { was.to }, ..on }
            }),
        };
        if let Some(place) = moved.filter(|p| p.from <= p.to) {
            self.put(&mut out, place);
        }
        out
    }

    /// The layer that shows `list`'s marks of `file` over the book, and the document with it.
    pub fn with_marks(&self, list: &[Annotation], file: &str) -> Result<Document> {
        let pieces = self.on_pages(list, file);
        let Some(pdf) = self.doc.sheet().filter(|_| !pieces.is_empty()) else { return Ok(self.doc.clone()) };
        let wrong = |e: reader_ops::Error| lanti_library::Error::new(lanti_library::ErrorKind::RenderFailed, e.message);
        let mut sheet = reader_ops::edit::open_engine(pdf, None, self.doc.path()).map_err(wrong)?;
        Layer::of(&sheet, &pieces, file, &[]).lay(&mut sheet);
        self.doc.with_overlay(sheet.overlay().map_err(wrong)?).map_err(of_engine)
    }
}

/// The corner of a note's icon beside the line character `i` is on, and which line that is.
fn note_at(tp: &TextPage, i: usize) -> (usize, [f64; 2]) {
    let n = tp.line_of(i).or_else(|| tp.lines.len().checked_sub(1)).unwrap_or(0);
    let width = f64::from(tp.size.w);
    let Some(line) = tp.lines.get(n) else { return (n, [NOTE_EDGE, NOTE]) };
    let [x0, y0, x1, y1] = [line.bbox.x0, line.bbox.y0, line.bbox.x1, line.bbox.y1].map(f64::from);
    // Where the line starts.
    let x = if line.rtl { x1 + NOTE_GAP } else { x0 - NOTE_GAP - NOTE };
    (n, [x.min(width - NOTE - NOTE_EDGE).max(NOTE_EDGE), ((y0 + y1 - NOTE) / 2.0).max(0.0)])
}

/// The page's text up to `end` stops inside a word.
fn ends_in_hyphen(tp: &TextPage, end: usize) -> bool {
    tp.chars.iter().take(end).rev().map(|c| c.c).find(|c| !c.is_whitespace()) == Some('\u{AD}')
}

/// Two stretches of text with what was between them on the page: nothing inside a word, or between
/// Chinese characters.
fn spaced(mut a: String, b: &str, inside_word: bool) -> String {
    let (last, first) = (a.chars().last(), b.chars().next());
    if let (Some(last), Some(first)) = (last, first)
        && !inside_word
        && !last.is_whitespace()
        && !first.is_whitespace()
        && !(is_cjk(last) && is_cjk(first))
    {
        a.push(' ');
    }
    a.push_str(b);
    a
}

/// `out` and then these characters of the next page.
fn join(out: &mut String, tp: &TextPage, r: Range<usize>) {
    let text = tp.as_searched(r.clone());
    let inside = out.ends_with('\u{AD}');
    if inside {
        out.pop();
    }
    *out = spaced(std::mem::take(out), if out.is_empty() { text.trim_start() } else { &text }, inside);
    if ends_in_hyphen(tp, r.end) {
        out.push('\u{AD}');
    }
}

fn last_chars(s: &str, n: usize) -> String {
    s.chars().skip(s.chars().count().saturating_sub(n)).collect()
}
