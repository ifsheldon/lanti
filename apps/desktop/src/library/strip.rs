//! The library's tab, the shelf's and the reference files' in the window's strip: before the
//! documents' and never closed (but for the files').

use super::{ON_DISK, TAB, projects, reffile, shelf};
use crate::app::App;

/// The library's tab: pinned first, an icon with its name in the tooltip, never closed. Pinned,
/// the strip keeps it in a partition of its own, so no tab or group is dragged before it; it has
/// no tab menu, so it never joins a group. In the vertical rail, unless folded to icons, its name
/// beside the icon, painted as the documents' are (`chrome::strip`).
///
/// The shelf's is the second, the same way.
pub fn tab_items<'a>(s: &App, k: &'a rune_kit::Kit, vertical: bool, compact: bool) -> Vec<rune_kit::shell::TabItem<'a, App>> {
    let mut tabs = vec![tab_item(TAB, reader_i18n::t::library_tab(), &rune_theme_opencode::icons::ARCHIVE, shown(s), k, vertical, compact)];
    if ON_DISK {
        tabs.push(tab_item(shelf::TAB, reader_i18n::t::library_shelf_tab(), &shelf::ICON, shelf::shown(s), k, vertical, compact));
    }
    tabs.extend(reffile::tab_items(s, k, vertical, compact));
    tabs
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
    home(s).then(|| reffile::tab_shown(s).unwrap_or_else(|| if s.library.shelf.on { shelf::TAB } else { TAB }.to_string()))
}

/// The name of the one showing, or that would with no document open.
pub fn tab_name(s: &App) -> String {
    reffile::tab_name(s).unwrap_or_else(|| if s.library.shelf.on { reader_i18n::t::library_shelf_tab() } else { reader_i18n::t::library_tab() }.to_string())
}

/// The name of the project it shows.
pub fn shown_project(s: &App) -> Option<String> {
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

fn tab_item<'a>(id: &'static str, name: &'static str, icon: &'static rune::Icon, on: bool, k: &'a rune_kit::Kit, vertical: bool, compact: bool) -> rune_kit::shell::TabItem<'a, App> {
    let item = rune_kit::shell::TabItem::new(id, if vertical { "" } else { name }).icon(icon).pinned(true).closable(false).allow_drop_onto(false);
    if vertical { named(item.help(name), name.to_string(), on, k, compact) } else { item }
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

/// Whether the library or the shelf is the tab showing: picked, or no document is open.
pub fn home(s: &App) -> bool {
    s.library.shown || s.tabs.is_empty()
}

/// Whether the library is the tab showing.
pub fn shown(s: &App) -> bool {
    home(s) && !s.library.shelf.on && s.library.files.on.is_none()
}

/// To the library tab.
pub fn show(s: &mut App) {
    reffile::put_away(s);
    s.library.shelf.on = false;
    if !s.library.shown {
        s.library.shown = true;
        s.search_open = false;
        s.goto_open = false;
        // As behind another tab: a page flung on a touchpad stops where it is.
        if let Some(t) = s.tabs.get_mut(s.active) {
            t.view.stop_scroll_motion();
        }
    }
}

/// Away from the library, to the document tab `App::activate` or an open goes to: true when
/// the library was showing.
pub fn leave(s: &mut App) -> bool {
    if !s.library.shown {
        return false;
    }
    reffile::put_away(s);
    s.library.shown = false;
    s.reveal_tab = true;
    crate::tiles::sync(s);
    true
}

/// Ctrl+Tab and Ctrl+Shift+Tab through the library and the shelf too, and the reference files, the tabs
/// before the documents'. True when it moved.
pub fn step_tab(s: &mut App, forward: bool) -> bool {
    let ours = before_documents(s);
    let all = ours + s.tabs.len();
    let at = match reffile::shown_at(s) {
        Some(i) => PINNED + i,
        None if home(s) => usize::from(s.library.shelf.on),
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
