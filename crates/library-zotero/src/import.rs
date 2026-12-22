//! Carrying out a plan: the collections' folders, then the items, several at a time, each put
//! together in a hidden folder and renamed into place.

use crate::marks;
use crate::note::{Names, to_markdown};
use crate::plan::{ItemJob, Left, NoteJob, Plan, Problem, cited};
use crate::source::Data;
use lanti_library::annotate::id_seed;
use lanti_library::clone::copy_file;
use lanti_library::fsio::write_atomic;
use lanti_library::ingest::dup::Rule;
use lanti_library::ingest::{Staged, copy_hashing};
use lanti_library::item::{self, ASSETS_DIR, BIB_FILE};
use lanti_library::{AnnotationFile, Error, Lock, LockEntry, Metadata, Result};
use reader_core::Document;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

/// How far an import is, for the caller to show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Progress {
    pub done: usize,
    pub total: usize,
}

#[derive(Clone, Debug)]
pub enum Status {
    Imported,
    /// An earlier import made it.
    Already,
    /// The project has the paper, from elsewhere.
    Duplicate(Rule),
    Failed(Error),
}

/// What became of one item.
#[derive(Clone, Debug)]
pub struct Outcome {
    /// Zotero's link to it.
    pub link: String,
    pub title: String,
    pub status: Status,
    /// Its key here; for a duplicate, the key of the item the project has.
    pub key: String,
    /// Its folder.
    pub dir: Option<PathBuf>,
    /// The key it had in Zotero, when that one couldn't be kept.
    pub old_key: Option<String>,
    /// Files copied, their bytes, notes and annotations written.
    pub files: usize,
    pub bytes: u64,
    pub notes: usize,
    pub annotations: usize,
    /// The other collections it shows in, by links.
    pub links: usize,
    pub problems: Vec<Problem>,
    /// Where its files were last read at.
    pub pages: Vec<ReadAt>,
}

/// A file Zotero's reader had open, for the caller to keep where it keeps such things.
#[derive(Clone, Debug)]
pub struct ReadAt {
    /// The file's content hash.
    pub hash: String,
    /// 0-based.
    pub page: u32,
    /// When its item was added (Unix seconds): a paper read in Zotero is never unread here, and
    /// this says whether it is one being read or one of an old library's.
    pub added: Option<i64>,
}

#[derive(Clone, Debug, Default)]
pub struct Report {
    /// In the plan's order: the items left out first.
    pub items: Vec<Outcome>,
    /// Notes that belong to no item, as files in their collections: written, and failed.
    pub notes: Vec<PathBuf>,
    pub failed_notes: Vec<(String, Error)>,
    /// Folders made for collections.
    pub collections: usize,
    /// Stopped before the end: by the caller, or by a full disk (then the error).
    pub stopped: bool,
    pub error: Option<Error>,
}

struct NoteNames<'a> {
    plan: &'a Plan,
    job: &'a NoteJob,
}

impl Names for NoteNames<'_> {
    fn image(&self, key: &str) -> Option<String> {
        self.job.pictures.iter().find(|p| p.key == key).map(|p| p.name.clone())
    }
    fn cited(&self, uri: &str) -> Option<String> {
        cited(self.plan, uri)
    }
}

fn parent_made(path: &Path) -> Result<()> {
    match path.parent() {
        Some(p) => std::fs::create_dir_all(p).map_err(|e| Error::io(p, e)),
        None => Ok(()),
    }
}

fn is_full(e: &std::io::Error) -> bool {
    matches!(e.kind(), std::io::ErrorKind::StorageFull | std::io::ErrorKind::QuotaExceeded)
}

