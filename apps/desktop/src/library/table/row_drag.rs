//! The table's selected rows dragged onto a collection in the sidebar: they move there, or with
//! Alt (Option) held a link to them is added there; on All items they move to the top. A label
//! by the pointer says which, and changes with the key at once; over a place that can't take
//! them it says nothing and only shows how many are held. Esc lets go of them (Rune's own).
//!
//! It is a drag of the row's own (`El::on_drag`), as the tabs' is, not Rune's payload drag: that
//! one becomes the compositor's under Wayland, GNOME then takes the keyboard away from the
//! window, and Rune (892bf01) ends the drag there as it starts; nor would Alt be heard. A press
//! that doesn't move far is still a press, so selecting and double-clicking stay as they are.
//! Files dragged in from outside are another kind of drag (`drop_layer`).

use crate::library::backend::moves::{self, Carry, Todo};
use crate::library::sidebar;
use crate::app::App;
use lanti_library::{Collection, Item};
use lanti_library::transfer::{Mode, What};
use reader_i18n::t;
use rune::{Direction, Drag, DragAutoScroll, El, Phase, Tx, el, icon, row, text};
use rune_kit::Kit;
use rune_theme_opencode::icons as ic;
use std::time::Duration;

/// How far the pointer goes before a press is a drag, in points: past what a click moves, as the
/// tabs' is.
const SLOP: f32 = 5.0;
/// How often the drag looks again while the pointer is still: near an edge of the sidebar's list
/// it scrolls, and what is under the pointer changes.
const TICK: Duration = Duration::from_millis(16);

/// The sidebar's row of a collection, or of All items: where what is dropped on it goes.
#[derive(Clone, PartialEq, Eq)]
pub struct Target {
    /// The collection; empty: All items, the top.
    pub collection: Collection,
    /// The sidebar row's key: it shows picked while they're over it (`State::drop_at`).
    pub key: String,
}

/// The key of the sidebar's All items.
pub const ALL: &str = "lib-all";

struct Dragged {
    key: String,
    /// The place in the project it moves from: the link's, when it is only a link where it was
    /// dragged from.
    from: Collection,
    /// Every collection it is in.
    places: Vec<Collection>,
}

pub struct RowDrag {
    items: Vec<Dragged>,
    /// The collection picked when they were taken.
    out_of: Option<Collection>,
    over: Option<Target>,
    /// The pointer, in the window.
    at: [f32; 2],
    /// The sidebar's list as it shows in the window; none while the sidebar is away.
    list: Option<[f32; 4]>,
    /// Alt is down (`alt`).
    alt: bool,
}

impl RowDrag {
    /// What a drop does now: Alt held, a link.
    fn mode(&self) -> Mode {
        if self.alt { Mode::Link } else { Mode::Move }
    }

    /// Whether dropping on the collection does something: at least one isn't there yet.
    fn can(&self, mode: Mode, collection: &Collection) -> bool {
        match mode {
            Mode::Link => !collection.is_empty() && self.items.iter().any(|i| !i.places.iter().any(|p| p == collection)),
            _ => self.items.iter().any(|i| i.from != *collection),
        }
    }
}

/// Rows are being dragged: Alt is theirs then, not the menu bar's (`keymap::alt_key`).
pub fn on(s: &App) -> bool {
    s.library.row_drag.is_some()
}

/// Alt went down or up; true while rows are being dragged, whose label says what a drop does.
pub fn alt(s: &mut App, down: bool) -> bool {
    match &mut s.library.row_drag {
        Some(held) => {
            held.alt = down;
            true
        }
        None => false,
    }
}

/// The table's row `id` as what the pointer takes hold of: it and the rest of the selection, or
/// it alone, selected first, when it isn't in it.
pub fn source(e: El, id: &str) -> El {
    if !crate::library::ON_DISK {
        return e;
    }
    let id = id.to_string();
    e.on_drag(move |s: &mut App, d: &mut Drag, tx: &mut Tx| dragged(s, &id, d, tx))
}

fn dragged(s: &mut App, id: &str, d: &Drag, tx: &mut Tx) {
    if d.phase == Phase::Up {
        match s.library.row_drag.take() {
            Some(held) if !d.cancelled() => drop_on(s, held),
            Some(_) => {}
            None => tx.live_only(),
        }
        return;
    }
    if s.library.row_drag.is_none() {
        if d.phase == Phase::Down || d.dx.hypot(d.dy) <= SLOP || !crate::library::can_add(s) {
            tx.live_only();
            return;
        }
        begin(s, id, tx.mods().alt);
    }
    let Some(held) = &mut s.library.row_drag else { return };
    let [x, y] = d.window_point();
    held.at = [x, y];
    if tx.drag_repeat() {
        tx.live_only();
    } else {
        tx.instant();
    }
    tx.drag_repeat_after(TICK);
    // The kit's own keys inside ours.
    let list = format!("{}/sidebar/sidebar-scroll", sidebar::KEY);
    tx.read_layout(list.clone(), |s: &mut App, rect, tx| {
        if let Some(held) = &mut s.library.row_drag {
            held.list = rect;
        }
        tx.live_only();
    });
    tx.read_scroll_offset(list.clone(), move |s: &mut App, pos, tx| {
        tx.live_only();
        let (Some(pos), Some([left, top, w, h])) = (pos, s.library.row_drag.as_ref().and_then(|d| d.list)) else { return };
        if x < left || x > left + w {
            return;
        }
        // As Rune scrolls a list during a drag of its own.
        let to = (pos.offset[1] + DragAutoScroll::default().speed(y, top, top + h) * TICK.as_secs_f32()).clamp(0.0, pos.max[1].max(0.0));
        if (to - pos.offset[1]).abs() > f32::EPSILON {
            tx.scroll_to_y(list, to);
        }
    });
    // In the sidebar alone: the label and the window's frame are drawn over it.
    tx.element_at_in(sidebar::KEY, x, y, |s: &mut App, under, tx| {
        let over = under.and_then(|p| p.data::<Target>().cloned());
        match &mut s.library.row_drag {
            Some(held) if held.over != over => held.over = over,
            _ => tx.live_only(),
        }
    });
}

