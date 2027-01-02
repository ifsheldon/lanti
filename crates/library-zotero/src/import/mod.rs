//! Carrying out a plan: the collections' folders, then the items. Several are put together at a
//! time, each in a hidden folder, and they are renamed into place a batch at a time, with the
//! project held for that alone: others go on writing it while an import runs.

mod complete;
mod fill;

use crate::marks::{Open, Writer};
use crate::plan::{FileJob, ItemJob, Left, LoosePicture, MoreJob, Plan, Problem, ProblemKind, WebLink};
use fill::{Came, Run, records, with_words};
use lanti_library::fsio::{self, write_atomic};
use lanti_library::ingest::Staged;
use lanti_library::ingest::dup::{Index, Rule};
use lanti_library::item::{self, ASSETS_DIR, BIB_FILE};
use lanti_files::clone;
use lanti_files::parallel::{at_once, par_map};
use lanti_library::related::{self, Change};
use lanti_library::{AnnotationFile, Error, ErrorKind, FileKind, Item, Library, Lock, Metadata, Result, guard, link};
use lanti_library::guard::Projects;
use ref_formats::text::collapse_ws;
use reader_core::{DocLocation, Document};
use std::collections::{BTreeMap, HashSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::sync_channel;

/// How far an import is, for the caller to show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Progress {
    pub done: usize,
    pub total: usize,
}

#[derive(Clone, Debug)]
pub enum Status {
    Imported,
    /// An earlier import made it, and this one brought files that one couldn't.
    Completed,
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

impl Outcome {
    fn error(&self) -> Option<Error> {
        if let Status::Failed(e) = &self.status { Some(e.clone()) } else { None }
    }
}

/// A file Zotero's reader had open, for the caller to keep where it keeps such things.
#[derive(Clone, Debug)]
pub struct ReadAt {
    /// The file's content hash.
    pub hash: String,
    /// 0-based; of a book, in the layout it opens with here.
    pub page: u32,
    /// Where in a book (EPUB), by its own words, and how many pages that layout has.
    pub book: Option<(DocLocation, u32)>,
    /// When its item was added (Unix seconds): a paper read in Zotero is never unread here, and
    /// this says whether it is one being read or one of an old library's.
    pub added: Option<i64>,
}

#[derive(Clone, Debug, Default)]
pub struct Report {
    /// In the plan's order: the items left out first.
    pub items: Vec<Outcome>,
    /// Notes that belong to no item, as files in their collections: written, failed, and what
    /// some came in without (by their titles).
    pub notes: Vec<PathBuf>,
    pub failed_notes: Vec<(String, Error)>,
    pub note_problems: Vec<(String, Problem)>,
    /// Pictures an earlier import missed of such notes.
    pub pictures: usize,
    /// Folders made for collections.
    pub collections: usize,
    /// Stopped before the end: by the caller, or by a full disk (then the error).
    pub stopped: bool,
    pub error: Option<Error>,
}

/// Web addresses: more than one has no place in the entry.
fn links_file(job: &ItemJob) -> Option<String> {
    let line = |s: &str| collapse_ws(s).replace(['[', ']'], "");
    let mut out = String::new();
    if !job.links.is_empty() {
        out.push_str("# Links\n\n");
        for WebLink { title, url } in &job.links {
            let title = if title.is_empty() { url } else { title };
            writeln!(out, "- [{}](<{}>)", line(title), url.replace(['<', '>', '\n'], "")).unwrap_or_default();
        }
    }
    (!out.is_empty()).then_some(out)
}

/// An item put together in its hidden folder, to be put in its place.
struct Made<'a> {
    /// Its place in the plan.
    at: usize,
    job: &'a ItemJob,
    staged: Staged,
    out: Outcome,
    bib: String,
    meta: Metadata,
    lock: Option<Lock>,
    /// The attachments in its folder.
    files: Vec<String>,
}

/// A folder has the item's name, made since the plan: importing again gives the item another key.
fn taken(job: &ItemJob) -> Error {
    Error::new(ErrorKind::KeyExists, format!("something else got the name {} meanwhile: importing again brings this in", job.key)).at(job.parent.join(&job.key))
}

