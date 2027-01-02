//! Annotations to and from other PDF programs (spec 5.2): `annotate export` and `annotate import`
//! (XFDF, or the annotations a PDF's pages have). `lanti-library` reads and writes XFDF,
//! `lanti-library-pdf`'s `own` does the rest; this wires them to arguments and output.

use crate::cmd::library::exits::Own;
use super::{annotation_value, item_named, rel_file};
use crate::Global;
use crate::cmd::library::common::warn;
use crate::cmd::library::item_ref::{self, ItemRef};
use crate::cmd::library::{fail, schema};
use crate::input::Input;
use crate::out::{BIN, Fail, emit, line, note, print_json};
use clap::{Args, ValueEnum};
use lanti_library::item::ANNOTATION_FILE;
use lanti_library::{FileKind, Json, Run, annotate, fsio, xfdf};
use lanti_library_pdf::exchange::{self, Differs, Pdf, Source};
use lanti_library_pdf::own;
use schemars::JsonSchema;
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::Path;

/// Which of a PDF's two sets of annotations to take, when it has both.
#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum FromArg {
    /// The XFDF embedded in it (by `lib export --embed-xfdf`), as it was exported.
    Embedded,
    /// What its pages show now, with another program's changes.
    Pages,
}

impl From<FromArg> for Source {
    fn from(f: FromArg) -> Source {
        match f {
            FromArg::Embedded => Source::Embedded,
            FromArg::Pages => Source::Pages,
        }
    }
}

#[derive(Args, Debug)]
pub struct ExportArgs {
    /// A library item's PDF (@KEY, or @KEY/FILE): the annotations of its annotation.jsonc. Or any
    /// other PDF: its own.
    #[arg(value_name = "@KEY|PDF")]
    pub from: String,
    /// Write it to this file (atomically) instead of stdout; `-` is stdout.
    #[arg(short, long, value_name = "FILE.xfdf")]
    pub output: Option<String>,
    /// For a PDF with an XFDF in it whose pages another program changed since: which to take.
    #[arg(long = "from", value_enum, value_name = "WHICH")]
    pub which: Option<FromArg>,
    #[command(flatten)]
    pub password: crate::secret::PasswordArgs,
}

#[derive(Args, Debug)]
pub struct ImportArgs {
    /// An XFDF file; a PDF (the XFDF in it, else what its pages have); or the item itself (@KEY),
    /// to bring its PDF's own annotations into its annotation.jsonc, where they can be changed.
    #[arg(value_name = "FILE.xfdf|PDF|@KEY")]
    pub file: String,
    /// The library item whose annotations they become (@KEY, or @KEY/FILE for another of its
    /// attachments).
    #[arg(long, value_name = "@KEY")]
    pub to: String,
    /// For a PDF with an XFDF in it whose pages another program changed since: which to take.
    #[arg(long = "from", value_enum, value_name = "WHICH")]
    pub which: Option<FromArg>,
    /// Report what would be added, but write nothing.
    #[arg(long)]
    pub dry_run: bool,
    #[command(flatten)]
    pub password: crate::secret::PasswordArgs,
}

/// `lanti.lib-annotate-export/1`
#[derive(Serialize, JsonSchema)]
pub struct LibAnnotateExportDoc {
    schema: String,
    /// The item's key; none for a PDF outside the library.
    #[serde(skip_serializing_if = "Option::is_none")]
    key: Option<String>,
    /// The PDF they are on.
    file: String,
    /// `library` (the item's annotation file), `embedded` (the XFDF in the PDF) or `pages`.
    source: &'static str,
    exported: usize,
    /// Left out: not found again in the item's PDF as it is now.
    unlocated: usize,
    /// Left out: kinds that aren't written, and how many of each.
    skipped: BTreeMap<String, usize>,
    /// The file written, with -o.
    output: Option<String>,
    /// The XFDF, without -o.
    #[serde(skip_serializing_if = "Option::is_none")]
    xfdf: Option<String>,
}

