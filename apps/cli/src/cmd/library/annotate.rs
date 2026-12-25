//! The library's annotations on the command line (spec 5, 11.2): `annotate @KEY --quote TEXT`
//! adds one to the item's `annotation.jsonc` (never to the PDF), `annotations @KEY` lists the
//! file's together with the PDF's own (read-only), and `lib relocate KEY` finds them again after
//! the attachment changed. `lanti-library-pdf` finds the text and its geometry,
//! `lanti-library` writes the file; this wires them to arguments and output.

use crate::cmd::library::fail;
use crate::Global;
use crate::input::Input;
use crate::library_ref::{self, ItemRef};
use super::schema;
use crate::out::{BIN, Fail, err_line, line, note, print_json};
use clap::Args;
use lanti_library::annotate::{self, KINDS, TextAnnotation};
use lanti_library::ingest::{FirstLook, PdfReader, Relocated};
use lanti_library::item::ANNOTATION_FILE;
use lanti_library::{Annotation, Item, Json, time};
use lanti_library_pdf::quote::{self, QuoteMatch};
use lanti_library_pdf::relocate;
use schemars::JsonSchema;
use serde::Serialize;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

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
    MatchDoc { page: m.page + 1, text: m.text.clone(), before: m.before.clone(), after: m.after.clone(), quads: m.quads.clone() }
}

/// `lanti.lib-annotate/1`
#[derive(Serialize, JsonSchema)]
pub struct LibAnnotateDoc {
    schema: String,
    /// `add`, `edit`, `move` or `delete`: what was done to the item's annotation file.
    action: &'static str,
    key: String,
    /// The attachment annotated (its file name in the item folder).
    file: String,
    /// The annotation file.
    annotation_file: String,
    dry_run: bool,
    /// The annotation file was written.
    written: bool,
    /// The annotation as written (as it was, for `delete`); none when a quote didn't match
    /// exactly one place.
    #[serde(skip_serializing_if = "Option::is_none")]
    annotation: Option<serde_json::Value>,
    /// Its line in the file.
    #[serde(skip_serializing_if = "Option::is_none")]
    line: Option<String>,
    /// The ids removed (`delete`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    deleted: Vec<String>,
    /// Every place a quote matched (`--quote`: one when it was added).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    matches: Vec<MatchDoc>,
}

impl LibAnnotateDoc {
    /// What `action` did to the annotations `done` of `r`.
    pub(crate) fn of(r: &ItemRef, action: &'static str, done: &[Annotation], dry_run: bool) -> Self {
        let one = if let [a] = done { Some(a) } else { None };
        LibAnnotateDoc {
            schema: schema("lib-annotate"),
            action,
            key: r.item.key.clone(),
            file: r.file.clone(),
            annotation_file: r.item.dir.join(ANNOTATION_FILE).to_string_lossy().into_owned(),
            dry_run,
            written: !dry_run,
            annotation: one.map(annotation_value),
            line: one.map(Annotation::line),
            deleted: if action == "delete" { done.iter().filter_map(|a| a.id().map(str::to_string)).collect() } else { Vec::new() },
            matches: Vec::new(),
        }
    }
}

/// An annotation file value as JSON.
pub fn json_value(v: &Json) -> serde_json::Value {
    match v {
        Json::Null => serde_json::Value::Null,
        Json::Bool(b) => (*b).into(),
        Json::Num(n) => serde_json::from_str(n).unwrap_or(serde_json::Value::Null),
        Json::Str(s) => s.clone().into(),
        Json::Arr(a) => a.iter().map(json_value).collect(),
        Json::Obj(o) => o.iter().map(|(k, v)| (k.clone(), json_value(v))).collect::<serde_json::Map<_, _>>().into(),
    }
}

pub(crate) fn annotation_value(a: &Annotation) -> serde_json::Value {
    a.fields.iter().map(|(k, v)| (k.clone(), json_value(v))).collect::<serde_json::Map<_, _>>().into()
}

/// The item and attachment `arg` names: `@KEY[/FILE]`, or a path to a library attachment.
pub(crate) fn item_ref(arg: &str) -> Result<ItemRef, Fail> {
    library_ref::item_ref(arg).unwrap_or_else(|| {
        Err(Fail::usage(format!("{arg} isn't a library item's attachment: annotate --quote writes to an item's annotation.jsonc")).hint(format!("name the item as @KEY; to mark a PDF outside the library, `{BIN} annotate add FILE --page P --type highlight --quads X,Y,W,H -o OUT.pdf`")))
    })
}