/// The collection `dir` was there when the import began, and isn't any more: it isn't made again.
fn gone(dir: &Path) -> Error {
    Error::new(ErrorKind::NoSuchCollection, format!("the collection {} was renamed or removed meanwhile: importing again brings this in", dir.file_name().unwrap_or_default().display())).at(dir)
}

/// Whether `job` can still go where the plan has it.
fn has_place(job: &ItemJob) -> Result<()> {
    if !job.parent.is_dir() {
        return Err(gone(&job.parent));
    }
    if job.parent.join(&job.key).exists() { Err(taken(job)) } else { Ok(()) }
}

/// Put one item's folder together.
fn make<'a>(run: &Run, at: usize, job: &'a ItemJob, out: &mut Outcome) -> Result<Made<'a>> {
    // Looked at again when it is put there; nothing is copied for one that can't be.
    has_place(job)?;
    let staged = Staged::within(&run.waits(&job.parent), &job.parent)?;
    let stage = staged.path();
    let assets = stage.join(ASSETS_DIR);
    let came = run.files(stage, &job.files, out)?;
    let mut lock = Lock::new();
    let mut left = BTreeMap::new();
    let mut annotations = AnnotationFile::default();
    for c in &came {
        if let Some(e) = c.listed() {
            lock.upsert(&e);
        }
        left.extend(c.left.clone());
        let on = c.open(stage);
        run.marks(&mut annotations, c.job, on.as_ref(), out);
        out.pages.extend(c.read_at(on.as_ref(), &job.added));
    }
    for t in &job.texts {
        run.text(&assets, &t.name, t, out)?;
    }
    for n in &job.notes {
        left.extend(run.note(&assets, &n.name, n, "", &mut out.problems)?);
        out.notes += 1;
    }
    if let Some(l) = links_file(job) {
        std::fs::create_dir_all(&assets).map_err(|e| Error::io(&assets, e))?;
        write_atomic(&assets.join("links.md"), l.as_bytes())?;
    }
    let bib = job.entry.to_canonical();
    write_atomic(&stage.join(BIB_FILE), bib.as_bytes())?;
    let mut meta = Metadata::for_new_item(&job.added);
    meta.set_tags(&job.tags);
    meta.set_track(&came.iter().filter_map(Came::tracked).collect::<Vec<_>>());
    if job.incomplete {
        meta.set_incomplete(true);
        meta.set_provisional_key(true);
    }
    meta.set_zotero(&[&job.link]);
    meta.set_zotero_left(&left);
    item::write_metadata(stage, &meta)?;
    let lock = Some(lock).filter(|l| !l.entries().is_empty());
    if let Some(l) = &lock {
        item::write_lock(stage, l)?;
    }
    if !annotations.annotations.is_empty() {
        item::write_annotations(stage, &annotations)?;
    }
    let files = came.iter().filter(|c| c.hash.is_some() && !c.job.is_asset()).map(|c| c.job.name.clone()).collect();
    Ok(Made { at, job, staged, out: out.clone(), bib, meta, lock, files })
}

/// The project as the import goes: what is in it, and what others put there meanwhile.
struct Here<'a> {
    lib: &'a mut Library,
    /// The reference directories: the name of each, and where it is.
    refs: Vec<(String, PathBuf)>,
    /// Items there when the plan was made, and the import's own.
    known: HashSet<PathBuf>,
    /// The others, by what makes two items one.
    theirs: Index,
    others: Vec<(String, Vec<String>)>,
}

impl<'a> Here<'a> {
    fn new(lib: &'a mut Library) -> Self {
        let refs = lib.project.refs_dirs();
        Here { known: lib.items.iter().map(|i| i.dir.clone()).collect(), refs, theirs: Index::default(), others: Vec::new(), lib }
    }

    /// The project held, and what others did to the folders since read.
    fn hold(&mut self) -> Result<Projects> {
        let held = self.lib.hold()?;
        for i in self.lib.items.iter().filter(|i| !i.outside) {
            if self.known.insert(i.dir.clone()) {
                self.theirs.set(self.others.len(), i);
                self.others.push((i.key.clone(), i.read_metadata().map_or_default(|m| m.zotero().into_iter().map(str::to_string).collect())));
            }
        }
        Ok(held)
    }

