//! What came of each input: the item picked out, a notice, a question, or why it failed.

use crate::library::annotations::exchange;
use crate::library::backend::moved::Moved;
use crate::library::backend::trash;
use crate::library::reffile::lost_name;
use crate::library::table::filters;
use crate::library::{Failed, Pick, actions, errors, name_of, notice, selected, switch};
use super::input::{add_files, ask, enqueue, enqueue_to, is_here, shown_root};
use super::queue::{Done, ToAdd, into};
use super::{Adds, Question, by_hand};
use crate::app::App;
use reader_i18n::t;
use lanti_library::{Collection, ErrorKind, FileKind};
use lanti_library::ingest::{self, AddError, Added, Input, NewVersion};
use lanti_library::reffile::{Lost, by_kind};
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
    ToAdd(Box<ToAdd>),
    /// A dropped file that couldn't be read, and the collection it was dropped on.
    File(PathBuf, Collection),
}

impl Failure {
    pub(super) fn file(path: PathBuf, why: String, collection: Collection) -> Failure {
        Failure { label: name_of(&path), why, tried: Tried::File(path, collection) }
    }
}

/// Adds into a project that isn't the one shown: files dropped on it in the sidebar while the
/// library stays here (Settings), or an add under way when the person switched away from it.
#[derive(Default)]
pub struct Away {
    pub(super) root: PathBuf,
    pub(super) added: Vec<PathBuf>,
    /// The items PDFs were added as: whether those came with annotations is asked about there too.
    pdfs: Vec<PathBuf>,
    pub(super) tally: Tally,
    /// Another arXiv version of an item there: asked when the person goes to that project.
    pub(super) versions: Vec<(String, ToAdd)>,
    pub(super) failed: Vec<Failure>,
}

/// What came of a batch besides what was added and what failed, for one notice once it's over.
#[derive(Default)]
pub struct Tally {
    /// An item added, and the one it may be the same work as.
    maybe: Vec<(String, String)>,
    /// In the project already: the item's key and folder.
    there: Vec<(String, PathBuf)>,
    /// What the records added had that the library has no place for, by the job that brought them.
    lost: Vec<Lost>,
    /// There was a folder of PDFs in it: how many came in is said too.
    whole: bool,
}

impl Tally {
    fn added(&mut self, job: &ToAdd, added: &Added) {
        self.maybe.extend(added.possible_duplicates.first().map(|other| (added.key.clone(), other.clone())));
        self.lost.extend(job.req.lost.iter().map(|loss| Lost { record: usize::try_from(job.id).ok(), loss: loss.clone() }));
        self.whole |= job.whole;
    }

    fn take_in(&mut self, other: Tally) {
        self.maybe.extend(other.maybe);
        self.there.extend(other.there);
        self.lost.extend(other.lost);
        self.whole |= other.whole;
    }

    /// `root`: the project it is about.
    fn follow(&mut self, root: &Path, moved: &Moved) {
        for key in self.maybe.iter_mut().flat_map(|(key, other)| [key, other]) {
            moved.follow_key(root, key);
        }
        for (key, dir) in &mut self.there {
            if let Some(now) = moved.path(dir) {
                (*key, *dir) = (name_of(&now), now);
            }
        }
    }

    /// In sentences; the project is called `name`.
    fn words(&self, name: &str) -> Vec<String> {
        let mut words = Vec::new();
        // Half of a long file may be there: a few by their keys, and how many more.
        let (added, others): (Vec<String>, Vec<String>) = self.maybe.iter().cloned().unzip();
        if !added.is_empty() {
            words.push(t::library_may_be_same(notice::some_of(&added), notice::some_of(&others)));
        }
        if !self.there.is_empty() {
            let keys: Vec<String> = self.there.iter().map(|(key, _)| key.clone()).collect();
            words.push(t::library_already_in(name, notice::some_of(&keys)));
        }
        if !self.lost.is_empty() {
            let kinds: Vec<(String, usize)> = by_kind(&self.lost).into_iter().map(|(field, n)| (lost_name(field), n)).collect();
            words.push(t::library_lost_fields(notice::some_of(&notice::counted(&kinds))));
        }
        words
    }
}

impl Failure {
    /// What it was to go into, in the project at `root`, is elsewhere now perhaps.
    fn follow(&mut self, root: &Path, moved: &Moved) {
        match &mut self.tried {
            Tried::ToAdd(job) => {
                job.follow(moved);
            }
            Tried::File(_, collection) => moved.follow_collection(root, collection),
        }
    }
}

