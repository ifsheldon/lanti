//! `annotate @KEY --quote TEXT`: marks the one place that has the text.

use crate::cmd::library::exits::Own;
use super::{LibAnnotateDoc, item_named, rel_file};
use crate::Global;
use crate::cmd::library::fail;
use crate::input::Input;
use crate::out::{BIN, Fail, line, print_json};
use clap::Args;
use lanti_library::annotate::{self, TextAnnotation};
use lanti_library::look::Passage;
use lanti_library::{Annotation, ErrorKind, MarkKind, Run, time};
use lanti_library_pdf::book_marks::{self, BookText, Place};
use lanti_library_pdf::markup as records;
use lanti_library_pdf::quote::{self, QuoteMatch};
use schemars::JsonSchema;
use serde::Serialize;

/// `annotate @KEY --quote TEXT`: the arguments `annotate` takes when no action (`add`, `edit`...)
/// is named.
#[derive(Args, Debug, Default)]
pub struct QuoteArgs {
    /// A library item's PDF, `@KEY` (or `@KEY/FILE` for another of its attachments): the
    /// annotation goes in the item's annotation.jsonc and the PDF is never changed.
    #[arg(value_name = "@KEY")]
    pub item: Option<String>,
    /// The text to mark, as it reads on the page: whitespace and a word hyphenated across lines
    /// needn't match, letters, case and accents must. It must match exactly one place. In a book, whose
    /// style can set words in capitals, case only tells places apart.
    #[arg(long, value_name = "TEXT")]
    pub quote: Option<String>,
    /// Look on this page only (1-based); the whole document by default. A book's (EPUB) pages are
    /// those `text` and `render` give.
    #[arg(short, long)]
    pub page: Option<usize>,
    /// highlight, underline, squiggly, strikeout or note (a note is placed over the text and needs --comment).
    #[arg(long, default_value = "highlight")]
    pub kind: String,
    /// #rrggbb, or yellow, green, blue, purple, red, black, orange or pink.
    #[arg(long, default_value = "yellow")]
    pub color: String,
    /// A comment on it.
    #[arg(long)]
    pub comment: Option<String>,
    /// Who adds it, written as `by` (an agent gives its own name). Left out, it isn't written.
    #[arg(long, value_name = "NAME")]
    pub by: Option<String>,
    /// Find the place and report the annotation, but write nothing.
    #[arg(long)]
    pub dry_run: bool,
    #[command(flatten)]
    pub password: crate::secret::PasswordArgs,
}

/// A place a quote matched.
#[derive(Serialize, JsonSchema)]
pub struct MatchDoc {
    /// 1-based.
    page: usize,
    /// As the page's text has it.
    text: String,
    before: String,
    after: String,
    /// PDF user space (points, origin bottom-left), one per line: `[x0, y0, x1, y0, x0, y1, x1, y1]`.
    /// None in a book.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    quads: Vec<[f64; 8]>,
    /// In a book: the chapter, from 1 in the reading order, and where in it the text starts and ends,
    /// in characters without white space and hyphens.
    #[serde(skip_serializing_if = "Option::is_none")]
    chapter: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    at: Option<[usize; 2]>,
}

/// A place a quote matched, and what makes it a mark.
enum Match {
    OnPage(QuoteMatch),
    InBook(Place, Passage, usize),
}

impl Match {
    fn passage(&self) -> &Passage {
        match self {
            Match::OnPage(m) => &m.passage,
            Match::InBook(_, p, _) => p,
        }
    }

    /// From 1.
    fn page(&self) -> usize {
        match self {
            Match::OnPage(m) => m.page + 1,
            Match::InBook(.., page) => page + 1,
        }
    }
}

fn match_doc(m: &Match) -> MatchDoc {
    let Passage { quote, before, after } = m.passage().clone();
    let (quads, place) = match m {
        Match::OnPage(m) => (m.quads.clone(), None),
        Match::InBook(p, ..) => (Vec::new(), Some(p)),
    };
    MatchDoc { page: m.page(), text: quote, before, after, quads, chapter: place.map(|p| p.chapter), at: place.map(|p| [p.from, p.to]) }
}

fn context_line(m: &Match) -> String {
    let p = m.passage();
    format!("page {}: …{}[{}]{}…", m.page(), p.before, p.quote, p.after)
}

