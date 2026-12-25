//! What is added waits here, one queue for every window and project, and is done on a thread of its
//! own. It knows a window only by its number: `Back::pump_ingest` takes what came of it.

use crate::library::jobs::{self, guarded};
use crate::library::went::Went;
use crate::library::{collections, name_of, network, platform, trash, wake, why};
use crate::windows::Id;
use reader_i18n::t;
use lanti_library::{Project, scan};
use lanti_library::transfer::What;
use lanti_library::ingest::{self, AddError, AddOptions, Added, Ingest, Input, Request};
use std::collections::{BTreeMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// One input to add, and how.
#[derive(Clone)]
pub struct Job {
    pub(super) id: u64,
    /// What its row says: a file's name, an identifier, a URL, an entry's title.
    pub label: String,
    pub(super) req: Request,
    pub(super) opts: AddOptions,
    /// The project it goes into: the one shown when it was asked for, even if the person has
    /// switched since.
    pub(super) root: PathBuf,
    /// The window it was added in.
    pub(super) window: Id,
    /// What it goes into was renamed or moved after the worker took it, or tried it: failed there,
    /// it is tried again ([`Queue::went`]).
    pub(super) followed: bool,
    /// One of a folder's: what comes of them all is said together, once they're in.
    pub(super) whole: bool,
    /// How many of its collection's folders, the last ones, are made with the first paper in them:
    /// the others were there when it was asked for.
    pub(super) unmade: usize,
}

/// A row "recognising…": an input waiting or under way.
#[derive(Clone)]
pub struct Row {
    pub id: u64,
    pub label: String,
    pub(super) root: PathBuf,
    pub(super) window: Id,
}

/// Files dropped or pasted, being read on a thread to see what each is: a reference file of
/// thousands of records, or files on a slow disk, take a while. Until then each has a row.
struct Sorting {
    job: jobs::Job<Sorted>,
    rows: Vec<u64>,
    files: Vec<PathBuf>,
    root: PathBuf,
    collection: String,
    window: Id,
}

/// What dropped files are.
struct Sorted {
    /// What to add.
    reqs: Vec<Request>,
    /// Those nothing recognises.
    unsure: Vec<PathBuf>,
    /// Those that can't be read, and why.
    unread: Vec<(PathBuf, String)>,
}

/// What of a window's dropped files isn't being added: it says so, or asks.
pub struct Left {
    pub(super) root: PathBuf,
    pub(super) collection: String,
    pub(super) unsure: Vec<PathBuf>,
    pub(super) unread: Vec<(PathBuf, String)>,
}

/// What every window adds goes through here: one input at a time, whatever project it's for.
#[derive(Default)]
pub struct Queue {
    /// Inputs waiting or under way, in order, of every project. Shared with the windows, which
    /// take them each time they change.
    pub(super) rows: Vec<Arc<Row>>,
    /// Bumped whenever `rows` changes.
    pub(super) rev: u64,
    pub(super) next: u64,
    /// Per project, how many came in and how many are done since it last had none.
    pub(super) batches: BTreeMap<PathBuf, (usize, usize)>,
    /// The person quits without waiting for what's left: in which quit (`windows::Shared::quits`).
    pub(super) quit_now: Option<u64>,
    /// In the order they were dropped.
    sorting: VecDeque<Sorting>,
    /// Inputs that are a paper on its way to the trash, by its folder: added once it's gone.
    pub(super) after_trash: Vec<(PathBuf, Job)>,
    /// When results were last taken in.
    pub(super) taken: Option<rune::time::Instant>,
    pub(super) shared: Arc<Mutex<Shared>>,
}

/// A job finished: what came of it, and why its annotations couldn't follow a replaced PDF.
pub struct Done {
    pub(super) job: Job,
    pub(super) result: Result<Added, AddError>,
    pub(super) moved: Option<String>,
}

impl Job {
    /// What it goes into, an item or a collection, is elsewhere now perhaps: true when it is.
    pub(in crate::library) fn went(&mut self, w: &Went) -> bool {
        let Some(key) = &mut self.opts.to else { return into(w, &mut self.root, &mut self.opts.collection) };
        let Some((root, What::Item(now))) = w.what(&self.root, &What::Item(key.clone())) else { return false };
        (self.root, *key) = (root.to_path_buf(), now);
        true
    }
}

/// The collection of the project at `root` that something goes into, elsewhere now perhaps.
pub(in crate::library) fn into(w: &Went, root: &mut PathBuf, collection: &mut String) -> bool {
    let Some((there, What::Collection(now))) = w.what(root, &What::Collection(collections::parts(collection))) else { return false };
    (*root, *collection) = (there.to_path_buf(), now.join("/"));
    true
}

impl Left {
    pub(in crate::library) fn went(&mut self, w: &Went) {
        into(w, &mut self.root, &mut self.collection);
    }
}

impl Done {
    /// Its item, or the one it is the same as, is elsewhere now perhaps, or what it went into is.
    pub(in crate::library) fn went(&mut self, w: &Went) {
        self.job.went(w);
        if let Ok(Added { key, dir, .. }) | Err(AddError::Duplicate { key, dir, .. } | AddError::OtherVersion { key, dir, .. }) = &mut self.result
            && let Some(now) = w.path(dir)
        {
            (*key, *dir) = (name_of(&now), now);
        }
    }

    /// What it was to go into isn't there.
    pub(super) fn nowhere(&self) -> bool {
        matches!(&self.result, Err(AddError::Failed(e)) if matches!(e.code, "no_such_item" | "no_such_collection"))
    }
}

#[derive(Default)]
pub(super) struct Shared {
    pub(super) jobs: VecDeque<Job>,
    /// Those the worker has taken.
    going: Vec<Job>,
    /// The worker is running (it stops when the queue is empty).
    pub(super) running: bool,
    pub(super) results: Vec<Done>,
}

impl Queue {
    /// Inputs waiting or under way, of every project.
    pub fn left(&self) -> usize {
        self.rows.len()
    }

    /// Window `me` has inputs for `root` waiting or under way.
    pub(in crate::library) fn has(&self, root: &Path, me: Id) -> bool {
        self.rows.iter().any(|r| r.window == me && r.root == root)
    }

    /// Queue `reqs` for `project`.
    pub(super) fn add(&mut self, me: Id, project: &Path, reqs: Vec<Request>, opts: &AddOptions) {
        self.add_at(self.rows.len(), me, project, reqs, opts);
    }

    /// Queue `reqs`, their rows from the one at `at` on.
    fn add_at(&mut self, at: usize, me: Id, project: &Path, reqs: Vec<Request>, opts: &AddOptions) {
        let jobs = self.jobs(at, me, project, reqs.into_iter().map(|r| (r, opts.clone())).collect());
        self.push(jobs);
    }

    /// Queue `reqs`, a folder's PDFs, for `project`: the collection it goes into is `under` folders
    /// down, and those below are the folder's own.
    pub(super) fn add_whole(&mut self, me: Id, project: &Path, reqs: Vec<(Request, AddOptions)>, under: usize) {
        let mut jobs = self.jobs(self.rows.len(), me, project, reqs);
        for j in &mut jobs {
            (j.whole, j.unmade) = (true, collections::parts(&j.opts.collection).len() - under);
        }
        self.push(jobs);
    }

    /// Jobs for `reqs`, their rows from the one at `at` on.
    fn jobs(&mut self, at: usize, me: Id, project: &Path, reqs: Vec<(Request, AddOptions)>) -> Vec<Job> {
        let labels: Vec<String> = reqs.iter().map(|(r, _)| label(r)).collect();
        let first = self.row(at, me, project, labels.clone());
        (first..).zip(reqs.into_iter().zip(labels)).map(|(id, ((req, opts), label))| Job { id, label, req, opts, root: project.to_path_buf(), window: me, followed: false, whole: false, unmade: 0 }).collect()
    }

    /// Rows for `labels` from the one at `at` on, numbered from the number given.
    fn row(&mut self, at: usize, me: Id, project: &Path, labels: Vec<String>) -> u64 {
        let (first, n) = (self.next, labels.len());
        self.rows.splice(at..at, (first..).zip(labels).map(|(id, label)| Arc::new(Row { id, label, root: project.to_path_buf(), window: me })));
        self.next += n as u64;
        self.batches.entry(project.to_path_buf()).or_default().0 += n;
        self.rev += 1;
        first
    }

    /// Queue what `files` turn out to be ([`Queue::take_sorted`]) for `project`, in `collection`.
    pub(super) fn sort(&mut self, me: Id, project: &Path, files: Vec<PathBuf>, collection: String) {
        let first = self.row(self.rows.len(), me, project, files.iter().map(|f| name_of(f)).collect());
        let todo = files.clone();
        let job = jobs::Job::spawn("library-sort", move || sort(todo));
        self.sorting.push_back(Sorting { job, rows: (first..self.next).collect(), files, root: project.to_path_buf(), collection, window: me });
    }

    /// Dropped files a thread has looked at: what they are queued in place of their rows, and
    /// what isn't to be added given back for the window they were dropped in.
    pub(super) fn take_sorted(&mut self) -> Vec<(Id, Left)> {
        let mut out = Vec::new();
        while let Some(r) = self.sorting.front().and_then(|s| s.job.poll())
            && let Some(s) = self.sorting.pop_front()
        {
            let r = r.unwrap_or_else(|e| Sorted { reqs: Vec::new(), unsure: Vec::new(), unread: s.files.into_iter().map(|f| (f, why::why(&e))).collect() });
            let at = self.rows.iter().position(|r| s.rows.contains(&r.id)).unwrap_or(self.rows.len());
            self.drop_rows(&s.root, &s.rows);
            self.add_at(at, s.window, &s.root, r.reqs, &AddOptions { collection: s.collection.clone(), ..AddOptions::default() });
            self.settle();
            out.push((s.window, Left { root: s.root, collection: s.collection, unsure: r.unsure, unread: r.unread }));
        }
        out
    }

    /// The rows `ids`, of the project at `root`, go without having been done.
    fn drop_rows(&mut self, root: &Path, ids: &[u64]) {
        let ids: std::collections::HashSet<u64> = ids.iter().copied().collect();
        self.rows.retain(|r| !ids.contains(&r.id));
        self.rev += 1;
        if let Some(b) = self.batches.get_mut(root) {
            b.0 = b.0.saturating_sub(ids.len());
        }
    }

    /// `job` is the paper in `dir`, on its way to the trash: added once it's gone.
    pub(super) fn wait_for_trash(&mut self, dir: PathBuf, job: Job) {
        self.after_trash.push((dir, job));
    }

    /// Items and collections are elsewhere now: what is still coming in for one goes there.
    pub(in crate::library) fn went(&mut self, w: &Went) {
        if w.names.is_empty() {
            return;
        }
        // The rows that are another project's now, and whose.
        let mut elsewhere: Vec<(u64, PathBuf)> = Vec::new();
        for s in &mut self.sorting {
            let was = s.root.clone();
            if into(w, &mut s.root, &mut s.collection) && s.root != was {
                elsewhere.extend(s.rows.iter().map(|id| (*id, s.root.clone())));
            }
        }
        let mut follow = |j: &mut Job, taken: bool| {
            let was = j.root.clone();
            if j.went(w) {
                j.followed |= taken;
                if j.root != was {
                    elsewhere.push((j.id, j.root.clone()));
                }
            }
        };
        self.after_trash.iter_mut().for_each(|(_, j)| follow(j, false));
        let mut sh = self.shared.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        sh.jobs.iter_mut().for_each(|j| follow(j, false));
        sh.going.iter_mut().for_each(|j| follow(j, true));
        sh.results.iter_mut().for_each(|d| follow(&mut d.job, true));
        drop(sh);
        if !elsewhere.is_empty() {
            for r in &mut self.rows {
                let Some((_, root)) = elsewhere.iter().find(|(id, _)| *id == r.id) else { continue };
                let was = std::mem::replace(&mut Arc::make_mut(r).root, root.clone());
                self.batches.entry(root.clone()).or_default().0 += 1;
                if let Some(b) = self.batches.get_mut(&was) {
                    b.0 = b.0.saturating_sub(1);
                }
            }
            self.rev += 1;
            self.settle();
        }
        // One that failed for it is looked at again.
        wake();
    }

    /// `job` once more, its row still there.
    pub(super) fn retry(&self, job: Job) {
        self.push(vec![Job { followed: false, ..job }]);
    }

    /// Hand `jobs` to the worker, starting it if it's stopped.
    fn push(&self, jobs: Vec<Job>) {
        let mut sh = self.shared.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        sh.jobs.extend(jobs);
        if sh.running {
            return;
        }
        sh.running = true;
        drop(sh);
        let shared = Arc::clone(&self.shared);
        // No thread: every job waiting fails as it would adding, each row saying why.
        if let Err(e) = crate::background::spawn("library-ingest", move || work(shared)) {
            let mut sh = self.shared.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            sh.running = false;
            let failed: Vec<Done> = sh.jobs.drain(..).map(|job| Done { job, result: Err(AddError::Failed(lanti_library::Error::new("io", e.to_string()))), moved: None }).collect();
            sh.results.extend(failed);
        }
    }

    /// The input `id` is done.
    pub(super) fn finished(&mut self, id: u64) {
        let Some(at) = self.rows.iter().position(|r| r.id == id) else { return };
        let row = self.rows.remove(at);
        self.rev += 1;
        if let Some(b) = self.batches.get_mut(&row.root) {
            b.1 += 1;
        }
        self.settle();
    }

    /// A project with nothing left coming in starts counting anew.
    fn settle(&mut self) {
        let rows = &self.rows;
        self.batches.retain(|root, _| rows.iter().any(|r| r.root == *root));
    }

    /// What hasn't started of the project at `root` is dropped; the one under way finishes.
    pub(super) fn cancel(&mut self, root: &Path) {
        let mut dropped: Vec<u64> = {
            let mut sh = self.shared.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            let (gone, kept): (VecDeque<Job>, VecDeque<Job>) = std::mem::take(&mut sh.jobs).into_iter().partition(|j| j.root == root);
            sh.jobs = kept;
            drop(sh);
            gone.into_iter().map(|j| j.id).collect()
        };
        let (gone, kept): (VecDeque<Sorting>, VecDeque<Sorting>) = std::mem::take(&mut self.sorting).into_iter().partition(|s| s.root == root);
        self.sorting = kept;
        dropped.extend(gone.into_iter().flat_map(|s| s.rows));
        self.drop_rows(root, &dropped);
        self.settle();
    }

    /// Window `from` closed: what it added is `to`'s to say from here.
    pub(in crate::library) fn hand_over(&mut self, from: Id, to: Id) {
        for r in self.rows.iter_mut().filter(|r| r.window == from) {
            Arc::make_mut(r).window = to;
        }
        for s in self.sorting.iter_mut().filter(|s| s.window == from) {
            s.window = to;
        }
        for (_, j) in self.after_trash.iter_mut().filter(|(_, j)| j.window == from) {
            j.window = to;
        }
        let mut sh = self.shared.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        for j in sh.jobs.iter_mut().filter(|j| j.window == from) {
            j.window = to;
        }
    }
}

/// How many records that need nothing looked up are given to the library at a time: what it
/// writes side by side.
const TOGETHER: usize = 64;

/// The project the worker adds to, and what its duplicate checks know of it.
struct Open {
    root: PathBuf,
    lib: lanti_library::Library,
    index: ingest::dup::Index,
}

impl Open {
    fn read(root: &Path) -> Result<Open, lanti_library::Error> {
        let p = Project::open(root, crate::brand::PROJECT_FILE)?;
        Ok(Open { root: root.to_path_buf(), lib: scan::scan(&p), index: ingest::dup::Index::default() })
    }
}

/// The worker, until the queue is empty. Each job's project is read once while the jobs keep to
/// it: the library sees to what others change in it meanwhile (`Ingest`).
fn work(shared: Arc<Mutex<Shared>>) {
    let net = platform::net();
    let mut open: Option<Open> = None;
    loop {
        let jobs = {
            let mut sh = shared.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            let jobs = next(&mut sh.jobs);
            sh.running = !jobs.is_empty();
            sh.going.clone_from(&jobs);
            jobs
        };
        if jobs.is_empty() {
            return;
        }
        add(&shared, &net, &mut open, &jobs);
    }
}

/// The next input, or the next few when they are a reference file's records.
fn next(jobs: &mut VecDeque<Job>) -> Vec<Job> {
    let record = |j: &Job| j.opts.to.is_none() && matches!(j.req.input, Input::Bib(_) | Input::Unreadable(_));
    let first = jobs.front();
    let n = first.filter(|j| record(j)).map_or(1, |f| jobs.iter().take(TOGETHER).take_while(|j| record(j) && j.root == f.root).count());
    jobs.drain(..n.min(jobs.len())).collect()
}

/// Add `jobs`, of one project, each told of as soon as it is done.
fn add(shared: &Mutex<Shared>, net: &lanti_library::net::Net, open: &mut Option<Open>, jobs: &[Job]) {
    let Some(first) = jobs.first() else { return };
    // The item a PDF goes into may have another key by now.
    open.take_if(|o| o.root != first.root || first.opts.to.is_some());
    let project = match open.take().map_or_else(|| Open::read(&first.root), Ok) {
        Ok(o) => open.insert(o),
        Err(e) => {
            jobs.iter().for_each(|j| finish(shared, j, Err(AddError::Failed(e.clone()))));
            return;
        }
    };
    let there = |j: &&Job| match gone(&project.lib.project, j) {
        Some(e) => {
            finish(shared, j, Err(AddError::Failed(e)));
            false
        }
        None => true,
    };
    let jobs: Vec<&Job> = jobs.iter().filter(there).collect();
    let reqs: Vec<(&Request, &AddOptions)> = jobs.iter().map(|j| (&j.req, &j.opts)).collect();
    let mut left = jobs.iter().copied();
    let r = guarded(|| {
        let mut ing = Ingest::with_index(&mut project.lib, std::mem::take(&mut project.index), network::services(net, Some(&first.req)));
        ing.add_all(&reqs, |r| {
            if let Some(j) = left.next() {
                finish(shared, j, r);
            }
        });
        project.index = ing.into_index();
    });
    // A paper that brings the reader of it down fails alone; the others are added, one by one,
    // with the project read again.
    if let Err(e) = r {
        *open = None;
        match left.collect::<Vec<_>>().as_slice() {
            [] => {}
            [one] => finish(shared, one, Err(AddError::Failed(e))),
            rest => rest.iter().for_each(|j| add(shared, net, open, std::slice::from_ref(*j))),
        }
    }
}

/// Why `job` can't go into its collection any more: it was there when it was asked for, and what is
/// deleted isn't made again by a paper that comes late.
fn gone(project: &Project, job: &Job) -> Option<lanti_library::Error> {
    let collection = job.opts.collection.as_str();
    let parts = collections::parts(collection);
    let was = parts[..parts.len().saturating_sub(job.unmade)].join("/");
    let on_disk = || project.refs_dirs().iter().any(|(_, refs)| refs.join(&was).is_dir());
    let there = collection.is_empty() || (!trash::deleted(&project.root, collection) && on_disk());
    (!there).then(|| no_collection(&project.root, collection))
}

pub(super) fn no_collection(root: &Path, collection: &str) -> lanti_library::Error {
    lanti_library::Error::new("no_such_collection", format!("no collection {collection} in the project")).at(root.join(collection))
}

/// The worker has something for the windows: they are woken for the first of what waits, and take
/// the rest with it (`Back::pump_ingest`).
fn finish(shared: &Mutex<Shared>, job: &Job, result: Result<Added, AddError>) {
    // Why a replaced PDF's annotations couldn't be found again in the new one.
    let moved = result.as_ref().ok().and_then(|a| a.relocated.as_ref()?.as_ref().err()).map(ToString::to_string);
    let mut sh = shared.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    // As it is now: what it goes into may have been renamed since.
    let job = sh.going.extract_if(.., |j| j.id == job.id).next().unwrap_or_else(|| job.clone());
    let d = Done { job, result, moved };
    // Its collection is there now, and so are those it is in.
    if d.job.unmade > 0 && d.result.is_ok() {
        let made = collections::parts(&d.job.opts.collection);
        for j in sh.jobs.iter_mut().filter(|j| j.unmade > 0 && j.root == d.job.root) {
            let parts = collections::parts(&j.opts.collection);
            let same = parts.iter().zip(&made).take_while(|(a, b)| a == b).count();
            j.unmade = j.unmade.min(parts.len() - same);
        }
    }
    let first = sh.results.is_empty();
    sh.results.push(d);
    drop(sh);
    if first {
        wake();
    }
}

/// What each of `files` is.
fn sort(files: Vec<PathBuf>) -> Sorted {
    let mut out = Sorted { reqs: Vec::new(), unsure: Vec::new(), unread: Vec::new() };
    for f in files {
        match ingest::classify(&f.to_string_lossy()) {
            Ok(rs) if rs.iter().any(ingest::unsure) => out.unsure.push(f),
            Ok(rs) => out.reqs.extend(rs),
            // A reference file that doesn't read, say.
            Err(e) if f.is_file() && e.os_error.is_none() => {
                tracing::debug!("{}: {}", f.display(), e.message);
                out.unsure.push(f);
            }
            Err(e) => out.unread.push((f, why::why(&e))),
        }
    }
    out
}

/// What a row says for a request.
pub(super) fn label(r: &Request) -> String {
    match &r.input {
        Input::Pdf(p) => p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| r.label.clone()),
        Input::Bib(_) if ingest::is_blank(r) => t::library_new_item().to_string(),
        Input::Bib(e) => e.title().filter(|t| !t.is_empty()).unwrap_or_else(|| e.key.clone()),
        Input::Id(id) => id.value().to_string(),
        Input::PdfUrl(u) => u.clone(),
        Input::Unreadable(_) => r.label.clone(),
        Input::Text(text) => text.trim().lines().next().unwrap_or_default().to_string(),
        Input::File(p) => p.file_name().map_or_else(|| r.label.clone(), |n| n.to_string_lossy().into_owned()),
    }
}
