//! The library tab's body (visual.md 7.1): the sidebar on the window's colour, then a frame as
//! the reader's, with the search bar on the window's colour over the table and the details pane
//! on the surface colour. The sidebar and the details pane are as wide as the person dragged them
//! (within visual.md's ranges), and either can be put away from the bar.
//!
//! Files dropped anywhere on the table go into the collection picked (else the top); on a
//! collection's row in the sidebar, into that one; on an item, to it (`ingest::drop_on_item`);
//! on another project's row, into that project; on the details column, opened only. While they're
//! dragged, a layer says which (`drop_layer`).

use super::annotations::exchange;
use super::backend::{remember, undo};
use super::first_run::{self, welcome};
use super::ingest::{self, by_hand, folder, zotero};
use super::table::{self, filters, items, picking, relating, row_drag, row_menu, rows, tagging, unreadable};
use super::{Load, Pick, SEARCH, citing, details, drop_layer, export, kit, links, merging, notice, project_file, shelf, sidebar, without};
use crate::app::App;
use crate::tokens;
use reader_i18n::t;
use rune::{Align, El, Tx, col, el, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, IconButton, IconButtonVariant, Kit};
use rune_theme_opencode::icons as ic;

/// The width a body `width` wide leaves the table beside the panes shown.
fn table_width(s: &App, width: f32, side: bool, detail: bool) -> f32 {
    let p = &s.library.panes;
    width - 2.0 * crate::chrome::INSET - if side { p.side } else { 0.0 } - if detail { p.detail } else { 0.0 }
}

/// Which panes show in a window `width` wide: as the person left them while the table keeps its
/// narrowest width; below that the details pane goes first, then the sidebar (visual.md 7: the
/// table is the content). Their settings stay: widen the window and they come back.
pub fn panes_shown(s: &App, width: f32) -> (bool, bool) {
    let p = &s.library.panes;
    let room = |side: bool, detail: bool| table_width(s, width, side, detail);
    // Before the window's size is known (0), as set.
    if width <= 0.0 || room(p.side_open, p.detail_open) >= kit::TABLE_MIN {
        return (p.side_open, p.detail_open);
    }
    // An item being filled in by hand has nowhere else to be typed into: the table gives way.
    if p.detail_open && s.library.selected_item().is_some_and(|i| by_hand::unfinished(s, i)) {
        return (false, true);
    }
    if p.side_open && room(true, false) >= kit::TABLE_MIN {
        return (true, false);
    }
    (false, p.detail_open && room(false, true) >= kit::TABLE_MIN)
}

pub fn body(s: &App, k: &Kit, dark: bool, width: f32) -> El {
    let body = content(s, k, dark, width);
    // Under Settings: neither Tab nor a screen reader finds what it covers, as with a document's.
    if s.settings.open { body.inert().a11y_hidden() } else { body }
}

fn content(s: &App, k: &Kit, dark: bool, width: f32) -> El {
    if super::reffile::shown(s) {
        return super::reffile::body(s, k, dark, width);
    }
    if shelf::shown(s) {
        return shelf::body(s, k, dark, width);
    }
    if let Some(at) = welcome::up(s) {
        return kit::frame(welcome::screen(s, at, k, dark), k, false);
    }
    let st = &s.library;
    let (side, detail) = panes_shown(s, width);
    // The sidebar put away shows over the frame's start for a drag (`drop_layer`).
    let floating = if side { None } else { drop_layer::floating_sidebar(s, k) };
    let left = if floating.is_some() { (st.panes.side - crate::chrome::INSET).max(0.0) } else { 0.0 };
    let inner = match &st.load {
        // The welcome's, above.
        Load::NoProject => el(),
        Load::Missing(path) => first_run::missing(path, k, dark),
        Load::Failed { path, why, settings } => failed(path, why, *settings, k),
        Load::Loading | Load::Ready => table_area(s, k, dark, (side, detail), table_width(s, width, side, detail), left),
    };
    // Without the sidebar the frame brings its own row and insets (`frame`).
    if !side {
        return drop_layer::body(kit::frame(inner, k, false).children(floating));
    }
    let sidebar = drop_layer::sidebar(sidebar::sidebar(s, k).child(kit::handle("library-side-handle", false)), s, k);
    drop_layer::body(row().key("body").w_full().grow(1.0).min_h(0.0).pt(crate::chrome::INSET).pb(crate::chrome::INSET).instant_changes().child(sidebar).child(kit::frame(inner, k, true)))
}

/// Whether the library's sidebar shows in a body `width` wide: the vertical tab rail draws its
/// quiet divider beside it, as beside a document's sidebar (`rail::body`).
pub fn sidebar_shown(s: &App, width: f32) -> bool {
    super::shown(s) && panes_shown(s, width).0
}