/// The annotation file as a person reads it: relative to the project, or where the item is.
pub(crate) fn rel_file(r: &ItemRef) -> PathBuf {
    let dir = &r.item.dir;
    r.project.as_ref().and_then(|p| dir.strip_prefix(&p.root).ok()).unwrap_or(dir).join(ANNOTATION_FILE)
}

fn context_line(m: &QuoteMatch) -> String {
    format!("page {}: …{}[{}]{}…", m.page + 1, m.before, m.text, m.after)
}

pub fn annotate(a: &QuoteArgs, g: &Global) -> Result<(), Fail> {
    let Some(arg) = &a.item else {
        return Err(Fail::usage("annotate needs an action (add, edit, move, sign, delete) or a library item: annotate @KEY --quote TEXT").hint(format!("`{BIN} annotate --help`")));
    };
    let quote_text = a.quote.as_deref().filter(|q| !q.trim().is_empty()).ok_or_else(|| Fail::usage("say what to mark: --quote TEXT"))?;
    if !KINDS.contains(&a.kind.as_str()) {
        return Err(Fail::usage(format!("--kind {}: one of {}", a.kind, KINDS.join(", "))));
    }
    if annotate::color_of(&a.color, &a.kind).is_err() {
        return Err(Fail::usage(format!("--color {}: it takes {}", a.color, lanti_library::color::accepted())));
    }
    if a.kind == "note" && a.comment.as_deref().is_none_or(|c| c.trim().is_empty()) {
        return Err(Fail::usage("a note is its comment: give --comment TEXT"));
    }
    if a.by.as_deref().is_some_and(|b| b.trim().is_empty()) {
        return Err(Fail::usage("--by takes a name; leave it out for none"));
    }
    let r = item_ref(arg)?;
    let input = Input::open(&r.path.to_string_lossy(), a.password.get()?)?;
    let doc = input.doc()?;
    let pages = match a.page {
        Some(p) if p == 0 || p > doc.page_count() => return Err(Fail::new("page_out_of_range", 2, format!("page {p} is not in the document ({} pages)", doc.page_count()))),
        Some(p) => Some(vec![p - 1]),
        None => None,
    };
    let found = quote::find(doc, quote_text, pages).map_err(Fail::usage)?;
    let doc_of = |added: &[Annotation]| LibAnnotateDoc { matches: found.iter().map(match_doc).collect(), ..LibAnnotateDoc::of(&r, "add", added, a.dry_run) };
    let where_ = a.page.map_or_else(|| "in the document".to_string(), |p| format!("on page {p}"));
    if found.len() != 1 {
        if g.json {
            print_json(&LibAnnotateDoc { written: false, ..doc_of(&[]) })?;
        }
        if found.is_empty() {
            return Err(Fail::new("quote_not_found", 2, format!("the quote isn't {where_}")).hint(format!(
                "letters, case and accents must match the page's text (whitespace and line-break hyphens needn't): `{BIN} search @{} TEXT` shows what it has",
                r.item.key
            )));
        }
        let list: Vec<String> = found.iter().map(context_line).collect();
        return Err(Fail::new("quote_ambiguous", 2, format!("the quote matches {} places {where_}:\n  {}", found.len(), list.join("\n  "))).hint("give --page P, or a longer quote that only one place has"));
    }
    let m = &found[0];
    let t = TextAnnotation {
        file: r.file.clone(),
        page: m.page as u64 + 1,
        kind: a.kind.clone(),
        color: a.color.clone(),
        quads: m.quads.clone(),
        quote: m.text.clone(),
        before: m.before.clone(),
        after: m.after.clone(),
        comment: a.comment.clone(),
        by: a.by.clone(),
        created: time::now_utc(),
    };
    let added = annotate::add(&r.item.dir, &t, a.dry_run).map_err(fail)?;
    if g.json {
        return print_json(&doc_of(&[added]));
    }
    let rel = rel_file(&r);
    line(format!("{} {} to {}: page {} {} \"{}\"", if a.dry_run { "would add" } else { "added" }, added.id().unwrap_or(""), rel.display(), t.page, t.kind, t.quote))
}

