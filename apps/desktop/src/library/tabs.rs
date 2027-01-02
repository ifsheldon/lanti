//! The library's tab, the shelf's and the reference files' in the window's strip: before the
//! documents' and never closed (but for the files').

use super::sidebar::projects;
use super::{ON_DISK, TAB, annotations, go_to, reffile, shelf};
use crate::app::App;
use crate::own_menu::{Item as MenuItem, Rows};
use rune::Tx;
use std::path::PathBuf;

/// One of our tabs, as the row of tabs paints it (`chrome::horizontal_strip`).
pub struct RowTab {
    pub id: String,
    pub name: String,
    pub help: String,
    pub icon: &'static rune::Icon,
    pub status: Option<rune_kit::shell::TabItemStatus>,
    /// The library's and the shelf's: an icon alone, first, and never closed.
    pub pinned: bool,
}

/// The library's tab: pinned first, an icon with its name in the tooltip, never closed. Pinned,
/// the strip keeps it in a partition of its own, so no tab or group is dragged before it; it has
/// no tab menu, so it never joins a group. The shelf's is the second, the same way. Then the
/// reference files'.
pub fn row_tabs(s: &App) -> Vec<RowTab> {
    let pinned = |(id, name, icon): (&str, &str, &'static rune::Icon)| RowTab { id: id.into(), name: name.into(), help: name.into(), icon, status: None, pinned: true };
    ours().map(pinned).chain(reffile::row_tabs(s)).collect()
}

/// The pinned tabs' ids, names and icons.
fn ours() -> impl Iterator<Item = (&'static str, &'static str, &'static rune::Icon)> {
    let shelf = ON_DISK.then(|| (shelf::TAB, reader_i18n::t::library_shelf_tab(), &shelf::ICON));
    std::iter::once((TAB, reader_i18n::t::library_tab(), &rune_theme_opencode::icons::ARCHIVE)).chain(shelf)
}

/// The same tabs in the vertical rail: unless it is folded to icons, each one's name beside its
/// icon, painted as the documents' are (`chrome::strip`).
pub fn tab_items<'a>(s: &App, k: &'a rune_kit::Kit, compact: bool) -> Vec<rune_kit::shell::TabItem<'a, App>> {
    let shown = tab_shown(s);
    let pinned = ours().map(|(id, name, icon)| tab_item(id, name, icon, shown.as_deref() == Some(id), k, compact));
    pinned.chain(reffile::tab_items(s, k, compact)).collect()
}

/// The project tab `id`'s paper shows in, and its item's folder: the project shown when the item is
/// in it, by a link too, else the one it is itself in, if the app knows it.
fn paper_in(s: &App, id: u64) -> Option<(PathBuf, PathBuf)> {
    let i = s.tabs.iter().position(|t| t.id == id)?;
    let dir = &annotations::mode(s, i)?.dir;
    let st = &s.library;
    let here = st.data.as_ref().filter(|d| !st.stale() && d.at(dir).is_some()).map(|d| d.lib.project.root.clone());
    let root = here.or_else(|| st.projects.iter().map(|p| &p.path).filter(|p| dir.starts_with(p)).max_by_key(|p| p.components().count()).cloned())?;
    Some((root, dir.clone()))
}

/// The tab menu's rows for tab `id`: a paper's, its item in the library.
pub fn menu_items(s: &App, id: u64, rows: Rows) -> Rows {
    rows.item_if(paper_in(s, id).is_some(), MenuItem::new("library-show", reader_i18n::t::library_shelf_show()).icon(&rune_theme_opencode::icons::ARCHIVE))
}

/// A row of [`menu_items`] picked; false for any other.
pub fn menu_pick(s: &mut App, id: u64, picked: &str, tx: &mut Tx) -> bool {
    if picked != "library-show" {
        return false;
    }
    if let Some((root, dir)) = paper_in(s, id) {
        go_to(s, &root, &dir, tx);
    }
    true
}

/// How many tabs those are.
const PINNED: usize = if ON_DISK { 2 } else { 1 };

/// How many tabs come before the documents' in the strip: the pinned ones and the reference
/// files' (`reffile`).
pub fn before_documents(s: &App) -> usize {
    PINNED + reffile::count(s)
}

/// A tab dragged from `from` to `to`, places in the strip: each kind moves among its own.
pub fn move_tab(s: &mut App, from: usize, to: usize) {
    let ours = before_documents(s);
    match from {
        _ if from >= ours => s.move_tab(from - ours, to.max(ours) - ours),
        _ if from >= PINNED => reffile::move_tab(s, from - PINNED, to.clamp(PINNED, ours - 1) - PINNED),
        _ => {}
    }
}

/// The id of the one showing, when no document is.
pub fn tab_shown(s: &App) -> Option<String> {
    match front(s)? {
        Front::Library => Some(TAB.to_string()),
        Front::Shelf => Some(shelf::TAB.to_string()),
        Front::File(_) => reffile::tab_shown(s),
    }
}

/// The name of the one showing, or that would with no document open.
pub fn tab_name(s: &App) -> String {
    match s.library.strip.front {
        Front::Library => reader_i18n::t::library_tab().to_string(),
        Front::Shelf => reader_i18n::t::library_shelf_tab().to_string(),
        Front::File(_) => reffile::tab_name(s).unwrap_or_default(),
    }
}

