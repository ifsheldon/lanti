//! What a link to a place in the same PDF leads to, as areas of its pages to show beside the link:
//! a reference's whole entry, a figure or table with its caption, an equation, a heading and the
//! lines under it (spec 6).
//!
//! A destination says only where to start: a page and a point near the top left of what it names.
//! Where that ends is worked out here, from the page's blocks in reading order (`reader_export`'s
//! flow, which has told columns, tables, figures and running heads apart) and from where the
//! document's other destinations of the same kind start. hyperref's names (`cite.`, `figure.`) say
//! what a place is, and so do some publishers'; where the name says nothing, what stands there does.
//!
//! No place found for certain is no preview: a wrong one is worse than none.
//!
//! A book (an EPUB) has neither the inspector nor names: its own links say where they lead, its
//! marked notes how long they are, and its paragraphs are known for what they are.

use reader_core::{CancelToken, Document, LinkTarget, PaginationState, Rect, TextPage};
use reader_export::{Block, Flow, Pass, flow};
use reader_ops::inspect::{Dest, Inspector, Link};
use regex::Regex;
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, LazyLock, Mutex, OnceLock, PoisonError};

/// What a link leads to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// An entry of the reference list.
    Reference,
    /// A figure, a table or an algorithm, its caption with it.
    Figure,
    Equation,
    Footnote,
    /// Anywhere else in the text: a section's heading, a theorem, a paragraph.
    Text,
}

impl Kind {
    /// The kind in one lower-case word, as the command line's JSON has it.
    pub fn id(self) -> &'static str {
        match self {
            Kind::Reference => "reference",
            Kind::Figure => "figure",
            Kind::Equation => "equation",
            Kind::Footnote => "footnote",
            Kind::Text => "text",
        }
    }
}

/// A piece of a page, in page space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    /// 0-based.
    pub page: usize,
    pub rect: Rect,
}

/// What to show for a link.
#[derive(Clone, Debug, PartialEq)]
pub struct Preview {
    pub kind: Kind,
    /// In reading order: more than one when an entry runs on in the next column or over the page.
    pub areas: Vec<Area>,
    /// The words there: a figure's are its caption's.
    pub text: String,
}

/// A document's destinations and pages as previews need them, read once each and kept. Share one
/// between threads: a worker works a preview out while others read theirs.
pub struct Previews {
    doc: Document,
    /// None for a book.
    insp: Option<Inspector>,
    pass: OnceLock<Option<Pass>>,
    /// The named destinations by the kind their names say, then in the document's order.
    named: OnceLock<BTreeMap<String, Vec<Start>>>,
    /// Where the links that name no destination lead, over the whole document.
    unnamed: OnceLock<Vec<Start>>,
    pages: Mutex<Vec<(usize, Arc<Read>)>>,
}

/// Where a destination puts its page's top left: page (0-based), x when it has one, y.
type Start = (usize, Option<f32>, f32);

/// A page and the one after it, read.
struct Read {
    flow: Flow,
    /// Their lines in reading order, running heads and page numbers left out.
    lines: Vec<Line>,
    /// The flow's blocks that are running text.
    prose: Vec<bool>,
    texts: Vec<Arc<TextPage>>,
}

struct Line {
    page: usize,
    rect: Rect,
    chars: std::ops::Range<usize>,
    /// Its block's place in the flow.
    block: usize,
}

/// Pages kept read. A reader's links lead to the reference list's few pages again and again.
const KEEP: usize = 12;
/// An entry longer than this has an end that wasn't found.
const ENTRY_LINES: usize = 24;
/// No caption, footnote or algorithm is longer.
const LONGEST: usize = 60;
/// A page of more lines isn't one to read (a map's labels, a file made to be slow): what is worked
/// out here compares lines with each other. The densest pages of ten papers and manuals have under two hundred.
const MOST_LINES: usize = 3000;
/// More places on one page than this aren't a list's entries, but a file made to be slow: each one's
/// preview is worked out against the others. A page of references has under two hundred.
pub const MOST_PLACES: usize = 500;
/// The lines shown of running text, its heading's included.
const TEXT_LINES: usize = 9;
/// A place's first line starts within this many points below the point the destination gives.
const NEAR: f32 = 48.0;

/// `[13]`, `13.`, `(13)`: what a numbered entry starts with.
static MARKER: LazyLock<Regex> = LazyLock::new(|| compile(r"^\s*(?:\[([^\]\s]{1,12})\]|\(?(\d{1,4})[.)])(?:\s|$)"));
/// A caption's own label.
static LABEL: LazyLock<Regex> = LazyLock::new(|| {
    compile(r"^\s*(?i:fig(?:ure|\.)?|table|tab\.|algorithm|scheme|chart|listing|plate|abbildung|abb\.|tabelle|tableau|图|圖|表|図|算法|그림|표)\s*(?:[A-Z]{1,2}[.-]?)?(?:\d|[IVX]+\b)")
});
/// A label and a title straight after it.
static NAMED: LazyLock<Regex> = LazyLock::new(|| compile(r"^\s*\S+\s*(?:[A-Z]{1,2}[.-]?)?[\dIVX]+(?:[.-]\d+)*[a-z]?\s+[\p{Lu}\p{Han}(]"));
/// An equation's number at the end of its line.
static NUMBER: LazyLock<Regex> = LazyLock::new(|| compile(r"\((?:[A-Z]{1,2}[.-]?)?\d{1,3}(?:[.-]\d{1,3}){0,2}[a-z]?['′*]?\)\s*$"));

/// A pattern of this file's own.
#[expect(clippy::expect_used, reason = "the pattern is a constant here, not input: failing to compile is a bug in this file")]
fn compile(pattern: &str) -> Regex {
    Regex::new(pattern).expect("a valid pattern")
}

impl Previews {
    /// None for a document the inspector can't read, and isn't a book.
    pub fn new(doc: &Document) -> Option<Self> {
        let insp = if doc.is_pdf() { Some(Inspector::from_document(doc)?) } else { None };
        Some(Self { doc: doc.clone(), insp, pass: OnceLock::new(), named: OnceLock::new(), unnamed: OnceLock::new(), pages: Mutex::default() })
    }

