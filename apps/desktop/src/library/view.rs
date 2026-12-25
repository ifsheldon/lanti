//! The library tab's body (visual.md 7.1): the sidebar on the window's colour, then a frame as
//! the reader's, with the search bar on the window's colour over the table and the details pane
//! on the surface colour. The sidebar and the details pane are as wide as the person dragged them
//! (within visual.md's ranges), and either can be put away from the bar.
//!
//! Files dropped anywhere on the table go into the collection picked (else the top); on a
//! collection's row in the sidebar, into that one; on an item, to it (`ingest::drop_on_item`);
//! on another project's row, into that project; on the details column, opened only. While they're
//! dragged, a layer says which (`drop_layer`).

use super::{Load, Pick, SEARCH, TABLE, ask, blank, column_drag, columns, drop_layer, ingest, prefs};
use crate::app::App;
use crate::tokens;
use reader_i18n::t;
use lanti_library::columns::Column;
use lanti_library::listing::Attached;
use rune::{Align, Drag, El, Phase, Tx, col, el, icon, row, text, text_input};
use rune_kit::{Button, ButtonVariant, Cell, ControlSize, IconButton, IconButtonVariant, Kit, ScrollBar, SortDir, Table, TableStyle};
use rune_theme_opencode::icons as ic;
use std::borrow::Cow;

/// The frame's corners, as the reader's (`chrome::FRAME_RADIUS`).
const FRAME_RADIUS: f32 = 10.0;
pub(super) const ROW_H: f32 = 32.0;
/// The table's header row.
pub(super) const HEADER_H: f32 = 28.0;
/// The cells' inset either side.
pub(super) const CELL_PAD: f32 = 8.0;
/// What comes before a title in its cell: the unread dot, the attachment's mark and their gaps.
pub(super) const UNREAD_MARK_W: f32 = 6.0 + 4.0 + 14.0 + 8.0;
/// An empty state's paragraph: at most 64 Latin or 36 CJK characters wide (visual.md 3), so
/// about 13 pt × 36 for either.
const PARAGRAPH_W: f32 = 440.0;
/// A pane's edge the pointer takes to resize it.
const HANDLE_W: f32 = 6.0;
/// Dragged this far under its narrowest, a pane is put away.
const COLLAPSE: f32 = 64.0;
/// Below this the last of the columns shown at first would be cut off: title 200, authors 80 and
/// venue 64 at their narrowest, year 64 and added 100, tags 48, and a few points over. With more
/// columns the table scrolls sideways.
pub(super) const TABLE_MIN: f32 = 560.0;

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
    if width <= 0.0 || room(p.side_open, p.detail_open) >= TABLE_MIN {
        return (p.side_open, p.detail_open);
    }
    // An item being filled in by hand has nowhere else to be typed into: the table gives way.
    if p.detail_open && s.library.selected_item().is_some_and(|i| blank::by_hand(s, i)) {
        return (false, true);
    }
    if p.side_open && room(true, false) >= TABLE_MIN {
        return (true, false);
    }
    (false, p.detail_open && room(false, true) >= TABLE_MIN)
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
    if super::shelf::shown(s) {
        return super::shelf::body(s, k, dark, width);
    }
    if let Some(at) = super::welcome::up(s) {
        return frame(super::welcome::screen(s, at, k, dark), k, false);
    }
    let st = &s.library;
    let (side, detail) = panes_shown(s, width);
    // The sidebar put away shows over the frame's start for a drag (`drop_layer`).
    let floating = if side { None } else { drop_layer::floating_sidebar(s, k) };
    let left = if floating.is_some() { (st.panes.side - crate::chrome::INSET).max(0.0) } else { 0.0 };
    let inner = match &st.load {
        // The welcome's, above.
        Load::NoProject => el(),
        Load::Missing(path) => super::first_run::missing(path, k, dark),
        Load::Failed { path, why, settings } => failed(path, why, *settings, k),
        Load::Loading(_) | Load::Ready => table_area(s, k, dark, (side, detail), table_width(s, width, side, detail), left),
    };
    // Without the sidebar the frame brings its own row and insets (`frame`).
    if !side {
        return drop_layer::body(frame(inner, k, false).children(floating));
    }
    let sidebar = drop_layer::sidebar(super::sidebar::sidebar(s, k).child(handle("library-side-handle", false)), s, k);
    drop_layer::body(row().key("body").w_full().grow(1.0).min_h(0.0).pt(crate::chrome::INSET).pb(crate::chrome::INSET).instant_changes().child(sidebar).child(frame(inner, k, true)))
}

/// Whether the library's sidebar shows in a body `width` wide: the vertical tab rail draws its
/// quiet divider beside it, as beside a document's sidebar (`rail::body`).
pub fn sidebar_shown(s: &App, width: f32) -> bool {
    super::shown(s) && panes_shown(s, width).0
}

