//! "Add…" under Related in the details pane: the project's items in a list, searched as the table
//! is, those the one selected is related to checked and first. A press relates the two, or parts
//! them, at once (`moves`, with Undo), and the list stays for the next one.

use super::picking::{self, MAX_H};
use crate::app::App;
use crate::library::backend::moved::Moved;
use crate::library::{TABLE, related, shown, table};
use lanti_library::index::Index;
use lanti_library::search::{hay_matches, query_words};
use reader_i18n::t;
use rune::{El, Key, KeyEvent, TextEdit, Tx, col, row, text};
use rune_kit::{Checkbox, Kit, Placement, Popover};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// The pane's button.
pub const BUTTON: &str = "library-add-related";
const FIELD: &str = "library-relating-search";
const LIST: &str = "library-relating-list";
/// Titles are longer than a filter's values.
const W: f32 = 400.0;

/// The list open. The items that were related when it opened stay first, so that a second press is
/// where the first was.
pub struct Relating {
    /// The item's folder.
    item: PathBuf,
    first: HashSet<PathBuf>,
    /// The keys it is related to, in lower case.
    now: HashSet<String>,
    /// Pressed, and not written yet: what it will be, by the folder.
    turning: HashMap<PathBuf, bool>,
    find: TextEdit,
    /// The items `find` leaves, by their index.
    shown: Vec<usize>,
    /// Which row the keys are at.
    at: usize,
}

impl Relating {
    pub fn composing(&self) -> bool {
        self.find.is_composing()
    }

    pub fn follow(&mut self, moved: &Moved) {
        moved.follow(&mut self.item);
        self.first = std::mem::take(&mut self.first).into_iter().map(|mut dir| (moved.follow(&mut dir), dir).1).collect();
    }

    /// The items as they are now, in the table's order (`sorted`), but for those out of view
    /// (`gone`).
    pub fn take(&mut self, d: &Index, sorted: &[usize], gone: impl Fn(&Path) -> bool) {
        let Some(item) = d.at(&self.item).and_then(|i| d.lib.items.get(i)) else { return self.shown.clear() };
        self.now = d.lib.project.config.related.of(&item.key).iter().map(|k| k.to_ascii_lowercase()).collect();
        let words = query_words(&self.find.text);
        let found = |i: &&usize| d.lib.items.get(**i).zip(d.rows.get(**i)).is_some_and(|(it, r)| !it.outside && it.dir != self.item && hay_matches(&r.hay, &words) && !gone(&it.dir));
        let (first, rest): (Vec<usize>, Vec<usize>) = sorted.iter().filter(found).partition(|&&i| d.lib.items.get(i).is_some_and(|it| self.first.contains(&it.dir)));
        self.shown = first.into_iter().chain(rest).collect();
    }

    fn on(&self, dir: &Path, key: &str) -> bool {
        self.turning.get(dir).copied().unwrap_or_else(|| self.now.contains(&key.to_ascii_lowercase()))
    }
}

fn key(i: usize) -> String {
    format!("library-relating-{i}")
}

/// The list for the item selected.
pub fn open(s: &mut App, tx: &mut Tx) {
    let st = &mut s.library;
    let Some(item) = st.selected_item().filter(|i| !i.outside) else { return };
    let Some(d) = &st.data else { return };
    let now: HashSet<String> = d.lib.project.config.related.of(&item.key).iter().map(|k| k.to_ascii_lowercase()).collect();
    let first = d.lib.items.iter().filter(|i| !i.outside && now.contains(&i.key.to_ascii_lowercase())).map(|i| i.dir.clone()).collect();
    st.relating = Some(Relating { item: item.dir.clone(), first, now, turning: HashMap::new(), find: TextEdit::new(""), shown: Vec::new(), at: 0 });
    st.look_relating();
    tx.focus_when_shown(FIELD, false);
}

fn close(s: &mut App, tx: &mut Tx) {
    s.library.relating = None;
    tx.focus(TABLE, false);
}

/// Once a frame: what was pressed is written, or couldn't be: the rows say what is.
pub fn poll(s: &mut App) -> bool {
    let st = &mut s.library;
    let (Some(r), Some(root)) = (st.relating.as_mut().filter(|r| !r.turning.is_empty()), &st.current) else { return false };
    if st.backend.moves.borrow().busy() || st.backend.scanning(root) {
        return false;
    }
    r.turning.clear();
    true
}

fn typed(s: &mut App, tx: &mut Tx) {
    s.library.look_relating();
    if let Some(r) = &mut s.library.relating {
        r.at = 0;
    }
    step(s, 0, tx);
}

fn step(s: &mut App, by: isize, tx: &mut Tx) {
    let Some(r) = &mut s.library.relating else { return };
    if let Some(at) = table::beside(Some(r.at), by, r.shown.len()) {
        r.at = at;
        tx.scroll_into_view_in(LIST, key(r.shown[at]));
    }
}

