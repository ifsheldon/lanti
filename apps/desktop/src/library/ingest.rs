//! Papers coming in from the window (spec 7.1): PDFs dropped on the library (into the collection
//! under the pointer, else the one picked, else the top), a PDF dropped on an item that has none
//! (its attachment), a `.bib` dropped, and what's pasted (a DOI, an arXiv id, a URL of either or
//! of a PDF, BibTeX), from the keyboard or the toolbar's Add… field.
//!
//! Each thing shows at once as a row "recognising…" at the top of the table, nothing on disk yet.
//! The work is the library's (`reader_library::ingest`, as `lib add` does it), on one thread of
//! its own, one input at a time in the order given: the recogniser's spacing is inside the
//! library. When an input is done its row goes and the item's comes (read from its folder, as
//! the watcher would), selected if it was the only one. Cancel drops what hasn't started; the
//! one under way finishes.
//!
//! What came of each: added (its row); added but left to be completed (the row's mark); there
//! already (the existing item selected, a notice with Add anyway); the same arXiv paper in
//! another version (a question: only the person can choose, DESIGN.md: errors); possibly the
//! same paper as another (a notice naming it); failed (an error pill with Try again).

use super::{Failed, Pick, notice, platform};
use crate::app::App;
use reader_i18n::t;
use reader_library::ingest::{self, AddError, AddOptions, Added, Ingest, Input, NewVersion, Request, Services};
use reader_library::net::{NetError, Recognized, Recognizer, RecognizerInput};
use reader_library::{Project, scan};
use rune::{TextEdit, Tx};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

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
    /// Send its PDF to the recogniser (Settings' switch, spec 10.1).
    recognize: bool,
    /// The project it goes into: the one shown when it was asked for, even if the person has
    /// switched since.
    root: PathBuf,
}

/// A row "recognising…": an input waiting or under way.
pub struct Row {
    pub id: u64,
    pub label: String,
}

/// The same arXiv paper in another version: replace the item's PDF, keep both, or neither.
pub struct Question {
    job: Job,
    pub key: String,
    pub have: u32,
    pub new: u32,
}

#[derive(Default)]
pub struct Queue {
    /// Inputs waiting or under way, in order.
    pub rows: Vec<Row>,
    shared: Arc<Mutex<Shared>>,
    next: u64,
    /// This batch: how many came in, how many are done.
    total: usize,
    done: usize,
    /// The items this batch added.
    added: Vec<PathBuf>,
    /// This batch's inputs that failed, and why: the error pill, and Try again.
    failures: Vec<(Job, String)>,
    /// Questions waiting for an answer, the first one asked.
    pub questions: VecDeque<Question>,
    /// The toolbar's Add… field while it's open, and why what was typed couldn't be added.
    pub field: Option<(TextEdit, Option<String>)>,
}

/// A job finished: what came of it, and why its annotations couldn't follow a replaced PDF.
type Done = (Job, Result<Added, AddError>, Option<String>);

#[derive(Default)]
struct Shared {
    jobs: VecDeque<Job>,
    /// The worker is running (it stops when the queue is empty).
    running: bool,
    results: Vec<Done>,
}

impl Queue {
    /// Adding is under way: how many of how many (for "3 of 12").
    pub fn progress(&self) -> Option<(usize, usize)> {
        (!self.rows.is_empty() && self.total > 1).then_some((self.done + 1, self.total))
    }

    pub fn busy(&self) -> bool {
        !self.rows.is_empty()
    }
}

/// The recogniser while Settings' switch is off: it finds nothing, without being asked, so a PDF
/// becomes an item left to be completed (spec 10.1); DOIs and arXiv ids still resolve.
pub(super) struct Off;

impl Recognizer for Off {
    fn recognize(&self, _: &RecognizerInput) -> Result<Option<Recognized>, NetError> {
        Ok(None)
    }
}

/// The project shown, when it's read.
fn shown_root(s: &App) -> Option<PathBuf> {
    s.library.data.as_ref().filter(|_| !s.library.stale()).map(|d| d.lib.project.root.clone())
}