/// A pane's resizing edge: the pointer drags it 1:1 (interaction.md), within visual.md 7's range,
/// and past its narrowest puts the pane away. `detail`: the details pane's (its leading edge).
pub(super) fn handle(key: &'static str, detail: bool) -> El {
    let pin = if detail { el().pin(Some(0.0), Some(0.0), None, Some(0.0)) } else { el().pin(None, Some(0.0), Some(0.0), Some(0.0)) };
    pin.key(key).w(HANDLE_W).cursor(rune::Cursor::ResizeEw).on_drag(move |s: &mut App, d: &mut Drag, tx: &mut Tx| {
        let p = &mut s.library.panes;
        let (now, (_, lo, hi)) = if detail { (p.detail, prefs::DETAIL) } else { (p.side, prefs::SIDE) };
        if d.phase == Phase::Down {
            d.data = now;
            return;
        }
        // The details pane grows to the start, the sidebar to the end; mirrored right to left.
        let rtl = crate::i18n::direction() == rune::Direction::Rtl;
        let dx = if detail != rtl { -d.dx } else { d.dx };
        let want = d.data + dx;
        tx.instant();
        if want < lo - COLLAPSE {
            if detail { p.detail_open = false } else { p.side_open = false }
        } else if detail {
            p.detail = want.clamp(lo, hi);
        } else {
            p.side = want.clamp(lo, hi);
        }
        if d.phase == Phase::Up {
            super::save_prefs(s);
        }
    })
}

/// The raised frame the reader's pages sit in (`chrome::frame`), holding the library's view.
pub(super) fn frame(content: El, k: &Kit, sidebar: bool) -> El {
    let c = &k.c;
    let inside = col().key("frame-clip").w_full().grow(1.0).min_h(0.0).clip_rounded(FRAME_RADIUS).child(content);
    let f = col().key("frame").grow(1.0).h_full().min_w(0.0).ml(if sidebar { 0.0 } else { crate::chrome::INSET }).mr(crate::chrome::INSET).radius(FRAME_RADIUS).fill(c.bg_deep).child(inside);
    let f = k.elevate(f, &k.elevation.raised);
    if sidebar { f } else { row().key("body").w_full().grow(1.0).min_h(0.0).pt(crate::chrome::INSET).pb(crate::chrome::INSET).child(f) }
}

/// The search bar, the table and the details pane (when it shows: `panes_shown`); the pills over
/// them; during a drag, the layer over them (`left`: what a floating sidebar covers). `table_w`:
/// the table's width.
fn table_area(s: &App, k: &Kit, dark: bool, (side, detail): (bool, bool), table_w: f32, left: f32) -> El {
    let st = &s.library;
    let tk = tokens::tokens(dark);
    let mut middle = row().key("library-main").w_full().grow(1.0).min_h(0.0).fill(tk.bg_surface);
    let pending = !pending_rows(s).is_empty();
    let main = match &st.data {
        // Progress once the project shown before has gone (`super::KEEP_SHOWN`), not at once.
        None if st.asked.is_some_and(|a| a.elapsed() >= super::KEEP_SHOWN) && matches!(st.load, Load::Loading(_)) => {
            col().key("library-loading").w_full().grow(1.0).center().child(rune_kit::Spinner::new().size(16.0).color(k.c.icon_muted).build(k))
        }
        None => el().grow(1.0),
        Some(d) if d.rows.is_empty() && !pending => super::unread::screen(s, k).unwrap_or_else(|| empty(t::library_empty_title(), t::library_empty(), Some(first_paper(k)), k)),
        Some(_) if st.visible.is_empty() && !pending => no_match(s, k),
        Some(_) => table(s, k, dark, table_w),
    };
    let list = col().key("library-list").grow(1.0).h_full().min_w(0.0).children(super::unread::strip(s, k)).children(super::links::strip(s, k)).children(st.data.as_ref().and_then(|_| columns::strip(s, k))).child(main);
    // A right-click where there's no row or header: the list's own menu.
    middle = middle.child(list.on_secondary_press(|s: &mut App, p: rune::PointerPress, _tx: &mut Tx| super::menu::open_blank(s, p.into())));
    // The details pane once there are items to pick.
    if detail && st.data.as_ref().is_some_and(|d| !d.rows.is_empty()) {
        middle = middle.child(super::detail::panel(s, k, dark).child(handle("library-detail-handle", true)));
    }
    let below: Vec<El> = super::notice::pill(s, k).into_iter().chain(super::undo::pills(s, k)).chain(failed_pill(s, k)).collect();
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
    drop_layer::zone(area, drop_layer::Zone::Table).child(toolbar(s, k, side, detail)).child(middle).children(add_popover(s, k)).children(pills).children(drop_layer::frame_layer(s, k, dark, left))
}

/// An action that failed, until it's closed.
pub(super) fn failed_pill(s: &App, k: &Kit) -> Option<El> {
    s.library.failed.as_ref().map(|f| {
        let details = f.details.clone().map(|why| crate::chrome::Details {
            why,
            shown: f.shown,
            toggle: |s: &mut App| {
                if let Some(f) = &mut s.library.failed {
                    f.shown = !f.shown;
                }
            },
        });
        let fix = ingest::can_retry(s).then(|| crate::chrome::fix("library-retry-add", t::library_try_again(), ingest::retry, k));
        crate::chrome::error_pill(crate::chrome::Failed { key: "library-error", title: f.title.clone(), about: None, fix, details, close: |s: &mut App| s.library.failed = None }, k)
    })
}

/// The rows "recognising…" the table shows: none while the project shown is the one before a
/// switch, kept in view for a moment (`State::stale`), as they're the next one's.
fn pending_rows(s: &App) -> &[std::sync::Arc<ingest::Row>] {
    if s.library.stale() { &[] } else { &s.library.ingest.rows }
}

/// An icon button in the bar: a pane's toggle.
pub(super) fn pane_toggle(key: &'static str, icon: &'static rune::Icon, help: &str, f: fn(&mut App, &mut Tx), k: &Kit) -> El {
    IconButton::new(icon).variant(IconButtonVariant::GhostMuted).help(help.to_string()).on_press(f).build(k).key(key)
}