impl ShowIn {
    pub(in crate::library) fn follow(&mut self, moved: &Moved) {
        self.reveal.iter_mut().chain(&mut self.pdfs).for_each(|dir| moved.follow(dir));
        for job in &mut self.again {
            job.follow(moved);
        }
    }
}

impl Adds {
    /// What was added, or couldn't be, is elsewhere now perhaps, or what it was to go into is.
    /// `root`: the project shown.
    pub(in crate::library) fn follow(&mut self, root: Option<&Path>, moved: &Moved) {
        self.added.iter_mut().for_each(|dir| moved.follow(dir));
        if let Some((root, what)) = &mut self.picking
            && let Some((there, now)) = moved.what(root, what)
        {
            (*root, *what) = (there.to_path_buf(), now);
        }
        if let Some(root) = root {
            self.tally.follow(root, moved);
            self.failures.iter_mut().for_each(|f| f.follow(root, moved));
        }
        let named = |job: &mut ToAdd, key: &mut String| {
            moved.follow_key(&job.root, key);
            job.follow(moved);
        };
        self.questions.iter_mut().for_each(|q| named(&mut q.job, &mut q.key));
        for u in &mut self.unsure {
            into(moved, &mut u.root, &mut u.collection);
        }
        for a in &mut self.away {
            a.added.iter_mut().chain(&mut a.pdfs).for_each(|dir| moved.follow(dir));
            a.tally.follow(&a.root, moved);
            a.versions.iter_mut().for_each(|(key, job)| named(job, key));
            a.failed.iter_mut().for_each(|f| f.follow(&a.root, moved));
        }
    }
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
    let (questions, tally) = (std::mem::take(&mut a.questions), std::mem::take(&mut a.tally));
    a.unsure.retain(|u| Some(&u.root) != st.current.as_ref());
    if !failed.is_empty() {
        st.failed = None;
    }
    if let Some(root) = st.current.as_ref().filter(|root| st.backend.ingest.borrow().has(root, st.me)) {
        let away = away(&mut st.ingest, root);
        away.added.extend(added);
        away.tally.take_in(tally);
        away.failed.extend(failed);
        away.versions.extend(questions.into_iter().map(|q| (q.key, q.job)));
    }
}

/// The window came to a project it was still adding to: what came of the batch so far is this
/// project's again. What it asks or says of the rest is said once the last one is in.
pub fn arrived(s: &mut App) {
    let st = &mut s.library;
    let Some(root) = st.current.clone().filter(|root| st.backend.ingest.borrow().has(root, st.me)) else { return };
    let Some(a) = st.ingest.away.iter_mut().find(|a| a.root == root) else { return };
    let (added, failed, tally, pdfs) = (std::mem::take(&mut a.added), std::mem::take(&mut a.failed), std::mem::take(&mut a.tally), std::mem::take(&mut a.pdfs));
    st.ingest.added = added;
    st.ingest.tally = tally;
    st.ingest.failures = failed;
    say_failures(s);
    exchange::added(s, pdfs);
}

/// Add anyway (a duplicate's notice): the same input again, forced, in the project it was for; or
/// into the item that is there, when that has no such file.
pub fn again(s: &mut App, mut job: ToAdd, _tx: &mut Tx) {
    if shown_root(s).as_ref() != Some(&job.root) {
        return;
    }
    job.opts.force = true;
    let req = job.req.clone();
    enqueue(s, vec![req], job.opts);
}

/// The same input again, now that the paper it was is gone (`News::Again`).
pub(in crate::library) fn after_trash(s: &mut App, job: ToAdd) {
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
    let mut files: BTreeMap<Collection, Vec<PathBuf>> = BTreeMap::new();
    for f in failed {
        match f.tried {
            Tried::ToAdd(job) if job.root == root => enqueue(s, vec![job.req], job.opts),
            Tried::ToAdd(_) => {}
            Tried::File(path, collection) => files.entry(collection).or_default().push(path),
        }
    }
    for (collection, files) in files {
        add_files(s, &files, root.clone(), collection);
    }
}

