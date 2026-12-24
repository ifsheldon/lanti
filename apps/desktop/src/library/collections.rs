//! New collection, Rename and the sidebar's menu on a collection (`lanti_library::collection`
//! does the folder work). The name is typed in place, in the sidebar row: a name no folder can
//! have, or one beside it already, is refused there with why under it, and the field stays with
//! what was typed (interaction.md: errors).

use super::moves::{self, NewName, Todo};
use super::{Pick, State};
use crate::app::App;
use crate::own_menu::{At, Item as MenuItem, Rows};
use lanti_library::collection::{self, NameProblem};
use lanti_library::Error;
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

// A collection's path as the sidebar has it: `a/b`; empty: the top.

/// The folders `path` goes through.
pub(super) fn parts(path: &str) -> Vec<String> {
    path.split('/').filter(|p| !p.is_empty()).map(str::to_string).collect()
}

/// The collection's own name.
pub(super) fn name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// The collection it is in; none: the top.
pub(super) fn parent(path: &str) -> Option<&str> {
    path.rsplit_once('/').map(|(up, _)| up)
}

/// Where the collection `path` is once `from`, itself or one above it, is `to`.
pub(super) fn moved_to(path: &str, from: &str, to: &str) -> Option<String> {
    path.strip_prefix(from).filter(|r| r.is_empty() || r.starts_with('/')).map(|r| format!("{to}{r}"))
}

/// The items under the collection `path` (it and below), by themselves or by a link.
pub(super) fn items_under<'a>(s: &'a App, path: &str) -> Vec<&'a lanti_library::Item> {
    let Some(d) = &s.library.data else { return Vec::new() };
    let parts = parts(path);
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

impl State {
    /// The collections above `path` unfolded, so its row shows.
    pub(super) fn unfold_to(&mut self, path: &str) {
        for up in std::iter::successors(parent(path), |up| parent(up)) {
            self.folded.remove(up);
        }
    }
}

fn start_new(s: &mut App, tx: &mut Tx, parent: String) {
    if !can_create(s) {
        return;
    }
    let st = &mut s.library;
    st.panes.side_open = true;
    // Its parent unfolds, so the field shows where the collection will be.
    st.folded.remove(&parent);
    st.unfold_to(&parent);
    st.collections.naming = Some(Naming { parent, old: None, edit: TextEdit::new(""), error: None });
    tx.focus_when_shown(FIELD, false);
}

fn start_rename(s: &mut App, tx: &mut Tx, path: String) {
    if !can_create(s) {
        return;
    }
    let name = name(&path);
    let mut edit = TextEdit::new(name);
    edit.set_selection(0, name.len());
    let parent = parent(&path).unwrap_or_default().to_string();
    s.library.collections.naming = Some(Naming { parent, old: Some(path), edit, error: None });
    tx.focus_when_shown(FIELD, false);
}

pub fn cancel(s: &mut App, _tx: &mut Tx) {
    s.library.collections.naming = None;
}



/// Return in the field: the collection made or renamed (`moves`, on a thread: it may have to wait
/// for another writer), or why not, under the field.
pub fn commit(s: &mut App, _tx: &mut Tx) {
    let Some(n) = &s.library.collections.naming else { return };
    let Some(d) = &s.library.data else { return };
    let project = &d.lib.project;
    let (name, parent) = (n.edit.text.trim().to_string(), parts(&n.parent));
    let old = n.old.as_deref().map(parts);
    // Unchanged: nothing to do.
    if old.as_ref().and_then(|o| o.last()) == Some(&name) {
        s.library.collections.naming = None;
        return;
    }
    if s.library.back.moves.borrow().naming() {
        return;
    }
    let checked = match &old {
        None => collection::check_new(project, &parent, &name),
        Some(old) => collection::check_rename(project, old, &name),
    };
    let root = project.root.clone();
    if let Err(p) = checked {
        if let Some(n) = &mut s.library.collections.naming {
            n.error = Some(problem_words(p));
        }
        return;
    }
    moves::start(s, Todo::Name(NewName { root, parent, old, name }));
}

/// The collection is there under its name, and picked if the keyboard is still in its field; or
/// why not.
pub(super) fn named(s: &mut App, n: &NewName, r: Result<(), Error>, tx: &mut Tx) {
    // Esc closed the field meanwhile, or another project shows: what is done is done, but it isn't
    // gone to.
    let here = s.library.data.as_ref().is_some_and(|d| d.lib.project.root == n.root);
    let open = here && s.library.collections.naming.as_ref().is_some_and(|x| parts(&x.parent) == n.parent && x.old.as_deref().map(parts) == n.old);
    if let Err(e) = r {
        let why = super::why::why(&e);
        match &mut s.library.collections.naming {
            Some(x) if open => x.error = Some(why),
            _ => s.library.failed = Some(super::Failed { title: why, details: None, shown: false }),
        }
        return;
    }
    if !here {
        return;
    }
    let st = &mut s.library;
    let new_path = n.parent.iter().chain([&n.name]).map(String::as_str).collect::<Vec<_>>().join("/");
    if let Some(old) = n.old.as_ref().map(|o| o.join("/")) {
        // What was folded under the old name stays folded under the new.
        let under = |f: &str| moved_to(f, &old, &new_path);
        st.folded = std::mem::take(&mut st.folded).into_iter().map(|f| under(&f).unwrap_or(f)).collect();
        if let Pick::Collection(c) = &mut st.pick
            && let Some(to) = under(c)
        {
            *c = to;
        }
    }
    if open {
        st.collections.naming = None;
        // It may have waited for a long copy: whoever went on elsewhere meanwhile stays there.
        if tx.focused() == Some(FIELD) {
            st.pick = Pick::Collection(new_path.clone());
            tx.focus_when_shown(super::sidebar::row_key(&new_path), false);
        }
    }
    // The project is being read again, which shows it (an empty collection is no item's, so only a
    // scan knows of it).
    st.refilter();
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