/// Queue `reqs` for the shown project.
fn enqueue(s: &mut App, reqs: Vec<Request>, opts: AddOptions) {
    let Some(project) = shown_root(s) else { return };
    let recognize = super::first_run::recognize();
    let q = &mut s.library.ingest;
    if q.rows.is_empty() {
        q.total = 0;
        q.done = 0;
        q.added.clear();
        q.failures.clear();
        s.library.failed = None;
    }
    let q = &mut s.library.ingest;
    let mut jobs = Vec::new();
    for req in reqs {
        q.next += 1;
        let label = label(&req);
        q.rows.push(Row { id: q.next, label: label.clone() });
        jobs.push(Job { id: q.next, label, req, opts: opts.clone(), recognize, root: project.clone() });
    }
    q.total += jobs.len();
    push(q, jobs);
}

/// Hand `jobs` to the worker, starting it if it's stopped.
fn push(q: &mut Queue, jobs: Vec<Job>) {
    let mut sh = q.shared.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    sh.jobs.extend(jobs);
    if sh.running {
        return;
    }
    sh.running = true;
    drop(sh);
    let shared = Arc::clone(&q.shared);
    // No thread: every job waiting fails as it would adding, each row saying why.
    if let Err(e) = crate::background::spawn("library-ingest", move || work(shared)) {
        let mut sh = q.shared.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        sh.running = false;
        let failed: Vec<Done> = sh.jobs.drain(..).map(|job| (job, Err(AddError::Failed(reader_library::Error::new("io", e.to_string()))), None)).collect();
        sh.results.extend(failed);
    }
}

/// The worker: one input at a time until the queue is empty. Each job's project is read once
/// while the jobs keep to it, and each add sees the items the ones before it made (`Ingest`
/// keeps them).
fn work(shared: Arc<Mutex<Shared>>) {
    let net = platform::net();
    let off = Off;
    let mut lib: Option<(PathBuf, reader_library::Library)> = None;
    loop {
        let job = {
            let mut sh = shared.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            let Some(j) = sh.jobs.pop_front() else {
                sh.running = false;
                return;
            };
            drop(sh);
            j
        };
        let project = job.root.clone();
        if lib.as_ref().is_none_or(|(p, _)| *p != project) {
            lib = match Project::open(&project, crate::brand::PROJECT_FILE) {
                Ok(p) => Some((project.clone(), scan::scan(&p))),
                Err(e) => {
                    let mut sh = shared.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                    sh.results.push((job, Err(AddError::Failed(e)), None));
                    drop(sh);
                    super::wake();
                    continue;
                }
            };
        }
        let Some((_, l)) = lib.as_mut() else { continue };
        let recognizer: &dyn Recognizer = if job.recognize { net.recognizer.as_ref() } else { &off };
        let mut ing = Ingest::new(l, Services { recognizer, resolver: net.resolver.as_ref(), downloader: net.downloader.as_ref(), pdf: platform::pdf() });
        let r = ing.add(&job.req, &job.opts);
        // A replaced PDF may set the text elsewhere: the annotations follow it (spec 5), as
        // `lib add --new-version replace` does.
        let mut moved = None;
        if let Ok(a) = &r
            && a.action == ingest::Action::Replaced
        {
            moved = platform::relocate(&a.dir).err();
        }
        shared.lock().unwrap_or_else(std::sync::PoisonError::into_inner).results.push((job, r, moved));
        super::wake();
    }
}

/// What a row says for a request.
fn label(r: &Request) -> String {
    match &r.input {
        Input::Pdf(p) => p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| r.label.clone()),
        Input::Bib(e) => e.title().filter(|t| !t.is_empty()).unwrap_or_else(|| e.key.clone()),
        Input::Id(id) => id.value().to_string(),
        Input::PdfUrl(u) => u.clone(),
    }
}

/// Where dropped PDFs go when not dropped on a collection: the one picked, else the top.
fn picked_collection(s: &App) -> String {
    match &s.library.pick {
        Pick::Collection(c) => c.clone(),
        _ => String::new(),
    }
}

/// Files dropped on the library: PDFs and `.bib` files, into `collection` (none: the one picked).
pub fn drop_files(s: &mut App, files: &[PathBuf], collection: Option<String>) {
    let collection = collection.unwrap_or_else(|| picked_collection(s));
    let mut reqs = Vec::new();
    let mut unread = Vec::new();
    for f in files {
        match ingest::classify(&f.to_string_lossy()) {
            Ok(rs) => reqs.extend(rs),
            Err(e) => unread.push((f.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), e.message)),
        }
    }
    report_unread(s, unread);
    if !reqs.is_empty() {
        enqueue(s, reqs, AddOptions { collection, ..AddOptions::default() });
    }
}

