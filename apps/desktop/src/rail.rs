//! The outer document navigator. Keep the reserved width separate from the painted width:
//! peeking at an unpinned strip never changes the PDF's viewport or requests new tiles.

use crate::{app::App, chrome, groups, own_menu::{Item, Row, Rows}};
use reader_core::tabs::{TabGroup, TabLayout};
use reader_i18n::t;
use rune::{Cursor, Direction, Drag, El, Phase, PointerPress, Tx, col, el, icon, row, text};
use rune_kit::{ControlSize, IconButton, IconButtonVariant, Kit, shell};
use rune_kit::glyphs;
use rune_theme_opencode::icons as ic;
use std::collections::HashMap;

const COMPACT: f32 = 48.0;
/// How far the divider stops short of the body's top and bottom: a little inside the frame's own
/// inset (`chrome::INSET`), so it reads as part of the sidebar's column, not a window-high rule.
const LINE_INSET: f32 = 12.0;
/// The height a strip along the window's foot takes: its tabs' 28 and the inset under them (the
/// frame's own inset is over them).
pub const FOOT: f32 = 28.0 + chrome::INSET;
/// The titlebar's start, before any tab: where a menu with no button of its own opens.
pub const LEAD: &str = "titlebar-lead";

/// Where the tabs are, as the window shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Top,
    Bottom,
    Left,
    Right,
}

impl Place {
    pub const ALL: [Place; 4] = [Place::Top, Place::Bottom, Place::Left, Place::Right];

    pub fn words(self) -> &'static str {
        match self {
            Place::Top => t::tabs_at_top(),
            Place::Bottom => t::tabs_at_bottom(),
            Place::Left => t::tabs_at_left(),
            Place::Right => t::tabs_at_right(),
        }
    }

    /// The words with nothing over them to say what they place.
    fn whole(self) -> &'static str {
        match self {
            Place::Top => t::tabs_on_top(),
            Place::Bottom => t::tabs_on_bottom(),
            Place::Left => t::tabs_on_left(),
            Place::Right => t::tabs_on_right(),
        }
    }

    /// The setting's value.
    fn name(self) -> &'static str {
        match self {
            Place::Top => "top",
            Place::Bottom => "bottom",
            Place::Left => "left",
            Place::Right => "right",
        }
    }

    fn id(self) -> &'static str {
        match self {
            Place::Top => "tabs-top",
            Place::Bottom => "tabs-bottom",
            Place::Left => "tabs-left",
            Place::Right => "tabs-right",
        }
    }
}

/// The layout says start and end, as the rest of the window is laid out; a person sees left and right.
pub fn place(l: TabLayout) -> Place {
    match (l.vertical, l.bottom) {
        (false, false) => Place::Top,
        (false, true) => Place::Bottom,
        (true, _) if l.end != rtl() => Place::Right,
        (true, _) => Place::Left,
    }
}

/// Where the tabs are, in the settings file. The session has it too, with the rail's width and fold.
const POSITION: &str = "tabs.position";

/// `l` with the tabs where the settings file has them, if it says.
pub fn placed(mut l: TabLayout) -> TabLayout {
    let to = crate::config::string(POSITION).and_then(|v| Place::ALL.into_iter().find(|p| p.name() == v));
    if let Some(to) = to.filter(|to| *to != place(l)) {
        l.vertical = matches!(to, Place::Left | Place::Right);
        if l.vertical {
            l.end = (to == Place::Right) != rtl();
        } else {
            l.bottom = to == Place::Bottom;
        }
    }
    l
}

/// The settings file, or the way the language reads, changed: the tabs where the file has them.
pub fn follow(s: &mut App) {
    let l = placed(s.tab_layout);
    if l != s.tab_layout {
        s.tab_layout = l;
        s.relayout();
    }
}

/// The person moved the tabs: into the settings file.
pub fn keep(s: &App) {
    crate::config::set(POSITION, Some(place(s.tab_layout).name()));
}

pub fn put(s: &mut App, to: Place, tx: &mut Tx) {
    if place(s.tab_layout) == to {
        return;
    }
    let vertical = matches!(to, Place::Left | Place::Right);
    if vertical {
        s.tab_layout.end = (to == Place::Right) != rtl();
    } else {
        s.tab_layout.bottom = to == Place::Bottom;
    }
    if vertical != s.tab_layout.vertical {
        groups::toggle_vertical(s, tx);
        return;
    }
    tx.instant();
    s.rail.peek = false;
    s.tab_drag = Default::default();
    s.mark_tabs_changed();
    keep(s);
}