// ---- annotations @KEY ----

/// One annotation in `annotations @KEY`.
#[derive(Serialize, JsonSchema)]
pub struct ListedAnnotation {
    /// `library` (the item's annotation.jsonc) or `pdf` (the PDF's own, read-only: spec 5).
    source: &'static str,
    /// 1-based.
    page: usize,
    /// The library's `kind` (highlight, underline, strikeout, note, ink...) or the PDF's subtype.
    kind: String,
    /// The library's `id`, or the PDF object's (`"12 0"`).
    #[serde(skip_serializing_if = "Option::is_none")]
    id: Option<String>,
    /// The marked text: the library's `quote`, or the text under a PDF text mark.
    #[serde(skip_serializing_if = "Option::is_none")]
    text: Option<String>,
    /// The library's `comment`, or the PDF annotation's contents.
    #[serde(skip_serializing_if = "Option::is_none")]
    comment: Option<String>,
    /// The library's `by`, or the PDF annotation's author.
    #[serde(skip_serializing_if = "Option::is_none")]
    by: Option<String>,
    read_only: bool,
    /// The library's annotation couldn't be found again in a new version of the file.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    unlocated: bool,
    /// The whole record: the line from annotation.jsonc (PDF user space), or `annotations`'
    /// record of the PDF's annotation (page space, as `reader.annotations/1`).
    record: serde_json::Value,
}

/// `lanti.lib-annotations/1`
#[derive(Serialize, JsonSchema)]
pub struct LibAnnotationsDoc {
    schema: String,
    key: String,
    /// The attachment (its file name in the item folder) and its path.
    file: String,
    path: String,
    annotation_file: String,
    /// Why the annotation file's are left out: it doesn't read, or is a newer version's. The
    /// PDF's own are still listed.
    #[serde(skip_serializing_if = "Option::is_none")]
    annotation_error: Option<String>,
    count: usize,
    /// By page; on a page the library's first, each source in its own order.
    annotations: Vec<ListedAnnotation>,
}

/// `annotations` on one input that is a library attachment (`@KEY`, or its path, as each input
/// is resolved): `None` for any other, which `annotations` lists as before. Each of several inputs
/// is looked at on its own, so `annotations @a @b plain.pdf` lists both items' files.
pub fn annotations(input: &Input, a: &crate::cmd::inspect::AnnotationsArgs, g: &Global) -> Option<Result<(), Fail>> {
    if input.name == "-" {
        return None;
    }
    let r = library_ref::item_ref(&input.name)?;
    Some(r.and_then(|r| list(&r, input, a, g)))
}