    /// What becomes of `job` when someone else was here first: another import that made it, or a
    /// paper added that is the same, or that has its key.
    fn before(&self, job: &ItemJob) -> Option<Outcome> {
        let left = |status, key: &str| Some(outcome(&job.link, &job.title, status, key));
        if let Some((key, _)) = self.others.iter().find(|(_, links)| links.contains(&job.link)) {
            return left(Status::Already, key);
        }
        if let Some((rule, at)) = self.theirs.by_ids(&job.ids, None)
            && let Some((key, _)) = self.others.get(at)
        {
            return left(Status::Duplicate(rule), key);
        }
        if self.theirs.is_taken(&job.key) { left(Status::Failed(taken(job)), &job.key) } else { None }
    }

    /// Put `batch` in its place, with links in the other collections. An error when the project
    /// couldn't be had: then none of it is in.
    fn place(&mut self, batch: Vec<Made>) -> (Vec<(usize, Outcome)>, Option<Error>) {
        let failed = |job: &ItemJob, e: Error, problems| Outcome { problems, ..outcome(&job.link, &job.title, Status::Failed(e), &job.key) };
        let held = match self.hold() {
            Ok(g) => g,
            Err(e) => {
                let all = batch.into_iter().map(|m| (m.at, failed(m.job, e.clone(), Vec::new()))).collect();
                return (all, Some(e));
            }
        };
        let mut links = Vec::new();
        let mut done = Vec::with_capacity(batch.len());
        for m in batch {
            let job = m.job;
            if let Some(out) = self.before(job) {
                done.push((m.at, out));
                continue;
            }
            let dir = job.parent.join(&job.key);
            if let Err(e) = has_place(job).and_then(|()| m.staged.place_as(&held, &dir)) {
                done.push((m.at, failed(job, e, m.out.problems)));
                continue;
            }
            links.extend(job.also.iter().map(|c| (done.len(), c.clone(), dir.clone())));
            // Its collection may be in another than the first.
            let within = self.refs.iter().find_map(|(name, r)| Some((name.as_str(), job.parent.strip_prefix(r).ok()?)));
            let (refs, collection) = within.map_or_default(|(name, p)| (name, p.iter().map(|c| c.to_string_lossy().into_owned()).collect()));
            self.lib.items.push(Item::written(dir.clone(), refs, collection, &m.bib, &m.meta, m.lock.as_ref(), m.files));
            self.known.insert(dir.clone());
            done.push((m.at, Outcome { dir: Some(dir), ..m.out }));
        }
        // The items are in: a link that can't be made is a problem of its own.
        let made = at_once(&links, |(_, c, dir)| dir.file_name().map_or(Ok(()), |k| if c.is_dir() { link::create(&held, &c.join(k), dir) } else { Err(gone(c)) }));
        for ((at, c, _), r) in links.iter().zip(made) {
            let Some((_, out)) = done.get_mut(*at) else { continue };
            match r {
                Ok(()) => out.links += 1,
                Err(e) => {
                    let name = c.file_name().unwrap_or_default().to_string_lossy();
                    out.problems.push(Problem::new(ProblemKind::LinkFailed(name.into_owned()), format!("it isn't linked in {}: {}", c.display(), e.message)));
                }
            }
        }
        (done, None)
    }
}

fn outcome(link: &str, title: &str, status: Status, key: &str) -> Outcome {
    Outcome { link: link.to_string(), title: title.to_string(), status, key: key.to_string(), dir: None, old_key: None, files: 0, bytes: 0, notes: 0, annotations: 0, links: 0, problems: Vec::new(), pages: Vec::new() }
}

/// What is left out, as a report has it.
fn left(plan: &Plan) -> Vec<Outcome> {
    let of = |l: &Left| match l {
        Left::Already { key } => (Status::Already, key.clone()),
        Left::Duplicate { rule, key } => (Status::Duplicate(*rule), key.clone()),
    };
    let out = plan.left.iter().map(|l| {
        let (status, key) = of(&l.why);
        Outcome { problems: l.problems.clone(), ..outcome(&l.link, &l.title, status, &key) }
    });
    out.collect()
}