/// A bar's search field, its look: what it does is the caller's.
pub(super) fn search_field(edit: &rune::TextEdit, key: &'static str, words: &str, k: &Kit) -> El {
    let c = &k.c;
    text_input(edit, k.ty.ui)
        .key(key)
        .single_line()
        // What a person would look for; a book pasted here held the window for seconds.
        .max_len(1000)
        .label(words)
        .placeholder(words.to_string(), c.text_faint)
        .grow(1.0)
        .shrink()
        .min_w(64.0)
        .h(20.0)
        .color(c.text_base)
        .caret(c.text_base, k.selection())
}

/// The box around it, with the glass.
pub(super) fn search_box(key: &'static str, field: El, k: &Kit) -> El {
    let c = &k.c;
    row()
        .key(key)
        .w(320.0)
        .shrink()
        .min_w(120.0)
        .h(28.0)
        .px(8.0)
        .gap(6.0)
        .center_y()
        .radius(k.radius.md)
        .fill(c.bg_base)
        .border(1.0, c.border_base)
        .child(icon(&ic::MAGNIFYING_GLASS, 14.0).color(c.icon_muted))
        .child(field)
}

/// The bar over the table, on the window's colour (visual.md 7.1): the sidebar's toggle, the
/// search field, how far adding is, the number of items shown, Add…, the details pane's toggle.
fn toolbar(s: &App, k: &Kit, side_shown: bool, detail_shown: bool) -> El {
    let c = &k.c;
    let st = &s.library;
    let field = search_field(&st.search, SEARCH, t::library_search(), k)
        .on_edit(|s: &mut App| &mut s.library.search)
        .on_input_change(|s: &mut App, tx: &mut Tx| super::search_changed(s, tx))
        // The arrows move through the rows from the field, Return opens, Esc clears: the search
        // and the table are one place for the keys.
        .on_input_key(|s: &mut App, ev: &rune::KeyEvent, tx: &mut Tx| {
            if ev.mods.cmd || ev.mods.alt || ev.mods.ctrl {
                return false;
            }
            match ev.key {
                rune::Key::Up | rune::Key::Down => {
                    step(s, if ev.key == rune::Key::Down { 1 } else { -1 }, tx);
                    true
                }
                rune::Key::Escape if !s.library.search.text.is_empty() => {
                    // Emptied in place: a new `TextEdit` is another model to the runtime, which
                    // drops the field's focus, and the next Down went nowhere.
                    let e = &mut s.library.search;
                    e.set_selection(0, e.text.len());
                    e.insert("");
                    super::search_changed(s, tx);
                    true
                }
                _ => false,
            }
        })
        .on_submit(super::open_selected);
    let search = search_box("library-search-box", field, k).children(recent_button(s, k));
    let shown = st.data.as_ref().map(|d| {
        let n = d.rows.len().saturating_sub(st.out.total);
        if st.visible.len() == n { t::library_items(n as u64) } else { t::library_items_of(st.visible.len() as u64, n as u64) }
    });
    // Adding several: how far, quietly, and Stop (what hasn't started is dropped).
    let progress = st.ingest.progress.map(|(at, of)| {
        let stop = IconButton::new(&ic::XMARK_SMALL).variant(IconButtonVariant::GhostMuted).control_size(ControlSize::Small).help(t::library_stop_adding()).on_press(|s: &mut App| super::ingest::cancel(s)).build(k).key("library-stop-adding");
        row().key("library-progress").gap(2.0).center_y().child(rune_kit::Spinner::new().size(12.0).color(c.icon_muted).build(k)).child(text(t::library_adding(at as u64, of as u64)).font(k.ty.small.features(crate::chrome::TNUM)).color(c.text_muted).pl(4.0)).child(stop)
    });
    let ready = st.data.is_some();
    let side = (!side_shown).then(|| pane_toggle("library-show-sidebar", &ic::LAYOUT_LEFT, t::library_show_sidebar(), |s, _| set_pane(s, false, true), k));
    let detail = st.data.as_ref().is_some_and(|d| !d.rows.is_empty()).then(|| {
        let (help, icon): (&str, &'static rune::Icon) = if detail_shown { (t::library_hide_details(), &ic::LAYOUT_RIGHT_FULL) } else { (t::library_show_details(), &ic::LAYOUT_RIGHT) };
        // Shown while the window is too narrow for both panes: the sidebar makes way for it.
        if detail_shown { pane_toggle("library-details-toggle", icon, help, |s, _| set_pane(s, true, false), k) } else if st.panes.detail_open { pane_toggle("library-details-toggle", icon, help, |s, _| set_pane(s, false, false), k) } else { pane_toggle("library-details-toggle", icon, help, |s, _| set_pane(s, true, true), k) }
    });
    let hide_side = (side_shown && ready).then(|| pane_toggle("library-hide-sidebar", &ic::LAYOUT_LEFT_FULL, t::library_hide_sidebar(), |s, _| set_pane(s, false, false), k));
    let add = (ready && super::ON_DISK).then(|| Button::new(t::library_add()).variant(ButtonVariant::Neutral).control_size(ControlSize::Small).icon(&ic::PLUS).on_press(ingest::open_field).build(k).key("library-add"));
    let new = (ready && super::ON_DISK).then(|| {
        IconButton::new(&blank::NEW)
            .variant(IconButtonVariant::GhostMuted)
            .control_size(ControlSize::Small)
            .help(t::library_new_item())
            .expanded(crate::own_menu::open_under(s, blank::BUTTON))
            .on_press(|s: &mut App| blank::menu(s))
            .build(k)
            .key(blank::BUTTON)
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
    if !st.search.text.is_empty() || super::remember::store(s).searches(root).is_empty() {
        return None;
    }
    let b = IconButton::new(&ic::CHEVRON_DOWN).variant(IconButtonVariant::GhostMuted).control_size(ControlSize::Small).help(t::library_recent_searches()).on_press(|s: &mut App, _tx: &mut Tx| recent_menu(s)).build(k).key("library-recent");
    Some(b)
}

fn recent_menu(s: &mut App) {
    use crate::own_menu::{At, Item as MenuItem, Rows};
    let Some(root) = s.library.data.as_ref().map(|d| d.lib.project.root.clone()) else { return };
    let list: Vec<String> = super::remember::store(s).searches(&root).to_vec();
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
        super::remember::record_search(s);
        tx.focus(SEARCH, false);
    });
}

/// A pane shown or put away from the bar: the change lands at once (interaction.md: a change that
/// resizes the content isn't animated).
pub(super) fn set_pane(s: &mut App, detail: bool, open: bool) {
    let p = &mut s.library.panes;
    if detail { p.detail_open = open } else { p.side_open = open }
    super::save_prefs(s);
}

/// The details pane shown, if it was put away.
pub(super) fn show_details(s: &mut App) {
    if !s.library.panes.detail_open {
        set_pane(s, true, true);
    }
}

/// Add…'s field: under the bar at its end, a raised card with a box for a DOI, an arXiv id, a
/// URL or BibTeX (several lines), Add and Cancel; why what was typed can't be added under it.
fn add_popover(s: &App, k: &Kit) -> Option<El> {
    let (edit, err) = s.library.ingest.field.as_ref()?;
    let c = &k.c;
    let input = text_input(edit, k.ty.ui)
        .key(ingest::FIELD)
        .label(t::library_add())
        .placeholder(t::library_add_placeholder().to_string(), c.text_faint)
        .w_full()
        // As tall as the empty field's inside, so a press anywhere in it lands in the text.
        .min_h(56.0 - 12.0)
        // A URL or DOI pasted whole has no spaces to wrap at.
        .wrap_anywhere()
        .color(c.text_base)
        .caret(c.text_base, k.selection())
        .on_edit(|s: &mut App| match &mut s.library.ingest.field {
            Some((e, _)) => e,
            None => &mut s.library.search,
        })
        .on_input_change(|s: &mut App, _tx: &mut Tx| {
            if let Some((_, err)) = &mut s.library.ingest.field {
                *err = None;
            }
        })
        // Return adds (Shift+Return starts a line, for BibTeX typed by hand); Esc closes.
        .on_input_key(|s: &mut App, ev: &rune::KeyEvent, tx: &mut Tx| match ev.key {
            rune::Key::Escape => {
                s.library.ingest.field = None;
                tx.focus(TABLE, false);
                true
            }
            rune::Key::Enter if !ev.mods.shift => {
                ingest::submit_field(s, tx);
                true
            }
            _ => false,
        });
    let add = Button::new(t::library_add_button()).variant(ButtonVariant::Submit).control_size(ControlSize::Small).on_press(ingest::submit_field).build(k).key("library-add-submit");
    let cancel = Button::new(t::cancel())
        .variant(ButtonVariant::Ghost)
        .control_size(ControlSize::Small)
        .on_press(|s: &mut App, tx: &mut Tx| {
            s.library.ingest.field = None;
            tx.focus(TABLE, false);
        })
        .build(k)
        .key("library-add-cancel");
    // The text scrolls inside a viewport capped at the field's height (the shell's 160 points less
    // its padding), as Rune's own text area does: a text input grows with its text, and a
    // max height on the input itself let a long paste draw past it, over the buttons.
    let viewport = col().key("library-add-scroll").w_full().shrink().min_h(56.0 - 12.0).max_h(160.0 - 12.0).scroll(rune::ScrollSpec::default()).child(input);
    let field = col()
        .key("library-add-field")
        .w_full()
        .px(8.0)
        .py(6.0)
        .radius(k.radius.md)
        .fill(c.bg_base)
        .border(1.0, if err.is_some() { c.danger.fg } else { c.border_base })
        .child(viewport.scroll_bar(k));
    let mut card = col().key("library-add-card").role("dialog").label(t::library_add()).w(380.0).padding(12.0).gap(8.0).radius(8.0).fill(c.bg_base).child(field);
    if let Some(e) = err {
        card = card.child(crate::chrome::inline_error("library-add-error", e.clone(), k));
    }
    card = card.child(row().w_full().gap(8.0).child(el().grow(1.0)).child(cancel).child(add));
    let card = k.elevate(card, &k.elevation.floating);
    Some(row().key("library-add-pop").pin(None, Some(crate::chrome::TOOLBAR_H + 4.0), Some(8.0), None).child(card))
}

/// Move the selection `by` rows from the search field, as the table's own arrows do.
fn step(s: &mut App, by: isize, tx: &mut Tx) {
    let st = &mut s.library;
    let Some(d) = &st.data else { return };
    if st.visible.is_empty() {
        return;
    }
    let at = st.table.cursor().and_then(|id| d.by_id.get(id)).and_then(|i| st.visible.iter().position(|v| v == i));
    let next = match at {
        None if by > 0 => 0,
        None => st.visible.len() - 1,
        Some(p) => p.saturating_add_signed(by).min(st.visible.len().saturating_sub(1)),
    };
    let id = d.ids[st.visible[next]].clone();
    st.table.reset_selection();
    st.table.select(id.clone());
    st.table.reveal(id, tx);
    super::selected(s);
}

/// The item a table row shows: the rows "recognising…" come first.
fn item_at(s: &App, i: usize) -> Option<usize> {
    s.library.visible.get(i.checked_sub(pending_rows(s).len())?).copied()
}

/// A line over a table that says something of what it shows: a mark, and the words in the room
/// that is left.
pub(super) fn strip(key: &'static str, mark: El, words: El, k: &Kit) -> El {
    row()
        .key(key)
        .role("status")
        .w_full()
        .gap(8.0)
        .px(12.0)
        .py(6.0)
        .center_y()
        .border_sides([0.0, 0.0, 1.0, 0.0], k.c.border_weak)
        .child(mark)
        .child(words.grow(1.0).shrink().min_w(0.0))
}

/// How the library's tables look, and the kit that draws them: the header and the rows sit on the
/// table's own colour, the surface (the kit fills them with its base).
pub(super) fn table_look(k: &Kit) -> (TableStyle, Kit) {
    let tk = tokens::tokens(k.dark);
    let style = TableStyle {
        row_height: ROW_H,
        header_height: HEADER_H,
        cell_pad: CELL_PAD,
        font: k.ty.ui.features(crate::chrome::TNUM),
        mono: k.ty.mono.features(crate::chrome::TNUM),
        header_font: k.ty.small_medium,
        text: tk.text,
        muted: tk.text_muted,
        header_text: tk.text_muted,
        rule: tk.border_weak,
        selected: tokens::selected(k.dark),
        stripe: rune::Color::TRANSPARENT,
    };
    let mut kit = k.clone();
    kit.c.bg_base = tk.bg_surface;
    (style, kit)
}

fn table(s: &App, k: &Kit, dark: bool, table_w: f32) -> El {
    let tk = tokens::tokens(dark);
    let (style, tkit) = table_look(k);
    let hover = tk.hover();
    let sel = tokens::selected(dark);
    let faint = tk.text_faint;
    let muted = tk.text_muted;
    let strong = tk.text_strong;
    let title_font = title_font(k);
    let chip_font = CHIP_FONT;
    let chip_fill = tk.hover();
    let chip_ink = tk.text;
    let spin_ink = k.c.icon_muted;
    let skit = k.clone();
    let (head_font, head_ink, head_fill) = (style.header_font, (style.text, style.header_text), (tk.bg_surface, hover));
    let mut tb = Table::new(|s: &App| &s.library.table, |s: &mut App| &mut s.library.table, |s: &App| pending_rows(s).len() + s.library.visible.len(), |s: &App, i| row_id(s, i)).key(TABLE).name(t::library_tab()).style(style).scroll_bar(true).cursor_outline(false).scroll_wide(true).virtual_columns(true);
    for col in columns::defs(&s.library.table, table_w) {
        tb = tb.column(col);
    }
    tb.header_cell(move |s: &App, id, k| column_drag::header(s, id, k, head_font, head_ink, head_fill)).cell(move |s: &App, i, col| {
        let Some(d) = &s.library.data else { return Cell::text("") };
        let Some(r) = item_at(s, i).map(|r| &d.rows[r]) else {
            // A row "recognising…": what came in, and that it's being worked on.
            let Some(p) = pending_rows(s).get(i) else { return Cell::text("") };
            if col != "title" {
                return Cell::text("");
            }
            let spin = rune_kit::Spinner::new().size(14.0).color(spin_ink).build(&skit);
            let words = text(p.label.clone()).font(title_font).color(muted).truncate().shrink().min_w(0.0);
            let doing = text(t::library_recognising().to_string()).font(k_small(&skit)).color(faint);
            return Cell::el(row().gap(8.0).center_y().w_full().min_w(0.0).child(spin).child(words).child(doing)).label(t::library_label_with_state(&p.label, t::library_recognising()));
        };
        match col {
            "title" => {
                // The leading mark: a PDF on disk in the muted ink, one that isn't here faint
                // (visual.md 7.1), none for an item with no attachment.
                let mark: El = match r.attached {
                    Attached::OnDisk => icon(&ic::FILE_DOCUMENT, 14.0).color(muted).a11y_hidden(),
                    Attached::Missing => icon(&ic::FILE_DOCUMENT, 14.0).color(faint).opacity(0.6).a11y_hidden(),
                    Attached::None => el().size(14.0, 14.0),
                };
                let words = text(r.title.clone()).font(title_font).color(strong).truncate().help_when_truncated(r.title.clone()).shrink().min_w(0.0);
                // Left by ingest to be completed: a faint pencil after the title, named in its
                // tooltip and to assistive technology.
                let todo = r.incomplete.then(|| icon(&ic::PENCIL_LINE, 12.0).color(faint).help(t::library_incomplete()));
                // Unread (added since the project was first seen and not opened yet, or marked
                // so): a small dot before the mark, as a mail list marks what's unread (visual.md:
                // a quiet mark, no column). Reading and read show nothing here; the details pane
                // says which.
                let unread = r.attached == Attached::OnDisk
                    && item_at(s, i).and_then(|ix| super::remember::item_status(s, &d.lib.items[ix])) == Some(super::remember::Status::Unread);
                let dot = row().size(6.0, 14.0).center().child(if unread { el().size(6.0, 6.0).radius(3.0).fill(muted).help(t::library_unread()) } else { el().size(6.0, 6.0) });
                // Only a link here: the mark, saying where the item itself is.
                let elsewhere = item_at(s, i).and_then(|ix| super::links::where_it_is(&s.library, &d.lib.items[ix]));
                let mut label = if r.incomplete { t::library_label_with_state(&r.title, t::library_incomplete()) } else { r.title.clone() };
                if unread {
                    label = t::library_label_with_state(&label, t::library_unread());
                }
                if let Some(w) = &elsewhere {
                    label = t::library_label_with_state(&label, w);
                }
                let link = elsewhere.map(|w| super::links::mark(w, muted));
                Cell::el(row().gap(8.0).center_y().w_full().min_w(0.0).child(row().gap(4.0).center_y().child(dot).child(mark)).children(link).child(words).children(todo)).label(label)
            }
            "tags" => {
                let Some(ix) = item_at(s, i) else { return Cell::text("") };
                let tags = &d.lib.items[ix].tags;
                let room = columns::tags_width(&s.library.table, table_w) - 2.0 * CELL_PAD;
                let chip = |t: &str| row().h(20.0).px(6.0).center().radius(4.0).fill(chip_fill).min_w(0.0).shrink().child(text(t.to_string()).font(chip_font).color(chip_ink).truncate().min_w(0.0));
                let (shown, more) = tag_chips(tags, room);
                let rest = (more > 0).then(|| text(t::library_more_tags(more as u64)).font(chip_font.features(crate::chrome::TNUM)).color(muted));
                let cell = row().gap(4.0).center_y().w_full().min_w(0.0).clip_soft(0.0).children(tags[..shown].iter().map(|t| chip(t))).children(rest);
                // What "+N" stands for, on hover.
                let cell = if more > 0 { cell.help(r.tags.clone()) } else { cell };
                Cell::el(cell).label(r.tags.clone())
            }
            // The attachment's mark again, for a list that shows or sorts by it.
            "attachment" => match r.attached {
                Attached::OnDisk => Cell::el(icon(&ic::FILE_DOCUMENT, 14.0).color(muted)).label(t::library_col_attachment()),
                Attached::Missing => Cell::el(icon(&ic::FILE_DOCUMENT, 14.0).color(faint).opacity(0.6)).label(t::library_attachment_missing()),
                Attached::None => Cell::text(""),
            },
            col => match (Column::from_id(col), item_at(s, i)) {
                (Some(c), Some(ix)) => Cell::text(columns::cell_text(&s.library, d, ix, c).into_owned()).color(muted),
                _ => Cell::text(""),
            },
        }
    })
    .row(move |s: &App, i, e| {
        let Some(ix) = item_at(s, i) else { return e };
        let Some(d) = &s.library.data else { return e };
        let id = d.ids[ix].clone();
        // One PDF over an item without an attachment: it would become its attachment, so the row
        // shows picked, raised over the drag's veil (`drop_layer`).
        let target = s.library.drop_at.as_deref() == Some(id.as_str()) && (drop_layer::attaches(s, &d.lib.items[ix]) || drop_layer::annotates(s, &d.lib.items[ix]));
        let picked = s.library.table.is_selected(&id);
        let e = if target { e.fill(sel).raise() } else if picked { e.fill(sel) } else { e.hover(hover) };
        // Cut and waiting to be pasted: dimmed (`clip`).
        let e = if super::clip::dims(s, &d.lib.items[ix]) { e.opacity(0.45) } else { e };
        let e = super::row_drag::source(e, &id);
        let (menu_id, named_id, drop_id) = (id.clone(), id.clone(), id);
        e.on_secondary_press(move |s: &mut App, p: rune::PointerPress, _tx: &mut Tx| super::menu::open(s, &menu_id, p.into()))
            .on_drop_files(move |s: &mut App, files: &[std::path::PathBuf], _tx: &mut Tx| {
                s.drop_hover = false;
                s.library.drop_at = None;
                if drop_layer::named(s, &named_id) {
                    ingest::drop_on_item(s, files, ix);
                } else {
                    ingest::drop_files(s, files, None);
                }
            })
            .on_drop_hover(move |s: &mut App, over: bool, tx: &mut Tx| {
                tx.instant();
                if over {
                    // The row hears of a drag before the body does: begun after, the drag would
                    // forget the row it came in on.
                    drop_layer::begin(s, tx);
                    s.library.drop_named = Some(drop_id.clone());
                    s.library.drop_at = Some(drop_id.clone());
                } else if s.library.drop_at.as_deref() == Some(drop_id.as_str()) {
                    s.library.drop_at = None;
                }
            })
    })
    .on_sort(|s: &mut App, col, dir: SortDir, tx| super::sort_by(s, col, dir, tx))
    .on_select(|s: &mut App, _id, _| super::selected(s))
    .on_open(|s: &mut App, id, tx| {
        if let Some(&i) = s.library.data.as_ref().and_then(|d| d.by_id.get(id)) {
            super::open_item(s, i, tx);
        }
    })
    .on_column_resize_end(|s: &mut App, _, _| super::save_prefs(s))
    .on_column_fit(|s: &mut App, col, _| columns::fit_one(s, col))
    .on_header_secondary_press(|s: &mut App, col, p, _| columns::open_menu(s, col, p.into()))
    .build(s, &tkit)
    // Keeps the table's own key (its scrolling into view is by it).
    .w_full()
    .grow(1.0)
    .min_h(0.0)
}

/// The table's title: the text it's measured in to fit its column, too.
pub(super) fn title_font(k: &Kit) -> rune::TextStyle {
    rune::TextStyle { weight: 600.0, ..k.ty.ui }
}

/// A tag's chip: its text, the padding either side together, and the gap between two.
const CHIP_FONT: rune::TextStyle = rune::TextStyle::new(12.0, 400.0).lh(16.0);
const CHIP_PAD: f32 = 12.0;
const CHIP_GAP: f32 = 4.0;

fn chip_text_width(t: &str) -> f32 {
    rune::text::measure(t, &[], CHIP_FONT, None).0.ceil()
}

/// How wide a cell showing every one of `tags` is.
pub(super) fn tag_chips_width(tags: &[String]) -> f32 {
    tags.iter().map(|t| chip_text_width(t) + CHIP_PAD + CHIP_GAP).sum::<f32>() - if tags.is_empty() { 0.0 } else { CHIP_GAP }
}

/// How many of `tags` show as whole chips in `room` points, and how many are left for "+N"
/// (spec 10): a chip is never cut ("typesett" reads as another tag). A first tag that fits only
/// without its "+N" gives way to "+N" for all of them; one too wide for the column even alone
/// is the only chip that ends in "…", rather than a long tag never showing.
fn tag_chips(tags: &[String], room: f32) -> (usize, usize) {
    let mut used = 0.0;
    for (i, t) in tags.iter().enumerate() {
        let more = tags.len() - i - 1;
        let plus = if more > 0 { CHIP_GAP + chip_text_width(&t::library_more_tags(more as u64)) } else { 0.0 };
        let next = used + if i > 0 { CHIP_GAP } else { 0.0 } + chip_text_width(t) + CHIP_PAD;
        if next + plus > room {
            return if i == 0 && next > room { (1, more) } else { (i, tags.len() - i) };
        }
        used = next;
    }
    (tags.len(), 0)
}

fn k_small(k: &Kit) -> rune::TextStyle {
    k.ty.small
}

pub(super) fn row_id(s: &App, i: usize) -> Cow<'_, str> {
    let st = &s.library;
    if let Some(p) = pending_rows(s).get(i) {
        return Cow::Owned(format!("pending-{}", p.id));
    }
    match (&st.data, item_at(s, i)) {
        (Some(d), Some(r)) => Cow::Borrowed(d.ids[r].as_str()),
        _ => Cow::Owned(format!("missing-{i}")),
    }
}

