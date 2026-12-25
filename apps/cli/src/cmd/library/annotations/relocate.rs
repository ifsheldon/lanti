//! `lib relocate KEY`: finds the annotations on text again after the attachment changed.

use crate::Global;
use crate::cmd::library::common::{fail, warn};
use crate::cmd::library::{item_ref, ocr, schema};
use crate::out::{BIN, Fail, line, print_json};
use clap::Args;
use lanti_library::Item;
use lanti_library::ingest::{FirstLook, PdfReader, Relocated};
use lanti_library::item::ANNOTATION_FILE;
use lanti_library_pdf::relocate;
use schemars::JsonSchema;
use serde::Serialize;
use std::path::Path;

#[derive(Args, Debug)]
pub struct RelocateArgs {
    /// The item whose annotations to find again.
    #[arg(value_parser = item_ref::key_arg)]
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
    ocr::apply(&doc, &p.to_string_lossy());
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
/// `relocate_item`, with an attachment's OCR file joined to its scanned pages (`library::ocr`), as
/// every command that reads its text has. What `lib relocate` and `lib add --new-version replace`
/// run.
pub fn relocate_item(item: &Item, password: Option<&str>, dry_run: bool) -> Result<LibRelocateDoc, Fail> {
    let done = relocate::relocate_item(&item.dir, dry_run, |p| open_with_ocr(p, password)).map_err(fail)?;
    let results = done.results.into_iter().map(|(file, r)| RelocationDoc { id: r.id, file, outcome: r.outcome.as_str(), page: r.page, new_page: r.new_page, matches: r.matches, context_matches: r.context_matches, changed: r.changed }).collect();
    Ok(LibRelocateDoc { schema: schema("lib-relocate"), key: item.key.clone(), annotation_file: item.dir.join(ANNOTATION_FILE).to_string_lossy().into_owned(), dry_run, written: done.written, results, missing: done.missing })
}

pub fn run(a: &RelocateArgs, g: &Global) -> Result<(), Fail> {
    let (_, item) = item_ref::item(&a.key)?;
    let doc = relocate_item(&item, a.password.get()?, a.dry_run)?;
    if g.json {
        return print_json(&doc);
    }
    for r in &doc.results {
        let at = if r.page == r.new_page { format!("page {}", r.page) } else { format!("page {} -> {}", r.page, r.new_page) };
        line(format!("{:<9} {} {} {at}", r.outcome, r.id, r.file))?;
    }
    for m in &doc.missing {
        warn(format!("{m} isn't on disk: its annotations weren't checked (`{BIN} lib fetch {}`)", doc.key));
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