/// The search bar, the table and the details pane (when it shows: `panes_shown`); the pills over
/// them; during a drag, the layer over them (`left`: what a floating sidebar covers). `table_w`:
/// the table's width.
fn table_area(s: &App, k: &Kit, dark: bool, (side, detail): (bool, bool), table_w: f32, left: f32) -> El {
    let st = &s.library;
    let tk = tokens::tokens(dark);
    let mut middle = row().key("library-main").w_full().grow(1.0).min_h(0.0).fill(tk.bg_surface);
    let pending = !rows::pending(s).is_empty();
    let main = match &st.data {
        // Progress once the project shown before has gone (`super::KEEP_SHOWN`), not at once.
        None if st.asked.is_some_and(|a| a.elapsed() >= super::KEEP_SHOWN) && matches!(st.load, Load::Loading) => {
            col().key("library-loading").w_full().grow(1.0).center().child(rune_kit::Spinner::new().size(16.0).color(k.c.icon_muted).build(k))
        }
        None => el().grow(1.0),
        Some(d) if d.rows.is_empty() && !pending => unreadable::screen(s, k).unwrap_or_else(|| kit::empty(t::library_empty_title(), t::library_empty(), Some(first_paper(k)), k)),
        Some(_) if st.visible.is_empty() && !pending => no_match(s, k),
        Some(_) => items::items(s, k, dark, table_w),
    };
    let list = col().key("library-list").grow(1.0).h_full().min_w(0.0).children(unreadable::strip(s, k)).children(project_file::strip(s, k)).children(links::strip(s, k)).children(project_file::missing(s, k)).children(st.data.as_ref().and_then(|_| filters::strip(s, k))).child(main);
    // A right-click where there's no row or header: the list's own menu.
    middle = middle.child(list.on_secondary_press(|s: &mut App, p: rune::PointerPress, _tx: &mut Tx| row_menu::open_blank(s, p.into())));
    // The details pane once there are items to pick.
    if detail && st.data.as_ref().is_some_and(|d| !d.rows.is_empty()) {
        middle = middle.child(details::panel(s, k, dark).child(kit::handle("library-detail-handle", true)));
    }
    // Under a bibliography's window a click on Undo would only close it: they are in it then.
    let undone = if citing::window_open(s) { Vec::new() } else { undo::pills(s, k) };
    let below: Vec<El> = notice::pill(s, k).into_iter().chain(undone).chain(kit::failed_pill(s, k)).collect();
    let pills = crate::chrome::pills(&[], below, 16.0, k);
    let area = col()
        .key("library")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        // Files dropped on the table, its bar or the details pane: into the collection picked,
        // else the top (the open-only zone, over the details pane during a drag, takes its own).
        .on_drop_files(|s: &mut App, files: &[std::path::PathBuf], _tx: &mut Tx| {
            s.drop_hover = false;
            s.library.drop_at = None;
            ingest::drop_files(s, files, None);
        })
        .accepts_drag(|s: &App, paths: &[std::path::PathBuf]| super::can_add(s) && ingest::accepts(paths));
    drop_layer::zone(area, drop_layer::Zone::Table).child(toolbar(s, k, side, detail)).child(middle).children(ingest::dialogs::add_field(s, k)).children(pills).children(drop_layer::frame_layer(s, k, dark, left))
}

