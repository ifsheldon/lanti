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
    /// needn't match, letters, case and accents must. It must match exactly one place.
    #[arg(long, value_name = "TEXT")]
    pub quote: Option<String>,
    /// Look on this page only (1-based); the whole document by default.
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
    quads: Vec<[f64; 8]>,
}

fn match_doc(m: &QuoteMatch) -> MatchDoc {
    let Passage { quote, before, after } = m.passage.clone();
    MatchDoc { page: m.page + 1, text: quote, before, after, quads: m.quads.clone() }
}

fn context_line(m: &QuoteMatch) -> String {
    format!("page {}: …{}[{}]{}…", m.page + 1, m.passage.before, m.passage.quote, m.passage.after)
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
    let pages = match a.page {
        Some(p) if p == 0 || p > doc.page_count() => return Err(Fail::of(ErrorKind::PageOutOfRange, format!("page {p} is not in the document ({} pages)", doc.page_count()))),
        Some(p) => Some(vec![p - 1]),
        None => None,
    };
    let found = quote::find(doc, quote_text, pages).map_err(fail)?;
    let doc_of = |added: &[Annotation]| LibAnnotateDoc { matches: found.iter().map(match_doc).collect(), ..LibAnnotateDoc::of(&r, "add", added, a.dry_run) };
    let where_ = a.page.map_or_else(|| "in the document".to_string(), |p| format!("on page {p}"));
    if found.len() != 1 {
        if g.json {
            print_json(&LibAnnotateDoc { written: false, ..doc_of(&[]) })?;
        }
        if found.is_empty() {
            return Err(Fail::of(Own::QuoteNotFound, format!("the quote isn't {where_}")).hint(format!(
                "letters, case and accents must match the page's text (whitespace and line-break hyphens needn't): `{BIN} search @{} TEXT` shows what it has",
                r.item.key
            )));
        }
        let list: Vec<String> = found.iter().map(context_line).collect();
        return Err(Fail::of(Own::QuoteAmbiguous, format!("the quote matches {} places {where_}:\n  {}", found.len(), list.join("\n  "))).hint("give --page P, or a longer quote that only one place has"));
    }
    let m = &found[0];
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
        created: time::now_utc(),
    };
    let added = annotate::add(&r.item.dir, &t, Run::dry_if(a.dry_run)).map_err(fail)?;
    if g.json {
        return print_json(&doc_of(&[added]));
    }
    let rel = rel_file(&r);
    line(format!("{} {} to {}: page {} {} \"{}\"", if a.dry_run { "would add" } else { "added" }, added.id().unwrap_or(""), rel.display(), t.page, t.kind.as_str(), t.passage.quote))
}