    /// What the link at `rect` on `page` (0-based), as the document's links have it, leads to.
    pub fn of_link(&self, page: usize, rect: [f32; 4], cancel: &CancelToken) -> Option<Preview> {
        // The same link read twice, one of them rounded to a hundredth of a point.
        let same = |r: &[f32; 4]| r.iter().zip(rect).all(|(a, b)| (a - b).abs() < 0.02);
        let Some(insp) = &self.insp else {
            // Until all of a book is laid out its pages' numbers move.
            if !matches!(self.doc.pagination_state(), PaginationState::Exact) {
                return None;
            }
            let (i, link) = self.doc.links(page).into_iter().enumerate().find(|(_, l)| same(&l.rect))?;
            let LinkTarget::Page { page: to, top } = link.target else { return None };
            return self.in_book(to, top, self.doc.note_preview(page, i).map(|n| n.text), cancel);
        };
        let link = insp.links(page).ok()?.into_iter().find(|l| l.action.kind == "goto" && same(&l.rect))?;
        self.of_dest(link.action.dest.as_ref()?, cancel)
    }

    /// What a book has at `y` on `page`, where a chapter starts without one: a note of this text, or
    /// what stands there.
    fn in_book(&self, page: usize, y: Option<f32>, note: Option<String>, cancel: &CancelToken) -> Option<Preview> {
        let read = self.read(page, cancel)?;
        let drawn: Vec<Rect> = read.flow.blocks.iter().filter_map(|b| b.region).filter(|r| r.0 == page).map(|r| r.1).collect();
        let y = y.or_else(|| drawn.iter().chain(read.lines.iter().filter(|l| l.page == page).map(|l| &l.rect)).map(|r| r.y0).min_by(f32::total_cmp))?;
        let start = (page, None, y);
        // Down the page and then over it: a book's page is one column, whatever stands indented.
        let under = |l: &&(usize, &Line)| l.1.page > page || mid(&l.1.rect) > y - 1.0 && l.1.rect.y0 < y + NEAR;
        let first = read.lines.iter().enumerate().filter(|l| under(&l)).min_by(|a, b| (a.1.page, a.1.rect.y0).partial_cmp(&(b.1.page, b.1.rect.y0)).unwrap_or(Ordering::Equal)).map(|(i, _)| i);
        if let (Some(first), Some(note)) = (first, note) {
            return read.note(first, &note);
        }
        let over = first.and_then(|i| read.lines.get(i)).filter(|l| l.page == page).map_or(f32::MAX, |l| l.rect.y0);
        let figure = drawn.iter().any(|r| r.y1 > y && r.y0 < (y + NEAR).min(over));
        figure.then(|| read.figure(start, None)).flatten().or_else(|| first.and_then(|i| read.item(i).or_else(|| read.passage(i))))
    }

    /// What `link`, one of this document's, leads to.
    pub fn of(&self, link: &Link, cancel: &CancelToken) -> Option<Preview> {
        match self.insp {
            Some(_) => self.of_dest(link.action.dest.as_ref()?, cancel),
            None => self.of_link(link.page.checked_sub(1)?, link.rect, cancel),
        }
    }

    /// What a destination of this document names.
    fn of_dest(&self, dest: &Dest, cancel: &CancelToken) -> Option<Preview> {
        let page = dest.page?.checked_sub(1)?;
        let class = dest.name.as_deref().map(class_of);
        let class = class.as_deref();
        // A page as a whole, by its fit or by hyperref's name for one.
        let y = dest.y?;
        if matches!(class, Some("page" | "Doc-Start")) {
            return None;
        }
        // A left edge of 0 is what a writer without one puts.
        let start = (page, dest.x.filter(|x| *x > 1.0), y);
        let read = self.read(page, cancel)?;
        let says = class.and_then(kind_of);
        let found = match says {
            Some(Kind::Figure) => read.figure(start, class),
            Some(Kind::Equation) => read.equation(start),
            _ => None,
        };
        if let Some(p) = found {
            return Some(p);
        }
        let first = read.landing(start)?;
        let block = read.flow.blocks.get(read.lines.get(first)?.block)?;
        let starts = self.starts(class, page);
        match says {
            Some(Kind::Reference) => return read.entry(first, &starts, true),
            Some(Kind::Footnote) => return read.footnote(first),
            // A section's, a line or two up from its heading.
            Some(_) => {
                let heading = |i: &usize| read.lines.get(*i).is_some_and(|l| l.page == page && l.rect.y0 < start.2 + NEAR && read.flow.blocks.get(l.block).is_some_and(|b| matches!(b.block, Block::Heading { .. })));
                let skip = read.lines.get(first).is_some_and(|l| read.prose(l) && !heading(&first));
                return read.passage(if skip { (first..first + 4).find(heading).unwrap_or(first) } else { first });
            }
            None => {}
        }
        match &block.block {
            Block::Figure { .. } | Block::Table { .. } | Block::Caption(_) => read.figure(start, class).or_else(|| read.passage(first)),
            Block::Footnote { .. } => read.footnote(first),
            Block::Title(_) | Block::Heading { .. } => read.passage(first),
            _ => read.entry(first, &starts, false).or_else(|| read.numbered(first)).or_else(|| read.passage(first)),
        }
    }

    /// Where the destinations of `class` (or, for a link that names none, the others that don't)
    /// start on `page` and the one after.
    fn starts(&self, class: Option<&str>, page: usize) -> Vec<Start> {
        let all = match class {
            Some(c) => self
                .named
                .get_or_init(|| {
                    let mut by: BTreeMap<String, Vec<Start>> = BTreeMap::new();
                    let mut all: Vec<_> = self.insp.iter().flat_map(Inspector::named_dests).filter_map(|(name, d)| Some((class_of(&String::from_utf8_lossy(name)), (d.page?.checked_sub(1)?, d.x, d.y?)))).collect();
                    all.sort_by(|a, b| a.1.0.cmp(&b.1.0).then(a.1.2.total_cmp(&b.1.2)));
                    for (class, start) in all {
                        by.entry(class).or_default().push(start);
                    }
                    by
                })
                .get(c)
                .map(Vec::as_slice),
            None => Some(
                self.unnamed
                    .get_or_init(|| {
                        let links = self.insp.iter().flat_map(|i| (0..i.page_count()).filter_map(|p| i.links(p).ok())).flatten();
                        let mut all: Vec<Start> = links.filter_map(|l| l.action.dest.filter(|d| d.name.is_none())).filter_map(|d| Some((d.page?.checked_sub(1)?, d.x, d.y?))).collect();
                        all.sort_by(|a, b| a.0.cmp(&b.0).then(a.2.total_cmp(&b.2)).then(a.1.partial_cmp(&b.1).unwrap_or(Ordering::Equal)));
                        all
                    })
                    .as_slice(),
            ),
        };
        let mut starts: Vec<Start> = all.unwrap_or_default().iter().filter(|s| s.0 == page || s.0 == page + 1).copied().collect();
        // Many links lead to one place.
        starts.dedup();
        if starts.len() > 2 * MOST_PLACES { Vec::new() } else { starts }
    }