/// The bar over the table, on the window's colour (visual.md 7.1): the sidebar's toggle, the
/// search field and the Filter button, how far adding is, the number of items shown, Add…, the details pane's toggle.
fn toolbar(s: &App, k: &Kit, side_shown: bool, detail_shown: bool) -> El {
    let c = &k.c;
    let st = &s.library;
    let field = table::search(&st.search, SEARCH, t::library_search(), |s: &mut App| Some(&mut s.library.search), super::search_changed, rows::step, k)
        // Return opens.
        .on_submit(super::open_selected);
    let search = table::search_box("library-search-box", field, k).children(recent_button(s, k));
    let shown = st.data.as_ref().map(|d| {
        let n = d.rows.len().saturating_sub(st.out.total);
        if st.visible.len() == n { t::library_items(n as u64) } else { t::library_items_of(st.visible.len() as u64, n as u64) }
    });
    // Adding several: how far, quietly, and Stop (what hasn't started is dropped).
    let progress = st.ingest.progress.map(|(at, of)| {
        let stop = IconButton::new(&ic::XMARK_SMALL).variant(IconButtonVariant::GhostMuted).control_size(ControlSize::Small).help(t::library_stop_adding()).on_press(|s: &mut App| ingest::cancel(s)).build(k).key("library-stop-adding");
        row().key("library-progress").gap(2.0).center_y().child(rune_kit::Spinner::new().size(12.0).color(c.icon_muted).build(k)).child(text(t::library_adding(at as u64, of as u64)).font(k.ty.small.features(crate::chrome::TNUM)).color(c.text_muted).pl(4.0)).child(stop)
    });
    let ready = st.data.is_some();
    let side = (!side_shown).then(|| kit::pane_toggle("library-show-sidebar", &ic::LAYOUT_LEFT, t::library_show_sidebar(), |s, _| kit::set_pane(s, false, true), k));
    let detail = st.data.as_ref().is_some_and(|d| !d.rows.is_empty()).then(|| {
        let (help, icon): (&str, &'static rune::Icon) = if detail_shown { (t::library_hide_details(), &ic::LAYOUT_RIGHT_FULL) } else { (t::library_show_details(), &ic::LAYOUT_RIGHT) };
        // Shown while the window is too narrow for both panes: the sidebar makes way for it.
        if detail_shown { kit::pane_toggle("library-details-toggle", icon, help, |s, _| kit::set_pane(s, true, false), k) } else if st.panes.detail_open { kit::pane_toggle("library-details-toggle", icon, help, |s, _| kit::set_pane(s, false, false), k) } else { kit::pane_toggle("library-details-toggle", icon, help, |s, _| kit::set_pane(s, true, true), k) }
    });
    let filter = st.data.as_ref().is_some_and(|d| !d.rows.is_empty()).then(|| filters::button(s, k));
    let hide_side = (side_shown && ready).then(|| kit::pane_toggle("library-hide-sidebar", &ic::LAYOUT_LEFT_FULL, t::library_hide_sidebar(), |s, _| kit::set_pane(s, false, false), k));
    let add = (ready && super::ON_DISK).then(|| Button::new(t::library_add()).variant(ButtonVariant::Neutral).control_size(ControlSize::Small).icon(&ic::PLUS).on_press(ingest::open_field).build(k).key("library-add"));
    let new = (ready && super::ON_DISK).then(|| {
        IconButton::new(&by_hand::NEW)
            .variant(IconButtonVariant::GhostMuted)
            .control_size(ControlSize::Small)
            .help(t::library_new_item())
            .expanded(crate::own_menu::open_under(s, by_hand::BUTTON))
            .on_press(|s: &mut App| by_hand::menu(s))
            .build(k)
            .key(by_hand::BUTTON)
    });
    row()
        .key("library-toolbar")
        .role("toolbar")
        .w_full()
        .h(crate::chrome::TOOLBAR_H)
        .px(8.0)
        .gap(8.0)
        .center_y()
        .border_sides([0.0, 0.0, 1.0, 0.0], c.border_weak)
        .children(hide_side)
        .children(side)
        .child(search)
        .children(filter)
        .child(el().grow(1.0))
        .children(progress)
        .children(shown.map(|w| text(w).font(k.ty.small.features(crate::chrome::TNUM)).color(c.text_muted).pr(4.0)))
        .children(new)
        .children(add)
        .children(detail)
}

/// The project's recent searches, from the empty field's end: a quiet chevron, its menu under
/// the field. Picking one searches for it again.
fn recent_button(s: &App, k: &Kit) -> Option<El> {
    let st = &s.library;
    let root = &st.data.as_ref()?.lib.project.root;
    if !st.search.text.is_empty() || remember::store(s).searches(root).is_empty() {
        return None;
    }
    let b = IconButton::new(&ic::CHEVRON_DOWN).variant(IconButtonVariant::GhostMuted).control_size(ControlSize::Small).help(t::library_recent_searches()).on_press(|s: &mut App, _tx: &mut Tx| recent_menu(s)).build(k).key("library-recent");
    Some(b)
}

fn recent_menu(s: &mut App) {
    use crate::own_menu::{At, Item as MenuItem, Rows};
    let Some(root) = s.library.data.as_ref().map(|d| d.lib.project.root.clone()) else { return };
    let list: Vec<String> = remember::store(s).searches(&root).to_vec();
    let mut rows = Rows::new();
    for (i, q) in list.iter().enumerate() {
        rows = rows.item(MenuItem::new(format!("q{i}"), q.clone()).icon(&ic::MAGNIFYING_GLASS));
    }
    crate::own_menu::open(s, t::library_recent_searches(), rows.done(), At::Under("library-search-box".into()), move |s, picked, tx| {
        let Some(q) = picked.strip_prefix('q').and_then(|n| n.parse::<usize>().ok()).and_then(|i| list.get(i)) else { return };
        let mut edit = rune::TextEdit::new(q);
        edit.set_selection(q.len(), q.len());
        s.library.search = edit;
        super::search_changed(s, tx);
        remember::record_search(s);
        tx.focus(SEARCH, false);
    });
}

/// The empty library's ways in besides dropping and pasting (spec 10.1): a paper to try it with,
/// Zotero's library, or another project.
fn first_paper(k: &Kit) -> El {
    let sample = Button::new(t::welcome_sample()).variant(ButtonVariant::Neutral).on_press(|s: &mut App, _: &mut Tx| ingest::add_sample(s)).build(k).key("library-sample");
    row().gap(8.0).flex_wrap().justify_center().child(sample).children(zotero::button(k)).child(open_existing(k))
}

fn open_existing(k: &Kit) -> El {
    Button::new(t::library_open_existing()).variant(ButtonVariant::Ghost).on_press(|s: &mut App, tx: &mut Tx| super::choose_folder(s, tx, false)).build(k).key("library-open-existing")
}

/// Nothing matches the filters or the search, or the collection has nothing yet.
fn no_match(s: &App, k: &Kit) -> El {
    let st = &s.library;
    let q = st.search.text.trim();
    let filtered = st.filters.on() && st.data.as_ref().is_some_and(|d| !d.rows.is_empty());
    let unfilter = filtered.then(|| filters::clear_all(s, "library-no-match-clear", ControlSize::Regular, k));
    if q.is_empty() && filtered {
        return kit::empty(t::library_no_match_title(), t::library_no_match_filter(), unfilter, k);
    }
    if q.is_empty() {
        // Every item out of view under a pending Delete: the library looks empty, so it says
        // what an empty library says, not a collection's words.
        if st.pick == Pick::All {
            return kit::empty(t::library_empty_title(), t::library_empty(), Some(first_paper(k)), k);
        }
        return kit::empty(t::library_nothing_here_title(), t::library_nothing_here(), None, k);
    }
    let clear = Button::new(t::clear_search())
        .variant(ButtonVariant::Ghost)
        .on_press(|s: &mut App, tx: &mut Tx| {
            s.library.search = rune::TextEdit::new("");
            super::search_changed(s, tx);
            tx.focus(SEARCH, false);
        })
        .build(k)
        .key("library-clear-search");
    let within = filtered || !matches!(st.pick, Pick::All);
    let words = if within { t::library_no_match_here(q) } else { t::library_no_match(q) };
    // Either may be what leaves nothing.
    let clear = row().gap(8.0).child(clear).children(unfilter);
    kit::empty(t::library_no_match_title(), &words, Some(clear), k)
}

/// The project that couldn't be opened: why, its path, and another to choose.
fn failed(path: &std::path::Path, why: &str, settings: bool, k: &Kit) -> El {
    let c = &k.c;
    let choose = Button::new(t::library_choose_folder()).on_press(|s: &mut App, tx: &mut Tx| super::choose_folder(s, tx, false)).build(k).key("library-choose");
    col()
        .key("library-failed")
        .w_full()
        .grow(1.0)
        .fill(c.layer_01)
        .center()
        .gap(8.0)
        .px(24.0)
        .child(text(t::library_couldnt_open_project().to_string()).font(rune::TextStyle::new(20.0, 600.0).lh(28.0)).color(c.text_strong).wrap().align(Align::Center).max_w(kit::PARAGRAPH_W))
        .child(text(why.to_string()).font(k.ty.ui).color(c.text_muted).wrap().align(Align::Center).max_w(kit::PARAGRAPH_W))
        // The path, unless the error already says it.
        .children((!why.contains(&*path.to_string_lossy())).then(|| text(path.display().to_string()).font(k.ty.mono).color(c.text_muted).wrap_anywhere().align(Align::Center).max_w(kit::PARAGRAPH_W).selectable(true).selection_color(k.selection())))
        .child(row().gap(8.0).mt(8.0).child(choose).children(settings.then(|| crate::privacy::button(crate::privacy::Pane::Files, "library-system-settings", k))).child(first_run::retry(k)))
}

/// Over the window: the rows being dragged, and what the library asks.
pub fn layers(s: &App, k: &Kit, layer: &mut Vec<El>, window_w: f32) {
    layer.extend(row_drag::label(s, k));
    let below = layer.len();
    picking::layer(s, k, layer);
    tagging::layer(s, k, layer);
    relating::layer(s, k, layer);
    dialogs(s, k, layer, window_w);
    s.library.asks.set(layer.len() > below);
}

/// The library's questions, one at a time.
fn dialogs(s: &App, k: &Kit, layer: &mut Vec<El>, window_w: f32) {
    exchange::dialogs(s, k, layer);
    if super::reffile::dialogs(s, k, layer) {
        return;
    }
    if ingest::asks(s) {
        return ingest::dialogs::quitting(s, k, layer);
    }
    if links::explain(s, k, layer) || merging::dialog(s, k, layer, window_w) || citing::dialog(s, k, layer, window_w) || without::dialog(s, k, layer) || export::dialog(s, k, layer) {
        return;
    }
    zotero::layer(s, k, layer);
    folder::layer(s, k, layer);
    ingest::dialogs::questions(s, k, layer);
}