/// What came of an input this window added (`News::Added`), said or asked here.
pub(in crate::library) fn landed(s: &mut App, d: Done, tx: &mut Tx) {
    let Done { mut job, result } = d;
    // The same paper as one deleted here, still within its Undo or on its way: it is wanted.
    let result = match result {
        Err(AddError::Duplicate { dir, .. } | AddError::OtherVersion { dir, .. }) if trash::take_back(s, &dir) == trash::Was::Going => {
            s.library.backend.ingest.borrow_mut().wait_for_trash(dir, job);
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
    // Annotations that couldn't follow a replaced PDF: said, whichever project shows.
    match result.as_ref().ok().and_then(|a| Some((&a.key, a.relocated.as_ref()?))) {
        Some((key, Err(e))) => {
            tracing::warn!("couldn't place {key}'s annotations on the new PDF: {e}");
            s.library.failed = Some(Failed { title: t::library_couldnt_relocate(key), details: Some(errors::why(e)), shown: false });
        }
        Some((key, Ok(r))) if r.unlocated > 0 => s.library.failed = Some(Failed { title: t::library_couldnt_find_annotations(r.unlocated as u64, key), details: None, shown: false }),
        _ => {}
    }
    let pdf = matches!(&job.req.input, Input::Paper(p) if crate::files::has_pdf_extension(&p.to_string_lossy()));
    if !is_here(s, &job.root) {
        let a = away(&mut s.library.ingest, &job.root);
        match result {
            Ok(added) => {
                a.tally.added(&job, &added);
                a.pdfs.extend(pdf.then(|| added.dir.clone()));
                a.added.push(added.dir);
            }
            Err(AddError::Duplicate { key, dir, .. }) => a.tally.there.push((key, dir)),
            Err(AddError::OtherVersion { key, .. }) => a.versions.push((key, job)),
            Err(AddError::Failed { error: e, .. }) => {
                tracing::warn!("couldn't add {} to {}: {e}", job.label, job.root.display());
                a.failed.push(Failure { label: job.label.clone(), why: errors::why(&e), tried: Tried::ToAdd(Box::new(job)) });
            }
        }
        return;
    }
    match result {
        Ok(a) => {
            s.library.ingest.added.push(a.dir.clone());
            s.library.ingest.tally.added(&job, &a);
            if pdf {
                exchange::added(s, vec![a.dir.clone()]);
            }
            if ingest::is_blank(&job.req) {
                s.library.by_hand.added(a.dir.clone());
            }
        }
        Err(AddError::Duplicate { key, dir, .. }) if job.whole => {
            let tally = &mut s.library.ingest.tally;
            tally.there.push((key, dir));
            tally.whole = true;
        }
        Err(AddError::Duplicate { key, dir, .. }) => {
            reveal_added(s, &job.root, &dir, ready, tx);
            // The book of a paper that is there as a PDF, or the other way round: it goes to that.
            if let Input::Paper(f) = &job.req.input
                && let Some(kind) = FileKind::of_name(&f.to_string_lossy())
                && s.library.data.as_ref().and_then(|d| d.lib.items.iter().find(|i| i.dir == dir)).is_some_and(|i| i.wants(kind))
            {
                job.opts.to = Some(key.clone());
            }
            notice::show(s, t::library_duplicate(&key), Some(notice::Action::AddAnyway(Box::new(job))));
        }
        Err(AddError::OtherVersion { key, dir, have, new }) => {
            reveal_added(s, &job.root, &dir, ready, tx);
            s.library.ingest.questions.push_back(Question { job, key, have, new });
        }
        // A web page, not a paper: it may still be worth an item with its address.
        Err(AddError::Failed { error: e, .. }) if e.kind == ErrorKind::NotAPdf && matches!(job.req.input, Input::PaperUrl(_)) => {
            let Input::PaperUrl(url) = job.req.input else { return };
            ask(s, super::What::Text(url, t::library_unsure_not_pdf()), job.root, job.opts.collection);
        }
        Err(AddError::Failed { error: e, .. }) => {
            tracing::warn!("couldn't add {}: {e}", job.label);
            s.library.ingest.failures.push(Failure { label: job.label.clone(), why: errors::why(&e), tried: Tried::ToAdd(Box::new(job)) });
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
/// it added, selected if the person is still where they were ([`free`]); adds into another project, in one notice.
pub(in crate::library) fn settle(s: &mut App, tx: &mut Tx) {
    let me = s.library.me;
    let current = s.library.current.clone();
    let over: Vec<PathBuf> = {
        let q = s.library.backend.ingest.borrow();
        s.library.ingest.away.iter().filter(|a| !q.has(&a.root, me)).map(|a| a.root.clone()).collect()
    };
    // What was just said of another batch is added to, not replaced.
    let mut said = false;
    for root in over {
        said |= report_away(s, &root);
    }
    let Some(root) = current else { return };
    if s.library.backend.ingest.borrow().has(&root, me) {
        return;
    }
    // Taken, not looked at: this runs after every news there is, and a batch is over once. Left
    // there, whatever landed later (a Delete, a paste) selected its one item again.
    let added = std::mem::take(&mut s.library.ingest.added);
    let tally = std::mem::take(&mut s.library.ingest.tally);
    let name = s.library.backend.name_of(&root);
    let mut words = tally.words(&name);
    if tally.whole && !added.is_empty() {
        words.insert(0, t::library_added_to(added.len() as u64, &name));
    }
    if !words.is_empty() {
        let words = notice::sentences(&words);
        // One pair of them can be looked at; of several, which would it be?
        let compare = if let [(key, other)] = tally.maybe.as_slice() { Some(notice::Action::Compare(root.clone(), [key.clone(), other.clone()])) } else { None };
        if said || notice::of_paper(s) { notice::more(s, words, compare) } else { notice::show(s, words, compare) }
    }
    if let [one] = added.as_slice() {
        let ready = shown_root(s).as_ref() == Some(&root);
        reveal_added(s, &root, one, ready, tx);
    }
    let free = free(s, tx);
    by_hand::begin(s, free, tx);
}

/// Whether what came of an add may take the selection, and with it the search and the keyboard:
/// not from whoever has picked or looked for something else since they asked for it, nor from a
/// field being typed in.
fn free(s: &App, tx: &Tx) -> bool {
    !s.library.ingest.went_on && !(actions::typing(s) && tx.text_focused())
}

/// Select the item in `dir` that an add came to, when that is still where the person is.
fn reveal_added(s: &mut App, root: &Path, dir: &Path, ready: bool, tx: &mut Tx) {
    if free(s, tx) {
        reveal_when_read(s, root, dir, ready, tx);
        // Our doing, not the person's.
        s.library.ingest.went_on = false;
    }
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
/// error pill with their reasons under Details, which stays until closed. Nothing is dropped. True
/// when there is a notice.
fn report_away(s: &mut App, root: &Path) -> bool {
    let q = &mut s.library.ingest;
    let Some(at) = q.away.iter().position(|a| a.root == root) else { return false };
    let a = q.away.remove(at);
    let name = s.library.backend.name_of(root);
    if let Some(f) = couldnt_add(&a.failed, Some(&name)) {
        s.library.failed = Some(f);
    }
    let mut words: Vec<String> = Vec::new();
    if !a.added.is_empty() {
        words.push(t::library_added_to(a.added.len() as u64, &name));
    }
    words.extend(a.tally.words(&name));
    words.extend(a.versions.iter().map(|(key, _)| t::library_other_version_in(key, &name)));
    if words.is_empty() {
        return false;
    }
    // What Show selects there: the one item added, else the first one that was there already.
    let reveal = match a.added.as_slice() {
        [one] => Some(one.clone()),
        _ => a.tally.there.first().map(|(_, dir)| dir.clone()),
    };
    let show = ShowIn { root: a.root, reveal, pdfs: a.pdfs, again: a.versions.into_iter().map(|(_, j)| j).collect() };
    notice::show(s, notice::sentences(&words), Some(notice::Action::Show(Box::new(show))));
    true
}

/// A notice's Show: the project some adds went into, what to select there, and what is to be asked
/// about there: the PDFs added, and the adds that found another version of an item.
pub struct ShowIn {
    root: PathBuf,
    reveal: Option<PathBuf>,
    pdfs: Vec<PathBuf>,
    again: Vec<ToAdd>,
}

/// Show (a notice about adds into another project): to it, the item selected once it's read, and
/// each other-version question asked there by adding it again.
pub fn show_in(s: &mut App, show: ShowIn) {
    switch(s, show.root.clone());
    if let Some(dir) = show.reveal {
        s.library.reveal_after = Some((show.root.clone(), dir));
    }
    exchange::added(s, show.pdfs);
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
pub(in crate::library) fn show_item(s: &mut App, root: &Path, dir: &Path, tx: &mut Tx) {
    let there = shown_root(s).as_deref() == Some(root) && s.library.data.as_ref().is_some_and(|d| d.at(dir).is_some());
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
    let i = d.at(dir)?;
    let id = d.ids[i].clone();
    // A filter that hides it would leave the selection out of view: the whole library instead.
    if !st.visible.contains(&i) {
        st.pick = Pick::All;
        st.search = TextEdit::new("");
        st.filters = filters::Filters::default();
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