    fn read(&self, page: usize, cancel: &CancelToken) -> Option<Arc<Read>> {
        if let Some((_, r)) = self.pages.lock().unwrap_or_else(PoisonError::into_inner).iter().find(|(p, _)| *p == page) {
            return Some(Arc::clone(r));
        }
        let pass = match self.pass.get() {
            Some(p) => p,
            None => {
                let pass = Pass::sample(&self.doc, cancel).ok();
                // Stopped half way says nothing about the document: the next asks again.
                if cancel.is_cancelled() {
                    return None;
                }
                self.pass.get_or_init(|| pass)
            }
        }
        .as_ref()?;
        // Lines are followed down the page: on one whose text lies on its side, nothing here holds.
        let texts: Vec<Arc<TextPage>> = (page..(page + 2).min(self.doc.page_count())).map_while(|p| self.doc.text_page(p).ok().filter(|t| t.lines.len() <= MOST_LINES && upright(t))).collect();
        if texts.is_empty() {
            return None;
        }
        let pages: Vec<usize> = texts.iter().map(|t| t.page).collect();
        let flow = flow(&self.doc, &pages, pass, cancel).ok()?;
        let mut lines: Vec<Line> = Vec::new();
        for (block, b) in flow.blocks.iter().enumerate() {
            // A figure's own words are the figure's, not lines to read.
            if b.region.is_some() {
                continue;
            }
            for s in &b.source {
                match lines.last_mut() {
                    // A mark set apart from its line has the line's box: one line.
                    Some(l) if l.page == s.page && l.block == block && l.rect == s.rect => l.chars = l.chars.start.min(s.chars.start)..l.chars.end.max(s.chars.end),
                    _ => lines.push(Line { page: s.page, rect: s.rect, chars: s.chars.clone(), block }),
                }
            }
        }
        let prose = flow.blocks.iter().map(|b| prose(&b.block)).collect();
        let read = Arc::new(Read { flow, lines, prose, texts });
        let mut kept = self.pages.lock().unwrap_or_else(PoisonError::into_inner);
        if kept.len() >= KEEP {
            kept.remove(0);
        }
        kept.push((page, Arc::clone(&read)));
        drop(kept);
        Some(read)
    }
}

/// The kind a destination's name says, as far as names of its document compare: what stands before
/// hyperref's first dot (`cite.vaswani2017`), or before the number (`bib13`, `CR13`, `Fig2`).
fn class_of(name: &str) -> String {
    match name.split_once('.') {
        Some((class, _)) if !class.is_empty() => class.to_string(),
        _ => name.trim_end_matches(|c: char| c.is_ascii_digit()).to_string(),
    }
}

/// What the names hyperref and the larger publishers write say a place is; None says nothing.
fn kind_of(class: &str) -> Option<Kind> {
    Some(match class.to_ascii_lowercase().trim_end_matches(['-', '_']) {
        "cite" | "bib" | "cr" | "ref" | "bibr" | "bb" => Kind::Reference,
        "figure" | "fig" | "f" | "table" | "tab" | "tbl" | "t" | "algorithm" | "algocf" | "subfigure" | "subtable" | "listing" | "lstlisting" | "scheme" => Kind::Figure,
        "equation" | "equ" | "eq" | "eqn" | "fd" | "ams" => Kind::Equation,
        "hfootnote" | "footnote" | "fn" => Kind::Footnote,
        "part" | "chapter" | "section" | "subsection" | "subsubsection" | "paragraph" | "appendix" | "sec" => Kind::Text,
        _ => return None,
    })
}

/// Whether most of a page's text reads from left to right as the page is shown.
fn upright(t: &TextPage) -> bool {
    let set = t.chars.iter().filter(|c| !c.synthetic && !c.c.is_whitespace());
    let (on, all) = set.fold((0_usize, 0_usize), |(on, all), c| (on + usize::from(c.quad.direction().x > 0.9), all + 1));
    on * 2 > all
}

/// A paragraph of some length, a heading or a list: running text, not a drawing's label or a
/// formula.
fn prose(block: &Block) -> bool {
    match block {
        Block::Para(t) => {
            let t = reader_export::plain(t);
            let words = t.split_whitespace().filter(|w| w.chars().filter(|c| c.is_alphabetic()).nth(2).is_some()).nth(7).is_some();
            (words || t.chars().filter(|c| reader_core::text::is_cjk(*c)).nth(15).is_some()) && !LABEL.is_match(&t)
        }
        Block::Heading { .. } | Block::Title(_) | Block::List { .. } => true,
        _ => false,
    }
}

/// How much of the narrower one's width the two share.
fn shared(a: &Rect, b: &Rect) -> f32 {
    (a.x1.min(b.x1) - a.x0.max(b.x0)) / a.width().min(b.width()).max(1.0)
}

fn mid(r: &Rect) -> f32 {
    f32::midpoint(r.y0, r.y1)
}

/// Whether `a` is in `b`, by its middle.
fn within(a: &Rect, b: &Rect) -> bool {
    mid(a) > b.y0 && mid(a) < b.y1 && shared(a, b) > 0.5
}

/// Around what is shown, so a letter's edge isn't cut; under half the space between two lines.
fn pad(r: Rect) -> Rect {
    r.inflate(2.0, 1.0)
}

impl Read {
    fn text(&self, l: &Line) -> String {
        self.texts.iter().find(|t| t.page == l.page).map_or_default(|t| t.text_range(l.chars.clone()))
    }

    /// The words of `lines`, a word broken at a line's end whole.
    fn words(&self, lines: &[usize]) -> String {
        let mut out = String::new();
        for l in lines.iter().filter_map(|&i| self.lines.get(i)) {
            let page = self.texts.iter().filter(|t| t.page == l.page);
            let hyphenated = page.clone().flat_map(|t| &t.lines).any(|t| t.hyphenated && t.chars.end == l.chars.end);
            let broken = page.filter_map(|t| t.chars.get(l.chars.clone())?.last()).any(|c| c.c == '\u{ad}');
            out.push_str(self.text(l).replace('\n', " ").trim());
            if hyphenated && out.ends_with(['-', '\u{ad}', '‐']) {
                out.pop();
            } else if !broken {
                out.push(' ');
            }
        }
        out.trim_end().to_string()
    }