/// A PDF dropped on an item: its attachment when it has none (spec 7.1); otherwise, and for
/// anything else, as if dropped beside it, in its collection.
pub fn drop_on_item(s: &mut App, files: &[PathBuf], index: usize) {
    let Some(item) = s.library.data.as_ref().and_then(|d| d.lib.items.get(index)) else { return };
    let (key, collection, bare) = (item.key.clone(), item.collection_path(), item.attachments().is_empty());
    if let [one] = files
        && bare
        && reader_library::ingest::looks_like_pdf(one)
    {
        let req = Request { label: one.to_string_lossy().into_owned(), input: Input::Pdf(one.clone()) };
        enqueue(s, vec![req], AddOptions { to: Some(key), ..AddOptions::default() });
        return;
    }
    drop_files(s, files, Some(collection));
}

/// Whether a drag carries something the library takes: a PDF or a `.bib` (by name; a PDF without
/// the extension is sniffed when it's dropped).
pub fn accepts(paths: &[PathBuf]) -> bool {
    paths.iter().any(|p| p.is_file())
}

/// Text pasted or typed into Add…: BibTeX (every entry), else each word that's a DOI, an arXiv
/// id or a URL. `Err` with why when there's nothing to add in it.
pub fn requests_in(text: &str) -> Result<Vec<Request>, String> {
    let text = text.trim();
    if text.is_empty() {
        return Err(t::library_nothing_to_add().to_string());
    }
    if text.starts_with('@') && text.contains('{') {
        // The parser's reason is English and technical: the person gets the plain sentence, the
        // log the detail.
        return ingest::from_bib_text(text, "BibTeX").map_err(|e| {
            tracing::debug!("pasted BibTeX didn't read: {}", e.message);
            t::library_bibtex_unreadable().to_string()
        });
    }
    let mut out = Vec::new();
    for w in text.split_whitespace() {
        // A word that names a file on this computer isn't what pasting a reference means.
        if Path::new(w).is_absolute() {
            continue;
        }
        if let Ok(rs) = ingest::classify(w) {
            out.extend(rs);
        }
    }
    if out.is_empty() { Err(t::library_nothing_to_add().to_string()) } else { Ok(out) }
}