fn list(r: &ItemRef, input: &Input, a: &crate::cmd::inspect::AnnotationsArgs, g: &Global) -> Result<(), Fail> {
    let pages = a.common.pages(input)?;
    let wanted: BTreeSet<usize> = pages.iter().copied().collect();
    // A file that doesn't read (or is a newer version's) is said, and the PDF's own are still
    // listed (spec 6).
    let (file, annotation_error) = match annotate::read(&r.item.dir) {
        Ok(f) => (f, None),
        Err(e) => {
            let msg = crate::cmd::library_edit::unreadable_note(e);
            err_line(&msg);
            (lanti_library::AnnotationFile::new(), Some(msg))
        }
    };
    let mut out: Vec<ListedAnnotation> = Vec::new();
    let s = |a: &Annotation, k: &str| a.get(k).and_then(Json::as_str).map(str::to_string);
    for x in file.annotations.iter().filter(|x| x.file() == Some(r.file.as_str())) {
        let page = usize::try_from(x.page().unwrap_or(0)).unwrap_or(usize::MAX);
        if !wanted.contains(&page.wrapping_sub(1)) {
            continue;
        }
        let kind = s(x, "kind").unwrap_or_default();
        if !a.types.is_empty() && !a.types.iter().any(|t| t.eq_ignore_ascii_case(&kind)) {
            continue;
        }
        out.push(ListedAnnotation { source: "library", page, kind, id: s(x, "id"), text: s(x, "quote"), comment: s(x, "comment"), by: s(x, "by"), read_only: false, unlocated: x.unlocated(), record: annotation_value(x) });
    }
    let insp = input.inspector()?;
    // Those the file has are listed from there.
    let names = file.hidden(&r.file);
    let hidden: BTreeSet<String> = if names.is_empty() {
        BTreeSet::new()
    } else {
        let edit = crate::cmd::edit::open(input, a.common.password.get()?)?;
        lanti_library_pdf::own::hidden_refs(&edit, &names).into_iter().map(|(_, r)| format!("{} {}", r.num, r.gn)).collect()
    };
    for &p in &pages {
        for mut x in insp.annotations(p)? {
            if x.id.as_ref().is_some_and(|id| hidden.contains(id)) {
                continue;
            }
            if !a.types.is_empty() && !a.types.iter().any(|t| t.eq_ignore_ascii_case(&x.subtype)) {
                continue;
            }
            // An item's listing is its marks: a paper's hundred links, its form fields and the
            // popups that hold notes' text are left out unless --type names them.
            if (a.markup_only || a.types.is_empty()) && matches!(x.subtype.as_str(), "Widget" | "Popup" | "Link") {
                continue;
            }
            if matches!(x.subtype.as_str(), "Highlight" | "Underline" | "StrikeOut" | "Squiggly") {
                let areas: Vec<[f32; 4]> = if x.quads.is_empty() {
                    vec![x.rect]
                } else {
                    x.quads
                        .iter()
                        .map(|q| {
                            let (xs, ys) = (q.map(|p| p[0]), q.map(|p| p[1]));
                            [xs.iter().copied().fold(f32::INFINITY, f32::min), ys.iter().copied().fold(f32::INFINITY, f32::min), xs.iter().copied().fold(f32::NEG_INFINITY, f32::max), ys.iter().copied().fold(f32::NEG_INFINITY, f32::max)]
                        })
                        .collect()
                };
                x.text = crate::cmd::inspect::text_under(input, p, &areas);
            }
            if a.no_raw {
                x.raw = serde_json::Value::Null;
            }
            out.push(ListedAnnotation {
                source: "pdf",
                page: p + 1,
                kind: x.subtype.clone(),
                id: x.id.clone(),
                text: x.text.clone(),
                comment: x.contents.clone(),
                by: x.author.clone(),
                read_only: true,
                unlocated: false,
                record: serde_json::to_value(&x).unwrap_or_default(),
            });
        }
    }
    // Stable: each source keeps its own order (the file's by position, the PDF's by /Annots).
    out.sort_by_key(|x| (x.page, x.source != "library"));
    let doc = LibAnnotationsDoc {
        schema: schema("lib-annotations"),
        key: r.item.key.clone(),
        file: r.file.clone(),
        path: r.path.to_string_lossy().into_owned(),
        annotation_file: r.item.dir.join(ANNOTATION_FILE).to_string_lossy().into_owned(),
        annotation_error,
        count: out.len(),
        annotations: out,
    };
    if g.json {
        return print_json(&doc);
    }
    for x in &doc.annotations {
        let who = x.by.as_deref().map_or_default(|b| format!(" ({b})"));
        let text = x.text.as_deref().map_or_default(|t| format!(" \"{t}\""));
        let comment = x.comment.as_deref().map_or_default(|c| format!(" — {c}"));
        let flag = if x.unlocated { " [unlocated]" } else { "" };
        line(format!("page {:<3} {:<7} {:<10} {}{who}{text}{comment}{flag}", x.page, x.source, x.kind, x.id.as_deref().unwrap_or("")))?;
    }
    if doc.annotations.is_empty() && doc.annotation_error.is_none() {
        note("no annotations");
    }
    Ok(())
}

// ---- relocate ----

#[derive(Args, Debug)]
pub struct RelocateArgs {
    /// The item whose annotations to find again.
    #[arg(value_parser = super::item_ref::key_arg)]
    pub key: String,
    /// Report what would change, but write nothing.
    #[arg(long)]
    pub dry_run: bool,
    #[command(flatten)]
    pub password: crate::secret::PasswordArgs,
}

/// One annotation checked.
#[derive(Serialize, JsonSchema)]
pub struct RelocationDoc {
    id: String,
    /// The attachment it is on.
    file: String,
    /// `kept` (still on its quote), `found` (was unlocated, is where it was), `moved` (page and
    /// place changed), `unlocated` (not found, or found in several places: place kept).
    outcome: &'static str,
    page: u64,
    new_page: u64,
    /// Places its quote alone matched, and of those its context too.
    matches: usize,
    context_matches: usize,
    /// The file changed for it.
    changed: bool,
}

