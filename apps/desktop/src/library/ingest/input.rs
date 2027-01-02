//! What a person drops, pastes or types, turned into what the queue adds.

use crate::library::annotations::exchange;
use crate::library::{Failed, ON_DISK, TABLE, can_add, clip, errors, first_run, notice, reffile, switch};
use super::outcome::{Failure, Tally, away, say_failures};
use super::queue::{Left, Queue};
use super::{FIELD, Unsure, What, folder};
use crate::app::App;
use crate::windows::Id;
use reader_i18n::t;
use lanti_library::{Collection, FileKind, ItemType};
use lanti_library::ingest::folder::Found;
use lanti_library::ingest::{self, AddOptions, Input, Request};
use lanti_library::transfer;
use rune::Tx;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The project shown, when it's read.
pub(super) fn shown_root(s: &App) -> Option<PathBuf> {
    s.library.data.as_ref().filter(|_| !s.library.stale()).map(|d| d.lib.project.root.clone())
}

/// Queue `reqs` for the shown project.
pub(super) fn enqueue(s: &mut App, reqs: Vec<Request>, opts: AddOptions) {
    let Some(project) = shown_root(s) else { return };
    enqueue_to(s, project, reqs, opts);
}

/// Queue `reqs` for the project at `project`.
pub(super) fn enqueue_to(s: &mut App, project: PathBuf, reqs: Vec<Request>, opts: AddOptions) {
    queue(s, &project, |q, me| q.add(me, &project, reqs, &opts));
}

/// `add` to the queue, something for the project at `project`. Into the current one (the one shown, or being
/// switched to) each shows as a row "recognising…" and counts in "3 of 12"; into another the
/// add runs unseen and says what came of it when that project's last one is in (`report_away`).
pub(super) fn queue(s: &mut App, project: &Path, add: impl FnOnce(&mut Queue, Id)) {
    let st = &mut s.library;
    let here = st.current.as_deref() == Some(project);
    if here && !st.backend.ingest.borrow().has(project, st.me) {
        st.ingest.added.clear();
        st.ingest.failures.clear();
        st.ingest.tally = Tally::default();
        st.failed = None;
    }
    st.ingest.went_on = false;
    add(&mut st.backend.ingest.borrow_mut(), st.me);
    st.backend.redraw();
    st.take_rows();
}

/// Where dropped PDFs go when not dropped on a collection: the one picked, else the top.
fn picked_collection(s: &App) -> Collection {
    s.library.pick.parts().unwrap_or_default()
}

/// Queue `reqs` for the shown project, into the collection picked.
fn enqueue_picked(s: &mut App, reqs: Vec<Request>) {
    let collection = picked_collection(s);
    enqueue(s, reqs, AddOptions { collection, ..AddOptions::default() });
}

/// Records of a reference file that is open (`reffile`), into the collection picked.
pub(in crate::library) fn add_from_file(s: &mut App, reqs: Vec<Request>) {
    enqueue_picked(s, reqs);
}

/// An empty item of type `ty`, into the collection picked.
pub(in crate::library) fn add_blank(s: &mut App, ty: ItemType) {
    enqueue_picked(s, vec![ingest::blank(ty.entry())]);
}

/// The welcome's paper to try the library with, the one the site's own try-out has: an item like
/// any other, from arXiv.
pub(in crate::library) fn add_sample(s: &mut App) {
    if let Ok(reqs) = ingest::classify("arXiv:1706.03762") {
        enqueue_picked(s, reqs);
    }
}

/// Files dropped on the library, into `collection` (none: the one picked).
pub fn drop_files(s: &mut App, files: &[PathBuf], collection: Option<Collection>) {
    if only_annotations(s, files) {
        return;
    }
    let Some(root) = shown_root(s) else { return };
    let collection = collection.unwrap_or_else(|| picked_collection(s));
    if let Some(dir) = folder::only(files) {
        return folder::look(s, dir.to_path_buf(), root, collection);
    }
    add_files(s, files, root, collection);
}

/// Files dropped or pasted, into `collection` of the project at `root`: PDFs, books and reference
/// files are added, files of another kind asked about ([`Unsure`]), once a thread has seen which they
/// are.
pub(super) fn add_files(s: &mut App, files: &[PathBuf], root: PathBuf, collection: Collection) {
    queue(s, &root, |q, me| q.sort(me, &root, files.to_vec(), collection));
}

/// The PDFs and books of a folder into the collection `under` of the project at `root`, the folders in it as
/// collections there.
pub(in crate::library) fn add_folder(s: &mut App, root: &Path, under: &Collection, found: &Found) {
    queue(s, root, |q, me| q.add_whole(me, root, found.requests(under, &AddOptions::default()), under.len()));
}

/// Annotations are some paper's: dropped beside one, there is nothing to add them to.
fn only_annotations(s: &mut App, files: &[PathBuf]) -> bool {
    let only = exchange::all_xfdf(files);
    if only {
        notice::show(s, t::library_drop_annotations_where().to_string(), None);
    }
    only
}