    /// The line a destination points at: the first under it in the column it names.
    fn landing(&self, (page, x, y): Start) -> Option<usize> {
        let under = |l: &Line| l.page == page && mid(&l.rect) > y - 1.0 && l.rect.y0 < y + NEAR;
        // Set at a page's foot, for what the break moved to the next one's top.
        let rest = |r: &Rect| r.y1 > y;
        if !self.lines.iter().any(|l| l.page == page && rest(&l.rect)) && !self.flow.blocks.iter().filter_map(|b| b.region).any(|(p, r)| p == page && rest(&r)) {
            let top = self.lines.iter().position(|l| l.page == page + 1)?;
            let heading = |i: &usize| self.lines.get(*i).and_then(|l| self.flow.blocks.get(l.block)).is_some_and(|b| matches!(b.block, Block::Heading { .. }));
            return Some((top..self.lines.len().min(top + 40)).find(heading).unwrap_or(top));
        }
        // The first of each column.
        let mut firsts: Vec<(usize, &Line)> = Vec::new();
        for (i, l) in self.lines.iter().enumerate().filter(|(_, l)| under(l)) {
            match firsts.iter_mut().find(|(_, f)| shared(&f.rect, &l.rect) > 0.0) {
                Some(f) if mid(&l.rect) + 1.0 < mid(&f.1.rect) => *f = (i, l),
                Some(_) => {}
                None => firsts.push((i, l)),
            }
        }
        let Some(x) = x else {
            // Without a left edge, side by side columns are a guess.
            return match firsts.as_slice() {
                [(i, _)] => Some(*i),
                _ => None,
            };
        };
        // hyperref points up to a label's width left of an entry, so past the end of the lines of
        // the column before: nearest by where lines start, then by being inside one.
        let far = |l: &Line| {
            let off = (l.rect.x0 - x).abs();
            if off <= 40.0 {
                off
            } else if x > l.rect.x0 && x < l.rect.x1 - 10.0 {
                41.0
            } else {
                42.0 + off
            }
        };
        firsts.into_iter().min_by(|a, b| far(a.1).total_cmp(&far(b.1))).map(|(i, _)| i)
    }

    /// The left edge of the column `l` stands in, as its page's lines have it.
    fn column(&self, l: &Line) -> f32 {
        self.lines.iter().filter(|o| o.page == l.page && shared(&o.rect, &l.rect) > 0.5).map(|o| o.rect.x0).fold(l.rect.x0, f32::min)
    }

    /// The reference entry whose first line is `first`: down to the next one's, in this column, the
    /// next, or over the page. `sure`: its name says it is one; otherwise the list has to show it.
    fn entry(&self, first: usize, starts: &[Start], sure: bool) -> Option<Preview> {
        let head = self.lines.get(first)?;
        let others: BTreeSet<usize> = starts.iter().filter_map(|&s| self.landing(s)).filter(|&i| i > first).collect();
        let next = others.first().copied();
        let marked = MARKER.is_match(&self.text(head));
        if !sure && !(marked && !matches!(self.flow.blocks.get(head.block)?.block, Block::Heading { .. }) || next.is_some_and(|n| n - first <= ENTRY_LINES && self.lines.get(n).is_some_and(|l| (self.column(l) - l.rect.x0).abs() < 2.0) && (self.column(head) - head.rect.x0).abs() < 2.0)) {
            return None;
        }
        let edge = head.rect.x0 - self.column(head);
        // The indent of the lines after an entry's first, when they have one.
        let hanging = self.lines.get(first + 1).filter(|l| l.page == head.page && l.rect.y0 > head.rect.y0 && shared(&l.rect, &head.rect) > 0.5).is_some_and(|l| l.rect.x0 > head.rect.x0 + 4.0);
        let mut take = vec![first];
        let mut ended = false;
        for i in first + 1..self.lines.len() {
            let (l, last) = (self.lines.get(i)?, self.lines.get(i - 1)?);
            let below = l.page == last.page && l.rect.y0 > last.rect.y0 && shared(&l.rect, &last.rect) > 0.5;
            let pitch = last.rect.height().max(1.0);
            let new_block = l.block != last.block;
            // Read on past a line set apart from its own (an address drawn over the line): not an end.
            let same_line = l.page == last.page && (mid(&l.rect) - mid(&last.rect)).abs() < pitch * 0.5;
            let ends = Some(i) == next
                || matches!(self.flow.blocks.get(l.block)?.block, Block::Heading { .. } | Block::Title(_) | Block::Caption(_) | Block::Footnote { .. })
                || (marked && !same_line && MARKER.is_match(&self.text(l)) && (l.rect.x0 - self.column(l) - edge).abs() < 8.0)
                || (hanging && !same_line && !marked && l.rect.x0 - self.column(l) < 2.0)
                || (new_block && below && l.rect.y0 - last.rect.y1 > pitch * 0.6);
            if ends {
                ended = true;
                break;
            }
            if next.is_none() && take.len() == ENTRY_LINES {
                break;
            }
            take.push(i);
        }
        // The list's last entry may end with the document's words.
        let last = take.last().is_some_and(|&i| i + 1 == self.lines.len());
        (ended || last).then(|| self.shown(Kind::Reference, &take))
    }