/// `lanti.lib-annotate-import/1`
#[derive(Serialize, JsonSchema)]
pub struct LibAnnotateImportDoc {
    schema: String,
    key: String,
    /// The attachment annotated (its file name in the item folder).
    file: String,
    annotation_file: String,
    /// `xfdf` (a file), `embedded` (the XFDF in a PDF) or `pages` (what a PDF's pages have).
    source: &'static str,
    dry_run: bool,
    /// The annotations added, as written.
    added: Vec<serde_json::Value>,
    /// How many the item had already, the same.
    same: usize,
    /// The ids of those the item has already but not the same: left as they are.
    conflicts: Vec<String>,
    /// Not added: on pages the attachment doesn't have.
    no_page: usize,
    /// Not added: kinds an annotation file doesn't keep, and how many of each.
    skipped: BTreeMap<String, usize>,
    /// The attachment's own annotations that are no longer shown, the annotation file having them.
    hidden: usize,
}

/// `input` for its marks.
fn open(input: &Input, password: Option<&str>) -> Result<Pdf, Fail> {
    Pdf::of(input.doc()?, password).map_err(|e| fail(e).file(&input.name))
}

/// The marks a PDF brings, or why the person has to choose.
fn bring(input: &Input, password: Option<&str>, hidden: &[&str], which: Option<FromArg>) -> Result<exchange::Brought, Fail> {
    let brought = open(input, password)?.bring(hidden, which.map(Source::from)).map_err(|Differs(n)| {
        Fail::of(Own::AnnotationsDiffer, format!("{}: the XFDF in it and its pages differ in {n} annotations: another program changed or deleted them since it was exported", input.name))
            .hint("--from pages takes what the pages show now, --from embedded what was exported")
    })?;
    if let Some(e) = &brought.unread {
        warn(format!("the XFDF in {} doesn't read, so its pages' annotations are taken: {e}", input.name));
    }
    if brought.source == Source::Pages && matches!(which, Some(FromArg::Embedded)) {
        return Err(Fail::usage(format!("{} has no XFDF in it: leave out --from embedded", input.name)));
    }
    if brought.pages_only > 0 {
        warn(format!("{} annotations on the pages of {} aren't in the XFDF in it, and aren't taken: --from pages takes them too", brought.pages_only, input.name));
    }
    Ok(brought)
}

fn source_name(s: Source) -> &'static str {
    match s {
        Source::Embedded => "embedded",
        Source::Pages => "pages",
    }
}

fn say_skipped(skipped: &BTreeMap<String, usize>) {
    if !skipped.is_empty() {
        let list = skipped.iter().map(|(k, n)| format!("{n} {k}")).collect::<Vec<_>>().join(", ");
        warn(format!("left out, being of kinds that aren't kept: {list}"));
    }
}

/// XFDF has places on pages, which a book hasn't.
fn not_a_book(r: &ItemRef) -> Result<(), Fail> {
    if !lanti_library_pdf::book::is_book(&r.path) {
        return Ok(());
    }
    Err(Fail::unsupported(format!("{} is a book, and XFDF has no place for a mark in one", r.file)).hint(format!("`{BIN} annotations @{0}/{1} --json` lists them, `{BIN} lib export {0} --pdf -o FILE.pdf` writes the book as a PDF with them", r.item.key, r.file)))
}

// ---- annotate export ----

pub fn export(a: &ExportArgs, g: &Global) -> Result<(), Fail> {
    let password = a.password.get()?;
    let (key, file, source, written, mut skipped) = if let Some(r) = item_ref::item_ref(&a.from) {
        let r = r?;
        not_a_book(&r)?;
        let f = annotate::read(&r.item.dir).map_err(fail)?;
        let written = xfdf::write(&f.annotations, &r.file);
        let left = own::read(&crate::cmd::edit::open(&*Input::open(&r.path.to_string_lossy(), password)?, password)?, &f.hidden(&r.file)).marks.len();
        if left > 0 {
            warn(format!("{left} annotations the PDF itself has aren't in it: `{BIN} annotate import {0} --to {0}` brings them into {ANNOTATION_FILE}", a.from));
        }
        (Some(r.item.key.clone()), r.file, "library", written, BTreeMap::new())
    } else {
        let input = Input::open(&a.from, password)?;
        let file = Path::new(&input.name).file_name().map_or_else(|| "document.pdf".to_string(), |n| n.to_string_lossy().into_owned());
        let mut b = bring(&input, password, &[], a.which)?;
        for m in &mut b.marks {
            m.set("file", Json::Str(file.clone()));
        }
        let written = xfdf::write(&b.marks, &file);
        (None, file, source_name(b.source), written, b.skipped)
    };
    for (k, n) in &written.skipped {
        *skipped.entry(k.clone()).or_default() += n;
    }
    let to_file = a.output.as_deref().filter(|o| *o != "-");
    if let Some(o) = to_file {
        crate::confine::write(o)?;
        fsio::save(Path::new(o), written.xml.as_bytes()).map_err(fail)?;
    }
    if written.unlocated > 0 {
        warn(format!("{} annotations left out: they weren't found again in the PDF as it is now", written.unlocated));
    }
    say_skipped(&skipped);
    if g.json {
        return print_json(&LibAnnotateExportDoc {
            schema: schema("lib-annotate-export"),
            key,
            file,
            source,
            exported: written.count,
            unlocated: written.unlocated,
            skipped,
            output: to_file.map(str::to_string),
            xfdf: to_file.is_none().then_some(written.xml),
        });
    }
    match to_file {
        Some(o) => {
            note(format!("wrote {} annotations to {o}", written.count));
            Ok(())
        }
        None => emit(written.xml.as_bytes()),
    }
}