/// The menu rows that put the tabs in a place, and fold the rail: `under` a row that names them,
/// or a menu of their own.
pub fn places(s: &App, under: bool) -> Vec<Row> {
    let now = place(s.tab_layout);
    let rows = Place::ALL.into_iter().fold(Rows::new(), |rows, p| rows.item(Item::new(p.id(), if under { p.words() } else { p.whole() }).checked(p == now)));
    rows.group().item_if(s.tab_layout.vertical, Item::new("tabs-fold", fold_words(s)).shortcut_of("toggle-tab-rail")).done()
}

/// A pick among those rows; false when it is another's.
pub fn pick(s: &mut App, picked: &str, tx: &mut Tx) -> bool {
    if picked == "tabs-fold" {
        groups::toggle_pin(s);
        return true;
    }
    let to = Place::ALL.into_iter().find(|p| p.id() == picked);
    if let Some(to) = to {
        put(s, to, tx);
    }
    to.is_some()
}

fn fold_words(s: &App) -> &'static str {
    if s.tab_layout.pinned { t::collapse_tab_rail() } else { t::expand_tab_rail() }
}

#[derive(Default)]
pub struct State {
    pub edit: Option<groups::Edit>,
    pub peek: bool,
    /// The resize edge under the pointer, or being dragged: what lights its handle.
    pub edge: bool,
    pub resizing: bool,
    pub closing: Vec<u64>,
    rows: HashMap<Target, [f32; 4]>,
    over: Option<Target>,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Target {
    Tab(u64),
    Group(u64),
}

impl State {
    pub fn over_tab(&self, id: u64) -> bool {
        self.over == Some(Target::Tab(id))
    }