pub fn annotate(a: &QuoteArgs, g: &Global) -> Result<(), Fail> {
    let Some(arg) = &a.item else {
        return Err(Fail::usage("annotate needs an action (add, edit, move, sign, delete) or a library item: annotate @KEY --quote TEXT").hint(format!("`{BIN} annotate --help`")));
    };
    let quote_text = a.quote.as_deref().filter(|q| !q.trim().is_empty()).ok_or_else(|| Fail::usage("say what to mark: --quote TEXT"))?;
    let kind = MarkKind::parse(&a.kind).filter(|k| k.takes_quote()).ok_or_else(|| Fail::usage(format!("--kind {}: one of {}", a.kind, annotate::accepted_kinds())))?;
    if annotate::color_of(&a.color, kind).is_err() {
        return Err(Fail::usage(format!("--color {}: it takes {}", a.color, lanti_library::color::accepted())));
    }
    if kind == MarkKind::Note && a.comment.as_deref().is_none_or(|c| c.trim().is_empty()) {
        return Err(Fail::usage("a note is its comment: give --comment TEXT"));
    }
    if a.by.as_deref().is_some_and(|b| b.trim().is_empty()) {
        return Err(Fail::usage("--by takes a name; leave it out for none"));
    }
    let r = item_named(arg)?;
    let input = Input::open(&r.path.to_string_lossy(), a.password.get()?)?;
    let doc = input.doc()?;
    let settled = crate::input::settle_ref(doc)?;
    let doc = settled.as_ref().unwrap_or(doc);
    let book = book_marks::by_text(doc).then(|| BookText::of(doc));
    let pages = match a.page {
        Some(p) if p == 0 || p > doc.page_count() => return Err(Fail::of(ErrorKind::PageOutOfRange, format!("page {p} is not in the document ({} pages)", doc.page_count()))),
        Some(p) => Some(vec![p - 1]),
        None => None,
    };
    let found: Vec<Match> = if let Some(book) = &book {
        let on = |place: &Place| book.page_of(*place).unwrap_or(0);
        let places = book.find_words(quote_text).into_iter().filter(|p| pages.as_ref().is_none_or(|pages| pages.contains(&on(p))));
        places.map(|p| Match::InBook(p, book.passage(p), on(&p))).collect()
    } else {
        quote::find(doc, quote_text, pages).map_err(fail)?.into_iter().map(Match::OnPage).collect()
    };
    let doc_of = |added: &[Annotation]| LibAnnotateDoc { matches: found.iter().map(match_doc).collect(), ..LibAnnotateDoc::of(&r, "add", added, a.dry_run) };
    let where_ = a.page.map_or_else(|| "in the document".to_string(), |p| format!("on page {p}"));
    if found.len() != 1 {
        if g.json {
            print_json(&LibAnnotateDoc { written: false, ..doc_of(&[]) })?;
        }
        if found.is_empty() {
            let case = if book.is_some() { "letters" } else { "letters, case" };
            return Err(Fail::of(Own::QuoteNotFound, format!("the quote isn't {where_}")).hint(format!(
                "{case} and accents must match the page's text (whitespace and line-break hyphens needn't): `{BIN} search @{} TEXT` shows what it has",
                r.item.key
            )));
        }
        let list: Vec<String> = found.iter().map(context_line).collect();
        return Err(Fail::of(Own::QuoteAmbiguous, format!("the quote matches {} places {where_}:\n  {}", found.len(), list.join("\n  "))).hint("give --page P, or a longer quote that only one place has"));
    }
    let (run, created) = (Run::dry_if(a.dry_run), time::now_utc());
    let added = match (&found[0], &book) {
        (Match::InBook(place, ..), Some(book)) => {
            let shape = records::text_mark(kind);
            let mut m = records::plain_mark(shape.clone(), lanti_library::color::parse(&a.color, kind.shade()).map_or_else(|| records::usual_color(&shape), records::fractions));
            m.contents.clone_from(&a.comment);
            m.author.clone_from(&a.by);
            annotate::insert(&r.item.dir, book.record(&r.file, *place, &m, &created), run)
        }
        (Match::OnPage(m), _) => {
            let t = TextAnnotation {
                file: r.file.clone(),
                page: m.page as u64 + 1,
                kind,
                color: a.color.clone(),
                quads: m.quads.clone(),
                turns: m.turns.clone(),
                passage: m.passage.clone(),
                comment: a.comment.clone(),
                by: a.by.clone(),
                created,
            };
            annotate::add(&r.item.dir, &t, run)
        }
        (Match::InBook(..), None) => return Err(Fail::usage("not a book")),
    }
    .map_err(fail)?;
    if g.json {
        return print_json(&doc_of(&[added]));
    }
    let rel = rel_file(&r);
    line(format!("{} {} to {}: page {} {} \"{}\"", if a.dry_run { "would add" } else { "added" }, added.id().unwrap_or(""), rel.display(), found[0].page(), kind.as_str(), found[0].passage().quote))
}
