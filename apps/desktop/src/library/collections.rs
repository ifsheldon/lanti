//! New collection, Rename and the sidebar's menu on a collection (`lanti_library::collection`
//! does the folder work). The name is typed in place, in the sidebar row: a name no folder can
//! have, or one beside it already, is refused there with why under it, and the field stays with
//! what was typed (interaction.md: errors).

use super::{Pick, State};
use crate::app::App;
use crate::own_menu::{At, Item as MenuItem, Rows};
use lanti_library::collection::{self, NameProblem};
use lanti_library::transfer::Mode;
use reader_i18n::t;
use rune::{TextEdit, Tx};
use rune_theme_opencode::icons as ic;

/// The key of the field a name is typed in (inside the row `SidebarRow::renaming` makes).
pub const FIELD: &str = "rename";

/// A name being typed: a new collection's, or a collection's new name.
pub struct Naming {
    /// Where the new collection goes (`a/b`; empty: the top level).
    pub parent: String,
    /// The collection being renamed; none for a new one.
    pub old: Option<String>,
    pub edit: TextEdit,
    pub error: Option<String>,
}

#[derive(Default)]
pub struct Collections {
    pub naming: Option<Naming>,
    /// The collection whose sidebar row has the keyboard: Cut, Copy and Delete act on it.
    pub focused: Option<String>,
    /// What the field edits once it's closed, for a keystroke already on its way.
    scratch: TextEdit,
}

fn edit_of(s: &mut App) -> &mut TextEdit {
    let c = &mut s.library.collections;
    match &mut c.naming {
        Some(n) => &mut n.edit,
        None => &mut c.scratch,
    }
}

fn problem_words(p: NameProblem) -> String {
    match p {
        NameProblem::Empty => t::library_collection_needs_name(),
        NameProblem::Character => t::library_collection_bad_character(),
        NameProblem::Edges => t::library_collection_bad_edges(),
        NameProblem::Reserved => t::library_collection_reserved(),
        NameProblem::TooLong => t::library_collection_too_long(),
        NameProblem::Taken => t::library_collection_taken(),
    }
    .to_string()
}

/// The items under the collection `path` (it and below), by themselves or by a link.
pub(super) fn items_under<'a>(s: &'a App, path: &str) -> Vec<&'a lanti_library::Item> {
    let Some(d) = &s.library.data else { return Vec::new() };
    let parts: Vec<String> = path.split('/').map(str::to_string).collect();
    d.lib.items.iter().filter(|i| i.place_in(&parts).is_some() && !super::trash::hides(s, &i.dir)).collect()
}

/// New collection can run: the library shows a project, nothing else being typed.
pub fn can_create(s: &App) -> bool {
    super::can_add(s) && !s.settings.open && s.library.collections.naming.is_none()
}

/// File ▸ New collection: inside the collection whose row has the keyboard, else the one
/// picked, else at the top level.
pub fn new_command(s: &mut App, tx: &mut Tx) {
    let parent = s.library.collections.focused.clone().or_else(|| match &s.library.pick {
        Pick::Collection(c) => Some(c.clone()),
        _ => None,
    });
    start_new(s, tx, parent.unwrap_or_default());
}

fn start_new(s: &mut App, tx: &mut Tx, parent: String) {
    if !can_create(s) {
        return;
    }
    let st = &mut s.library;
    st.panes.side_open = true;
    // Its parent unfolds, so the field shows where the collection will be.
    let mut at = parent.as_str();
    loop {
        st.folded.remove(at);
        match at.rsplit_once('/') {
            Some((up, _)) => at = up,
            None => break,
        }
    }
    st.collections.naming = Some(Naming { parent, old: None, edit: TextEdit::new(""), error: None });
    tx.focus_when_shown(FIELD, false);
}

fn start_rename(s: &mut App, tx: &mut Tx, path: String) {
    if !can_create(s) {
        return;
    }
    let name = path.rsplit('/').next().unwrap_or(&path).to_string();
    let mut edit = TextEdit::new(&name);
    edit.set_selection(0, name.len());
    let parent = path.rsplit_once('/').map_or_default(|(p, _)| p.to_string());
    s.library.collections.naming = Some(Naming { parent, old: Some(path), edit, error: None });
    tx.focus_when_shown(FIELD, false);
}

pub fn cancel(s: &mut App, _tx: &mut Tx) {
    s.library.collections.naming = None;
}

fn parts(path: &str) -> Vec<String> {
    if path.is_empty() { Vec::new() } else { path.split('/').map(str::to_string).collect() }
}