/// How many files `files` are, and their bytes.
fn weight(files: &[FileJob]) -> (usize, u64) {
    let all = files.iter().flat_map(|f| {
        let folder = f.from.as_deref().and_then(Path::parent);
        f.from.iter().cloned().chain(f.rest.iter().filter_map(move |r| folder.map(|d| d.join(r))))
    });
    all.fold((0, 0), |(n, bytes), from| (n + 1, bytes + std::fs::metadata(from).map_or(0, |m| m.len())))
}

/// What a planned item would be.
fn planned(job: &ItemJob, plan: &Plan) -> Outcome {
    let (files, bytes) = weight(&job.files);
    let mut out = Outcome {
        dir: Some(job.parent.join(&job.key)),
        old_key: job.old_key.clone(),
        problems: job.problems.clone(),
        files,
        bytes,
        notes: job.notes.len(),
        annotations: job.texts.iter().map(|t| with_words(plan, t).len()).sum(),
        links: job.also.len(),
        ..outcome(&job.link, &job.title, Status::Imported, &job.key)
    };
    for f in job.files.iter().filter(|f| f.marks) {
        let on = f.from.as_deref().and_then(|p| Document::open(p).ok()).map(Open::Pdf).filter(|_| FileKind::of_name(&f.name) == Some(FileKind::Pdf));
        records(plan, f, &Writer { file: &f.name, on: on.as_ref(), dry: true, by: None }, &mut out);
    }
    out
}

/// What an earlier import's item would get.
fn planned_more(job: &MoreJob) -> Outcome {
    let (files, bytes) = weight(&job.files);
    Outcome {
        dir: Some(job.dir.clone()),
        problems: job.problems.clone(),
        files,
        bytes,
        ..outcome(&job.link, &job.title, if files > 0 { Status::Completed } else { Status::Already }, &job.key)
    }
}

/// The report `run` would give of `plan`, with nothing written.
pub fn dry_run(plan: &Plan) -> Report {
    let mut items = left(plan);
    items.extend(par_map(&plan.items, |j| planned(j, plan)));
    items.extend(plan.more.iter().map(planned_more));
    Report {
        items,
        notes: plan.notes.iter().map(|n| n.parent.join(&n.note.name)).collect(),
        note_problems: plan.notes.iter().flat_map(|n| n.note.problems().into_iter().map(|p| (n.title.clone(), p))).collect(),
        pictures: plan.pictures.iter().filter(|p| p.from.is_some()).count(),
        collections: plan.folders.iter().filter(|f| !f.is_dir()).count(),
        ..Report::default()
    }
}

/// How many items are put together at once. Most of the time goes to the disk: small files
/// synced one after another.
const THREADS: usize = 16;

/// How many items are put in place at a time, at least, and as a part of those in the project:
/// before each batch the project's folders are listed again, which takes the longer the more there
/// are.
const BATCH: usize = 64;
const BATCH_PART: usize = 16;

/// Make `plan`'s folders for collections, and the reference directory `refs`: how many collections
/// weren't there.
fn folders(plan: &Plan, root: &Path, refs: Option<&PathBuf>) -> Result<usize> {
    let _held = guard::projects([root])?;
    if let Some(r) = refs {
        std::fs::create_dir_all(r).map_err(|e| Error::io(r, e))?;
    }
    let mut made = 0;
    for d in plan.folders.iter().filter(|d| !d.is_dir()) {
        std::fs::create_dir_all(d).map_err(|e| Error::io(d, e))?;
        made += 1;
    }
    Ok(made)
}

/// An item's folder on its way: whole and hidden, or why it isn't.
type Ready<'a> = std::result::Result<Made<'a>, (usize, Outcome)>;