    /// A few lines from `first` on, in its column: what one sees on arriving there.
    fn passage(&self, first: usize) -> Option<Preview> {
        let head = self.lines.get(first)?;
        let mut take = vec![first];
        let mut at = head.rect;
        let mut wide = head.rect;
        for (i, l) in self.lines.iter().enumerate().skip(first + 1) {
            // A figure between, the column's end or another heading ends it.
            let on = l.page == head.page && l.rect.y0 > at.y0 - 2.0 && l.rect.y0 - at.y1 < 40.0 && l.rect.x0 < wide.x1 && l.rect.x1 > wide.x0;
            let block = &self.flow.blocks.get(l.block)?.block;
            let heading = matches!(block, Block::Heading { .. } | Block::Title(_));
            if !on || matches!(block, Block::Footnote { .. } | Block::Caption(_)) || (heading && l.block != head.block && take.len() > 3) || take.len() == TEXT_LINES {
                break;
            }
            take.push(i);
            at = l.rect;
            wide = wide.union(&l.rect);
        }
        let mut shown = self.shown(Kind::Text, &take);
        // Not through the middle of a formula taller than its line.
        if let Some(a) = shown.areas.first_mut() {
            let cut = |b: f32, l: &SetLine| l.rect.y0 < b - 2.0 && l.rect.y1 > b + 1.0 && l.rect.x0 < wide.x1 && l.rect.x1 > wide.x0;
            for _ in 0..8 {
                let Some(l) = self.set_lines(head.page).into_iter().find(|l| cut(a.rect.y1, l)) else { break };
                a.rect = self.on_page(head.page, a.rect.union(&pad(l.rect)));
            }
        }
        Some(shown)
    }

    /// `lines` as areas: a run of them down one column is one.
    fn shown(&self, kind: Kind, lines: &[usize]) -> Preview {
        let mut areas: Vec<Area> = Vec::new();
        let mut bottom = f32::MIN;
        for l in lines.iter().filter_map(|&i| self.lines.get(i)) {
            match areas.last_mut() {
                Some(a) if a.page == l.page && l.rect.y1 > bottom - l.rect.height() && l.rect.x0 < a.rect.x1 + 24.0 => a.rect = a.rect.union(&l.rect),
                // From the column's edge: an entry going on in the next keeps its indent.
                _ => areas.push(Area { page: l.page, rect: Rect { x0: if kind == Kind::Reference { self.column(l) } else { l.rect.x0 }, ..l.rect } }),
            }
            bottom = l.rect.y1;
        }
        for a in &mut areas {
            a.rect = self.on_page(a.page, pad(a.rect));
        }
        Preview { kind, areas, text: self.words(lines) }
    }

    fn on_page(&self, page: usize, r: Rect) -> Rect {
        self.texts.iter().find(|t| t.page == page).map_or(r, |t| r.intersect(&Rect::new(0.0, 0.0, t.size.w, t.size.h)))
    }

