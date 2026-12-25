//! `lib import zotero`: a Zotero library into the project (`lanti_library_zotero` does the work
//! and says the rules). Nothing is written to Zotero's data, and Zotero may be running.
//! `lib import folder`: a folder of PDFs, its folders as collections (`ingest::folder`), added as
//! `lib add` does.

use super::common::{ended, rel};
use super::{ProjectArgs, ProjectDoc, exit_for, fail, project, project_doc, schema};
use crate::Global;
use crate::cmd::library_ingest::ErrorDoc;
use crate::library_state::Remember;
use crate::out::{BIN, Fail, err_line, line, note, print_json};
use clap::{Args, Subcommand};
use lanti_library::ingest::{self, AddOptions};
use lanti_library_zotero as zotero;
use schemars::JsonSchema;
use serde::Serialize;
use std::collections::BTreeMap;
use std::io::{IsTerminal, Write};
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;

#[derive(Args, Debug)]
pub struct ImportArgs {
    #[command(subcommand)]
    pub from: ImportFrom,
}

#[derive(Subcommand, Debug)]
pub enum ImportFrom {
    /// Bring a Zotero library in, once and one way: items, collections, tags, files, notes, annotations. Zotero's own data isn't changed. Importing again leaves what is in already as it is, but for files an earlier import couldn't find or read; a stopped import goes on.
    Zotero(ZoteroArgs),
    /// Add every PDF in a folder and the folders in it, which become collections: the PDFs are copied, and the folder stays as it is. It isn't made a project (`lib init` makes one). Importing it again adds only what is new.
    Folder(FolderArgs),
}

#[derive(Args, Debug)]
pub struct FolderArgs {
    /// The folder of PDFs. Hidden files, links to folders and projects in it are passed over.
    #[arg(value_name = "DIR")]
    pub dir: PathBuf,
    /// Put everything under this collection, made if it isn't there; the top by default.
    #[arg(long, value_name = "PATH")]
    pub collection: Option<String>,
    /// Tag new items (repeat for more).
    #[arg(long = "tag", value_name = "TAG")]
    pub tags: Vec<String>,
    /// Recognise and look everything up, and report what would be added, but write and download nothing.
    #[arg(long)]
    pub dry_run: bool,
}

#[derive(Args, Debug)]
pub struct ZoteroArgs {
    /// Zotero's data folder (the one with zotero.sqlite) or a profile; found by itself when it is where Zotero puts it.
    #[arg(long, value_name = "DIR")]
    pub from: Option<PathBuf>,
    /// The folder linked files are relative to (Zotero's "Linked Attachment Base Directory"), when the profile doesn't say.
    #[arg(long, value_name = "DIR")]
    pub linked_files: Option<PathBuf>,
    /// Bring in this library: a group's name, or `My Library`; may be given several times. My Library alone by default.
    #[arg(long = "library", value_name = "NAME")]
    pub libraries: Vec<String>,
    /// Put everything under this collection, made if it isn't there; the top by default.
    #[arg(long, value_name = "PATH")]
    pub collection: Option<String>,
    /// Bring in the papers the project has already (the same DOI, arXiv id or ISBN) too.
    #[arg(long)]
    pub force: bool,
    /// Who made the annotations that don't say.
    #[arg(long, value_name = "NAME")]
    pub by: Option<String>,
    /// Work out and report everything, but write nothing.
    #[arg(long)]
    pub dry_run: bool,
}

#[derive(Serialize, JsonSchema)]
pub struct ImportLibraryDoc {
    /// `My Library`, or the group's name.
    name: String,
    group: bool,
    /// Items and files on their own (not those in the trash).
    items: usize,
    /// Left in Zotero's trash.
    trashed: usize,
    /// Whether it is brought in.
    chosen: bool,
}

#[derive(Serialize, JsonSchema)]
pub struct ImportProblemDoc {
    /// `missing_file`, `unreadable_file`, `key_changed`, `annotation_skipped` or `link_failed`.
    code: String,
    message: String,
}

#[derive(Serialize, JsonSchema)]
pub struct ImportFailedNoteDoc {
    title: String,
    error: ErrorDoc,
}

