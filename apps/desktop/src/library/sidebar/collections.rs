//! New collection, Rename and the sidebar's menu on a collection (`lanti_library::collection`
//! does the folder work). The name is typed in place, in the sidebar row: a name no folder can
//! have, or one beside it already, is refused there with why under it, and the field stays with
//! what was typed (interaction.md: errors).

use crate::library::backend::moves::{self, Carry, NewName, Todo};
use crate::library::backend::trash;
use crate::library::field_editor::Typed;
use crate::library::export::{self, Scope};
use crate::library::{Pick, State, citing, clip, errors};
use crate::app::App;
use crate::own_menu::{At, Item as MenuItem, Rows};
use lanti_library::collection::{self, NameProblem};
use lanti_library::{Collection, Error};
use lanti_library::transfer::{Mode, What};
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
    /// Items to be linked in the new one once it is made.
    pub link: Vec<What>,
    pub typed: Typed,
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
        Some(n) => &mut n.typed.edit,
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
pub fn parts(path: &str) -> Collection {
    path.split('/').filter(|p| !p.is_empty()).map(str::to_string).collect()
}

/// The collection's own name.
pub fn name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// The collection it is in; none: the top.
pub fn parent(path: &str) -> Option<&str> {
    path.rsplit_once('/').map(|(up, _)| up)
}

/// The items under the collection `path` (it and below), by themselves or by a link.
pub fn items_under<'a>(s: &'a App, path: &str) -> Vec<&'a lanti_library::Item> {
    let Some(d) = &s.library.data else { return Vec::new() };
    let parts = parts(path);
    d.lib.items.iter().filter(|i| i.place_in(&parts).is_some() && !trash::hides(s, &i.dir)).collect()
}

/// New collection can run: the library shows a project, nothing else being typed.
pub fn can_create(s: &App) -> bool {
    crate::library::can_add(s) && s.library.collections.naming.is_none()
}

/// File ▸ New collection: inside the collection whose row has the keyboard, else the one
/// picked, else at the top level.
pub fn new_command(s: &mut App, tx: &mut Tx) {
    let parent = s.library.collections.focused.clone().or_else(|| s.library.pick.collection().map(str::to_string));
    start_new(s, tx, parent.unwrap_or_default());
}

impl State {
    /// The collection `path` and those above it unfolded, so the rows right under it show.
    pub(in crate::library) fn unfold(&mut self, path: Option<&str>) {
        let Some(folded) = self.current.as_ref().and_then(|root| self.folded.get_mut(root)) else { return };
        for path in std::iter::successors(path, |path| parent(path)) {
            folded.remove(path);
        }
    }
}

fn start_new(s: &mut App, tx: &mut Tx, parent: String) {
    begin(s, tx, parent, Vec::new());
}

/// The button by the Collections heading: a new one at the top level.
pub fn new_at_top(s: &mut App, tx: &mut Tx) {
    start_new(s, tx, String::new());
}

/// A new collection at the top level, with `link` in it by links once it is made.
pub(in crate::library) fn start_new_with(s: &mut App, tx: &mut Tx, link: Vec<What>) {
    begin(s, tx, String::new(), link);
}

fn begin(s: &mut App, tx: &mut Tx, parent: String, link: Vec<What>) {
    if !can_create(s) {
        return;
    }
    let st = &mut s.library;
    st.panes.side_open = true;
    // Its parent unfolds, so the field shows where the collection will be.
    st.unfold(Some(&parent));
    // At the top level it is the first row: in view by itself, it would be under the heading.
    if parent.is_empty() {
        tx.scroll_to_y(super::PLACES, 0.0);
    }
    st.collections.naming = Some(Naming { parent, old: None, link, typed: Typed::default() });
    tx.focus_when_shown(FIELD, false);
}

fn start_rename(s: &mut App, tx: &mut Tx, path: String) {
    if !can_create(s) {
        return;
    }
    let typed = Typed::selected(name(&path).to_string());
    let parent = parent(&path).unwrap_or_default().to_string();
    s.library.collections.naming = Some(Naming { parent, old: Some(path), link: Vec::new(), typed });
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
    let (name, parent, link) = (n.typed.words().to_string(), parts(&n.parent), n.link.clone());
    let old = n.old.as_deref().map(parts);
    // Unchanged: nothing to do.
    if old.as_ref().and_then(|o| o.last()) == Some(&name) {
        s.library.collections.naming = None;
        return;
    }
    if s.library.backend.moves.borrow().naming() {
        return;
    }
    let checked = match &old {
        None => collection::check_new(project, &parent, &name),
        Some(old) => collection::check_rename(project, old, &name),
    };
    let root = project.root.clone();
    if let Err(p) = checked {
        if let Some(n) = &mut s.library.collections.naming {
            n.typed.fail(problem_words(p));
        }
        return;
    }
    moves::start(s, Todo::Name(NewName { root, parent, old, name, link }));
}