    /// The figure or table at a destination, its caption with it. The destination is at its top, or
    /// at its caption where the document's class puts it there.
    fn figure(&self, (page, x, y): Start, class: Option<&str>) -> Option<Preview> {
        let captions = self.captions(page);
        // One with a caption inside is no figure: rows read out of the text around several.
        let whole = |r: &Rect| !captions.iter().any(|c| mid(&c.rect) > r.y0 && mid(&c.rect) < r.y1 && shared(&c.rect, r) > 0.5);
        let regions: Vec<Rect> = self.flow.blocks.iter().filter_map(|b| b.region).filter(|r| r.0 == page).map(|r| r.1).filter(whole).collect();
        let gap = |a: &Rect, b: &Rect| (a.y0.max(b.y0) - a.y1.min(b.y1)).max(0.0);
        // How far to the side: a destination can stand at either end of a figure, and past it.
        let aside = |r: &Rect| x.map_or(0.0, |x| (r.x0 - x).max(x - r.x1).max(0.0));
        // The first caption down from there, its own column's and of the kind its name says. An
        // algorithm's destination is a little under its title; another's that is past is another's.
        let class = class.unwrap_or_default().to_ascii_lowercase();
        let cost = |c: &Caption| {
            let other = (class.contains("fig") && c.table) || (class.starts_with("tab") && (!c.table || c.steps)) || (class.starts_with("algo") && !c.steps);
            let side = aside(&c.rect);
            (c.rect.y0 - y).max((y - c.rect.y0) * 5.0) + if side > 60.0 { side * 3.0 } else { 0.0 } + if other { 500.0 } else { 0.0 }
        };
        let nearest = captions.iter().enumerate().filter(|(_, c)| c.rect.y1 > y - if c.steps { 14.0 } else { 4.0 }).map(|(i, c)| (i, cost(c))).min_by(|a, b| a.1.total_cmp(&b.1));
        let Some((mine, _)) = nearest else {
            // Drawn there, with nothing said of it.
            let r = regions.iter().filter(|r| mid(r) > y && r.y0 < y + NEAR && aside(r) < 60.0).min_by(|a, b| a.y0.total_cmp(&b.y0))?;
            return Some(Preview { kind: Kind::Figure, areas: vec![Area { page, rect: self.on_page(page, pad(*r)) }], text: String::new() });
        };
        let label = captions.get(mine)?;
        let at_caption = label.rect.y0 - y < 28.0;
        // Nothing of the running text stands between a caption and what belongs to it.
        let clear = |a: &Rect, b: &Rect| {
            let (top, bottom) = (a.y1.min(b.y1), a.y0.max(b.y0));
            !self.lines.iter().any(|l| l.page == page && mid(&l.rect) > top && mid(&l.rect) < bottom && shared(&l.rect, a) > 0.0 && shared(&l.rect, b) > 0.0 && self.prose(l) && !captions.iter().any(|c| c.has(&l.chars)))
        };
        // Whether a caption's body is under it: a table's as a rule, unless this destination is above
        // the caption, at a body's top. The page's other tables are set alike.
        let below = |c: &Caption| regions.iter().any(|r| r.y0 > c.rect.y1 - 6.0 && shared(r, &c.rect) > 0.0 && gap(r, &c.rect) < 30.0);
        let under = |i: usize, c: &Caption| c.table && !(!at_caption && (i == mine || label.table)) && below(c);
        // How far a body is from a caption it can belong to.
        let far = |i: usize, c: &Caption, r: &Rect| {
            let side = if under(i, c) { r.y0 > c.rect.y1 - 6.0 } else { r.y1 < c.rect.y0 + 6.0 };
            (side && shared(r, &c.rect) > 0.0 && clear(r, &c.rect)).then(|| gap(r, &c.rect))
        };
        // Its caption is the nearest in a column: figures side by side can come as one.
        let owned = |r: &Rect| far(mine, label, r).is_some_and(|d| !captions.iter().enumerate().any(|(i, c)| i != mine && shared(&c.rect, &label.rect) > 0.0 && far(i, c, r).is_some_and(|o| o < d)));
        let taken = |r: &Rect| captions.iter().enumerate().any(|(i, c)| far(i, c, r).is_some());
        let mut all = label.rect;
        // Of one that spans two figures side by side, this one's side.
        let side = |whole: &Rect| {
            let mut r = *whole;
            for (_, c) in captions.iter().enumerate().filter(|(i, c)| *i != mine && far(*i, c, whole).is_some()) {
                if c.rect.x0 > label.rect.x1 {
                    r.x1 = r.x1.min(f32::midpoint(label.rect.x1, c.rect.x0));
                } else if c.rect.x1 < label.rect.x0 {
                    r.x0 = r.x0.max(f32::midpoint(c.rect.x1, label.rect.x0));
                }
            }
            r
        };
        let mut parts: Vec<Rect> = regions.iter().filter(|r| owned(r)).map(side).collect();
        if under(mine, label) {
            // The body, and no more: the next table's caption may be missing.
            parts.sort_by(|a, b| a.y0.total_cmp(&b.y0));
            parts.truncate(1);
        }
        for r in &parts {
            all = all.union(r);
        }
        // A panel beside those, past the end of a short caption, that is no other caption's.
        for r in regions.iter().filter(|r| !parts.is_empty() && !taken(r)) {
            if r.y0 >= all.y0 - 12.0 && r.y1 <= all.y1 && (r.x0 - all.x1).max(all.x0 - r.x1) < 40.0 {
                all = all.union(r);
            }
        }
        if parts.is_empty() && label.steps {
            // An algorithm that wasn't read as a table: its title's lines go on down to its end.
        } else if parts.is_empty() {
            // A drawing that wasn't told apart: from the destination down, or with that at the
            // caption, from the text above. As wide as that text.
            let above = self.lines.iter().filter(|l| l.page == page && self.prose(l) && l.rect.y1 < label.rect.y0 && shared(&l.rect, &label.rect) > 0.5).max_by(|a, b| a.rect.y1.total_cmp(&b.rect.y1));
            let top = if at_caption { above.filter(|_| !label.table).map(|l| l.rect.y1 + 4.0) } else { Some(y) };
            // A caption alone isn't its figure.
            let top = top.filter(|t| label.rect.y0 - t > 40.0)?;
            if let Some(l) = above {
                all = all.union(&Rect { y0: all.y0, y1: all.y1, ..l.rect });
            }
            all.y0 = all.y0.min(top);
        } else if !at_caption && y < all.y0 {
            // Its top is where the destination says, whatever part of the drawing was told apart.
            if !captions.iter().enumerate().any(|(i, c)| i != mine && mid(&c.rect) > y && c.rect.y1 < all.y0 && shared(&c.rect, &all) > 0.0) {
                all.y0 = y;
                let column = all;
                for l in self.set_lines(page).iter().filter(|l| mid(&l.rect) > y && l.rect.y1 < label.rect.y0 && shared(&l.rect, &column) > 0.5) {
                    all = all.union(&l.rect);
                }
            }
        }
        // What is another's: a caption, or a body of one.
        let others: Vec<Rect> = captions.iter().enumerate().filter(|(i, _)| *i != mine).map(|(_, c)| c.rect).chain(regions.iter().filter(|r| taken(r) && !owned(r)).copied()).collect();
        // The words within or against it: a drawing's labels past its region's edge, a panel's own
        // caption between the region and the figure's.
        for l in self.set_lines(page) {
            let mine = !captions.iter().any(|c| c.has(&l.chars)) && !self.lines.iter().any(|o| o.page == page && o.chars.start <= l.chars.start && o.chars.end >= l.chars.end && self.prose(o));
            if mine && l.rect.y1 > all.y0 - 3.0 && l.rect.y0 < all.y1 - 1.0 && shared(&l.rect, &all) > 0.5 && !others.iter().any(|o| within(&l.rect, o)) {
                all = all.union(&l.rect);
            }
        }
        all = all.inflate(4.0, 3.0);
        if !parts.is_empty() && !under(mine, label) {
            // A chart's title drawn as shapes is above what was told apart: up into the empty space.
            let ceiling = self.lines.iter().filter(|l| l.page == page && l.rect.y1 < all.y0 + 3.5 && shared(&l.rect, &all) > 0.0).map(|l| l.rect.y1 + 0.5).fold(0.0, f32::max);
            all.y0 = (all.y0 - 8.0).max(ceiling).min(all.y0);
        }
        let body = parts.iter().map(|r| r.y0).fold(label.rect.y0, f32::min);
        let over = others.iter().filter(|o| o.y0 < all.y0 && o.y1 > all.y0 && mid(o) < body && shared(o, &all) > 0.0).map(|o| o.y1 + 0.5).fold(all.y0, f32::max);
        all.y0 = over.min(body - 0.7).max(all.y0);
        // Up to the text and the captions beside it, in the next column or around it.
        let text = self.lines.iter().filter(|l| l.page == page && self.prose(l)).map(|l| l.rect);
        for o in text.chain(captions.iter().map(|c| c.rect)).filter(|o| o.y1 > all.y0 && o.y0 < all.y1) {
            if o.x0 > label.rect.x1 {
                all.x1 = all.x1.min(o.x0 - 3.0);
            } else if o.x1 < label.rect.x0 {
                all.x0 = all.x0.max(o.x1 + 3.0);
            }
        }
        Some(Preview { kind: Kind::Figure, areas: vec![Area { page, rect: self.on_page(page, all) }], text: label.text.clone() })
    }

    /// Whether a line is running text.
    fn prose(&self, l: &Line) -> bool {
        self.prose.get(l.block).copied().unwrap_or_default()
    }