#[derive(Serialize, JsonSchema)]
pub struct ImportResultDoc {
    /// Zotero's link to the item.
    zotero: String,
    title: String,
    /// `imported`, `completed` (an earlier import made it, and this one brought files that
    /// one couldn't), `already` (an earlier import made it), `duplicate` or `failed`.
    status: String,
    /// Its citation key here; a duplicate's is the project's own item.
    #[serde(skip_serializing_if = "String::is_empty")]
    key: String,
    /// Its folder, relative to the project's root.
    #[serde(skip_serializing_if = "Option::is_none")]
    path: Option<String>,
    /// Its citation key in Zotero, when that one couldn't be kept.
    #[serde(skip_serializing_if = "Option::is_none")]
    old_key: Option<String>,
    files: usize,
    notes: usize,
    annotations: usize,
    /// The other collections it shows in, by links (`lib link`).
    #[serde(skip_serializing_if = "is_zero")]
    links: usize,
    /// What it came in without, or still is without.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    problems: Vec<ImportProblemDoc>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<ErrorDoc>,
}

/// `lanti.lib-import/1`
#[derive(Serialize, JsonSchema)]
pub struct LibImportDoc {
    schema: String,
    project: ProjectDoc,
    /// Zotero's data folder.
    from: String,
    dry_run: bool,
    libraries: Vec<ImportLibraryDoc>,
    imported: usize,
    completed: usize,
    already: usize,
    duplicates: usize,
    failed: usize,
    /// Collection folders made.
    collections: usize,
    files: usize,
    bytes: u64,
    annotations: usize,
    /// Notes of the items, and those that belong to none (files in their collection's folder).
    notes: usize,
    loose_notes: Vec<String>,
    /// What notes that belong to no item came in without.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    note_problems: Vec<ImportProblemDoc>,
    /// Notes that belong to no item and couldn't be written.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    failed_notes: Vec<ImportFailedNoteDoc>,
    /// How many problems of each kind the items and those notes have.
    problems: BTreeMap<String, usize>,
    /// It ended before every item was in (a full disk): importing again goes on from there.
    stopped: bool,
    /// Why it stopped.
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<ErrorDoc>,
    results: Vec<ImportResultDoc>,
}

fn folder(a: &FolderArgs, at: &ProjectArgs, g: &Global) -> Result<(), Fail> {
    let p = project(at)?;
    let found = ingest::folder::look(&a.dir, &p, crate::brand::PROJECT_FILE).map_err(|e| {
        let is_project = e.code == "is_project";
        let f = fail(e);
        if is_project { f.hint(format!("it is used where it is: `{BIN} lib list --project DIR`; its PDFs can be given to `{BIN} lib add`")) } else { f }
    })?;
    for dir in &found.projects {
        note(format!("{} is a project of its own: passed over", dir.display()));
    }
    let under: Vec<String> = a.collection.iter().flat_map(|c| c.split('/')).filter(|c| !c.is_empty()).map(str::to_string).collect();
    let mut asked: Vec<super::ingest::Asked> = Vec::new();
    for (parts, files) in found.pdfs {
        let opts = AddOptions { collection: [under.as_slice(), &parts].concat().join("/"), tags: a.tags.clone(), dry_run: a.dry_run, ..AddOptions::default() };
        asked.extend(files.into_iter().map(|f| Ok((ingest::Request { label: f.to_string_lossy().into_owned(), input: ingest::Input::Pdf(f), lost: Vec::new() }, opts.clone()))));
    }
    asked.extend(found.unread.into_iter().map(|e| Err((e.path.as_deref().unwrap_or(&a.dir).to_string_lossy().into_owned(), e))));
    if asked.is_empty() {
        return Err(Fail::new("not_found", 1, format!("no PDFs in {}", a.dir.display())));
    }
    ended(super::ingest::add_all(&p, asked, a.dry_run, true, g)?, "add_failed")
}