/// The item at place `n` related to the one selected, or no longer.
fn toggle(s: &mut App, n: usize) {
    let Some(d) = s.library.data.clone() else { return };
    let Some(r) = &mut s.library.relating else { return };
    let (Some(me), Some(other)) = (d.at(&r.item).and_then(|i| d.lib.items.get(i)), r.shown.get(n).and_then(|&i| d.lib.items.get(i))) else { return };
    r.at = n;
    let on = !r.on(&other.dir, &other.key);
    r.turning.insert(other.dir.clone(), on);
    related::set(s, vec![me.key.clone(), other.key.clone()], on);
}

/// Return: the row the keys are at. What was typed is selected, for the next search to replace it.
fn toggle_here(s: &mut App, _tx: &mut Tx) {
    let Some(at) = s.library.relating.as_ref().map(|r| r.at) else { return };
    toggle(s, at);
    if let Some(r) = &mut s.library.relating {
        let len = r.find.text.len();
        r.find.set_selection(0, len);
    }
}

/// The keys of the field that aren't typing, as the filters' list has them.
fn field_key(s: &mut App, ev: &KeyEvent, tx: &mut Tx) -> bool {
    match &ev.key {
        Key::Escape => close(s, tx),
        Key::Text(t) if t == " " && s.library.relating.as_ref().is_some_and(|r| r.find.text.is_empty()) => toggle_here(s, tx),
        _ => return false,
    }
    true
}

/// The keys of the list, once it was pressed on.
fn list_key(s: &mut App, ev: &KeyEvent, tx: &mut Tx) -> bool {
    match &ev.key {
        Key::Down => step(s, 1, tx),
        Key::Up => step(s, -1, tx),
        Key::Enter => toggle_here(s, tx),
        Key::Text(t) if t == " " => toggle_here(s, tx),
        _ => return false,
    }
    true
}

/// The list over the window, while it's open.
pub fn layer(s: &App, k: &Kit, layer: &mut Vec<El>) {
    let Some(r) = s.library.relating.as_ref().filter(|_| shown(s) && s.library.data.is_some()) else { return };
    let here = r.shown.get(r.at).copied().map(key).unwrap_or_default();
    let field = table::search(&r.find, FIELD, t::library_find_related(), |s: &mut App| s.library.relating.as_mut().map(|r| &mut r.find), typed, step, k)
        .active_descendant(here.clone())
        .on_key_preview(field_key)
        .on_submit(toggle_here);
    let head = col().w_full().padding(8.0).border_sides([0.0, 0.0, 1.0, 0.0], k.c.border_weak).children([table::search_box("library-relating-search-box", field, k).w_full()]);
    let key_of = |s: &App, n: usize| s.library.relating.as_ref()?.shown.get(n).copied().map(key);
    let rows = if r.shown.is_empty() {
        picking::no_match(k)
    } else {
        picking::list_box(LIST, t::library_related(), r.shown.len(), here, key_of, row_el, list_key, k)
    };
    let body = col().w_full().max_h(MAX_H).shrink().min_h(0.0).child(head).child(rows);
    Popover::new("library-relating")
        .label(t::library_add_related())
        .anchor_key(BUTTON)
        .placement(Placement::BottomStart)
        .gutter(4.0)
        .width(W)
        .padding(0.0)
        .open(true)
        .close_on_escape(true)
        .focus_return(false)
        .on_close_tx(close)
        .child(body)
        .build_overlay(k, layer);
}

fn row_el(s: &App, n: usize, k: &Kit) -> Option<El> {
    let c = &k.c;
    let r = s.library.relating.as_ref()?;
    let d = s.library.data.as_ref()?;
    let &i = r.shown.get(n)?;
    let (item, l) = (d.lib.items.get(i)?, d.rows.get(i)?);
    let (here, on, by) = (r.at == n, r.on(&item.dir, &item.key), related::by(l));
    let e = row()
        .role("option")
        .label(l.title.clone())
        .description(by.clone())
        .focus_selected(here)
        .w_full()
        .h(picking::ROW_H)
        .px(8.0)
        .gap(8.0)
        .center_y()
        .radius(k.radius.md)
        .preserve_focus_on_press(true)
        .child(Checkbox::new(on).build(k).inert().a11y_hidden())
        .child(text(l.title.clone()).font(k.ty.ui).color(c.text_base).truncate().grow(1.0).shrink().min_w(0.0).help_when_truncated(l.title.clone()))
        .child(text(by).font(k.ty.small.features(crate::chrome::TNUM)).color(c.text_faint).truncate().max_w(140.0))
        .checked(on)
        .on_press(move |s: &mut App, _: &mut Tx| toggle(s, n));
    Some(if here { e.fill(c.hover) } else { e.hover(c.hover) })
}