    /// The captions of `page` that have a label ("Figure 2").
    fn captions(&self, page: usize) -> Vec<Caption> {
        let lines = self.set_lines(page);
        let tables: Vec<Rect> = self.flow.blocks.iter().filter(|b| matches!(b.block, Block::Table { .. })).filter_map(|b| b.region).filter(|r| r.0 == page).map(|r| r.1).collect();
        // A label with a point after it ("… in Table 2. We") or nothing ("Table 4 Continual learning
        // …"): when its block in the flow starts there, and it doesn't read on as a sentence.
        let said = |l: &SetLine| {
            let starts = |(i, o): (usize, &Line)| o.page == page && o.chars.start <= l.chars.start && o.chars.end > l.chars.start && i.checked_sub(1).and_then(|p| self.lines.get(p)).is_none_or(|p| p.block != o.block);
            let apart = || !lines.iter().any(|o| mid(&o.rect) < mid(&l.rect) - 3.0 && l.rect.y0 - o.rect.y1 < l.rect.height() * 0.4 && shared(&o.rect, &l.rect) > 0.5);
            (NAMED.is_match(&l.text) || set_off(&l.text)) && self.lines.iter().enumerate().any(starts) || set_off(&l.text) && apart()
        };
        let mut out: Vec<Caption> = Vec::new();
        for (i, l) in lines.iter().enumerate() {
            if LABEL.is_match(&l.text) && (marked_off(&l.text) || said(l)) && !out.iter().any(|c| c.has(&l.chars)) {
                let first = l.text.trim_start().to_lowercase();
                let steps = first.starts_with("algo") || first.starts_with('算');
                // Not a table's own rows: they can follow its caption as closely as its next line would.
                let rows: Vec<&Rect> = tables.iter().filter(|r| !within(&l.rect, r)).collect();
                let run = follow(&lines, i, if steps { 1.2 } else { 0.45 }, |n| LABEL.is_match(&n.text) && set_off(&n.text) || rows.iter().any(|r| within(&n.rect, r)));
                let rect = run.iter().fold(l.rect, |r, n| r.union(&n.rect));
                let text = if steps { l.text.trim().to_string() } else { joined(&run) };
                out.push(Caption { rect, table: steps || first.starts_with(['t', '表']), steps, text, lines: run.iter().map(|n| n.chars.clone()).collect() });
            }
        }
        out
    }

    /// The paragraph that `first` starts when it has a number or a sign of its own: a note, or an
    /// entry of a list, and nothing that follows it.
    fn item(&self, first: usize) -> Option<Preview> {
        static SIGN: LazyLock<Regex> = LazyLock::new(|| compile(r"^\s*(?:\[[^\]\s]{1,12}\]|\(?\d{1,4}[.)]?(?:\s|$)|[*†‡§¶]+)\s*"));
        let head = self.lines.get(first)?;
        let starts = first.checked_sub(1).and_then(|i| self.lines.get(i)).is_none_or(|l| l.block != head.block);
        let heading = matches!(self.flow.blocks.get(head.block)?.block, Block::Heading { .. } | Block::Title(_));
        let text = self.text(head);
        let sign = SIGN.find(&text).filter(|_| starts && !heading)?;
        // The sign can have a line of its own, which is read as a block.
        let alone = sign.end() == text.len();
        let last = head.block + usize::from(alone);
        let n = self.lines.get(first..)?.iter().take(LONGEST).take_while(|l| l.block <= last).count();
        Some(self.shown(Kind::Text, &(first..first + n).collect::<Vec<_>>()))
    }

    /// A book's note, from its first line on for as many letters as it has, over the page too.
    fn note(&self, first: usize, text: &str) -> Option<Preview> {
        let letters = |t: &str| t.chars().filter(|c| c.is_alphanumeric()).count();
        let all = letters(text);
        let mut got = 0;
        let more = |l: &&Line| {
            let on = got < all;
            got += letters(&self.text(l));
            on
        };
        let n = self.lines.get(first..)?.iter().take(LONGEST).take_while(more).count();
        (n > 0).then(|| self.shown(Kind::Footnote, &(first..first + n).collect::<Vec<_>>()))
    }

    /// A footnote from its first line on: down the page to the next one's, whatever blocks the
    /// formulas in it broke it into.
    fn footnote(&self, first: usize) -> Option<Preview> {
        let head = self.lines.get(first)?;
        let lines = self.set_lines(head.page);
        // Its words, not the raised mark before them, which can be a line of its own.
        let on = |l: &SetLine| l.chars.start < head.chars.end && l.chars.end > head.chars.start;
        let at = lines.iter().enumerate().filter(|(_, l)| on(l)).max_by(|a, b| a.1.rect.width().total_cmp(&b.1.rect.width())).map(|(i, _)| i)?;
        let next = |n: &SetLine| self.lines.iter().any(|o| o.page == head.page && o.block != head.block && (o.chars.start..o.chars.start + 4).contains(&n.chars.start) && matches!(self.flow.blocks.get(o.block).map(|b| &b.block), Some(Block::Footnote { .. })));
        let run = follow(&lines, at, 0.45, next);
        let rect = run.iter().fold(head.rect, |r, n| r.union(&n.rect));
        Some(Preview { kind: Kind::Footnote, areas: vec![Area { page: head.page, rect: self.on_page(head.page, pad(rect)) }], text: [self.words(&[first]), joined(run.get(1..).unwrap_or_default())].join(" ").trim_end().to_string() })
    }

    /// The numbered equation at a destination: its lines down to its number.
    fn equation(&self, (page, x, y): Start) -> Option<Preview> {
        let ends = |l: &SetLine| l.rect.x0 > x.unwrap_or(0.0) - 4.0 || l.rect.x1 > x.unwrap_or(0.0);
        let lines = self.set_lines(page);
        let number = lines
            .iter()
            .filter(|l| mid(&l.rect) > y - 2.0 && l.rect.y0 < y + 150.0 && ends(l) && NUMBER.is_match(&l.text))
            .min_by(|a, b| {
                let cost = |l: &SetLine| (l.rect.y0 - y).max(0.0) + if x.is_some_and(|x| l.rect.x1 - x > 330.0) && l.rect.x0 > x.unwrap_or(0.0) + 150.0 { 90.0 } else { 0.0 };
                cost(a).total_cmp(&cost(b))
            })?;
        self.around(page, &lines, number)
    }

    /// The equation `first` is a line of, when a number stands at its end.
    fn numbered(&self, first: usize) -> Option<Preview> {
        let l = self.lines.get(first)?;
        let lines = self.set_lines(l.page);
        let number = lines.iter().find(|n| (mid(&n.rect) - mid(&l.rect)).abs() < 4.0 && n.rect.x1 >= l.rect.x1 - 1.0 && NUMBER.is_match(&n.text))?;
        // "as in (3)" at a line's end isn't one.
        (!self.prose(l)).then(|| self.around(l.page, &lines, number)).flatten()
    }

