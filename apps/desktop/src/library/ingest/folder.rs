//! Import a folder of PDFs…: every PDF in a folder copied into the project shown, the folders in it
//! as collections (spec 7.1; `lanti_library::ingest::folder` finds them, as for `lib import
//! folder`). From the File menu, the project menu, or by dropping one folder on the library.
//!
//! Not Add a project…, which uses a folder where it is: the question before says what is copied
//! and where to, and a folder that is a project is offered to be opened instead.
//!
//! The folder is looked through on a thread; its PDFs then come in as any that are dropped
//! (`ingest`), each collection made with the first paper in it.

use crate::library::backend::jobs::Job;
use crate::library::backend::moved::Moved;
use crate::library::errors::why;
use crate::library::sidebar::projects;
use crate::library::{KEEP_SHOWN, ask, ingest, links, name_of, notice, reffile};
use crate::app::App;
use crate::chrome;
use lanti_library::ingest::folder::{self, Found};
use lanti_library::{Collection, Error, ErrorKind, Project};
use reader_i18n::t;
use rune::time::Instant;
use rune::{El, Tx, col, el, row, text};
use rune_kit::{Kit, Spinner};
use std::path::{Path, PathBuf};

/// A folder to be imported, until the person has said yes and its PDFs are the queue's.
pub struct Import {
    dir: PathBuf,
    /// The project it goes into, and the collection there; empty for the top.
    root: PathBuf,
    collection: Collection,
    view: View,
}

enum View {
    Looking { job: Job<Result<Found, Error>>, since: Instant, slow: bool },
    Found(Found),
    /// Nothing to import: why, and whether the folder can be opened as a project.
    Not { words: String, project: bool },
}

impl Import {
    /// The collection it goes into is elsewhere now perhaps.
    pub fn follow(&mut self, moved: &Moved) {
        ingest::into(moved, &mut self.root, &mut self.collection);
    }
}

/// The command: a folder chosen, to go into the collection picked.
pub fn choose(s: &mut App, tx: &mut Tx) {
    if !crate::library::can_add(s) {
        return;
    }
    crate::library::show(s);
    let options = rune::FileDialogOptions { title: t::library_folder_picker().into(), ..Default::default() };
    crate::files::ask_folder(tx, options, |s, dir, _tx| {
        if let Some(root) = s.library.data.as_ref().filter(|_| !s.library.stale()).map(|d| d.lib.project.root.clone()) {
            let into = s.library.pick.parts().unwrap_or_default();
            look(s, dir, root, into);
        }
    });
}

/// The one folder that was dropped, when that is all there is.
pub fn only(paths: &[PathBuf]) -> Option<&Path> {
    match paths {
        [one] if one.is_dir() => Some(one),
        _ => None,
    }
}

/// Look through `dir` for what to add to `collection` of the project at `root`, then ask.
pub fn look(s: &mut App, dir: PathBuf, root: PathBuf, collection: Collection) {
    let (at, to) = (dir.clone(), root.clone());
    let job = Job::spawn("library-folder", move || {
        let p = Project::open(&to, crate::brand::PROJECT_FILE)?;
        folder::look(&at, &p, crate::brand::PROJECT_FILE)
    });
    s.library.folder = Some(Import { dir, root, collection, view: View::Looking { job, since: Instant::now(), slow: false } });
}

fn close(s: &mut App) {
    s.library.folder = None;
}

/// Import: its PDFs are queued.
fn go(s: &mut App) {
    if let Some(Import { root, collection, view: View::Found(found), .. }) = s.library.folder.take() {
        ingest::add_folder(s, &root, &collection, &found);
    }
}

/// The folder is a project: used where it is.
fn open_project(s: &mut App) {
    let Some(i) = s.library.folder.take() else { return };
    projects::add(s, &i.dir, false);
}

pub fn poll(s: &mut App, tx: &mut Tx) -> bool {
    let Some(i) = &mut s.library.folder else { return false };
    match &mut i.view {
        View::Looking { job, since, slow } => {
            if let Some(found) = job.poll().map(Result::flatten) {
                i.view = match found {
                    Ok(f) if f.pdfs.is_empty() && f.unread.is_empty() => View::Not { words: t::library_folder_none(name_of(&i.dir)), project: false },
                    Ok(f) => View::Found(f),
                    Err(e) if e.kind == ErrorKind::IsProject => View::Not { words: t::library_folder_is_project(name_of(&i.dir)), project: true },
                    Err(e) if e.kind == ErrorKind::InvalidArgument => View::Not { words: t::library_folder_own(name_of(&i.dir)), project: false },
                    Err(e) => View::Not { words: why(&e), project: false },
                };
                return true;
            }
            if *slow {
                return false;
            }
            let left = KEEP_SHOWN.saturating_sub(since.elapsed());
            *slow = left.is_zero();
            if !*slow {
                tx.wake_after(left);
            }
            *slow
        }
        View::Found(_) | View::Not { .. } => false,
    }
}

/// The dialog: what the import would do, or why there is none.
pub fn layer(s: &App, k: &Kit, layer: &mut Vec<El>) {
    let Some(i) = s.library.folder.as_ref().filter(|_| !reffile::shown(s)) else { return };
    let dialog = || ask::dialog("library-folder", t::library_folder_title(name_of(&i.dir)), close);
    let foot = || ask::buttons().child(el().grow(1.0));
    let cancel = || ask::cancel("library-folder-cancel", close, k);
    match &i.view {
        // Under a moment, nothing shows (interaction.md: never a flash of a placeholder).
        View::Looking { slow: false, .. } => {}
        View::Looking { .. } => {
            let words = text(t::library_folder_looking()).font(k.ty.ui).color(k.c.text_muted).wrap().shrink();
            let looking = row().role("status").w_full().px(16.0).gap(8.0).center_y().child(Spinner::new().size(14.0).color(chrome::progress(k, k.c.icon_muted)).build(k)).child(words);
            dialog().child(looking).child(foot().child(cancel())).build(k, layer);
        }
        View::Not { words, project: true } => {
            let open = ask::submit("library-folder-open", t::library_folder_open_project(), open_project, k);
            dialog().description(words.clone()).child(foot().child(cancel()).child(open)).build(k, layer);
        }
        View::Not { words, project: false } => {
            dialog().description(words.clone()).child(foot().child(ask::submit("library-folder-done", t::done(), close, k))).build(k, layer);
        }
        View::Found(f) => {
            let n = f.count();
            let mut lines = vec![t::library_folder_about(n as u64, s.library.backend.name_of(&i.root))];
            if !i.collection.is_empty() {
                lines.push(t::library_folder_into(links::shown(&i.collection)));
            }
            if f.pdfs.iter().any(|(parts, _)| !parts.is_empty()) {
                lines.push(t::library_folder_collections().to_string());
            }
            lines.push(t::library_folder_stays().to_string());
            let names = |dirs: Vec<String>| (!dirs.is_empty()).then(|| notice::some_of(&dirs));
            let left_out = names(f.projects.iter().map(|d| name_of(d)).collect()).map(t::library_folder_projects);
            let unread = names(f.unread.iter().filter_map(|e| e.path.as_deref()).map(name_of).collect()).map(t::library_folder_unread);
            let rows = col().w_full().px(16.0).gap(6.0).children(left_out.into_iter().chain(unread).map(|w| text(w).font(k.ty.ui).color(k.c.text_base).wrap().w_full()));
            let go = (n > 0).then(|| ask::submit("library-folder-go", t::library_zotero_go(), go, k));
            dialog().description(notice::sentences(&lines)).child(rows).child(foot().child(cancel()).children(go)).build(k, layer);
        }
    }
}