/// What the window is called while one of them shows: a reference file's name, else the project's.
pub fn window_title(s: &App) -> String {
    reffile::tab_name(s).or_else(|| shown_project(s)).unwrap_or_else(|| tab_name(s))
}

/// The name of the project it shows.
pub(super) fn shown_project(s: &App) -> Option<String> {
    let root = s.library.current.as_ref()?;
    s.library.projects.iter().find(|p| &p.path == root).map(projects::project_name)
}

/// A press on the tab `id`: true when it is one of these.
pub fn select_tab(s: &mut App, id: &str) -> bool {
    match id {
        TAB => show(s),
        shelf::TAB => shelf::show(s),
        _ => return reffile::select_tab(s, id),
    }
    crate::settings::close(s);
    true
}

fn tab_item<'a>(id: &'static str, name: &'static str, icon: &'static rune::Icon, on: bool, k: &'a rune_kit::Kit, compact: bool) -> rune_kit::shell::TabItem<'a, App> {
    let item = rune_kit::shell::TabItem::new(id, "").icon(icon).pinned(true).closable(false).allow_drop_onto(false).help(name);
    named(item, name.to_string(), on, k, compact)
}

/// A tab in the vertical rail: its name beside its icon, unless folded to icons.
pub(super) fn named<'a>(item: rune_kit::shell::TabItem<'a, App>, name: String, on: bool, k: &'a rune_kit::Kit, compact: bool) -> rune_kit::shell::TabItem<'a, App> {
    let color = if on { k.c.text_strong } else { k.c.text_base };
    item.decorate(move |e, _| {
        let e = e.label(name.clone());
        if compact {
            return e;
        }
        let label = rune::text(name).font(k.ty.ui_compact).color(color).truncate_middle().w_full().a11y_hidden();
        e.child(rune::row().pin(Some(32.0), Some(0.0), Some(26.0), Some(0.0)).center_y().child(label))
    })
}

/// One of our tabs, the last of them picked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Front {
    #[default]
    Library,
    Shelf,
    /// A reference file's, by its tab's id.
    File(u64),
}

/// Which tab shows, as far as it is ours to say: asked of [`front`], changed by [`go`] and [`leave`].
#[derive(Default)]
pub struct Strip {
    front: Front,
    /// It was picked over the documents'. With none open it shows anyway.
    over: bool,
}

/// Which of our tabs shows: picked, or no document is open.
pub(super) fn front(s: &App) -> Option<Front> {
    (s.library.strip.over || s.tabs.is_empty()).then_some(s.library.strip.front)
}

/// Whether one of our tabs shows, not a document's.
pub fn home(s: &App) -> bool {
    front(s).is_some()
}

/// Whether the library is the tab showing.
pub fn shown(s: &App) -> bool {
    front(s) == Some(Front::Library)
}

/// To the library tab.
pub fn show(s: &mut App) {
    go(s, Front::Library);
}

/// To one of our tabs. What is being typed in a reference file is written, as on leaving a field.
pub(super) fn go(s: &mut App, to: Front) {
    reffile::commit(s);
    if !s.library.strip.over {
        // As on leaving a document's tab for another: what is typed on its page is in it before it is
        // behind. What can't be (no font has it) keeps the page where it is.
        if !crate::edit::markup::leave_tab(s) {
            return;
        }
        crate::link_preview::dismiss(s);
        s.stop_key_scroll();
        s.clear_finger();
        s.library.strip.over = true;
        s.search_open = false;
        s.goto_open = false;
        // As behind another tab: a page flung on a touchpad stops where it is.
        if let Some(t) = s.tabs.get_mut(s.active) {
            t.view.stop_scroll_motion();
        }
    }
    s.library.strip.front = to;
}

/// Away from our tabs, to the document tab `App::activate` or an open goes to: true when
/// one of them was showing over it.
pub fn leave(s: &mut App) -> bool {
    if !s.library.strip.over {
        return false;
    }
    reffile::commit(s);
    // Closing the last document goes back to the library or the shelf, not to a file.
    if matches!(s.library.strip.front, Front::File(_)) {
        s.library.strip.front = Front::Library;
    }
    s.library.strip.over = false;
    s.reveal_tab = true;
    crate::tiles::sync(s);
    true
}

/// Ctrl+Tab and Ctrl+Shift+Tab through the library and the shelf too, and the reference files, the tabs
/// before the documents'. True when it moved.
pub fn step_tab(s: &mut App, forward: bool) -> bool {
    let ours = before_documents(s);
    let all = ours + s.tabs.len();
    let at = match front(s) {
        Some(Front::Library) => 0,
        Some(Front::Shelf) => 1,
        Some(Front::File(id)) => PINNED + reffile::place(s, id).unwrap_or_default(),
        None => ours + s.active,
    };
    let to = if forward { (at + 1) % all } else { (at + all - 1) % all };
    match to {
        0 => show(s),
        _ if to < PINNED => shelf::show(s),
        _ if to < ours => reffile::show_at(s, to - PINNED),
        _ if at >= ours => return false,
        _ if to - ours == s.active => {
            leave(s);
        }
        _ => s.activate(to - ours),
    }
    true
}