/// Paste with no text field focused, while the library shows: files copied (PDFs, `.bib`), else
/// the text. What can't be added says so in an error pill.
pub fn paste(s: &mut App, content: &rune::ClipboardContent, _tx: &mut Tx) {
    if !super::can_add(s) || s.settings.open {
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
        Err(why) => s.library.failed = Some(Failed { title: t::library_couldnt_add_pasted().to_string(), details: Some(why), shown: true }),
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
                *err = Some(why);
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

/// Files that aren't anything ingest takes, said once in the error pill.
fn report_unread(s: &mut App, unread: Vec<(String, String)>) {
    if let Some((name, _)) = unread.first() {
        let title = if unread.len() == 1 { t::library_couldnt_add(name) } else { t::library_couldnt_add_n(unread.len() as u64) };
        let why = unread.iter().map(|(n, e)| format!("{n}: {e}")).collect::<Vec<_>>().join("\n");
        s.library.failed = Some(Failed { title, details: Some(why), shown: false });
    }
}

/// Cancel: what hasn't started is dropped; the one under way finishes.
pub fn cancel(s: &mut App) {
    let q = &mut s.library.ingest;
    let dropped: Vec<u64> = {
        let mut sh = q.shared.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        sh.jobs.drain(..).map(|j| j.id).collect()
    };
    q.rows.retain(|r| !dropped.contains(&r.id));
    q.total -= dropped.len().min(q.total);
}

/// The project changed (after `cancel`): its rows, questions and failures go with it. An input
/// under way still finishes into its own project (`poll`).
pub fn switched(s: &mut App) {
    let q = &mut s.library.ingest;
    q.rows.clear();
    q.questions.clear();
    q.total = 0;
    q.done = 0;
    q.added.clear();
    if !std::mem::take(&mut q.failures).is_empty() {
        s.library.failed = None;
    }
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
    let root = shown_root(s);
    for (job, _) in failed.into_iter().filter(|(j, _)| Some(&j.root) == root.as_ref()) {
        enqueue(s, vec![job.req], job.opts);
    }
}

/// What the worker finished: rows replaced by items, and what came of each said.
pub fn poll(s: &mut App, tx: &mut Tx) -> bool {
    let results = std::mem::take(&mut s.library.ingest.shared.lock().unwrap_or_else(std::sync::PoisonError::into_inner).results);
    if results.is_empty() {
        return false;
    }
    let shown = shown_root(s);
    // Items added, read into the table together after the loop: one sort and one collection
    // tree for what came in this frame, not one each.
    let mut fresh: Vec<PathBuf> = Vec::new();
    for (job, r, moved) in results {
        // The annotations couldn't follow the replaced PDF: said, whichever project shows.
        if let (Some(why), Ok(a)) = (&moved, &r) {
            tracing::warn!("couldn't place {}'s annotations on the new PDF: {why}", a.key);
            s.library.failed = Some(Failed { title: t::library_couldnt_relocate(&a.key), details: Some(why.clone()), shown: false });
        }
        // The BibTeX as fetched, for the update check to come (spec 7.3, 8), in its project.
        if let Ok(a) = &r
            && let Some(bib) = &a.fetched
        {
            super::remember::fetched(s, &job.root, &a.key, bib);
        }
        // A project switched away from: what came of it isn't this one's to show.
        if shown.as_ref() != Some(&job.root) {
            if let Err(AddError::Failed(e)) = &r {
                tracing::warn!("couldn't add {} to {}: {e}", job.label, job.root.display());
                s.library.failed = Some(Failed { title: t::library_couldnt_add(&job.label), details: Some(e.message.clone()), shown: false });
            }
            continue;
        }
        let q = &mut s.library.ingest;
        q.rows.retain(|row| row.id != job.id);
        q.done += 1;
        match r {
            Ok(a) => {
                fresh.push(a.dir.clone());
                s.library.ingest.added.push(a.dir.clone());
                if let Some(other) = a.possible_duplicates.first() {
                    notice::show(s, t::library_possible_duplicate(&a.key, other), None);
                }
            }
            Err(AddError::Duplicate { key, dir, .. }) => {
                // It may be one added a moment ago: in the table first.
                super::reload_items(s, &std::mem::take(&mut fresh));
                reveal(s, &dir, tx);
                notice::show(s, t::library_duplicate(&key), Some(notice::Action::AddAnyway(Box::new(job))));
            }
            Err(AddError::OtherVersion { key, dir, have, new }) => {
                // It may be one added a moment ago: in the table first.
                super::reload_items(s, &std::mem::take(&mut fresh));
                reveal(s, &dir, tx);
                s.library.ingest.questions.push_back(Question { job, key, have, new });
            }
            Err(AddError::Failed(e)) => {
                tracing::warn!("couldn't add {}: {e}", job.label);
                let q = &mut s.library.ingest;
                q.failures.push((job, e.message.clone()));
                let title = match q.failures.as_slice() {
                    [(j, _)] => t::library_couldnt_add(&j.label),
                    f => t::library_couldnt_add_n(f.len() as u64),
                };
                let why = q.failures.iter().map(|(j, m)| format!("{}: {m}", j.label)).collect::<Vec<_>>().join("\n");
                s.library.failed = Some(Failed { title, details: Some(why), shown: false });
            }
        }
    }
    super::reload_items(s, &fresh);
    // The batch is done: the one item it added, selected.
    let q = &mut s.library.ingest;
    if q.rows.is_empty()
        && let [one] = q.added.as_slice()
    {
        let dir = one.clone();
        reveal(s, &dir, tx);
    }
    true
}

/// Select the item in `dir` and scroll it into view.
fn reveal(s: &mut App, dir: &Path, tx: &mut Tx) {
    let st = &mut s.library;
    let Some(d) = &st.data else { return };
    let Some(i) = d.lib.items.iter().position(|it| it.dir == dir) else { return };
    let id = d.ids[i].clone();
    // A filter that hides it would leave the selection out of view: the whole library instead.
    if !st.visible.contains(&i) {
        st.pick = Pick::All;
        st.search = TextEdit::new("");
        st.refilter();
    }
    st.table.reset_selection();
    st.table.select(id.clone());
    st.table.reveal(id, tx);
    super::selected(s);
}

/// The failures' Try again, for the error pill (when the last failure is the ingest's).
pub fn can_retry(s: &App) -> bool {
    !s.library.ingest.failures.is_empty()
}