/// An empty view: what goes here, in a headline and a sentence, and the one action, if any.
pub(super) fn empty(title: &str, words: &str, action: Option<El>, k: &Kit) -> El {
    let c = &k.c;
    col()
        .key("library-empty")
        .w_full()
        .grow(1.0)
        .center()
        .gap(8.0)
        .px(24.0)
        .child(text(title.to_string()).font(rune::TextStyle::new(20.0, 600.0).lh(28.0)).color(c.text_strong).wrap().align(Align::Center).max_w(PARAGRAPH_W))
        // The search as typed is in these words: a pasted run with no spaces (citation keys joined
        // by commas) breaks anywhere, and a very long one stops at three lines with "…".
        .child(text(words.to_string()).font(k.ty.ui).color(c.text_muted).wrap_anywhere().max_lines(3).align(Align::Center).max_w(PARAGRAPH_W))
        .children(action.map(|a| a.mt(8.0)))
}

/// The empty library's ways in besides dropping and pasting (spec 10.1): a paper to try it with,
/// Zotero's library, or another project.
fn first_paper(k: &Kit) -> El {
    let sample = Button::new(t::welcome_sample()).variant(ButtonVariant::Neutral).on_press(|s: &mut App, _: &mut Tx| ingest::add_sample(s)).build(k).key("library-sample");
    row().gap(8.0).flex_wrap().justify_center().child(sample).children(super::import::button(k)).child(open_existing(k))
}

