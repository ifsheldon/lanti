//! `lib relocate KEY`: finds the annotations on text again after the attachment changed.

use crate::Global;
use crate::cmd::library::common::{fail, warn};
use crate::cmd::library::{item_ref, schema};
use crate::out::{BIN, Fail, line, print_json};
use clap::Args;
use lanti_library::{Item, Run};
use lanti_library::ingest::Relocated;
use lanti_library::item::ANNOTATION_FILE;
use lanti_library_pdf::relocate;
use schemars::JsonSchema;
use serde::Serialize;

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
    #[serde(skip_serializing_if = "Option::is_none")]
    page: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    new_page: Option<u64>,
    /// In a book (EPUB), its chapter in place of its page.
    #[serde(skip_serializing_if = "Option::is_none")]
    chapter: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    new_chapter: Option<u64>,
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

/// Find an item's annotations on text again in its attachments as they are on disk now, and
/// write the file when something changed (unless `dry_run`).
pub fn relocate_item(item: &Item, password: Option<&str>, dry_run: bool) -> Result<LibRelocateDoc, Fail> {
    let done = relocate::relocate_item(&item.dir, password, Run::dry_if(dry_run)).map_err(fail)?;
    let results = done.results.into_iter().map(|r| RelocationDoc { id: r.id, file: r.file, outcome: r.outcome.as_str(), page: (!r.in_book).then_some(r.page), new_page: (!r.in_book).then_some(r.new_page), chapter: r.in_book.then_some(r.page), new_chapter: r.in_book.then_some(r.new_page), matches: r.matches, context_matches: r.context_matches, changed: r.changed }).collect();
    Ok(LibRelocateDoc { schema: schema("lib-relocate"), key: item.key.clone(), annotation_file: item.dir.join(ANNOTATION_FILE).to_string_lossy().into_owned(), dry_run, written: done.written, results, missing: done.missing })
}

pub fn run(a: &RelocateArgs, g: &Global) -> Result<(), Fail> {
    let (_, item) = item_ref::item(&a.key)?;
    let doc = relocate_item(&item, a.password.get()?, a.dry_run)?;
    if g.json {
        return print_json(&doc);
    }
    for r in &doc.results {
        let (what, from, to) = if let (Some(c), Some(n)) = (r.chapter, r.new_chapter) { ("chapter", c, n) } else { ("page", r.page.unwrap_or(0), r.new_page.unwrap_or(0)) };
        let at = if from == to { format!("{what} {from}") } else { format!("{what} {from} -> {to}") };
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