    /// The equation whose number is `number`: what stands between the text over it and the text
    /// under it.
    fn around(&self, page: usize, lines: &[SetLine], number: &SetLine) -> Option<Preview> {
        // Its column: the lines that end where the number does.
        let left = lines.iter().filter(|l| (l.rect.x1 - number.rect.x1).abs() < 6.0 && l.rect.width() > 120.0).map(|l| l.rect.x0).fold(number.rect.x0, f32::min);
        let column = Rect::new(left - 8.0, 0.0, number.rect.x1 + 8.0, f32::MAX);
        let at = mid(&number.rect);
        let on = |l: &SetLine| l.rect.x0 > column.x0 && l.rect.x1 < column.x1;
        // Running text starts at the column's edge: a fraction read into its paragraph doesn't.
        let prose = |l: &SetLine| (mid(&l.rect) - at).abs() > 3.0 && l.rect.x0 < left + 24.0 && self.lines.iter().any(|o| o.page == page && o.chars.start <= l.chars.start && o.chars.end >= l.chars.end && self.prose(o));
        let rows: Vec<f32> = lines.iter().filter(|l| on(l) && prose(l)).map(|l| mid(&l.rect)).collect();
        let text = |l: &SetLine| rows.iter().any(|y| (y - mid(&l.rect)).abs() < 3.0);
        let over = lines.iter().filter(|l| on(l) && text(l) && mid(&l.rect) < at).map(|l| l.rect.y1).fold(at - 160.0, f32::max);
        let under = lines.iter().filter(|l| on(l) && text(l) && mid(&l.rect) > at).map(|l| l.rect.y0).fold(at + 160.0, f32::min);
        // What is on its row or against that, up to those.
        let mut all = number.rect;
        let mut inside: Vec<&SetLine> = Vec::new();
        loop {
            let more = lines.iter().filter(|l| on(l) && !text(l) && mid(&l.rect) > over && mid(&l.rect) < under && l.rect.y0 < all.y1 + 9.0 && l.rect.y1 > all.y0 - 9.0 && !inside.iter().any(|i| i.chars == l.chars));
            let more: Vec<&SetLine> = more.collect();
            if more.is_empty() {
                break;
            }
            all = more.iter().fold(all, |a, l| a.union(&l.rect));
            inside.extend(more);
        }
        if all.width() < 30.0 {
            return None;
        }
        inside.sort_by_key(|l| l.chars.start);
        let rect = Rect { y0: (all.y0 - 4.0).max(over + 0.5), y1: (all.y1 + 4.0).min(under - 0.5), x0: all.x0 - 4.0, x1: all.x1 + 4.0 };
        Some(Preview { kind: Kind::Equation, areas: vec![Area { page, rect: self.on_page(page, rect) }], text: joined(&inside) })
    }

    /// The page's lines as the text layer sets them, whatever block they are read in.
    fn set_lines(&self, page: usize) -> Vec<SetLine> {
        let Some(t) = self.texts.iter().find(|t| t.page == page) else { return Vec::new() };
        let size = |chars: &std::ops::Range<usize>| {
            let mut sizes: Vec<f32> = t.chars.get(chars.clone()).unwrap_or_default().iter().filter(|c| !c.synthetic).map(|c| c.size).collect();
            sizes.sort_by(f32::total_cmp);
            sizes.get(sizes.len() / 2).copied().unwrap_or_default()
        };
        t.lines.iter().map(|l| SetLine { rect: l.bbox, chars: l.chars.clone(), size: size(&l.chars), text: t.text_range(l.chars.clone()) }).collect()
    }
}

/// A line as the page sets it.
struct SetLine {
    rect: Rect,
    chars: std::ops::Range<usize>,
    /// Its letters' size, the middle one.
    size: f32,
    text: String,
}

struct Caption {
    rect: Rect,
    /// A table's, or an algorithm's: over its body as a rule.
    table: bool,
    /// An algorithm's, whose steps can be plain lines under it.
    steps: bool,
    text: String,
    lines: Vec<std::ops::Range<usize>>,
}

impl Caption {
    fn has(&self, chars: &std::ops::Range<usize>) -> bool {
        self.lines.iter().any(|l| l.start < chars.end && l.end > chars.start)
    }
}

/// `lines` from the one at `first` on, straight down its column while they are set as one
/// paragraph (no more than `apart` of a line's height between two), up to one that `next` says is
/// another.
fn follow(lines: &[SetLine], first: usize, apart: f32, next: impl Fn(&SetLine) -> bool) -> Vec<&SetLine> {
    let Some(head) = lines.get(first) else { return Vec::new() };
    // Down the column, each line once: the order is settled before the walk, so it ends.
    let mut under: Vec<&SetLine> = lines.iter().filter(|l| mid(&l.rect) > mid(&head.rect) && l.chars != head.chars).collect();
    under.sort_by(|a, b| mid(&a.rect).total_cmp(&mid(&b.rect)));
    let pitch = head.rect.height().max(1.0);
    let (mut run, mut all, mut bottom) = (vec![head], head.rect, head.rect.y1);
    for l in under {
        if shared(&l.rect, &all) <= 0.5 {
            continue;
        }
        let wide = l.rect.width() > pitch * 3.0;
        // Text of another size is something else.
        let other = wide && apart < 1.0 && (l.size - head.size).abs() > 0.4;
        if other || l.rect.y0 - bottom > pitch * apart || next(l) || run.len() > LONGEST {
            break;
        }
        all = all.union(&l.rect);
        // A raised or lowered mark is on its line: it doesn't say where the line ends.
        if wide || l.rect.y0 > bottom - pitch * 0.3 {
            bottom = l.rect.y1;
        }
        run.push(l);
    }
    run
}

fn joined(lines: &[&SetLine]) -> String {
    lines.iter().map(|l| l.text.trim()).collect::<Vec<_>>().join(" ")
}

/// A label with a sign after it that only captions have ("Figure 2:", "Table 1 |").
fn marked_off(text: &str) -> bool {
    static MARKED: LazyLock<Regex> = LazyLock::new(|| compile(r"^\s*\S+\s*[A-Z]{0,2}[.-]?[\dIVX]+(?:[.-]\d+)*[a-z]?\s*[:|–—]"));
    MARKED.is_match(text)
}

/// A caption's label and what sets it off ("Figure 2:", "Table 1."), not a sentence that starts
/// with one ("Figure 2 shows …").
fn set_off(text: &str) -> bool {
    static SET_OFF: LazyLock<Regex> = LazyLock::new(|| compile(r"^\s*\S+\s*[A-Z]{0,2}[.-]?[\dIVX]+(?:[.-]\d+)*[a-z]?\s*(?:[:.|–—-]|$)"));
    SET_OFF.is_match(text)
}