/// Return in the field: the collection made or renamed, picked; or why not, under the field.
pub fn commit(s: &mut App, tx: &mut Tx) {
    let Some(n) = &s.library.collections.naming else { return };
    let Some(d) = &s.library.data else { return };
    let name = n.edit.text.trim().to_string();
    let project = &d.lib.project;
    let parent = parts(&n.parent);
    let (checked, done) = match &n.old {
        None => (collection::check_new(project, &parent, &name), None),
        Some(old) => {
            // Unchanged: nothing to do.
            if old.rsplit('/').next() == Some(name.as_str()) {
                s.library.collections.naming = None;
                return;
            }
            (collection::check_rename(project, &parts(old), &name), Some(old.clone()))
        }
    };
    if let Err(p) = checked {
        if let Some(n) = &mut s.library.collections.naming {
            n.error = Some(problem_words(p));
        }
        return;
    }
    let new_path = if n.parent.is_empty() { name.clone() } else { format!("{}/{name}", n.parent) };
    let r = match &done {
        None => collection::create(project, &parent, &name).map(|_| Vec::new()),
        Some(old) => collection::rename(project, &d.lib.links, &parts(old), &name).map(|(_, bad)| bad),
    };
    match r {
        Ok(bad) => s.library.back.unlinked(s.library.me, &bad),
        Err(e) => {
            if let Some(n) = &mut s.library.collections.naming {
                n.error = Some(super::why::why(&e));
            }
            return;
        }
    }
    let st: &mut State = &mut s.library;
    st.collections.naming = None;
    if let Some(old) = &done {
        // What was folded under the old name stays folded under the new.
        let moved: Vec<String> = st.folded.iter().filter(|f| *f == old || f.starts_with(&format!("{old}/"))).cloned().collect();
        for f in moved {
            st.folded.remove(&f);
            st.folded.insert(format!("{new_path}{}", f.strip_prefix(old.as_str()).unwrap_or_default()));
        }
    }
    // The project read again shows it (an empty collection is no item's, so only a scan knows of
    // it). The watcher isn't told its folder is ours: it would take what the command line does
    // beside it in the next seconds, a link made there, for ours too.
    st.pick = Pick::Collection(new_path.clone());
    st.refilter();
    st.rescan();
    tx.focus_when_shown(super::sidebar::row_key(&new_path), false);
}

/// The menu of the sidebar's collection `path`: New collection inside it, Rename, Cut, Copy,
/// Paste into it (as links too), then Move to Trash last in the danger colour.
pub fn menu(s: &mut App, path: &str, at: At) {
    let rows = Rows::new()
        .item(MenuItem::new("new", t::library_new_collection()).icon(&ic::FOLDER))
        .item(MenuItem::new("rename", t::library_rename_collection()))
        .group()
        .item(MenuItem::new("cut", t::cut()))
        .item(MenuItem::new("copy", t::copy()).icon(&ic::COPY))
        .item_if(super::clip::can_paste(s), MenuItem::new("paste", t::paste()))
        .item_if(super::clip::can_paste_link_in(s, true), MenuItem::new("paste-link", t::library_paste_link()))
        .group()
        .item(MenuItem::new("trash", t::library_move_to_trash()).icon(&ic::TRASH).danger())
        .done();
    let path = path.to_string();
    crate::own_menu::open(s, t::library_collections(), rows, at, move |s, picked, tx| match picked {
        "new" => start_new(s, tx, path.clone()),
        "rename" => start_rename(s, tx, path.clone()),
        "cut" => super::clip::take_collection(s, tx, Mode::Move, path.clone()),
        "copy" => super::clip::take_collection(s, tx, Mode::Copy, path.clone()),
        "paste" => {
            super::pick(s, Pick::Collection(path.clone()), tx);
            tx.request_paste();
        }
        "paste-link" => {
            super::pick(s, Pick::Collection(path.clone()), tx);
            super::clip::paste_link_command(s, tx);
        }
        "trash" => super::trash::delete_collection(s, &path, tx),
        _ => {}
    });
}

/// The menu of All items and the Collections heading: New collection at the top level, Paste there.
pub fn top_menu(s: &mut App, at: At) {
    if !super::ON_DISK {
        return;
    }
    let rows = Rows::new().item(MenuItem::new("new", t::library_new_collection()).icon(&ic::FOLDER)).item_if(super::clip::can_paste(s), MenuItem::new("paste", t::paste())).item_if(super::clip::can_paste_link_in(s, false), MenuItem::new("paste-link", t::library_paste_link())).done();
    crate::own_menu::open(s, t::library_collections(), rows, at, move |s, picked, tx| match picked {
        "new" => start_new(s, tx, String::new()),
        "paste" => {
            super::pick(s, Pick::All, tx);
            tx.request_paste();
        }
        "paste-link" => {
            super::pick(s, Pick::All, tx);
            super::clip::paste_link_command(s, tx);
        }
        _ => {}
    });
}

/// The row a name is typed in, at `depth` in the tree, and why the name can't be under it.
pub fn naming_row(st: &State, depth: usize, k: &rune_kit::Kit) -> Option<rune::El> {
    let n = st.collections.naming.as_ref()?;
    let r = rune_kit::shell::SidebarRow::new(if n.old.is_some() { t::library_rename_collection() } else { t::library_new_collection() })
        .icon(&ic::FOLDER)
        .depth(u8::try_from(depth).unwrap_or(u8::MAX))
        .renaming(&n.edit, edit_of, commit, cancel)
        .build(k)
        .key("lib-naming");
    let mut c = rune::col().w_full().child(r);
    if let Some(e) = &n.error {
        c = c.child(crate::chrome::inline_error("lib-naming-error", e.clone(), k).pl(8.0 + 16.0 * f32::from(u8::try_from(depth).unwrap_or(u8::MAX))).pr(8.0).py(4.0));
    }
    Some(c)
}

/// A collection's sidebar row: its menu on a right-click, and whether the keyboard is on it
/// (Cut, Copy and Delete then act on the collection).
pub fn row_events(r: rune::El, path: &str) -> rune::El {
    let (menu_path, focus_path) = (path.to_string(), path.to_string());
    r.on_secondary_press(move |s: &mut App, p: rune::PointerPress, _tx: &mut Tx| menu(s, &menu_path, p.into())).on_focus_change(move |s: &mut App, on: bool, _tx: &mut Tx| {
        let f = &mut s.library.collections.focused;
        if on {
            *f = Some(focus_path.clone());
        } else if f.as_deref() == Some(focus_path.as_str()) {
            *f = None;
        }
    })
}