/// What a write came to: a full disk ends the import, any other failure is this file's alone.
fn or_problem<T>(r: std::io::Result<T>, from: &Path, problems: &mut Vec<Problem>, full: &AtomicBool) -> Result<Option<T>> {
    match r {
        Ok(v) => Ok(Some(v)),
        Err(e) if is_full(&e) => {
            full.store(true, Ordering::Relaxed);
            Err(Error::io(from, e))
        }
        Err(e) => {
            problems.push(Problem::of_file("unreadable_file", &from.file_name().unwrap_or_default().to_string_lossy(), format!("{}: {e}", from.display())));
            Ok(None)
        }
    }
}

/// A note and its pictures into `dir`.
fn write_note(dir: &Path, job: &NoteJob, plan: &Plan, end: &str, problems: &mut Vec<Problem>, full: &AtomicBool) -> Result<()> {
    std::fs::create_dir_all(dir).map_err(|e| Error::io(dir, e))?;
    for p in &job.pictures {
        or_problem(copy_file(&p.from, &dir.join(&p.name)), &p.from, problems, full)?;
    }
    let mut text = to_markdown(&job.html, &NoteNames { plan, job });
    text.push_str(end);
    write_atomic(&dir.join(&job.name), text.as_bytes())
}

/// Web addresses and related items: neither has a place in the entry.
fn links_file(job: &ItemJob, plan: &Plan) -> Option<String> {
    let line = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ").replace(['[', ']'], "");
    let mut out = String::new();
    if !job.links.is_empty() {
        out.push_str("# Links\n\n");
        for (title, url) in &job.links {
            let title = if title.is_empty() { url } else { title };
            writeln!(out, "- [{}](<{}>)", line(title), url.replace(['<', '>', '\n'], "")).unwrap_or_default();
        }
    }
    let related: Vec<&String> = job.related.iter().filter_map(|r| plan.keys.get(r)).collect();
    if !related.is_empty() {
        if !out.is_empty() {
            out.push('\n');
        }
        out.push_str("# Related\n\n");
        for k in related {
            writeln!(out, "- [@{k}]").unwrap_or_default();
        }
    }
    (!out.is_empty()).then_some(out)
}

