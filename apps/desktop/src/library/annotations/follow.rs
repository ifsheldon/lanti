//! Tabs that follow their item when its folder moves: renamed or pasted elsewhere here, or renamed
//! outside the app.

use super::{attachment_of, draw, mode, mode_mut, reload, root_of};
use crate::app::App;
use lanti_library::whereabouts;
use reader_i18n::t;
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// The item folder `from` is `to` now (its key renamed here: `rename::RenamePlan`), its files
/// renamed by `moves` (old name, new name): every tab showing one of its files goes on there,
/// with its view, its undo and its place as they were.
pub fn moved(s: &mut App, from: &Path, to: &Path, moves: &[(String, String)]) {
    for i in 0..s.tabs.len() {
        let Ok(rel) = s.tabs[i].path.strip_prefix(from) else { continue };
        let name = rel.to_string_lossy().into_owned();
        let name = moves.iter().find(|(a, _)| *a == name).map_or(name, |(_, b)| b.clone());
        retarget(s, i, to.join(name));
    }
}

/// Tab `i` shows the file at `path` now, the same bytes under another name: its path, its title
/// when that's the file's name, its library mode and its remembered place follow; the document,
/// already read, stays open as it is.
pub(super) fn retarget(s: &mut App, i: usize, path: PathBuf) {
    let tab = &mut s.tabs[i];
    let was = tab.edit.library.as_ref().is_some_and(|m| m.path == tab.path);
    let old = std::mem::replace(&mut tab.path, path.clone());
    if old.file_name().is_some_and(|n| n.to_string_lossy() == tab.title) {
        tab.title = path.file_name().map_or_default(|n| n.to_string_lossy().into_owned());
    }
    let id = tab.id;
    let place = was.then(|| attachment_of(&path)).flatten();
    if let (Some((dir, file)), Some(m)) = (&place, tab.edit.library.as_mut()) {
        m.path.clone_from(&path);
        m.dir.clone_from(dir);
        m.key = dir.file_name().map_or_default(|n| n.to_string_lossy().into_owned());
        m.file.clone_from(file);
        (m.root, m.copies) = (root_of(dir), None);
        (m.shown.error, m.shown.gone, m.shown.text) = (None, false, None);
    } else if was {
        tab.edit.library = None;
    }
    super::super::remember::moved(s, id, &old, &path);
    // What another app writes there now is what the tab follows.
    #[cfg(feature = "fs")]
    s.watcher.follow(&mut s.tabs[i], crate::files::watch::Stamp::read(&path));
    if place.is_some() {
        reload(s, i, true);
        s.library.tabs.rev = None;
    }
    s.mark_dirty();
}

/// Tabs whose attachment isn't where they opened it (its folder renamed or moved from outside,
/// by `lib rename` or a file manager): followed to where it went in its own project, known by its
/// content hash (`whereabouts`); otherwise the tab says its item is gone and writes nothing, until
/// it is back. Runs when an open project's items are read again, and when the watcher sees a tab's
/// files change.
pub(super) fn check_moved(s: &mut App) {
    // `Mode::root` is the real path; an open project's root may be spelled otherwise.
    let projects: Vec<_> = s.library.back.projects().into_iter().filter_map(|(root, data)| Some((root.canonicalize().ok()?, data))).collect();
    for i in 0..s.tabs.len() {
        let Some(m) = mode(s, i) else { continue };
        let hash = super::super::remember::tab_hash(s, s.tabs[i].id);
        let known = m.root.as_ref().and_then(|r| projects.iter().find(|(root, _)| root == r)).zip(hash);
        if m.path.exists() {
            let copies = known.map(|((_, data), hash)| whereabouts::copies(&data.lib, hash));
            let back = m.shown.gone;
            let Some(m) = mode_mut(s, i) else { continue };
            if copies.is_some() {
                m.copies = copies;
            }
            if back {
                (m.shown.error, m.shown.gone, m.shown.text) = (None, false, None);
                reload(s, i, true);
                s.mark_dirty();
            }
            continue;
        }
        let went = known.zip(m.copies.as_ref()).and_then(|(((root, data), hash), before)| Some(root.join(whereabouts::went(&data.lib, hash, before)?)));
        if let Some(path) = went {
            retarget(s, i, path);
            continue;
        }
        let Some(m) = mode_mut(s, i).filter(|m| !m.shown.gone) else { continue };
        m.shown.gone = true;
        m.shown.error = Some(t::library_item_gone().to_string());
        m.shown.list = Rc::default();
        m.shown.text = None;
        draw(s, i);
        s.mark_dirty();
    }
}

/// Items moved by a paste (`clip`), (from, to) folders: the tabs on their files follow them, in
/// another project too (`check_moved` looks only in the one they were in).
pub fn follow(s: &mut App, moves: &[(PathBuf, PathBuf)]) {
    for i in 0..s.tabs.len() {
        let path = s.tabs[i].path.clone();
        if path.exists() {
            continue;
        }
        if let Some(to) = moves.iter().find_map(|(from, to)| path.strip_prefix(from).ok().map(|rest| to.join(rest))) {
            retarget(s, i, to);
        }
    }
}

/// The items in `dirs` went to the trash: the tabs showing their files close.
pub fn trashed(s: &mut App, dirs: &[PathBuf]) {
    let ids: Vec<u64> = s.tabs.iter().filter(|t| dirs.iter().any(|d| t.path.starts_with(d))).map(|t| t.id).collect();
    for id in ids {
        // A comment being typed there goes with its item: it doesn't hold the tab open.
        if let Some(m) = s.tabs.iter_mut().find(|t| t.id == id).and_then(|t| t.edit.library.as_mut()) {
            m.typing = None;
        }
        s.close_tab_id(id);
    }
}