/// Make the plan's items, in the plan's order in the end.
fn items(run: &Run, lib: &mut Library, stop: &AtomicBool, told: &dyn Fn(usize)) -> (Vec<Outcome>, Option<Error>) {
    let jobs = &run.plan.items;
    let threads = THREADS.min(jobs.len());
    let (next_job, busy) = (AtomicUsize::new(0), AtomicBool::new(false));
    // As many wait to be placed as a batch has, so that one that is stopped by force leaves few.
    let (tx, rx) = sync_channel::<Ready>(BATCH);
    let mut done: Vec<(usize, Outcome)> = Vec::with_capacity(jobs.len());
    let mut error = None;
    std::thread::scope(|s| {
        for _ in 0..threads {
            let (tx, next_job, busy) = (tx.clone(), &next_job, &busy);
            s.spawn(move || {
                while !stop.load(Ordering::Relaxed) && !run.full.load(Ordering::Relaxed) && !busy.load(Ordering::Relaxed) {
                    let at = next_job.fetch_add(1, Ordering::Relaxed);
                    let Some(job) = jobs.get(at) else { break };
                    let mut out = outcome(&job.link, &job.title, Status::Imported, &job.key);
                    out.old_key.clone_from(&job.old_key);
                    out.problems.clone_from(&job.problems);
                    let ready = make(run, at, job, &mut out).map_err(|e| {
                        run.ends(&e);
                        // Nothing of it is there, so nothing of it counts.
                        (at, Outcome { problems: out.problems, ..outcome(&job.link, &job.title, Status::Failed(e), &job.key) })
                    });
                    if tx.send(ready).is_err() {
                        break;
                    }
                }
            });
        }
        drop(tx);
        let mut here = Here::new(lib);
        let mut ready = 0;
        loop {
            // The next batch, or the last of them. Each counts as it comes: a batch at a time, the
            // count of a small library would stand at nothing until it is all in.
            let n = BATCH.max(here.lib.items.len() / BATCH_PART);
            let batch: Vec<Ready> = rx.iter().take(n).inspect(|_| {
                ready += 1;
                told(ready);
            }).collect();
            if batch.is_empty() {
                break;
            }
            let mut made = Vec::with_capacity(batch.len());
            for r in batch {
                match r {
                    Ok(m) => made.push(m),
                    Err(failed) => done.push(failed),
                }
            }
            let (placed, e) = here.place(made);
            done.extend(placed);
            if let Some(e) = e {
                busy.store(true, Ordering::Relaxed);
                error.get_or_insert(e);
            }
        }
        // One whose name was taken before it was begun may be here by another import.
        for (at, out) in &mut done {
            if matches!(&out.status, Status::Failed(e) if e.kind == ErrorKind::KeyExists)
                && let Some(there) = jobs.get(*at).and_then(|j| here.before(j))
            {
                *out = there;
            }
        }
    });
    done.sort_by_key(|(at, _)| *at);
    let full = run.full.load(Ordering::Relaxed);
    let error = error.or_else(|| done.iter().filter(|_| full).find_map(|(_, o)| o.error()));
    (done.into_iter().map(|(_, o)| o).collect(), error)
}

/// Bring what earlier imports couldn't; `None` for those it was stopped before.
fn more(run: &Run, stop: &AtomicBool, told: &(dyn Fn() + Sync)) -> Vec<Option<Outcome>> {
    at_once(&run.plan.more, |job| {
        if stop.load(Ordering::Relaxed) || run.full.load(Ordering::Relaxed) {
            return None;
        }
        let mut out = Outcome { dir: Some(job.dir.clone()), problems: job.problems.clone(), ..outcome(&job.link, &job.title, Status::Completed, &job.key) };
        if let Err(e) = complete::complete(run, job, &mut out) {
            run.ends(&e);
            out.status = Status::Failed(e);
        }
        told();
        Some(out)
    })
}

/// Write the notes that belong to no item.
fn loose(run: &Run, report: &mut Report) {
    let taken = |p: &Path| Error::new(ErrorKind::KeyExists, format!("{} is there already: importing again brings this in", p.display())).at(p);
    let written = at_once(&run.plan.notes, |n| {
        let path = n.parent.join(&n.note.name);
        let mut problems = n.note.problems();
        if std::fs::symlink_metadata(&path).is_ok() {
            return (Err(taken(&path)), problems);
        }
        if !n.parent.is_dir() {
            return (Err(gone(&n.parent)), problems);
        }
        let r = run.note(&n.parent, &n.note.name, &n.note, &crate::plan::ending(n), &mut problems);
        (r.map(|_| path), problems)
    });
    for (n, (r, problems)) in run.plan.notes.iter().zip(written) {
        match r {
            Ok(path) => report.notes.push(path),
            Err(e) => report.failed_notes.push((n.title.clone(), e)),
        }
        report.note_problems.extend(problems.into_iter().map(|p| (n.title.clone(), p)));
    }
    // A failure here is tried again by the next import, as the picture is still not there.
    for p in &run.plan.pictures {
        match picture(p) {
            Ok(()) => report.pictures += usize::from(p.from.is_some()),
            Err(e) => {
                let name = p.to.file_name().unwrap_or_default().to_string_lossy();
                let at = e.path.as_deref().unwrap_or(&p.to).display();
                report.note_problems.push((String::new(), Problem::new(ProblemKind::UnreadableFile(name.into_owned()), format!("{at}: {}", e.message))));
            }
        }
    }
}

