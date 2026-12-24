//! Papers coming in from the window (spec 7.1): PDFs dropped on the library (into the collection
//! under the pointer, else the one picked, else the top), a PDF dropped on an item that has none
//! (its attachment), a `.bib` dropped, and what's pasted (a DOI, an arXiv id, a URL of either or
//! of a PDF, BibTeX), from the keyboard or the toolbar's Add… field.
//!
//! Each thing shows at once as a row "recognising…" at the top of the table, nothing on disk yet.
//! The work is the library's (`lanti_library::ingest`, as `lib add` does it), on one thread of
//! its own, one input at a time in the order given: the recogniser's spacing is inside the
//! library. When an input is done its row goes and the item's comes (read from its folder, as
//! the watcher would), selected if it was the only one. Cancel drops what hasn't started; the
//! one under way finishes.
//!
//! What came of each: added (its row); added but left to be completed (the row's mark); there
//! already (the existing item selected, a notice with Add anyway); the same arXiv paper in
//! another version (a question: only the person can choose, interaction.md: errors); possibly the
//! same paper as another (a notice naming it); failed (an error pill with Try again).
//!
//! The queue and its worker are the back end's ([`Queue`], in `back::Back`): every window showing
//! the project shows its rows, and each item as it comes in. What came of an input is said in the
//! window that added it ([`Adds`]).