/// What of the files this window was given isn't being added (`News::Left`).
pub(in crate::library) fn left_out(s: &mut App, l: Left) {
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
pub(super) fn is_here(s: &App, root: &Path) -> bool {
    s.library.current.as_deref() == Some(root) && !reffile::shown(s)
}

/// Ask whether to add `what` all the same.
pub(super) fn ask(s: &mut App, what: What, root: PathBuf, collection: Collection) {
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
                s.library.failed = Some(Failed { title: t::library_couldnt_add_pasted().to_string(), details: Some(errors::why_io(&std::env::temp_dir(), e)), shown: false });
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
pub(in crate::library) fn beside(s: &App, item: &lanti_library::Item) -> Collection {
    let picked = s.library.pick.parts().unwrap_or_default();
    item.place_in(&picked).unwrap_or(&item.collection).clone()
}

/// A PDF or a book dropped on the item whose row is `id`: its attachment when it has none (spec 7.1);
/// otherwise, and for anything else, as if dropped beside it, in its collection.
pub fn drop_on_item(s: &mut App, files: &[PathBuf], id: &str) {
    let Some(&index) = s.library.data.as_ref().and_then(|d| d.by_id.get(id)) else { return drop_files(s, files, None) };
    if exchange::dropped(s, files, index) {
        return;
    }
    let Some(item) = s.library.data.as_ref().and_then(|d| d.lib.items.get(index)) else { return };
    let (key, collection) = (item.key.clone(), beside(s, item));
    let wanted = |f: &PathBuf| FileKind::of_file(f).ok().flatten().is_some_and(|k| item.wants(k));
    if let [one] = files
        && wanted(one)
    {
        enqueue(s, vec![paper(one.clone())], AddOptions { to: Some(key), ..AddOptions::default() });
        return;
    }
    drop_files(s, files, Some(collection));
}

/// Add PDF or EPUB…: a file picked for the item selected, which has neither; then as if dropped on it.
pub fn pick_pdf(s: &mut App, tx: &mut Tx) {
    let Some(root) = shown_root(s) else { return };
    let Some(item) = s.library.selected_item().filter(|i| i.is_bare()) else { return };
    let options = rune::FileDialogOptions { title: t::library_add_pdf().trim_end_matches('…').trim_end().to_string(), ..Default::default() }.filter("PDF, EPUB", &FileKind::ALL.map(FileKind::ext));
    s.library.ingest.picking = Some((root, transfer::What::Item(item.key.clone())));
    tx.open_file(crate::files::native_open_options(options), |s: &mut App, picked, _tx| {
        let Some((root, transfer::What::Item(key))) = s.library.ingest.picking.take() else { return };
        match picked {
            Ok(Some(file)) => enqueue_to(s, root, vec![paper(file)], AddOptions { to: Some(key), ..AddOptions::default() }),
            Ok(None) => {}
            Err(e) => s.library.failed = Some(Failed { title: t::file_dialog_failed().to_string(), details: Some(e.to_string()), shown: false }),
        }
    });
}

fn paper(file: PathBuf) -> Request {
    Request { label: file.to_string_lossy().into_owned(), input: Input::Paper(file), lost: Vec::new() }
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
    if first_run::drop_switches() {
        // Switched first: they are bound to the project they're for, so they land there however
        // long it takes to read (`Job::root`), and switching clears the old one's errors.
        switch(s, project.clone());
    }
    if let Some(dir) = folder::only(files) {
        return folder::look(s, dir.to_path_buf(), project, Collection::default());
    }
    add_files(s, files, project, Collection::default());
}

/// Whether a drag carries something the library takes: a PDF or a `.bib` (by name; a PDF without
/// the extension is sniffed when it's dropped), or one folder, whose PDFs are asked about.
pub fn accepts(paths: &[PathBuf]) -> bool {
    paths.iter().any(|p| p.is_file()) || (ON_DISK && folder::only(paths).is_some())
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
    if s.settings.open || (can_add(s) && clip::paste(s, content)) {
        return;
    }
    import(s, content);
}

/// Import from clipboard: whatever the clipboard holds, by what it is: files, references, an
/// identifier, a web address. Anything else is asked about (`Unsure`), never dropped in silence.
pub fn import(s: &mut App, content: &rune::ClipboardContent) {
    if !can_add(s) {
        return;
    }
    let files: Vec<PathBuf> = content.files().to_vec();
    if !files.is_empty() {
        drop_files(s, &files, None);
        return;
    }
    let text = &*clip::whole(s, content.text());
    match requests_in(text) {
        Ok(reqs) => enqueue_picked(s, reqs),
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
    let Some(f) = &s.library.ingest.field else { return };
    match requests_in(&clip::whole(s, &f.edit.text)) {
        Ok(reqs) => {
            s.library.ingest.field = None;
            enqueue_picked(s, reqs);
            tx.focus(TABLE, false);
        }
        Err(why) => {
            if let Some(f) = &mut s.library.ingest.field {
                f.fail(why.to_string());
            }
        }
    }
}

pub fn open_field(s: &mut App, tx: &mut Tx) {
    s.library.ingest.field.get_or_insert_default();
    tx.focus_when_shown(FIELD, false);
}