/// Put a picture beside its note, which then no longer says it is to come: deleted here, it stays
/// deleted.
fn picture(p: &LoosePicture) -> Result<()> {
    if let Some(from) = &p.from {
        clone::copy_file(from, &p.to).and_then(|_| fsio::sync(&p.to)).map_err(|e| Error::io(from, e))?;
    }
    let text = fsio::read_opt(&p.note)?.unwrap_or_default();
    let rest: String = text.split_inclusive('\n').filter(|l| l.trim() != p.line).collect();
    if rest == text { Ok(()) } else { write_atomic(&p.note, rest.as_bytes()) }
}

/// What the items brought in are related to in Zotero, related here. Those that aren't in are left out.
fn relate(plan: &Plan, lib: &mut Library, items: &mut [Outcome]) {
    let pairs = |job: &ItemJob| job.related.iter().filter_map(|r| plan.keys.get(r)).filter(|k| **k != job.key).map(|k| (job.key.clone(), k.clone())).collect::<Vec<_>>();
    let add: Vec<(String, String)> = plan.items.iter().flat_map(pairs).collect();
    if add.is_empty() {
        return;
    }
    if let Err(e) = related::apply(lib, &Change { add, remove: Vec::new() }) {
        let theirs: HashSet<&str> = plan.items.iter().filter(|j| !pairs(j).is_empty()).map(|j| j.link.as_str()).collect();
        for out in items.iter_mut().filter(|o| matches!(o.status, Status::Imported) && theirs.contains(o.link.as_str())) {
            out.problems.push(Problem::new(ProblemKind::RelateFailed, format!("what it is related to in Zotero isn't written here: {}", e.message)));
        }
    }
}

/// Carry out `plan` in the project `lib` was read from, the one the plan was made for. `by` is who
/// made the annotations that don't say. `progress` is called as
/// items are ready to go in; `stop` ends the import between two items, and what is in by then
/// stays: importing again goes on from there.
pub fn run(plan: &Plan, lib: &mut Library, by: Option<&str>, stop: &AtomicBool, progress: &(dyn Fn(Progress) + Sync)) -> Report {
    let mut report = Report { items: left(plan), ..Report::default() };
    let total = plan.items.len() + plan.more.len();
    progress(Progress { done: 0, total });
    let root = lib.project.root.clone();
    let refs: Vec<PathBuf> = lib.project.refs_dirs().into_iter().map(|(_, r)| r).collect();
    match folders(plan, &root, refs.first()) {
        Ok(n) => report.collections = n,
        Err(e) => {
            report.stopped = true;
            report.error = Some(e);
            return report;
        }
    }
    let run = Run { plan, by, refs, full: AtomicBool::new(false) };
    let (made, error) = items(&run, lib, stop, &|done| progress(Progress { done, total }));
    let done = AtomicUsize::new(made.len());
    report.stopped = error.is_some() || made.len() < plan.items.len();
    report.items.extend(made);
    relate(plan, lib, &mut report.items);
    report.error = error;
    if report.stopped {
        return report;
    }
    let more = more(&run, stop, &|| progress(Progress { done: done.fetch_add(1, Ordering::Relaxed) + 1, total }));
    report.stopped = more.iter().any(Option::is_none) || run.full.load(Ordering::Relaxed);
    if run.full.load(Ordering::Relaxed) {
        report.error = more.iter().flatten().find_map(Outcome::error);
    }
    report.items.extend(more.into_iter().flatten());
    if !report.stopped {
        loose(&run, &mut report);
    }
    report
}