/// Make one item's folder.
fn make(job: &ItemJob, plan: &Plan, data: &Data, by: Option<&str>, out: &mut Outcome, full: &AtomicBool) -> Result<PathBuf> {
    let staged = Staged::new(&job.parent, &job.key)?;
    let stage = staged.path();
    let assets = stage.join(ASSETS_DIR);
    let mut lock = Lock::new();
    let mut track = Vec::new();
    let mut listed = false;
    let mut annotations = AnnotationFile::default();
    let mut texts: Vec<(String, String)> = Vec::new();
    for f in &job.files {
        let Some(a) = data.attachments.get(f.attachment) else { continue };
        let to = stage.join(&f.name);
        let mut hash = None;
        if let Some(from) = &f.from {
            parent_made(&to)?;
            hash = or_problem(copy_hashing(from, &to), from, &mut out.problems, full)?;
            if hash.is_some() {
                out.files += 1;
                out.bytes += std::fs::metadata(&to).map_or(0, |m| m.len());
            } else {
                // Copied but not synced or read back: not to be trusted. Mostly it isn't there.
                std::fs::remove_file(&to).unwrap_or_default();
            }
        }
        let folder = f.from.as_deref().and_then(Path::parent);
        for rel in f.rest.iter().filter(|_| hash.is_some()) {
            let Some(from) = folder.map(|d| d.join(rel)) else { continue };
            let to = stage.join(&f.rest_dir).join(rel);
            parent_made(&to)?;
            if let Some(n) = or_problem(copy_file(&from, &to), &from, &mut out.problems, full)? {
                out.files += 1;
                out.bytes += n;
            }
        }
        // Every attachment is listed; of the assets, those that can be fetched again.
        if !f.is_asset() || (f.url.is_some() && f.rest.is_empty()) {
            lock.upsert(&LockEntry { name: f.name.clone(), hash: hash.clone(), url: f.url.clone() });
            listed = true;
            if let Some(p) = f.name.strip_prefix(ASSETS_DIR).and_then(|p| p.strip_prefix('/')) {
                track.push(p.to_string());
            }
        }
        if let (Some(h), Some(p)) = (&hash, a.page) {
            out.pages.push(ReadAt { hash: h.clone(), page: p, added: lanti_library::time::parse_utc(&job.added) });
        }
        let Some(on) = plan.marks.get(&f.attachment) else { continue };
        if f.is_asset() || !f.name.to_ascii_lowercase().ends_with(".pdf") {
            let marks: Vec<_> = on.iter().collect();
            let name = f.name.rsplit('/').next().unwrap_or(&f.name);
            texts.push((format!("{name} annotations.md"), marks::as_markdown(name, &marks)));
            out.annotations += on.len();
            continue;
        }
        let doc = hash.as_ref().and_then(|_| Document::open(&to).ok());
        let writer = marks::Writer { file: &f.name, doc: doc.as_ref(), by };
        for m in on {
            let records = writer.records(m);
            if records.is_empty() {
                out.problems.push(Problem::of_file("annotation_skipped", &f.name, format!("an annotation on {} has no place this app reads", f.name)));
                continue;
            }
            out.annotations += 1;
            marks::insert(&mut annotations, records, id_seed());
        }
    }
    for n in &job.notes {
        write_note(&assets, n, plan, "", &mut out.problems, full)?;
        out.notes += 1;
    }
    if let Some(l) = links_file(job, plan) {
        texts.push(("links.md".to_string(), l));
    }
    for (name, text) in &texts {
        std::fs::create_dir_all(&assets).map_err(|e| Error::io(&assets, e))?;
        write_atomic(&assets.join(name), text.as_bytes())?;
    }
    write_atomic(&stage.join(BIB_FILE), job.entry.to_canonical().as_bytes())?;
    let mut meta = Metadata::for_new_item(&job.added);
    meta.set_tags(&job.tags);
    meta.set_track(&track);
    if job.incomplete {
        meta.set_incomplete(true);
        meta.set_provisional_key(true);
    }
    meta.set_zotero(&job.link);
    item::write_metadata(stage, &meta)?;
    if listed {
        item::write_lock(stage, &lock)?;
    }
    if !annotations.annotations.is_empty() {
        item::write_annotations(stage, &annotations)?;
    }
    let dir = staged.place()?;
    for c in &job.also {
        // The item is in: a link that can't be made is a problem of its own.
        match lanti_library::link::create(&c.join(&job.key), &dir) {
            Ok(()) => out.links += 1,
            Err(e) => out.problems.push(Problem::new("link_failed", format!("it isn't linked in {}: {}", c.display(), e.message))),
        }
    }
    Ok(dir)
}

fn outcome(link: &str, title: &str, status: Status, key: &str) -> Outcome {
    Outcome { link: link.to_string(), title: title.to_string(), status, key: key.to_string(), dir: None, old_key: None, files: 0, bytes: 0, notes: 0, annotations: 0, links: 0, problems: Vec::new(), pages: Vec::new() }
}

/// What is left out, as a report has it: all a dry run needs beside the plan.
pub fn left(plan: &Plan) -> Vec<Outcome> {
    let of = |l: &Left| match l {
        Left::Already { key } => (Status::Already, key.clone()),
        Left::Duplicate { rule, key } => (Status::Duplicate(*rule), key.clone()),
    };
    plan.left
        .iter()
        .map(|(link, title, l)| {
            let (status, key) = of(l);
            outcome(link, title, status, &key)
        })
        .collect()
}

/// What a planned item would be, for a dry run.
pub fn planned(job: &ItemJob, plan: &Plan) -> Outcome {
    let mut o = outcome(&job.link, &job.title, Status::Imported, &job.key);
    o.dir = Some(job.parent.join(&job.key));
    o.old_key.clone_from(&job.old_key);
    o.problems.clone_from(&job.problems);
    o.notes = job.notes.len();
    o.links = job.also.len();
    for f in &job.files {
        o.annotations += plan.marks.get(&f.attachment).map_or(0, Vec::len);
        let folder = f.from.as_deref().and_then(Path::parent);
        let rest = f.rest.iter().filter_map(|r| folder.map(|d| d.join(r)));
        for from in f.from.iter().cloned().chain(rest) {
            o.files += 1;
            o.bytes += std::fs::metadata(from).map_or(0, |m| m.len());
        }
    }
    o
}