fn open_existing(k: &Kit) -> El {
    Button::new(t::library_open_existing()).variant(ButtonVariant::Ghost).on_press(|s: &mut App, tx: &mut Tx| super::choose_folder(s, tx, false)).build(k).key("library-open-existing")
}

/// Nothing matches the search, or the collection has nothing yet.
fn no_match(s: &App, k: &Kit) -> El {
    let st = &s.library;
    let q = st.search.text.trim();
    if st.ranges.iter().any(|r| r.filter().is_some()) && st.data.as_ref().is_some_and(|d| !d.rows.is_empty()) {
        let clear = Button::new(t::library_clear_filter())
            .variant(ButtonVariant::Ghost)
            .on_press(|s: &mut App, tx: &mut Tx| {
                columns::clear_range(s, None, tx);
                tx.focus(TABLE, false);
            })
            .build(k)
            .key("library-clear-ranges");
        return empty(t::library_no_match_title(), t::library_no_match_filter(), Some(clear), k);
    }
    if q.is_empty() {
        // Every item out of view under a pending Delete: the library looks empty, so it says
        // what an empty library says, not a collection's words.
        if st.pick == Pick::All {
            return empty(t::library_empty_title(), t::library_empty(), Some(first_paper(k)), k);
        }
        return empty(t::library_nothing_here_title(), t::library_nothing_here(), None, k);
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
    let in_pick = !matches!(st.pick, Pick::All);
    let words = if in_pick { t::library_no_match_here(q) } else { t::library_no_match(q) };
    empty(t::library_no_match_title(), &words, Some(clear), k)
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
        .child(text(t::library_couldnt_open_project().to_string()).font(rune::TextStyle::new(20.0, 600.0).lh(28.0)).color(c.text_strong).wrap().align(Align::Center).max_w(PARAGRAPH_W))
        .child(text(why.to_string()).font(k.ty.ui).color(c.text_muted).wrap().align(Align::Center).max_w(PARAGRAPH_W))
        // The path, unless the error already says it.
        .children((!why.contains(&*path.to_string_lossy())).then(|| text(path.display().to_string()).font(k.ty.mono).color(c.text_muted).wrap_anywhere().align(Align::Center).max_w(PARAGRAPH_W).selectable(true)))
        .child(row().gap(8.0).mt(8.0).child(choose).children(settings.then(|| crate::privacy::button(crate::privacy::Pane::Files, "library-system-settings", k))).child(super::first_run::retry(k)))
}

/// Whether to add what nothing recognised (spec 11.2): what it is and why it wasn't, what adding
/// it would make.
fn unsure(u: &ingest::Unsure, k: &Kit, layer: &mut Vec<El>) {
    use ingest::What;
    let c = &k.c;
    let quoted = |s: &str| {
        let start = s.get(..s.floor_char_boundary(600)).unwrap_or(s);
        text(start.to_string()).font(k.ty.ui).color(c.text_base).wrap_anywhere().max_lines(5)
    };
    let (why, what, adds) = match &u.what {
        What::Text(words, why) => ((*why).to_string(), Some(quoted(words)), t::library_unsure_text_adds()),
        What::Files(files) => {
            let names: Vec<String> = files.iter().map(|f| super::name_of(f)).collect();
            match names.as_slice() {
                [one] => (t::library_unsure_file(one), None, t::library_unsure_file_adds()),
                _ => (t::library_unsure_files().to_string(), Some(quoted(&names.join("\n"))), t::library_unsure_file_adds()),
            }
        }
        What::Picture(_) => (t::library_unsure_picture().to_string(), None, t::library_unsure_file_adds()),
    };
    let what = what.map(|w| col().w_full().px(16.0).child(col().w_full().px(10.0).py(8.0).radius(k.radius.md).fill(c.bg_deep).child(w)));
    let buttons = ask::buttons()
        .child(el().grow(1.0))
        .child(ask::cancel("library-unsure-cancel", |s| ingest::answer_unsure(s, false), k))
        .child(ask::submit("library-unsure-add", t::library_add_anyway(), |s: &mut App| ingest::answer_unsure(s, true), k));
    ask::dialog("library-unsure", t::library_unsure_title(), |s| ingest::answer_unsure(s, false))
        .description(why)
        .child(col().w_full().children(what).child(text(adds).font(k.ty.ui).color(c.text_muted).wrap().w_full().px(16.0).pt(8.0)).child(buttons))
        .build(k, layer);
}

/// Quit while things are still being added, moved or deleted: it waits for them, or doesn't.
fn quitting(s: &App, k: &Kit, layer: &mut Vec<El>) {
    let buttons = ask::buttons()
        .child(ask::cancel("library-quit-cancel", ingest::stay, k))
        .child(el().grow(1.0))
        .child(Button::new(t::library_quit_now()).variant(ButtonVariant::Neutral).on_press(ingest::quit_now).build(k).key("library-quit-now"));
    let app = crate::i18n::display_name();
    let (title, about) = match ingest::left(&s.library.back) {
        0 => (t::library_quit_changing_title().to_string(), t::library_quit_changing_about(app)),
        n => (t::library_quit_adding_title(n as u64), t::library_quit_adding_about(app)),
    };
    ask::dialog("library-quit", title, ingest::stay).description(about).child(buttons).build(k, layer);
}

/// Over the window: the rows being dragged, and what the library asks.
pub fn layers(s: &App, k: &Kit, layer: &mut Vec<El>) {
    layer.extend(super::row_drag::label(s, k));
    let below = layer.len();
    dialogs(s, k, layer);
    s.library.asks.set(layer.len() > below);
}

/// The questions ingest has, one at a time: only the person can choose, so a dialog
/// (interaction.md: errors), the question as its title, verbs on its buttons. The other
/// version's (spec 7.2) first, then what wasn't recognised.
fn dialogs(s: &App, k: &Kit, layer: &mut Vec<El>) {
    super::exchange::dialogs(s, k, layer);
    if super::reffile::dialogs(s, k, layer) {
        return;
    }
    if ingest::asks(s) {
        return quitting(s, k, layer);
    }
    if super::links::explain(s, k, layer) {
        return;
    }
    super::import::layer(s, k, layer);
    super::folder::layer(s, k, layer);
    let Some(q) = s.library.ingest.questions.front() else {
        if let Some(u) = s.library.ingest.unsure.front() {
            unsure(u, k, layer);
        }
        return;
    };
    use lanti_library::ingest::NewVersion;
    let buttons = ask::buttons()
        .child(ask::cancel("library-version-cancel", |s| ingest::answer(s, None), k))
        .child(el().grow(1.0))
        .child(Button::new(t::library_keep_both()).variant(ButtonVariant::Neutral).on_press(|s: &mut App, _: &mut Tx| ingest::answer(s, Some(NewVersion::Attach))).build(k).key("library-version-attach"))
        .child(ask::submit("library-version-replace", t::library_replace_pdf(), |s: &mut App| ingest::answer(s, Some(NewVersion::Replace)), k));
    ask::dialog("library-version", t::library_other_version_title(&q.key), |s| ingest::answer(s, None))
        .description(t::library_other_version_about(u64::from(q.have), u64::from(q.new)))
        .child(buttons)
        .build(k, layer);
}