pub fn run(a: &ImportArgs, at: &ProjectArgs, g: &Global) -> Result<(), Fail> {
    let a = match &a.from {
        ImportFrom::Zotero(a) => a,
        ImportFrom::Folder(a) => return folder(a, at, g),
    };
    let p = project(at)?;
    let mut place = match &a.from {
        Some(d) => zotero::source::at(d).map_err(fail)?,
        None => zotero::found().into_iter().next().ok_or_else(|| Fail::new("no_zotero", exit_for("no_zotero"), "no Zotero library found on this computer").hint("`--from DIR` names Zotero's data folder: the one with zotero.sqlite in it"))?,
    };
    if let Some(d) = &a.linked_files {
        place.linked_base = Some(std::path::absolute(d).map_err(|e| Fail::io(e.to_string()))?);
    }
    let data = zotero::read(&place).map_err(|e| {
        let damaged = e.code == "unparseable";
        let f = fail(e);
        // The usual hint is for this project's own files.
        if damaged { f.hint("this file is damaged or isn't Zotero's: a Zotero that opens it offers to repair it") } else { f }
    })?;
    let mut lib = super::read_to_add(&p);
    let options = zotero::Options { libraries: (!a.libraries.is_empty()).then(|| a.libraries.clone()), collection: a.collection.clone().unwrap_or_default(), force: a.force, by: a.by.clone() };
    let plan = zotero::plan(&data, &place, &p, &lib, &options).map_err(fail)?;
    if place.linked_base.is_none() && data.attachments.iter().any(|f| f.held == zotero::source::Held::Linked && f.path.starts_with("attachments:")) {
        // Said before the work: it is a long one to do twice.
        note("some files are linked from a folder this Zotero library doesn't name: `--linked-files DIR` names it, now or when importing again");
    }
    let report = if a.dry_run { dry(&plan) } else { carry_out(&plan, &data, &mut lib, a.by.as_deref()) };
    let doc = document(&p, &place, &data, &plan, &report, a.dry_run);
    if g.json {
        print_json(&doc)?;
    } else {
        print_doc(&doc)?;
    }
    if let Some(e) = report.error {
        return Err(Fail { reported: g.json, ..fail(e) });
    }
    if doc.failed > 0 || !doc.failed_notes.is_empty() {
        return ended(Some(3), "import_failed");
    }
    Ok(())
}

/// The import itself, with a count on a terminal, and where each file was last read at kept in the
/// app's state store unless the app knows better.
fn carry_out(plan: &zotero::Plan, data: &zotero::Data, lib: &mut lanti_library::Library, by: Option<&str>) -> zotero::Report {
    let shows = std::io::stderr().is_terminal();
    let report = zotero::run(plan, data, lib, by, &AtomicBool::new(false), &|p| {
        if shows {
            // A count nobody sees is no reason to stop.
            write!(std::io::stderr().lock(), "\r{}/{}", p.done, p.total).unwrap_or_default();
        }
    });
    if shows {
        note("");
    }
    let pages: Vec<&zotero::ReadAt> = report.items.iter().flat_map(|i| &i.pages).collect();
    if !pages.is_empty() {
        Remember::default().read_to(&lib.project.root, &pages);
    }
    report
}

#[expect(clippy::trivially_copy_pass_by_ref, reason = "serde gives a reference")]
fn is_zero(n: &usize) -> bool {
    *n == 0
}

/// What the plan would make, as a report.
fn dry(plan: &zotero::Plan) -> zotero::Report {
    let mut items = zotero::import::left(plan);
    items.extend(plan.items.iter().map(|j| zotero::import::planned(j, plan)));
    items.extend(plan.more.iter().map(zotero::import::planned_more));
    zotero::Report {
        items,
        notes: plan.notes.iter().map(|n| n.parent.join(&n.note.name)).collect(),
        note_problems: plan.notes.iter().flat_map(|n| n.note.problems().into_iter().map(|p| (n.title.clone(), p))).collect(),
        pictures: plan.pictures.iter().filter(|p| p.from.is_some()).count(),
        collections: plan.folders.iter().filter(|f| !f.is_dir()).count(),
        ..zotero::Report::default()
    }
}