    pub fn prune(&mut self, tabs: &[crate::tab::Tab], groups: &[TabGroup]) {
        self.rows.retain(|key, _| match key {
            Target::Tab(id) => tabs.iter().any(|t| t.id == *id),
            Target::Group(id) => groups.iter().any(|g| g.id == *id),
        });
    }
}

pub(crate) fn rtl() -> bool { crate::i18n::direction() == Direction::Rtl }

/// The titlebar's two ends: the app's menu, the search at the end of the tabs, and the rail's
/// fold button on the rail's side.
pub fn ends(s: &App, k: &Kit, menu: Option<El>) -> (El, Vec<El>) {
    let lead = row().key(LEAD).h(28.0).center_y().gap(2.0).children(menu);
    if !s.tab_layout.vertical {
        // Along the foot, the search is there with the tabs.
        return (lead, if s.tab_layout.bottom { Vec::new() } else { vec![crate::tab_search::button(k)] });
    }
    // Chevrons the way the rail goes: the button collapses and expands it (a pin said otherwise).
    let glyph = if s.tab_layout.pinned == (place(s.tab_layout) == Place::Left) { &glyphs::CHEVRONS_LEFT } else { &glyphs::CHEVRONS_RIGHT };
    let fold = IconButton::new(glyph).variant(IconButtonVariant::GhostMuted).control_size(ControlSize::Large)
        .help(fold_words(s))
        .on_press(|s: &mut App, _: &mut Tx| groups::toggle_pin(s))
        .build(k).key("tabs-pin").preserve_focus_on_press(true);
    let search = crate::tab_search::button(k);
    if s.tab_layout.end { (lead, vec![search, fold]) } else { (lead.child(fold).child(search), Vec::new()) }
}

pub fn context(s: &mut App, p: PointerPress, _: &mut Tx) {
    let rows = places(s, false);
    crate::own_menu::open(s, t::tab_position(), rows, p, |s, picked, tx| {
        pick(s, picked, tx);
    });
}

pub fn open_in(_: &mut App, group: u64, tx: &mut Tx) {
    let options = crate::files::open_document_options(true);
    crate::files::ask_open(tx, options, move |s: &mut App, paths, _| {
        if paths.is_empty() { return; }
        for path in paths {
            s.open_path(path);
            if let Some(id) = s.tab().map(|tab| tab.id) {
                groups::set_group(s, id, Some(group));
            }
        }
        if let Some(g) = s.tab_groups.iter_mut().find(|g| g.id == group && g.collapsed) {
            g.collapsed = false;
            s.mark_tabs_changed();
        }
    });
}

/// The first render must use the same width as the live pane; otherwise launch queues
/// a full window's worth of tiles, then throws them away as soon as the rail mounts.
pub fn reserved(layout: TabLayout, window: f32) -> f32 {
    if !layout.vertical { 0.0 } else if layout.pinned { layout.width.clamp(180.0, (window - 360.0).clamp(180.0, 420.0)) } else { COMPACT }
}

/// The height a strip along the foot takes from the window.
pub fn foot(layout: TabLayout) -> f32 {
    if !layout.vertical && layout.bottom { FOOT } else { 0.0 }
}

/// What the tabs leave of a window `window` points large, its titlebar included.
pub fn room(layout: TabLayout, window: (f32, f32)) -> (f32, f32) {
    (window.0 - reserved(layout, window.0), window.1 - foot(layout))
}

pub fn body(s: &App, k: &Kit, window: (f32, f32), strip_w: Option<f32>, y: f32, viewer: El) -> El {
    if !s.tab_layout.vertical {
        let content = chrome::body(s, k, k.dark, room(s.tab_layout, window), y, viewer);
        if !s.tab_layout.bottom {
            return content;
        }
        let strip = row().key("tabs-foot").role("navigation").label(t::tabs()).w_full().h(FOOT).px(chrome::INSET).pb(chrome::INSET)
            .fill(k.c.bg_deep).on_secondary_press(context)
            .child(row().grow(1.0).min_w(0.0).h_full().center_y().child(chrome::horizontal_strip(s, k, strip_w, 28.0, 0.0, 0.0)))
            .child(crate::tab_search::button(k));
        return col().key("workspace").w_full().grow(1.0).min_h(0.0).instant_changes().child(content).child(strip);
    }
    let layout = s.tab_layout;
    let limit = (window.0 - 360.0).clamp(180.0, 420.0);
    let width = layout.width.clamp(180.0, limit);
    let reserved = reserved(layout, window.0);
    let compact = !layout.pinned && !s.rail.peek;
    let peeking = !layout.pinned && s.rail.peek;
    let painted = if compact { COMPACT } else { width };
    let content = chrome::body(s, k, k.dark, (window.0 - reserved, window.1), y, viewer);
    // Rune mirrors the start/end pins along with the spacer under RTL.
    let (start, end) = if layout.end { (None, Some(0.0)) } else { (Some(0.0), None) };
    let mut rail = col().key("tab-rail").role("navigation").label(t::tabs())
        .pin(start, Some(0.0), end, Some(0.0))
        .w(painted).px(6.0).py(8.0).gap(6.0).fill(k.c.bg_deep)
        .on_hover_change(|s: &mut App, over, tx: &mut Tx| {
            // A menu opened from the rail blocks it, which reads as the pointer leaving: the rail
            // stays open under its menu and folds when the menu closes (`own_menu::closed`).
            if !over && s.own_menu.is_some() {
                tx.live_only();
                return;
            }
            if !s.tab_layout.pinned && s.rail.peek != over {
                s.rail.peek = over;
                tx.instant();
            } else {
                tx.live_only();
            }
        })
        .on_secondary_press(context)
        .child(chrome::strip(s, k, None, true, compact));
    // Centred on the rail's last column of points, `inset` from the body's top and bottom.
    let edge = |w: f32, inset: f32| {
        let x = Some((1.0 - w) / 2.0);
        let (start, end) = if layout.end { (x, None) } else { (None, x) };
        el().pin(start, Some(inset), end, Some(inset)).w(w)
    };
    // The frame is a rounded card of its own, so beside it the rail needs no line: the gap is
    // the edge. Only an open sidebar, which shares the rail's background, gets a quiet divider;
    // the resize edge hovered or dragged shows a 2 pt accent handle in its place.
    if layout.pinned && (s.rail.edge || s.rail.resizing) {
        rail = rail.child(edge(2.0, LINE_INSET).key("tab-rail-handle").radius(1.0).fill(k.c.bg_accent));
    } else if !layout.end && (chrome::sidebar_open(s) || crate::library::hooks::sidebar_shown(s, window.0 - reserved)) && !peeking {
        rail = rail.child(edge(1.0, LINE_INSET).key("tab-rail-line").radius(0.5).fill(k.c.border_muted));
    }
    if layout.pinned {
        rail = rail.child(edge(9.0, 0.0).key("tab-rail-resize").cursor(Cursor::ResizeColumn)
            .label(t::resize_tab_rail()).help(t::resize_tab_rail()).role("separator")
            .touch_drags_at_once().touch_drag_axis(true)
            .on_hover_change(|s: &mut App, over, tx: &mut Tx| {
                if s.rail.edge != over {
                    s.rail.edge = over;
                    tx.instant();
                }
            })
            .on_drag(move |s: &mut App, d: &mut Drag, tx: &mut Tx| {
                if d.phase == Phase::Down {
                    d.data = if d.clicks == 2 { TabLayout::default().width } else { width };
                }
                let resizing = d.phase != Phase::Up;
                if s.rail.resizing != resizing {
                    s.rail.resizing = resizing;
                    tx.instant();
                }
                let dx = if layout.end != rtl() { -d.dx } else { d.dx };
                let next = (d.data + dx).clamp(180.0, limit);
                if s.tab_layout.width != next {
                    s.tab_layout.width = next;
                    s.mark_tabs_changed();
                    tx.instant();
                }
            }));
    }
    // A peeking rail floats over the frame: a shadow, not a line, marks its edge.
    if peeking {
        rail = k.elevate(rail, &k.elevation.floating);
    }
    let workspace = row().key("workspace").w_full().grow(1.0).min_h(0.0).instant_changes()
        .children((!layout.end).then(|| el().w(reserved)))
        .child(col().grow(1.0).min_w(0.0).h_full().child(content))
        .children(layout.end.then(|| el().w(reserved)));
    workspace.child(if s.settings.open { rail.inert().a11y_hidden() } else { rail })
}

pub fn row_height() -> f32 { 32.0 }

pub fn headers(s: &App, k: &Kit, vertical: bool, compact: bool, top_pad: f32) -> (Vec<shell::TabGroup>, f32) {
    let mut total_w = 0.0;
    let mut headers = Vec::with_capacity(s.tab_groups.len());
    let mut i = 0;
    while i < s.tabs.len() {
        let start = i;
        let Some(id) = s.tabs[i].group else { i += 1; continue };
        while i < s.tabs.len() && s.tabs[i].group == Some(id) { i += 1; }
        let Some(g) = s.tab_groups.iter().find(|g| g.id == id) else { continue };
        let active = s.tab().is_some() && (start..i).contains(&s.active);
        let (mut chip, length) = header(s, k, g, i - start, active, vertical, compact);
        if !vertical {
            chip = chip.focus_ring(2.0, -2.0, k.c.border_focus);
            if s.tab_drag.torn_out_group().and_then(|gid| gid.parse::<u64>().ok()) == Some(id) {
                chip = k.elevate(chip, &k.elevation.floating);
            }
        }
        let header = if !vertical && top_pad > 0.0 {
            row().w(length).h_full().pt(top_pad).center_y().child(chip)
        } else {
            chip
        };
        total_w += length + 6.0;
        // Ranges in the strip's tabs, after the library's (`library::hooks`).
        let before = crate::library::hooks::before_documents(s);
        let group = shell::TabGroup::new(id.to_string(), start + before..i + before, header, length).collapsed(g.collapsed);
        // Horizontal tabs paint their own group-accent bar on the 28 pt inset visual pill.
        let group = if vertical { group.color(groups::color(g.color, k.dark)) } else { group };
        headers.push(group.decorate(move |e| {
            let e = target(e, Target::Group(id)).role("button").focusable(true)
                .on_secondary_press(move |s: &mut App, p: PointerPress, _: &mut Tx| groups::menu(s, id, p));
            if vertical { e } else { e.no_focus_ring() }
        }));
    }
    (headers, total_w)
}

fn header(s: &App, k: &Kit, g: &TabGroup, count: usize, active: bool, vertical: bool, compact: bool) -> (El, f32) {
    let id = g.id;
    let accent = groups::color(g.color, k.dark);
    let height = if vertical { row_height() } else { 26.0 };
    let name = &g.name;
    let badge = if g.collapsed { format!(" {count}") } else { String::new() };
    let length = if vertical { height } else { (rune::text::measure(&format!("{name}{badge}"), &[], k.ty.small_medium, None).0.ceil() + if g.collapsed { 86.0 } else { 70.0 }).clamp(96.0, 224.0) };
    let selected = (g.collapsed && active) || s.rail.over == Some(Target::Group(id));
    let mut chip = row().h(height).gap(4.0).center_y().radius(k.radius.md)
        .fill(accent.alpha(if selected { 0.24 } else { 0.11 }))
        .help(name.clone()).label(format!("{name} {count}"));
    if selected { chip = chip.border(1.0, accent); }
    chip = if vertical { chip.w_full() } else { chip.w(length) };
    let dot = el().size(8.0, 8.0).radius(4.0).fill(accent);
    if compact { return (chip.justify_center().child(dot), length); }
    let fold = if !g.collapsed { &ic::CHEVRON_DOWN } else if rtl() { &ic::CHEVRON_LEFT } else { &ic::CHEVRON_RIGHT };
    // As the strip's `+`: a Start tab, here in the group; the file picked from it stays in it.
    let plus = IconButton::new(&ic::PLUS).variant(IconButtonVariant::GhostMuted)
        .control_size(ControlSize::Small).help(t::new_tab_in_group())
        .on_press(move |s: &mut App| s.new_start_tab(Some(id)))
        .build(k).key(format!("open-in-{id}")).preserve_focus_on_press(true);
    chip = chip.px(5.0).child(icon(fold, 14.0).color(k.c.icon_muted)).child(dot)
        .child(text(name.clone()).font(k.ty.small_medium).color(k.c.text_strong).truncate().min_w(0.0).grow(1.0).shrink());
    if g.collapsed {
        chip = chip.child(text(count.to_string()).font(k.ty.small.features(chrome::TNUM)).color(k.c.text_base).px(5.0).radius(8.0).fill(k.c.bg_base));
    }
    (chip.child(plus), length)
}

// The kit reorders whole groups but confines each tab to its original range. While groups
// exist, use the same slots as drop targets so a single gesture can change membership too.
fn target(e: El, key: Target) -> El {
    e.on_layout_tx(move |s: &mut App, rect, tx: &mut Tx| {
        s.rail.rows.insert(key, rect);
        tx.live_only();
    })
}

pub fn decorate(s: &App, e: El, id: u64, vertical: bool, k: &Kit) -> El {
    if s.tab_groups.is_empty() { return e; }
    let mut e = target(e, Target::Tab(id));
    if vertical && s.rail.over == Some(Target::Tab(id)) { e = e.border(1.0, k.c.border_focus).radius(k.radius.md); }
    e.claims_drag_axis(!vertical).drag_threshold(5.0).on_drag(move |s: &mut App, d: &mut Drag, tx: &mut Tx| drag_tab(s, id, d, tx))
}

/// Shared drag handler for reordering/grouping/tearing out a tab while tab groups exist.
pub(crate) fn drag_tab(s: &mut App, id: u64, d: &mut Drag, tx: &mut Tx) {
    {
        if d.phase == Phase::Down { return; }
        let [x,y] = d.window_point();
        let hit = |key| s.rail.rows.get(&key).is_some_and(|&[l,t,w,h]| x >= l && x < l+w && y >= t && y < t+h);
        let over = s.tab_groups.iter().map(|g| Target::Group(g.id)).find(|&key| hit(key))
            .or_else(|| s.tabs.iter().filter(|t| !s.tab_groups.iter().any(|g| Some(g.id) == t.group && g.collapsed))
                .map(|t| Target::Tab(t.id)).find(|&key| hit(key)));
        if d.phase == Phase::Move {
            s.rail.over = over;
            crate::split::tear_move(s, [x,y], over.is_none());
            crate::windows::drag::moved(s, id, [x,y], d.screen_point(), over.is_none(), tx);
        } else {
            s.rail.over = None;
            if d.cancelled() {
                crate::windows::drag::over(s);
                return;
            }
            // Told of every drop: over a tab or a group it isn't outside.
            if crate::windows::drag::dropped(s, id, d.screen_point(), tx) { return; }
            if over.is_some() { s.split_drop = None; }
            match over {
                Some(Target::Group(g)) => groups::set_group(s, id, Some(g)),
                Some(Target::Tab(other)) => {
                    let index = |id| s.tabs.iter().position(|t| t.id == id);
                    if let (Some(from), Some(to)) = (index(id), index(other)) { s.move_tab(from, to); }
                }
                None => crate::split::tear_out(s, &id.to_string(), Some([x,y])),
            }
        }
        tx.instant();
    }
}