use super::back::{Back, News};
use super::jobs::{self, guarded};
use super::{Failed, Pick, State, network, notice, platform};
use crate::app::App;
use crate::edit::Closing;
use crate::windows::Id;
use reader_i18n::t;
use lanti_library::ingest::{self, AddError, AddOptions, Added, Ingest, Input, NewVersion, Request};
use lanti_library::{Project, scan};
use rune::{TextEdit, Tx};
use std::collections::{BTreeMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// How often what the worker finished is taken in, while more is coming: each time the table is
/// sorted and filtered again, which for every paper of a long file was all the app did.
const TAKEN_IN: Duration = Duration::from_millis(100);

/// The Add… field's key.
pub const FIELD: &str = "library-add-field";

/// One input to add, and how.
#[derive(Clone)]
pub struct Job {
    id: u64,
    /// What its row says: a file's name, an identifier, a URL, an entry's title.
    pub label: String,
    req: Request,
    opts: AddOptions,
    /// The project it goes into: the one shown when it was asked for, even if the person has
    /// switched since.
    root: PathBuf,
    /// The window it was added in.
    window: Id,
}

/// A row "recognising…": an input waiting or under way.
#[derive(Clone)]
pub struct Row {
    pub id: u64,
    pub label: String,
    root: PathBuf,
    window: Id,
}

/// The same arXiv paper in another version: replace the item's PDF, keep both, or neither.
pub struct Question {
    job: Job,
    pub key: String,
    pub have: u32,
    pub new: u32,
}

/// What nothing recognises: only the person knows whether it belongs in the library.
pub enum What {
    /// Text, and why it isn't anything that can be looked up.
    Text(String, &'static str),
    Files(Vec<PathBuf>),
    /// A picture on the clipboard, as PNG.
    Picture(Arc<[u8]>),
}

/// Something unrecognised, and where it would go.
pub struct Unsure {
    pub what: What,
    collection: String,
    root: PathBuf,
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
    root: PathBuf,
    collection: String,
    unsure: Vec<PathBuf>,
    unread: Vec<(PathBuf, String)>,
}

/// Something that couldn't be added, and why.
struct Failure {
    label: String,
    why: String,
    tried: Tried,
}

enum Tried {
    Job(Box<Job>),
    /// A dropped file that couldn't be read, and the collection it was dropped on.
    File(PathBuf, String),
}

impl Failure {
    fn file(path: PathBuf, why: String, collection: String) -> Failure {
        Failure { label: name_of(&path), why, tried: Tried::File(path, collection) }
    }
}

/// What every window adds goes through here: one input at a time, whatever project it's for.
#[derive(Default)]
pub struct Queue {
    /// Inputs waiting or under way, in order, of every project. Shared with the windows, which
    /// take them each time they change.
    rows: Vec<Arc<Row>>,
    /// Bumped whenever `rows` changes.
    rev: u64,
    next: u64,
    /// Per project, how many came in and how many are done since it last had none.
    batches: BTreeMap<PathBuf, (usize, usize)>,
    /// The person quits without waiting for what's left: in which quit (`windows::Shared::quits`).
    quit_now: Option<u64>,
    /// In the order they were dropped.
    sorting: VecDeque<Sorting>,
    /// Inputs that are a paper on its way to the trash, by its folder: added once it's gone.
    after_trash: Vec<(PathBuf, Job)>,
    /// When results were last taken in.
    taken: Option<rune::time::Instant>,
    shared: Arc<Mutex<Shared>>,
}

/// What one window added, and what it asks about.
#[derive(Default)]
pub struct Adds {
    /// The shown project's inputs waiting or under way (`Queue::rows`, as last looked).
    pub rows: Vec<Arc<Row>>,
    /// The project and the queue's `rev` they were taken at.
    at: Option<(PathBuf, u64)>,
    /// How many of how many, when it's several (for "3 of 12").
    pub progress: Option<(usize, usize)>,
    /// The items this window's batch added into the project shown.
    added: Vec<PathBuf>,
    /// This batch's inputs that failed: the error pill, and Try again.
    failures: Vec<Failure>,
    /// Questions waiting for an answer, the first one asked.
    pub questions: VecDeque<Question>,
    /// What came in that nothing recognises, waiting to hear whether to add it all the same.
    pub unsure: VecDeque<Unsure>,
    /// The toolbar's Add… field while it's open, and why what was typed couldn't be added.
    pub field: Option<(TextEdit, Option<String>)>,
    /// What came of adds into projects other than the one shown, per project, until its last
    /// one is in: said together in one notice (`report_away`).
    away: Vec<Away>,
    /// The app is to quit once everything is in, and how it was asked to: the question whether to
    /// wait shows.
    pub leaving: Option<Closing>,
}

/// Adds into a project that isn't the one shown: files dropped on it in the sidebar while the
/// library stays here (Settings), or an add under way when the person switched away from it.
#[derive(Default)]
pub struct Away {
    root: PathBuf,
    added: Vec<PathBuf>,
    /// An item added, and the one it may be the same work as.
    maybe: Vec<(String, String)>,
    /// In that project already: the item's key and folder.
    there: Vec<(String, PathBuf)>,
    /// Another arXiv version of an item there: asked when the person goes to that project.
    versions: Vec<(String, Job)>,
    failed: Vec<Failure>,
}

/// A job finished: what came of it, and why its annotations couldn't follow a replaced PDF.
pub struct Done {
    job: Job,
    result: Result<Added, AddError>,
    moved: Option<String>,
}

#[derive(Default)]
struct Shared {
    jobs: VecDeque<Job>,
    /// The worker is running (it stops when the queue is empty).
    running: bool,
    results: Vec<Done>,
}

impl Queue {
    /// Inputs waiting or under way, of every project.
    pub fn left(&self) -> usize {
        self.rows.len()
    }

    /// Window `me` has inputs for `root` waiting or under way.
    pub(super) fn has(&self, root: &Path, me: Id) -> bool {
        self.rows.iter().any(|r| r.window == me && r.root == root)
    }

    /// Queue `reqs` for `project`.
    fn add(&mut self, me: Id, project: &Path, reqs: Vec<Request>, opts: &AddOptions) {
        self.add_at(self.rows.len(), me, project, reqs, opts);
    }

    /// Queue `reqs`, their rows from the one at `at` on.
    fn add_at(&mut self, at: usize, me: Id, project: &Path, reqs: Vec<Request>, opts: &AddOptions) {
        let labels: Vec<String> = reqs.iter().map(label).collect();
        let first = self.row(at, me, project, labels.clone());
        let jobs = (first..).zip(reqs.into_iter().zip(labels)).map(|(id, (req, label))| Job { id, label, req, opts: opts.clone(), root: project.to_path_buf(), window: me }).collect();
        self.push(jobs);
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
    fn sort(&mut self, me: Id, project: &Path, files: Vec<PathBuf>, collection: String) {
        let first = self.row(self.rows.len(), me, project, files.iter().map(|f| name_of(f)).collect());
        let todo = files.clone();
        let job = jobs::Job::spawn("library-sort", move || sort(todo));
        self.sorting.push_back(Sorting { job, rows: (first..self.next).collect(), files, root: project.to_path_buf(), collection, window: me });
    }

    /// Dropped files a thread has looked at: what they are queued in place of their rows, and
    /// what isn't to be added given back for the window they were dropped in.
    fn take_sorted(&mut self) -> Vec<(Id, Left)> {
        let mut out = Vec::new();
        while let Some(r) = self.sorting.front().and_then(|s| s.job.poll())
            && let Some(s) = self.sorting.pop_front()
        {
            let r = r.unwrap_or_else(|e| Sorted { reqs: Vec::new(), unsure: Vec::new(), unread: s.files.into_iter().map(|f| (f, super::why::why(&e))).collect() });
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
    fn wait_for_trash(&mut self, dir: PathBuf, job: Job) {
        self.after_trash.push((dir, job));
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
    fn finished(&mut self, id: u64) {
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
    fn cancel(&mut self, root: &Path) {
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
    pub(super) fn hand_over(&mut self, from: Id, to: Id) {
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

impl State {
    /// The shown project's rows "recognising…" and how far they are, when they changed.
    pub(super) fn take_rows(&mut self) -> bool {
        let q = self.back.ingest.borrow();
        let at = self.current.clone().map(|root| (root, q.rev));
        if self.ingest.at == at {
            return false;
        }
        let root = at.as_ref().map(|(root, _)| root.as_path());
        self.ingest.rows = q.rows.iter().filter(|r| Some(r.root.as_path()) == root).cloned().collect();
        self.ingest.progress = root.and_then(|root| q.batches.get(root)).filter(|(total, _)| *total > 1).map(|(total, done)| (done + 1, *total));
        self.ingest.at = at;
        true
    }
}

/// The project shown, when it's read.
fn shown_root(s: &App) -> Option<PathBuf> {
    s.library.data.as_ref().filter(|_| !s.library.stale()).map(|d| d.lib.project.root.clone())
}

/// Queue `reqs` for the shown project.
fn enqueue(s: &mut App, reqs: Vec<Request>, opts: AddOptions) {
    let Some(project) = shown_root(s) else { return };
    enqueue_to(s, project, reqs, opts);
}

/// Queue `reqs` for the project at `project`.
fn enqueue_to(s: &mut App, project: PathBuf, reqs: Vec<Request>, opts: AddOptions) {
    queue(s, &project, |q, me| q.add(me, &project, reqs, &opts));
}

/// `add` to the queue, something for the project at `project`. Into the current one (the one shown, or being
/// switched to) each shows as a row "recognising…" and counts in "3 of 12"; into another the
/// add runs unseen and says what came of it when that project's last one is in (`report_away`).
fn queue(s: &mut App, project: &Path, add: impl FnOnce(&mut Queue, Id)) {
    let st = &mut s.library;
    let here = st.current.as_deref() == Some(project);
    if here && !st.back.ingest.borrow().has(project, st.me) {
        st.ingest.added.clear();
        st.ingest.failures.clear();
        st.failed = None;
    }
    add(&mut st.back.ingest.borrow_mut(), st.me);
    st.back.redraw();
    st.take_rows();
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
    open.take_if(|o| o.root != first.root);
    let project = match open.take().map_or_else(|| Open::read(&first.root), Ok) {
        Ok(o) => open.insert(o),
        Err(e) => {
            jobs.iter().for_each(|j| finish(shared, j, Err(AddError::Failed(e.clone()))));
            return;
        }
    };
    let reqs: Vec<(&Request, &AddOptions)> = jobs.iter().map(|j| (&j.req, &j.opts)).collect();
    let mut left = jobs.iter();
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
        match left.as_slice() {
            [] => {}
            [one] => finish(shared, one, Err(AddError::Failed(e))),
            rest => rest.iter().for_each(|j| add(shared, net, open, std::slice::from_ref(j))),
        }
    }
}

/// The worker has something for the windows: they are woken for the first of what waits, and take
/// the rest with it (`Back::pump_ingest`).
fn finish(shared: &Mutex<Shared>, job: &Job, result: Result<Added, AddError>) {
    // Why a replaced PDF's annotations couldn't be found again in the new one.
    let moved = result.as_ref().ok().and_then(|a| a.relocated.as_ref()?.as_ref().err()).map(ToString::to_string);
    let d = Done { job: job.clone(), result, moved };
    let mut sh = shared.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let first = sh.results.is_empty();
    sh.results.push(d);
    drop(sh);
    if first {
        super::wake();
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
            Err(e) => out.unread.push((f, super::why::why(&e))),
        }
    }
    out
}

fn name_of(file: &Path) -> String {
    file.file_name().map_or_else(|| file.display().to_string(), |n| n.to_string_lossy().into_owned())
}

/// What a row says for a request.
fn label(r: &Request) -> String {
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

/// Where dropped PDFs go when not dropped on a collection: the one picked, else the top.
fn picked_collection(s: &App) -> String {
    match &s.library.pick {
        Pick::Collection(c) => c.clone(),
        _ => String::new(),
    }
}

/// Records of a reference file that is open (`reffile`), into the collection picked.
pub(super) fn add_from_file(s: &mut App, reqs: Vec<Request>) {
    let opts = AddOptions { collection: picked_collection(s), ..AddOptions::default() };
    enqueue(s, reqs, opts);
}

/// An empty item of `kind`, into the collection picked.
pub(super) fn add_blank(s: &mut App, kind: &str) {
    let opts = AddOptions { collection: picked_collection(s), ..AddOptions::default() };
    enqueue(s, vec![ingest::blank(kind)], opts);
}

/// The welcome's paper to try the library with, the one the site's own try-out has: an item like
/// any other, from arXiv.
pub(super) fn add_sample(s: &mut App) {
    if let Ok(reqs) = ingest::classify("arXiv:1706.03762") {
        enqueue(s, reqs, AddOptions { collection: picked_collection(s), ..AddOptions::default() });
    }
}

/// Files dropped on the library, into `collection` (none: the one picked).
pub fn drop_files(s: &mut App, files: &[PathBuf], collection: Option<String>) {
    if only_annotations(s, files) {
        return;
    }
    let Some(root) = shown_root(s) else { return };
    let collection = collection.unwrap_or_else(|| picked_collection(s));
    add_files(s, files, root, collection);
}

/// Files dropped or pasted, into `collection` of the project at `root`: PDFs and reference files
/// are added, files of another kind asked about ([`Unsure`]), once a thread has seen which they
/// are.
fn add_files(s: &mut App, files: &[PathBuf], root: PathBuf, collection: String) {
    queue(s, &root, |q, me| q.sort(me, &root, files.to_vec(), collection));
}

/// Annotations are some paper's: dropped beside one, there is nothing to add them to.
fn only_annotations(s: &mut App, files: &[PathBuf]) -> bool {
    let only = super::exchange::all_xfdf(files);
    if only {
        notice::show(s, t::library_drop_annotations_where().to_string(), None);
    }
    only
}

/// What of the files this window was given isn't being added (`News::Left`).
pub(super) fn left_out(s: &mut App, l: Left) {
    let here = is_here(s, &l.root);
    let failed: Vec<Failure> = l.unread.into_iter().map(|(f, why)| Failure::file(f, why, l.collection.clone())).collect();
    if here {
        s.library.ingest.failures.extend(failed);
        say_failures(s);
    } else if !failed.is_empty() {
        away(&mut s.library.ingest, &l.root).failed.extend(failed);
    }
    if !l.unsure.is_empty() {
        ask(s, What::Files(l.unsure), l.root, l.collection);
    }
}

/// Whether what comes of adds into the project at `root` is said as it comes: it shows. Else
/// (dropped on it from another, or switched away from) it is said together once its last one is
/// in, in a notice with Show, failures in the error pill. So are those added from a reference
/// file, whose tab shows and not the project.
fn is_here(s: &App, root: &Path) -> bool {
    s.library.current.as_deref() == Some(root) && !super::reffile::shown(s)
}

/// Ask whether to add `what` all the same.
fn ask(s: &mut App, what: What, root: PathBuf, collection: String) {
    s.library.ingest.unsure.push_back(Unsure { what, collection, root });
}

/// The answer: added as items to complete by hand (`ingest::as_is`), or not.
pub fn answer_unsure(s: &mut App, add: bool) {
    let Some(u) = s.library.ingest.unsure.pop_front() else { return };
    if !add {
        return;
    }
    let reqs = match u.what {
        What::Text(text, _) => vec![Request { label: text.clone(), input: Input::Text(text), lost: Vec::new() }],
        What::Files(files) => files.iter().map(|f| ingest::as_is(&f.to_string_lossy())).collect(),
        What::Picture(png) => match picture_file(&png) {
            Ok(f) => vec![Request { label: t::library_clipboard_picture().to_string(), input: Input::File(f), lost: Vec::new() }],
            Err(e) => {
                s.library.failed = Some(Failed { title: t::library_couldnt_add_pasted().to_string(), details: Some(super::why::why_io(&std::env::temp_dir(), e)), shown: false });
                return;
            }
        },
    };
    enqueue_to(s, u.root, reqs, AddOptions { collection: u.collection, ..AddOptions::default() });
}

/// The clipboard's picture as a file for ingest to copy, named what its item's title will be, in
/// a folder of its own in the system's temporary one (which the system empties): a duplicate's
/// Add anyway and a failure's Try again read it again.
fn picture_file(png: &[u8]) -> std::io::Result<PathBuf> {
    let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let dir = std::env::temp_dir().join(format!("{}-{}-{at}", crate::brand::BUNDLE_ID, std::process::id()));
    std::fs::create_dir_all(&dir)?;
    let file = dir.join(format!("{}.png", t::library_clipboard_picture()));
    std::fs::write(&file, png)?;
    Ok(file)
}

/// The collection a file dropped on `item`'s row goes into, beside it: where it shows, which is a
/// link's collection when only a link to it is in the one picked.
pub(super) fn beside(s: &App, item: &lanti_library::Item) -> String {
    let picked = s.library.pick.parts().unwrap_or_default();
    item.place_in(&picked).unwrap_or(&item.collection).join("/")
}

/// A PDF dropped on an item: its attachment when it has none (spec 7.1); otherwise, and for
/// anything else, as if dropped beside it, in its collection.
pub fn drop_on_item(s: &mut App, files: &[PathBuf], index: usize) {
    if super::exchange::dropped(s, files, index) {
        return;
    }
    let Some(item) = s.library.data.as_ref().and_then(|d| d.lib.items.get(index)) else { return };
    let (key, collection, bare) = (item.key.clone(), beside(s, item), item.wants_pdf());
    if let [one] = files
        && bare
        && lanti_library::ingest::looks_like_pdf(one)
    {
        let req = Request { label: one.to_string_lossy().into_owned(), input: Input::Pdf(one.clone()), lost: Vec::new() };
        enqueue(s, vec![req], AddOptions { to: Some(key), ..AddOptions::default() });
        return;
    }
    drop_files(s, files, Some(collection));
}

/// Files dropped on another project's row in the sidebar (spec 10): into its top level. By
/// default the library goes to that project first and they come in there as any drop does
/// (their rows "recognising…", the questions and prompts); with Settings' choice to stay, they
/// are added there unseen and a notice says what came of them (`report_away`). The CLI's
/// `lib add <file> --project <dir>` is the same add; staying or going is the app's preference.
pub fn drop_on_project(s: &mut App, files: &[PathBuf], project: PathBuf) {
    if only_annotations(s, files) {
        return;
    }
    if super::first_run::drop_switches() {
        // Switched first: they are bound to the project they're for, so they land there however
        // long it takes to read (`Job::root`), and switching clears the old one's errors.
        super::switch(s, project.clone());
    }
    add_files(s, files, project, String::new());
}

/// Whether a drag carries something the library takes: a PDF or a `.bib` (by name; a PDF without
/// the extension is sniffed when it's dropped).
pub fn accepts(paths: &[PathBuf]) -> bool {
    paths.iter().any(|p| p.is_file())
}

/// Text pasted or typed into Add…: references (BibTeX, RIS, EndNote tagged, CSL JSON: every
/// record), else each word that's a DOI, an arXiv id or a URL. `Err` with why when there's
/// nothing to add in it.
pub fn requests_in(text: &str) -> Result<Vec<Request>, &'static str> {
    let text = text.trim();
    if text.is_empty() {
        return Err(t::library_nothing_to_add());
    }
    if let Some(read) = ingest::from_text(text, "pasted") {
        // The reader's reason is English and technical: the person gets the plain sentence, the
        // log the detail.
        return read.map_err(|e| {
            tracing::debug!("pasted references didn't read: {}", e.message);
            if text.starts_with('@') { t::library_bibtex_unreadable() } else { t::library_references_unreadable() }
        });
    }
    let out = ingest::named_in(text);
    if out.is_empty() { Err(t::library_nothing_to_add()) } else { Ok(out) }
}

/// Paste with no text field focused, while the library shows: files copied (PDFs, `.bib`), else
/// the text. What the library's own Copy or Cut put there is pasted as items instead
/// (`clip::paste`).
pub fn paste(s: &mut App, content: &rune::ClipboardContent, _tx: &mut Tx) {
    if s.settings.open || (super::can_add(s) && super::clip::paste(s, content)) {
        return;
    }
    import(s, content);
}

/// Import from clipboard: whatever the clipboard holds, by what it is: files, references, an
/// identifier, a web address. Anything else is asked about (`Unsure`), never dropped in silence.
pub fn import(s: &mut App, content: &rune::ClipboardContent) {
    if !super::can_add(s) {
        return;
    }
    let files: Vec<PathBuf> = content.files().to_vec();
    if !files.is_empty() {
        drop_files(s, &files, None);
        return;
    }
    let text = content.text();
    match requests_in(text) {
        Ok(reqs) => enqueue(s, reqs, AddOptions { collection: picked_collection(s), ..AddOptions::default() }),
        Err(why) => {
            let Some(root) = shown_root(s) else { return };
            let collection = picked_collection(s);
            match content.image() {
                _ if !text.trim().is_empty() => ask(s, What::Text(text.trim().to_string(), why), root, collection),
                Some(picture) => ask(s, What::Picture(Arc::from(picture.png())), root, collection),
                None => s.library.failed = Some(Failed { title: t::library_couldnt_add_pasted().to_string(), details: Some(why.to_string()), shown: true }),
            }
        }
    }
}

/// Add…'s field: Return adds what's in it (the field closes), or says under it why it can't.
pub fn submit_field(s: &mut App, tx: &mut Tx) {
    let Some((edit, _)) = &s.library.ingest.field else { return };
    match requests_in(&edit.text) {
        Ok(reqs) => {
            s.library.ingest.field = None;
            enqueue(s, reqs, AddOptions { collection: picked_collection(s), ..AddOptions::default() });
            tx.focus(super::TABLE, false);
        }
        Err(why) => {
            if let Some((_, err)) = &mut s.library.ingest.field {
                *err = Some(why.to_string());
            }
        }
    }
}

pub fn open_field(s: &mut App, tx: &mut Tx) {
    if s.library.ingest.field.is_none() {
        s.library.ingest.field = Some((TextEdit::new(""), None));
    }
    tx.focus_when_shown(FIELD, false);
}

/// Things that couldn't be added, in one error pill; into the project named `to`, when it isn't
/// the one that shows.
fn couldnt_add(failures: &[Failure], to: Option<&str>) -> Option<Failed> {
    let first = failures.first()?;
    let n = failures.len() as u64;
    let title = match to {
        None if n == 1 => t::library_couldnt_add(&first.label),
        None => t::library_couldnt_add_n(n),
        Some(name) if n == 1 => t::library_couldnt_add_to(&first.label, name),
        Some(name) => t::library_couldnt_add_n_to(n, name),
    };
    let why = failures.iter().map(|f| format!("{}: {}", f.label, f.why)).collect::<Vec<_>>().join("\n");
    Some(Failed { title, details: Some(why), shown: false })
}

/// Stop: what hasn't started is dropped; the one under way finishes. Only the current project's:
/// adds into another one (dropped on it in the sidebar) carry on.
pub fn cancel(s: &mut App) {
    let st = &mut s.library;
    if let Some(root) = &st.current {
        st.back.ingest.borrow_mut().cancel(root);
    }
    st.back.redraw();
    st.take_rows();
}

/// The window goes to another project: the questions and failures of the one it leaves go with it.
/// What's still coming in goes on into its own project, and what came of the batch is said once
/// the last one is in (`settle`).
pub fn switched(s: &mut App) {
    let st = &mut s.library;
    let a = &mut st.ingest;
    let (added, failed) = (std::mem::take(&mut a.added), std::mem::take(&mut a.failures));
    let questions = std::mem::take(&mut a.questions);
    a.unsure.retain(|u| Some(&u.root) != st.current.as_ref());
    if !failed.is_empty() {
        st.failed = None;
    }
    if let Some(root) = st.current.as_ref().filter(|root| st.back.ingest.borrow().has(root, st.me)) {
        let away = away(&mut st.ingest, root);
        away.added.extend(added);
        away.failed.extend(failed);
        away.versions.extend(questions.into_iter().map(|q| (q.key, q.job)));
    }
}

/// The window came to a project it was still adding to: what came of the batch so far is this
/// project's again. What it asks or says of the rest is said once the last one is in.
pub fn arrived(s: &mut App) {
    let st = &mut s.library;
    let Some(root) = st.current.clone().filter(|root| st.back.ingest.borrow().has(root, st.me)) else { return };
    let Some(a) = st.ingest.away.iter_mut().find(|a| a.root == root) else { return };
    let (added, failed) = (std::mem::take(&mut a.added), std::mem::take(&mut a.failed));
    st.ingest.added = added;
    st.ingest.failures = failed;
    say_failures(s);
}

/// The app is about to quit (`how`) and things are still being added: true when it waits, and
/// this window asks whether to. It quits by itself once the last one is in (`leave`).
pub fn holds_quit(s: &mut App, how: Closing) -> bool {
    let q = s.library.back.ingest.borrow();
    let go = (q.rows.is_empty() && s.library.back.left_to_import() == 0) || q.quit_now == Some(s.shared.quits.get());
    drop(q);
    s.library.ingest.leaving = (!go).then_some(how);
    !go
}

/// Items still coming in: papers being added, and an import's.
pub(super) fn left(back: &Back) -> usize {
    back.ingest.borrow().left() + back.left_to_import()
}

/// The question's answer: quit at once, without what's left.
pub fn quit_now(s: &mut App, tx: &mut Tx) {
    let Some(how) = s.library.ingest.leaving.take() else { return };
    s.library.back.ingest.borrow_mut().quit_now = Some(s.shared.quits.get());
    crate::edit::go_on(s, how, tx);
}

/// The question's other answer: don't quit after all.
pub fn stay(s: &mut App) {
    if s.library.ingest.leaving.take() == Some(Closing::Quit) {
        crate::edit::call_off_quit(s);
    }
}

/// Everything is in: the quit that waited for it goes on.
pub(super) fn leave(s: &mut App, tx: &mut Tx) -> bool {
    if s.library.ingest.leaving.is_none() || left(&s.library.back) > 0 {
        return false;
    }
    let Some(how) = s.library.ingest.leaving.take() else { return false };
    crate::edit::go_on(s, how, tx);
    true
}

/// Add anyway (a duplicate's notice): the same input again, forced, in the project it was for.
pub fn again(s: &mut App, mut job: Job, _tx: &mut Tx) {
    if shown_root(s).as_ref() != Some(&job.root) {
        return;
    }
    job.opts.force = true;
    let req = job.req.clone();
    enqueue(s, vec![req], job.opts);
}

/// The same input again, now that the paper it was is gone (`News::Again`).
pub(super) fn after_trash(s: &mut App, job: Job) {
    enqueue_to(s, job.root, vec![job.req], job.opts);
}

/// The other-version question's answer: replace, keep both (`None`: cancel).
pub fn answer(s: &mut App, how: Option<NewVersion>) {
    let Some(q) = s.library.ingest.questions.pop_front() else { return };
    if shown_root(s).as_ref() != Some(&q.job.root) {
        return;
    }
    if let Some(how) = how {
        let mut opts = q.job.opts.clone();
        opts.new_version = Some(how);
        enqueue(s, vec![q.job.req], opts);
    }
}

/// Try again (the error pill): the inputs that failed, once more.
pub fn retry(s: &mut App, _tx: &mut Tx) {
    let failed = std::mem::take(&mut s.library.ingest.failures);
    s.library.failed = None;
    let Some(root) = shown_root(s) else { return };
    let mut files: BTreeMap<String, Vec<PathBuf>> = BTreeMap::new();
    for f in failed {
        match f.tried {
            Tried::Job(job) if job.root == root => enqueue(s, vec![job.req], job.opts),
            Tried::Job(_) => {}
            Tried::File(path, collection) => files.entry(collection).or_default().push(path),
        }
    }
    for (collection, files) in files {
        add_files(s, &files, root.clone(), collection);
    }
}

impl Back {
    /// What the worker finished: rows replaced by items, and what came of each on its way to the
    /// window that added it. How long until the next are taken in, when some wait.
    pub(super) fn pump_ingest(&self) -> Option<Duration> {
        let sorted = self.ingest.borrow_mut().take_sorted();
        if !sorted.is_empty() {
            self.redraw();
        }
        for (window, left) in sorted {
            self.tell(window, News::Left(Box::new(left)));
        }
        let results = {
            let mut q = self.ingest.borrow_mut();
            let mut sh = q.shared.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            if sh.results.is_empty() {
                return None;
            }
            // The last of them are taken in at once.
            if let Some(due) = q.taken.and_then(|at| TAKEN_IN.checked_sub(at.elapsed())).filter(|d| !d.is_zero() && sh.results.len() < q.rows.len()) {
                return Some(due);
            }
            let results = std::mem::take(&mut sh.results);
            drop(sh);
            q.taken = Some(rune::time::Instant::now());
            results
        };
        // Items added, put into their tables together after the loop: one collection tree for
        // what came in this frame, not one each. A new item comes as ingest wrote it.
        let mut fresh: BTreeMap<PathBuf, Vec<(PathBuf, Option<lanti_library::Item>)>> = BTreeMap::new();
        let mut done: Vec<Done> = Vec::new();
        for mut d in results {
            if let Ok(a) = &mut d.result {
                // The BibTeX as fetched, for the update check to come (spec 7.3, 8), in its project.
                if let Some(bib) = &a.fetched {
                    super::remember::fetched(self, &d.job.root, &a.key, bib);
                }
                fresh.entry(d.job.root.clone()).or_default().push((a.dir.clone(), a.item.take()));
            }
            self.ingest.borrow_mut().finished(d.job.id);
            done.push(d);
        }
        for (root, items) in fresh {
            self.put(&root, items);
        }
        for d in done {
            self.tell(d.job.window, News::Added(Box::new(d)));
        }
        self.redraw();
        None
    }

    /// The items in `dirs` have gone to the trash, or couldn't: what was added again meanwhile is
    /// now.
    pub(super) fn after_trash(&self, dirs: &[PathBuf]) {
        let jobs: Vec<Job> = self.ingest.borrow_mut().after_trash.extract_if(.., |(dir, _)| dirs.contains(dir)).map(|(_, j)| j).collect();
        for j in jobs {
            self.tell(j.window, News::Again(Box::new(j)));
        }
    }

    /// Items added, into the table of their project where it shows: a new one's row made from the
    /// item as ingest wrote it (`Added::item`), without reading its folder again on this thread;
    /// the rest (a PDF put into an item) read from their folders. In the order they came.
    fn put(&self, root: &Path, fresh: Vec<(PathBuf, Option<lanti_library::Item>)>) {
        let Some(d) = self.data(root) else {
            // Being read for the first time: these again when it lands, as it may have passed
            // their folders already.
            self.apply(root, fresh.into_iter().map(|(dir, _)| (dir, None)).collect());
            return;
        };
        let unread: Vec<PathBuf> = fresh.iter().filter(|(_, it)| it.is_none()).map(|(dir, _)| dir.clone()).collect();
        let mut read = if unread.is_empty() { Vec::new() } else { lanti_library::index::read_items(&d.lib.project, &unread) }.into_iter();
        // Let go of before the change, which is made in place then.
        drop(d);
        let items: Vec<lanti_library::index::ReadItem> = fresh
            .into_iter()
            .filter_map(|(dir, it)| match it {
                Some(it) => {
                    let row = lanti_library::listing::listing(&it);
                    Some((dir, Some((it, row))))
                }
                None => read.next(),
            })
            .collect();
        self.apply(root, items);
    }
}

/// What came of an input this window added (`News::Added`), said or asked here.
pub(super) fn landed(s: &mut App, d: Done, tx: &mut Tx) {
    let Done { job, result, moved } = d;
    // The same paper as one deleted here, still within its Undo or on its way: it is wanted.
    let result = match result {
        Err(AddError::Duplicate { dir, .. } | AddError::OtherVersion { dir, .. }) if super::trash::take_back(s, &dir) == super::trash::Was::Going => {
            s.library.back.ingest.borrow_mut().wait_for_trash(dir, job);
            return;
        }
        // Gone since the worker saw it there: the trash was that much faster.
        Err(AddError::Duplicate { dir, .. } | AddError::OtherVersion { dir, .. }) if !dir.is_dir() => return after_trash(s, job),
        r => r,
    };
    let current = s.library.current.clone();
    // The current project may still be being read (switched to by a drop on it): what is to be
    // selected in it is once it's in.
    let ready = shown_root(s).is_some() && shown_root(s) == current;
    // The annotations couldn't follow the replaced PDF: said, whichever project shows.
    if let (Some(why), Ok(a)) = (&moved, &result) {
        tracing::warn!("couldn't place {}'s annotations on the new PDF: {why}", a.key);
        s.library.failed = Some(Failed { title: t::library_couldnt_relocate(&a.key), details: Some(why.clone()), shown: false });
    }
    if !is_here(s, &job.root) {
        let a = away(&mut s.library.ingest, &job.root);
        match result {
            Ok(added) => {
                if let Some(other) = added.possible_duplicates.first() {
                    a.maybe.push((added.key.clone(), other.clone()));
                }
                a.added.push(added.dir);
            }
            Err(AddError::Duplicate { key, dir, .. }) => a.there.push((key, dir)),
            Err(AddError::OtherVersion { key, .. }) => a.versions.push((key, job)),
            Err(AddError::Failed(e)) => {
                tracing::warn!("couldn't add {} to {}: {e}", job.label, job.root.display());
                a.failed.push(Failure { label: job.label.clone(), why: super::why::why(&e), tried: Tried::Job(Box::new(job)) });
            }
        }
        return;
    }
    match result {
        Ok(a) => {
            s.library.ingest.added.push(a.dir.clone());
            if matches!(job.req.input, Input::Pdf(_)) {
                super::exchange::added(s, &a.dir);
            }
            if ingest::is_blank(&job.req) {
                s.library.blank.added(a.dir.clone());
            }
            if let Some(other) = a.possible_duplicates.first() {
                notice::show(s, t::library_possible_duplicate(&a.key, other), None);
            }
        }
        Err(AddError::Duplicate { key, dir, .. }) => {
            reveal_when_read(s, &job.root, &dir, ready, tx);
            notice::show(s, t::library_duplicate(&key), Some(notice::Action::AddAnyway(Box::new(job))));
        }
        Err(AddError::OtherVersion { key, dir, have, new }) => {
            reveal_when_read(s, &job.root, &dir, ready, tx);
            s.library.ingest.questions.push_back(Question { job, key, have, new });
        }
        // A web page, not a PDF: it may still be worth an item with its address.
        Err(AddError::Failed(e)) if e.code == "not_a_pdf" && matches!(job.req.input, Input::PdfUrl(_)) => {
            let Input::PdfUrl(url) = job.req.input else { return };
            ask(s, What::Text(url, t::library_unsure_not_pdf()), job.root, job.opts.collection);
        }
        Err(AddError::Failed(e)) => {
            tracing::warn!("couldn't add {}: {e}", job.label);
            s.library.ingest.failures.push(Failure { label: job.label.clone(), why: super::why::why(&e), tried: Tried::Job(Box::new(job)) });
            say_failures(s);
        }
    }
}

/// This batch's failures so far, in one error pill.
fn say_failures(s: &mut App) {
    if let Some(f) = couldnt_add(&s.library.ingest.failures, None) {
        s.library.failed = Some(f);
    }
}

/// After what came in this frame ([`landed`]): a batch that is done says the rest. The one item
/// it added, selected; adds into another project, in one notice.
pub(super) fn settle(s: &mut App, tx: &mut Tx) {
    let me = s.library.me;
    let current = s.library.current.clone();
    let over: Vec<PathBuf> = {
        let q = s.library.back.ingest.borrow();
        s.library.ingest.away.iter().filter(|a| !q.has(&a.root, me)).map(|a| a.root.clone()).collect()
    };
    for root in over {
        report_away(s, &root);
    }
    let Some(root) = current else { return };
    if s.library.back.ingest.borrow().has(&root, me) {
        return;
    }
    // Taken, not looked at: this runs after every news there is, and a batch is over once. Left
    // there, whatever landed later (a Delete, a paste) selected its one item again.
    if let [one] = std::mem::take(&mut s.library.ingest.added).as_slice() {
        let ready = shown_root(s).as_ref() == Some(&root);
        reveal_when_read(s, &root, one, ready, tx);
    }
    super::blank::begin(s, tx);
}

/// The tally of adds into another project at `root`, started when there's none.
fn away<'a>(q: &'a mut Adds, root: &Path) -> &'a mut Away {
    let at = match q.away.iter().position(|a| a.root == root) {
        Some(i) => i,
        None => {
            q.away.push(Away { root: root.to_path_buf(), ..Away::default() });
            q.away.len() - 1
        }
    };
    &mut q.away[at]
}

/// The last add into another project is in: one notice says what came of them all, with Show
/// (to that project, the item selected, a version question asked there); failures go in the
/// error pill with their reasons under Details, which stays until closed. Nothing is dropped.
fn report_away(s: &mut App, root: &Path) {
    let q = &mut s.library.ingest;
    let Some(at) = q.away.iter().position(|a| a.root == root) else { return };
    let a = q.away.remove(at);
    let name = s.library.back.name_of(root);
    if let Some(f) = couldnt_add(&a.failed, Some(&name)) {
        s.library.failed = Some(f);
    }
    let mut words: Vec<String> = Vec::new();
    if !a.added.is_empty() {
        words.push(t::library_added_to(a.added.len() as u64, &name));
    }
    words.extend(a.maybe.iter().map(|(key, other)| t::library_may_be_same(key, other)));
    if !a.there.is_empty() {
        // Half of a long file may be there: a few by their keys, and how many more.
        let keys: Vec<String> = a.there.iter().map(|(key, _)| key.clone()).collect();
        words.push(t::library_already_in(&name, notice::some_of(&keys)));
    }
    words.extend(a.versions.iter().map(|(key, _)| t::library_other_version_in(key, &name)));
    if words.is_empty() {
        return;
    }
    // What Show selects there: the one item added, else the first one that was there already.
    let reveal = match a.added.as_slice() {
        [one] => Some(one.clone()),
        _ => a.there.first().map(|(_, dir)| dir.clone()),
    };
    let show = ShowIn { root: a.root, reveal, again: a.versions.into_iter().map(|(_, j)| j).collect() };
    notice::show(s, words.join(" "), Some(notice::Action::Show(Box::new(show))));
}

/// A notice's Show: the project some adds went into, what to select there, and the adds that
/// found another version of an item there, to be asked about there.
pub struct ShowIn {
    root: PathBuf,
    reveal: Option<PathBuf>,
    again: Vec<Job>,
}

/// Show (a notice about adds into another project): to it, the item selected once it's read, and
/// each other-version question asked there by adding it again.
pub fn show_in(s: &mut App, show: ShowIn) {
    super::switch(s, show.root.clone());
    if let Some(dir) = show.reveal {
        s.library.reveal_after = Some((show.root.clone(), dir));
    }
    for job in show.again {
        enqueue_to(s, show.root.clone(), vec![job.req], job.opts);
    }
}

/// Select the item in `dir` of the project at `root` now, or once that project is read.
fn reveal_when_read(s: &mut App, root: &Path, dir: &Path, ready: bool, tx: &mut Tx) {
    if ready {
        reveal(s, dir, tx);
    } else {
        s.library.reveal_after = Some((root.to_path_buf(), dir.to_path_buf()));
    }
}

/// Select the item in `dir` of the current project, at `root`: now, or when the project is read
/// next if it isn't there yet (just written, or the project just opened).
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn show_item(s: &mut App, root: &Path, dir: &Path, tx: &mut Tx) {
    let there = shown_root(s).as_deref() == Some(root) && s.library.data.as_ref().is_some_and(|d| d.lib.items.iter().any(|i| i.dir == dir));
    reveal_when_read(s, root, dir, there, tx);
}

/// The project just read: the item waiting to be selected in it, if any.
pub fn reveal_waiting(s: &mut App, tx: &mut Tx) {
    let Some((root, dir)) = s.library.reveal_after.take() else { return };
    if shown_root(s).as_ref() == Some(&root) {
        reveal(s, &dir, tx);
    } else if s.library.current.as_ref() == Some(&root) {
        // Not this one yet (a rescan of the one before landed): kept for when it lands.
        s.library.reveal_after = Some((root, dir));
    }
}

/// Select the item in `dir` and scroll it into view.
pub(super) fn reveal(s: &mut App, dir: &Path, tx: &mut Tx) {
    if let Some(id) = pick_out(s, dir) {
        s.library.table.reveal(id, tx);
    }
}

/// Select the item in `dir`: its row's id.
pub(super) fn pick_out(s: &mut App, dir: &Path) -> Option<String> {
    let st = &mut s.library;
    let d = st.data.as_ref()?;
    let i = d.lib.items.iter().position(|it| it.dir == dir)?;
    let id = d.ids[i].clone();
    // A filter that hides it would leave the selection out of view: the whole library instead.
    if !st.visible.contains(&i) {
        st.pick = Pick::All;
        st.search = TextEdit::new("");
        st.ranges.clear();
        st.refilter();
    }
    st.table.reset_selection();
    st.table.select(id.clone());
    super::selected(s);
    Some(id)
}

/// The failures' Try again, for the error pill (when the last failure is the ingest's).
pub fn can_retry(s: &App) -> bool {
    !s.library.ingest.failures.is_empty()
}