// ---- annotate import ----

/// The marks `a.file` brings, and what they were read from. `pdf` is `to`'s, open.
fn read_marks(a: &ImportArgs, to: &ItemRef, pdf: &Input, password: Option<&str>) -> Result<(exchange::Brought, &'static str), Fail> {
    if let Some(r) = item_ref::item_ref(&a.file) {
        let r = r?;
        if r.path != to.path {
            return Err(Fail::usage(format!("{} is another item's PDF", a.file)).hint(format!("`{BIN} annotate export {} -o FILE.xfdf` writes its annotations to a file to import", a.file)));
        }
        let hidden = annotate::read(&r.item.dir).map_err(fail)?;
        let b = bring(pdf, password, &hidden.hidden(&r.file), a.which)?;
        let source = source_name(b.source);
        return Ok((b, source));
    }
    crate::confine::read(&a.file)?;
    if FileKind::of_file(Path::new(&a.file)).map_err(fail)? == Some(FileKind::Pdf) {
        let b = bring(&*Input::open(&a.file, password)?, password, &[], a.which)?;
        let source = source_name(b.source);
        return Ok((b, source));
    }
    let bytes = std::fs::read(&a.file).map_err(|e| Fail::io(e.to_string()).file(&a.file))?;
    let x = xfdf::read_bytes(&bytes).map_err(|e| fail(e).file(&a.file))?;
    Ok((x.into(), "xfdf"))
}

pub fn import(a: &ImportArgs, g: &Global) -> Result<(), Fail> {
    let password = a.password.get()?;
    let r = item_named(&a.to)?;
    not_a_book(&r)?;
    let input = Input::open(&r.path.to_string_lossy(), password)?;
    let (brought, source) = read_marks(a, &r, &input, password)?;
    let done = exchange::import(&r.item.dir, &r.file, &open(&input, password)?, brought, Run::dry_if(a.dry_run)).map_err(fail)?;
    let doc = LibAnnotateImportDoc {
        schema: schema("lib-annotate-import"),
        key: r.item.key.clone(),
        file: r.file.clone(),
        annotation_file: r.item.dir.join(ANNOTATION_FILE).to_string_lossy().into_owned(),
        source,
        dry_run: a.dry_run,
        added: done.marks.added.iter().map(annotation_value).collect(),
        same: done.marks.same,
        conflicts: done.marks.conflicts,
        no_page: done.no_page,
        skipped: done.skipped,
        hidden: done.hidden,
    };
    say_skipped(&doc.skipped);
    if doc.no_page > 0 {
        warn(format!("{} annotations left out: they are on pages {} doesn't have", doc.no_page, doc.file));
    }
    if g.json {
        return print_json(&doc);
    }
    line(format!("{} {} annotations to {}", if a.dry_run { "would add" } else { "added" }, doc.added.len(), rel_file(&r).display()))?;
    if doc.same > 0 {
        line(format!("{} were there already", doc.same))?;
    }
    if !doc.conflicts.is_empty() {
        line(format!("{} are there already but not the same, and were left as they are: {}", doc.conflicts.len(), doc.conflicts.join(", ")))?;
    }
    if doc.hidden > 0 {
        line(format!("{} of them are on the PDF's pages too, and are shown once, from the file", doc.hidden))?;
    }
    Ok(())
}