fn begin(s: &mut App, id: &str, alt: bool) {
    if !s.library.table.is_selected(id) {
        s.library.table.reset_selection();
        s.library.table.select(id.to_string());
        crate::library::selected(s);
    }
    let out_of = s.library.pick.parts();
    let from = |i: &Item| {
        let shown = out_of.as_ref().filter(|o| i.is_linked_in(o)).and_then(|o| i.place_in(o));
        shown.unwrap_or(&i.collection).clone()
    };
    let items = crate::library::targets(s).into_iter().map(|i| Dragged { key: i.key.clone(), from: from(i), places: i.collections().map(Collection::clone).collect() }).collect();
    s.library.row_drag = Some(RowDrag { items, out_of, over: None, at: [0.0; 2], list: None, alt });
    // Alt let go of after the drop isn't a tap of it, which would open the menu.
    s.alt_tap = None;
}

/// The sidebar's row of `target` as a place they can be dropped on.
pub fn target(e: El, target: Target) -> El {
    e.data(target)
}

/// Whether the rows held would go into the sidebar row `key`: it shows picked.
pub fn is_over(s: &App, key: &str) -> bool {
    s.library.row_drag.as_ref().and_then(|d| d.over.as_ref().filter(|o| o.key == key && d.can(d.mode(), &o.collection))).is_some()
}

fn drop_on(s: &mut App, d: RowDrag) {
    let mode = d.mode();
    let Some(root) = s.library.data.as_ref().map(|d| d.lib.project.root.clone()) else { return };
    let Some(to) = d.over.as_ref().map(|o| o.collection.clone()).filter(|to| d.can(mode, to)) else { return };
    let what = d.items.into_iter().map(|i| What::Item(i.key)).collect();
    moves::run(s, Todo::Carry(Carry { mode, from: root.clone(), to: root, what, out_of: d.out_of, collection: to, paste: false }));
}

/// The label's greatest width, its height, and how far from the pointer it is.
const LABEL_W: f32 = 400.0;
const LABEL_H: f32 = 28.0;
const BESIDE: f32 = 14.0;
const BELOW: f32 = 12.0;

/// By the pointer: how many are held, and over a collection that can take them, what letting go
/// does.
pub fn label(s: &App, k: &Kit) -> Option<El> {
    let d = s.library.row_drag.as_ref()?;
    let c = &k.c;
    let mode = d.mode();
    let words = d.over.as_ref().filter(|o| d.can(mode, &o.collection)).map(|o| {
        let place = o.collection.last().map_or_else(|| t::library_all_items(), String::as_str);
        if mode == Mode::Link { t::library_drop_link(place) } else { t::library_drop_move(place) }
    });
    let mark = if words.is_some() && mode == Mode::Link { &ic::LINK } else { &ic::FILE_DOCUMENT };
    let count = (d.items.len() > 1).then(|| text(d.items.len().to_string()).font(k.ty.small_medium.features(crate::chrome::TNUM)).color(c.text_muted));
    let pill = row()
        .h(LABEL_H)
        .px(8.0)
        .gap(6.0)
        .center_y()
        .radius(k.radius.md)
        .fill(c.bg_base)
        .border(1.0, c.border_base)
        .max_w(LABEL_W)
        .child(icon(mark, 14.0).color(c.icon_muted))
        .children(words.map(|w| text(w).font(k.ty.small_medium).color(c.text_strong).truncate().shrink().min_w(0.0)))
        .children(count);
    let pill = k.elevate(pill, &k.elevation.floating);
    let [x, y] = d.at;
    let dir = crate::i18n::direction();
    let held = row().w(LABEL_W).dir(Direction::Ltr);
    // Above the pointer where there's no room under it.
    let under = d.list.is_none_or(|[_, top, _, h]| y + BELOW + LABEL_H <= top + h);
    let top = if under { y + BELOW } else { y - BELOW - LABEL_H };
    // Right to left the sidebar is at the window's end: the label goes before the pointer.
    let held = if dir == Direction::Rtl { held.absolute(x - BESIDE - LABEL_W, top).justify_end() } else { held.absolute(x + BESIDE, top) };
    // The pointer's place is counted from the window's left, whatever the language's direction.
    Some(el().key("library-held").absolute(0.0, 0.0).w_full().h_full().dir(Direction::Ltr).inert().a11y_hidden().raise().child(held.child(pill.dir(dir))))
}