/// `lanti.lib-relocate/1`
#[derive(Serialize, JsonSchema)]
pub struct LibRelocateDoc {
    schema: String,
    key: String,
    annotation_file: String,
    dry_run: bool,
    /// The annotation file was written (something changed, and not a dry run).
    written: bool,
    /// Annotations on text, by attachment then their order in the file.
    results: Vec<RelocationDoc>,
    /// Attachments annotations point at that aren't on disk: their annotations weren't checked.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    missing: Vec<String>,
}

fn open_with_ocr(p: &Path, password: Option<&str>) -> lanti_library::Result<reader_core::Document> {
    let doc = relocate::open_attachment(p, password)?;
    crate::cmd::library_ocr::apply(&doc, &p.to_string_lossy());
    Ok(doc)
}

/// The PDF engine for ingest, an OCR file's words joined when a replaced PDF's annotations are
/// found again, as every command that reads its text has them.
pub struct Reader;

impl PdfReader for Reader {
    fn first_look(&self, path: &Path, file_name: &str) -> Result<FirstLook, String> {
        lanti_library_pdf::PdfEngine.first_look(path, file_name)
    }

    fn relocate(&self, dir: &Path) -> lanti_library::Result<Relocated> {
        relocate::relocate_item(dir, false, |p| open_with_ocr(p, None)).map(relocate::ItemRelocation::counts)
    }
}

/// Find an item's annotations on text again in its attachments as they are on disk now, and
/// write the file when something changed (unless `dry_run`): `lanti_library_pdf::relocate`'s
/// `relocate_item`, with an attachment's OCR file joined to its scanned pages (`library_ocr`), as
/// every command that reads its text has. What `lib relocate` and `lib add --new-version replace`
/// run.
pub fn relocate_item(item: &Item, password: Option<&str>, dry_run: bool) -> Result<LibRelocateDoc, Fail> {
    let done = relocate::relocate_item(&item.dir, dry_run, |p| open_with_ocr(p, password)).map_err(fail)?;
    let results = done.results.into_iter().map(|(file, r)| RelocationDoc { id: r.id, file, outcome: r.outcome.as_str(), page: r.page, new_page: r.new_page, matches: r.matches, context_matches: r.context_matches, changed: r.changed }).collect();
    Ok(LibRelocateDoc { schema: schema("lib-relocate"), key: item.key.clone(), annotation_file: item.dir.join(ANNOTATION_FILE).to_string_lossy().into_owned(), dry_run, written: done.written, results, missing: done.missing })
}

pub fn relocate_cmd(a: &RelocateArgs, g: &Global) -> Result<(), Fail> {
    let (_, item) = library_ref::item(&a.key)?;
    let doc = relocate_item(&item, a.password.get()?, a.dry_run)?;
    if g.json {
        return print_json(&doc);
    }
    for r in &doc.results {
        let at = if r.page == r.new_page { format!("page {}", r.page) } else { format!("page {} -> {}", r.page, r.new_page) };
        line(format!("{:<9} {} {} {at}", r.outcome, r.id, r.file))?;
    }
    for m in &doc.missing {
        err_line(&format!("{m} isn't on disk: its annotations weren't checked (`{BIN} lib fetch {}`)", doc.key));
    }
    let unlocated = doc.results.iter().filter(|r| r.outcome == "unlocated").count();
    line(format!("{} annotations checked, {} unlocated{}", doc.results.len(), unlocated, if doc.dry_run { " (dry run: nothing written)" } else { "" }))
}

/// What re-anchoring did, in counts (`lib add --new-version replace` reports it).
#[derive(Serialize, JsonSchema)]
pub struct RelocateSummary {
    /// Annotations on text checked.
    pub checked: usize,
    pub moved: usize,
    pub unlocated: usize,
    /// Attachments annotations point at that aren't on disk.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    missing: Vec<String>,
}

impl From<Relocated> for RelocateSummary {
    fn from(r: Relocated) -> Self {
        RelocateSummary { checked: r.checked, moved: r.moved, unlocated: r.unlocated, missing: r.missing }
    }
}