/// How many items are made at once. Most of the time goes to the disk: small files synced one
/// after another. More than this gains nothing on an SSD and makes a hard disk seek.
const THREADS: usize = 8;

/// Carry out `plan`. `progress` is called from several threads, after each item; `stop` ends
/// the import between two items, and what is in by then stays: importing again goes on from
/// there.
pub fn run(plan: &Plan, data: &Data, by: Option<&str>, stop: &AtomicBool, progress: &(dyn Fn(Progress) + Sync)) -> Report {
    let mut report = Report { items: left(plan), ..Report::default() };
    let total = plan.items.len();
    progress(Progress { done: 0, total });
    let full = AtomicBool::new(false);
    for d in &plan.folders {
        if d.is_dir() {
            continue;
        }
        if let Err(e) = std::fs::create_dir_all(d) {
            report.stopped = true;
            report.error = Some(Error::io(d, e));
            return report;
        }
        report.collections += 1;
    }
    let (next, done) = (AtomicUsize::new(0), AtomicUsize::new(0));
    let made: Mutex<Vec<(usize, Outcome)>> = Mutex::new(Vec::with_capacity(total));
    let work = || {
        while !stop.load(Ordering::Relaxed) && !full.load(Ordering::Relaxed) {
            let i = next.fetch_add(1, Ordering::Relaxed);
            let Some(job) = plan.items.get(i) else { break };
            let mut out = outcome(&job.link, &job.title, Status::Imported, &job.key);
            out.old_key.clone_from(&job.old_key);
            out.problems.clone_from(&job.problems);
            match make(job, plan, data, by, &mut out, &full) {
                Ok(dir) => out.dir = Some(dir),
                Err(e) => {
                    // The disk can also fill up under a text file.
                    if e.os_error.is_some_and(|n| is_full(&std::io::Error::from_raw_os_error(n))) {
                        full.store(true, Ordering::Relaxed);
                    }
                    // Nothing of it is there, so nothing of it counts.
                    out = Outcome { problems: out.problems, ..outcome(&job.link, &job.title, Status::Failed(e), &job.key) };
                }
            }
            // A worker that panicked holds no half-made list: each push is whole.
            made.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push((i, out));
            progress(Progress { done: done.fetch_add(1, Ordering::Relaxed) + 1, total });
        }
    };
    std::thread::scope(|s| {
        for _ in 0..std::thread::available_parallelism().map_or(4, std::num::NonZero::get).min(THREADS).min(total) {
            s.spawn(work);
        }
    });
    let mut made = made.into_inner().unwrap_or_else(std::sync::PoisonError::into_inner);
    made.sort_by_key(|(i, _)| *i);
    report.stopped = made.len() < total;
    if full.load(Ordering::Relaxed) {
        report.stopped = true;
        report.error = made.iter().find_map(|(_, o)| if let Status::Failed(e) = &o.status { Some(e.clone()) } else { None });
    }
    report.items.extend(made.into_iter().map(|(_, o)| o));
    if report.stopped {
        return report;
    }
    for n in &plan.notes {
        let mut problems = Vec::new();
        let end = format!("\n<!-- {} -->\n", n.link);
        match write_note(&n.parent, &n.note, plan, &end, &mut problems, &full) {
            Ok(()) => report.notes.push(n.parent.join(&n.note.name)),
            Err(e) => report.failed_notes.push((n.title.clone(), e)),
        }
        report.failed_notes.extend(problems.into_iter().map(|p| (n.title.clone(), Error::new("io", p.message))));
    }
    report
}
