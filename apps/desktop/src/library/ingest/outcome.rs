//! What came of each input: the item picked out, a notice, a question, or why it failed.

use super::queue::{Done, Job, name_of};
use super::input::{add_files, ask, enqueue, enqueue_to, is_here, shown_root};
use super::{Adds, Question, What};
use crate::library::{Failed, Pick, notice, blank, exchange, selected, switch, trash, why};
use crate::app::App;
use reader_i18n::t;
use lanti_library::ingest::{self, AddError, Input, NewVersion};
use rune::{TextEdit, Tx};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Something that couldn't be added, and why.
pub(super) struct Failure {
    pub(super) label: String,
    pub(super) why: String,
    pub(super) tried: Tried,
}

pub(super) enum Tried {
    Job(Box<Job>),
    /// A dropped file that couldn't be read, and the collection it was dropped on.
    File(PathBuf, String),
}

impl Failure {
    pub(super) fn file(path: PathBuf, why: String, collection: String) -> Failure {
        Failure { label: name_of(&path), why, tried: Tried::File(path, collection) }
    }
}

/// Adds into a project that isn't the one shown: files dropped on it in the sidebar while the
/// library stays here (Settings), or an add under way when the person switched away from it.
#[derive(Default)]
pub struct Away {
    pub(super) root: PathBuf,
    pub(super) added: Vec<PathBuf>,
    /// An item added, and the one it may be the same work as.
    pub(super) maybe: Vec<(String, String)>,
    /// In that project already: the item's key and folder.
    pub(super) there: Vec<(String, PathBuf)>,
    /// Another arXiv version of an item there: asked when the person goes to that project.
    pub(super) versions: Vec<(String, Job)>,
    pub(super) failed: Vec<Failure>,
}

/// Things that couldn't be added, in one error pill; into the project named `to`, when it isn't
/// the one that shows.
pub(super) fn couldnt_add(failures: &[Failure], to: Option<&str>) -> Option<Failed> {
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
pub(in crate::library) fn after_trash(s: &mut App, job: Job) {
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

/// What came of an input this window added (`News::Added`), said or asked here.
pub(in crate::library) fn landed(s: &mut App, d: Done, tx: &mut Tx) {
    let Done { job, result, moved } = d;
    // The same paper as one deleted here, still within its Undo or on its way: it is wanted.
    let result = match result {
        Err(AddError::Duplicate { dir, .. } | AddError::OtherVersion { dir, .. }) if trash::take_back(s, &dir) == trash::Was::Going => {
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
                a.failed.push(Failure { label: job.label.clone(), why: why::why(&e), tried: Tried::Job(Box::new(job)) });
            }
        }
        return;
    }
    match result {
        Ok(a) => {
            s.library.ingest.added.push(a.dir.clone());
            if matches!(job.req.input, Input::Pdf(_)) {
                exchange::added(s, &a.dir);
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
            s.library.ingest.failures.push(Failure { label: job.label.clone(), why: why::why(&e), tried: Tried::Job(Box::new(job)) });
            say_failures(s);
        }
    }
}

/// This batch's failures so far, in one error pill.
pub(super) fn say_failures(s: &mut App) {
    if let Some(f) = couldnt_add(&s.library.ingest.failures, None) {
        s.library.failed = Some(f);
    }
}

/// After what came in this frame ([`landed`]): a batch that is done says the rest. The one item
/// it added, selected; adds into another project, in one notice.
pub(in crate::library) fn settle(s: &mut App, tx: &mut Tx) {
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
    blank::begin(s, tx);
}

/// The tally of adds into another project at `root`, started when there's none.
pub(super) fn away<'a>(q: &'a mut Adds, root: &Path) -> &'a mut Away {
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
    switch(s, show.root.clone());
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
pub(in crate::library) fn show_item(s: &mut App, root: &Path, dir: &Path, tx: &mut Tx) {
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
pub(in crate::library) fn reveal(s: &mut App, dir: &Path, tx: &mut Tx) {
    if let Some(id) = pick_out(s, dir) {
        s.library.table.reveal(id, tx);
    }
}

/// Select the item in `dir`: its row's id.
pub(in crate::library) fn pick_out(s: &mut App, dir: &Path) -> Option<String> {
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
    selected(s);
    Some(id)
}

/// The failures' Try again, for the error pill (when the last failure is the ingest's).
pub fn can_retry(s: &App) -> bool {
    !s.library.ingest.failures.is_empty()
}