fn document(p: &lanti_library::Project, place: &zotero::Location, data: &zotero::Data, plan: &zotero::Plan, report: &zotero::Report, dry_run: bool) -> LibImportDoc {
    let libraries = data
        .libraries
        .iter()
        .map(|l| ImportLibraryDoc {
            name: l.group.as_ref().map_or_else(|| "My Library".to_string(), |(_, n)| n.clone()),
            group: l.group.is_some(),
            items: data.items_in(l.id),
            trashed: data.trashed.get(&l.id).copied().unwrap_or_default(),
            chosen: plan.libraries.iter().any(|c| c.id == l.id),
        })
        .collect();
    let mut problems: BTreeMap<String, usize> = BTreeMap::new();
    let mut results = Vec::with_capacity(report.items.len());
    let count = |f: fn(&zotero::Status) -> bool| report.items.iter().filter(|i| f(&i.status)).count();
    let problem = |x: &zotero::Problem| ImportProblemDoc { code: x.code.to_string(), message: x.message.clone() };
    for x in report.items.iter().flat_map(|i| &i.problems).chain(report.note_problems.iter().map(|(_, x)| x)) {
        *problems.entry(x.code.to_string()).or_default() += 1;
    }
    for i in &report.items {
        let (status, error) = match &i.status {
            zotero::Status::Imported => ("imported", None),
            zotero::Status::Completed => ("completed", None),
            zotero::Status::Already => ("already", None),
            zotero::Status::Duplicate(rule) => ("duplicate", Some(ErrorDoc::new("duplicate", format!("the project has it: {} ({})", i.key, rule.describe()), None))),
            zotero::Status::Failed(e) => ("failed", Some(ErrorDoc::of(e.clone(), &mut None))),
        };
        results.push(ImportResultDoc {
            zotero: i.link.clone(),
            title: i.title.clone(),
            status: status.to_string(),
            key: i.key.clone(),
            path: i.dir.as_ref().map(|d| rel(&p.root, d)),
            old_key: i.old_key.clone(),
            files: i.files,
            notes: i.notes,
            annotations: i.annotations,
            links: i.links,
            problems: i.problems.iter().map(problem).collect(),
            error,
        });
    }
    LibImportDoc {
        schema: schema("lib-import"),
        project: project_doc(p),
        from: place.data.to_string_lossy().into_owned(),
        dry_run,
        libraries,
        imported: count(|s| matches!(s, zotero::Status::Imported)),
        completed: count(|s| matches!(s, zotero::Status::Completed)),
        already: count(|s| matches!(s, zotero::Status::Already)),
        duplicates: count(|s| matches!(s, zotero::Status::Duplicate(_))),
        failed: count(|s| matches!(s, zotero::Status::Failed(_))),
        collections: report.collections,
        files: report.items.iter().map(|i| i.files).sum::<usize>() + report.pictures,
        bytes: report.items.iter().map(|i| i.bytes).sum(),
        annotations: report.items.iter().map(|i| i.annotations).sum(),
        notes: report.items.iter().map(|i| i.notes).sum(),
        loose_notes: report.notes.iter().map(|n| rel(&p.root, n)).collect(),
        note_problems: report.note_problems.iter().map(|(_, x)| problem(x)).collect(),
        failed_notes: report.failed_notes.iter().map(|(title, e)| ImportFailedNoteDoc { title: title.clone(), error: ErrorDoc::of(e.clone(), &mut None) }).collect(),
        problems,
        stopped: report.stopped,
        error: report.error.clone().map(|e| ErrorDoc::of(e, &mut None)),
        results,
    }
}

fn print_doc(doc: &LibImportDoc) -> Result<(), Fail> {
    for r in &doc.results {
        for x in &r.problems {
            note(format!("{}: {}", r.key, x.message));
        }
        if let Some(e) = &r.error {
            let name = if r.title.is_empty() { &r.zotero } else { &r.title };
            // One the project has already is nothing gone wrong.
            if r.status == "failed" { err_line(&format!("error[{}]: {name}: {}", e.code, e.message)) } else { note(format!("{name}: {}", e.message)) }
        }
    }
    for x in &doc.note_problems {
        note(&x.message);
    }
    for n in &doc.failed_notes {
        err_line(&format!("error[{}]: the note {}: {}", n.error.code, n.title, n.error.message));
    }
    let verb = if doc.dry_run { "would import" } else { "imported" };
    line(format!("{verb} {} items, {} files, {} annotations, {} notes from {}", doc.imported, doc.files, doc.annotations, doc.notes + doc.loose_notes.len(), doc.from))?;
    let mut rest = Vec::new();
    for (n, what) in [(doc.completed, "completed with what an earlier import missed"), (doc.already, "in already"), (doc.duplicates, "in the project from elsewhere"), (doc.failed, "failed")] {
        if n > 0 {
            rest.push(format!("{n} {what}"));
        }
    }
    if !rest.is_empty() {
        line(rest.join(", "))?;
    }
    for l in doc.libraries.iter().filter(|l| !l.chosen && l.items > 0) {
        line(format!("not brought in: the group library {} ({} items); --library names it", l.name, l.items))?;
    }
    if doc.stopped {
        note("stopped before the end: run it again to go on");
    }
    Ok(())
}