/// The collection is there under its name, and picked if the keyboard is still in its field; or
/// why not.
pub fn named(s: &mut App, n: &NewName, r: Result<(), Error>, tx: &mut Tx) {
    // Esc closed the field meanwhile, or another project shows: what is done is done, but it isn't
    // gone to.
    let here = s.library.data.as_ref().is_some_and(|d| d.lib.project.root == n.root);
    // The one renamed has its new name in the field too by now (`moved`).
    let old = n.old.as_ref().map(|old| if r.is_ok() { n.path() } else { old.clone() });
    let open = here && s.library.collections.naming.as_ref().is_some_and(|x| parts(&x.parent) == n.parent && x.old.as_deref().map(parts) == old);
    if let Err(e) = r {
        let why = errors::why(&e);
        match &mut s.library.collections.naming {
            Some(x) if open => x.typed.fail(why),
            _ => s.library.failed = Some(crate::library::Failed { title: why, details: None, shown: false }),
        }
        return;
    }
    if !n.link.is_empty() {
        moves::run(s, Todo::Carry(Carry { mode: Mode::Link, from: n.root.clone(), to: n.root.clone(), what: n.link.clone(), out_of: None, collection: n.path(), paste: false }));
    }
    if !here {
        return;
    }
    let st = &mut s.library;
    let new_path = n.path().join("/");
    if open {
        st.collections.naming = None;
        // It may have waited for a long copy: whoever went on elsewhere meanwhile stays there.
        if tx.focused() == Some(FIELD) {
            st.pick = Pick::Collection(new_path.clone());
            tx.focus_when_shown(crate::library::sidebar::row_key(&new_path), false);
        }
    }
    // The project is being read again, which shows it (an empty collection is no item's, so only a
    // scan knows of it). A new one has nothing in it until then; the one renamed, what it had.
    if n.old.is_none() {
        st.refilter();
    }
}

/// The menu of the sidebar's collection `path`: New collection inside it, Rename, Cut, Copy,
/// Paste into it (as links too), Export, then Move to Trash last in the danger colour.
pub fn menu(s: &mut App, path: &str, at: At) {
    let rows = Rows::new()
        .item(MenuItem::new("new", t::library_new_collection()).icon(&ic::FOLDER))
        .item(MenuItem::new("rename", t::library_rename_collection()))
        .group()
        .item(MenuItem::new("cut", t::cut()))
        .item(MenuItem::new("copy", t::copy()).icon(&ic::COPY))
        .item_if(clip::can_paste(s), MenuItem::new("paste", t::paste()))
        .item_if(clip::can_paste_link_in(s, true), MenuItem::new("paste-link", t::library_paste_link()))
        .group()
        .item(citing::scope_row())
        .item(export::menu())
        .group()
        .item(MenuItem::new("trash", trash::words::MOVE.text()).icon(&ic::TRASH).danger())
        .done();
    let path = path.to_string();
    crate::own_menu::open(s, t::library_collections(), rows, at, move |s, picked, tx| match picked {
        "new" => start_new(s, tx, path.clone()),
        "rename" => start_rename(s, tx, path.clone()),
        "cut" => clip::take_collection(s, tx, Mode::Move, path.clone()),
        "copy" => clip::take_collection(s, tx, Mode::Copy, path.clone()),
        "paste" => {
            crate::library::pick(s, Pick::Collection(path.clone()), tx);
            tx.request_paste();
        }
        "paste-link" => {
            crate::library::pick(s, Pick::Collection(path.clone()), tx);
            clip::paste_link_command(s, tx);
        }
        "trash" => trash::delete_collection(s, &path, tx),
        _ => {
            if !citing::picked(s, picked, |_| Scope::Collection(path.clone())) {
                export::pick(s, picked, |_| Scope::Collection(path.clone()), tx);
            }
        }
    });
}

/// The menu of All items and the Collections heading: New collection at the top level, Paste there,
/// Export of the whole project.
pub fn top_menu(s: &mut App, at: At) {
    if !crate::library::ON_DISK {
        return;
    }
    let rows = Rows::new().item(MenuItem::new("new", t::library_new_collection()).icon(&ic::FOLDER)).item_if(clip::can_paste(s), MenuItem::new("paste", t::paste())).item_if(clip::can_paste_link_in(s, false), MenuItem::new("paste-link", t::library_paste_link())).group().item(citing::scope_row()).item(export::menu()).done();
    crate::own_menu::open(s, t::library_collections(), rows, at, move |s, picked, tx| match picked {
        "new" => new_at_top(s, tx),
        "paste" => {
            crate::library::pick(s, Pick::All, tx);
            tx.request_paste();
        }
        "paste-link" => {
            crate::library::pick(s, Pick::All, tx);
            clip::paste_link_command(s, tx);
        }
        _ => {
            if !citing::picked(s, picked, |_| Scope::Project) {
                export::pick(s, picked, |_| Scope::Project, tx);
            }
        }
    });
}

/// The row a name is typed in, at `depth` in the tree, and why the name can't be under it.
pub fn naming_row(st: &State, depth: usize, k: &rune_kit::Kit) -> Option<rune::El> {
    let n = st.collections.naming.as_ref()?;
    let r = rune_kit::shell::SidebarRow::new(if n.old.is_some() { t::library_rename_collection() } else { t::library_new_collection() })
        .icon(&ic::FOLDER)
        .depth(u8::try_from(depth).unwrap_or(u8::MAX))
        .renaming(&n.typed.edit, edit_of, commit, cancel)
        .build(k)
        .key("lib-naming");
    let mut c = rune::col().w_full().child(r);
    if let Some(e) = n.typed.error() {
        c = c.child(crate::chrome::inline_error("lib-naming-error", e.to_string(), k).pl(8.0 + 16.0 * f32::from(u8::try_from(depth).unwrap_or(u8::MAX))).pr(8.0).py(4.0));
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
