//! "Tags…": the project's tags in a list for the items selected, each checked when all of them have
//! it and with a dash when some do. A press gives a tag to them all, or takes it off them, at once
//! (`moves`, with Undo), and the list stays for the next one; a name no tag has yet can be typed.
//! The items are those selected when it opened, whatever the table shows after.

use super::picking::{self, MAX_H, W};
use crate::app::App;
use crate::library::backend::moved::Moved;
use crate::library::backend::moves::{self, How, Retag, Todo};
use crate::library::{TABLE, shown, table};
use lanti_library::Item;
use lanti_library::facet::{self, Facet};
use lanti_library::index::Index;
use lanti_library::search::query_words;
use lanti_library::tags::{self, Change};
use reader_i18n::t;
use rune::{El, Key, KeyEvent, TextEdit, Tx, col, icon, row, text};
use rune_kit::{Checkbox, Kit, Placement, Popover};
use rune_theme_opencode::icons as ic;
use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// The details pane's button, with several items selected.
pub const BUTTON: &str = "library-tags-button";
const FIELD: &str = "library-tagging-search";
const LIST: &str = "library-tagging-list";
/// The key of the row that makes a new tag.
const NEW: &str = "library-tagging-new";

/// Where the list opens.
#[derive(Clone, Copy)]
pub enum Place {
    /// Where the menu was.
    At(f32, f32),
    /// Under [`BUTTON`].
    Button,
}

/// The list open. Its rows keep the order they had when it opened, so that a second press is
/// where the first was; one made here comes first.
pub struct Tagging {
    place: Place,
    root: PathBuf,
    /// The items' folders.
    items: Vec<PathBuf>,
    /// How many of them there are still.
    there: usize,
    rows: Vec<Row>,
    find: TextEdit,
    /// The rows `find` leaves, by their index.
    shown: Vec<usize>,
    /// The name typed, when no tag has it: the last row makes it.
    new: Option<String>,
    /// Which row the keys are at.
    at: usize,
}

struct Row {
    name: String,
    /// How many items of the project have it, and how many of these.
    count: usize,
    of: usize,
    /// Pressed, and not written yet: what it will be.
    turning: Option<bool>,
}

impl Tagging {
    pub fn composing(&self) -> bool {
        self.find.is_composing()
    }

    pub fn follow(&mut self, moved: &Moved) {
        for dir in &mut self.items {
            moved.follow(dir);
        }
    }

    /// The items among those of the project, in one pass over them.
    fn of<'a>(&self, d: &'a Index) -> Vec<&'a Item> {
        let mine: HashSet<&Path> = self.items.iter().map(PathBuf::as_path).collect();
        d.lib.items.iter().filter(|i| mine.contains(i.dir.as_path())).collect()
    }

    /// The tags as they are now.
    pub fn take(&mut self, d: &Index) {
        let items = self.of(d);
        self.there = items.len();
        let mut of: HashMap<&str, usize> = HashMap::new();
        for t in items.iter().flat_map(|i| &i.tags) {
            *of.entry(t).or_default() += 1;
        }
        let of = |name: &str| of.get(name).copied().unwrap_or_default();
        let mut counts: HashMap<&str, usize> = d.tags.iter().map(|(t, n)| (t.as_str(), *n)).collect();
        // One that no item has any more stays, to be given back.
        for r in &mut self.rows {
            (r.count, r.of) = (counts.remove(r.name.as_str()).unwrap_or_default(), of(&r.name));
        }
        let opening = self.rows.is_empty();
        let mut rows: Vec<Row> = d.tags.iter().filter(|(t, _)| counts.contains_key(t.as_str())).map(|(t, n)| Row { name: t.clone(), count: *n, of: of(t), turning: None }).collect();
        if opening {
            rows.sort_by_key(|r| (r.of == 0, Reverse(r.count)));
        }
        if !rows.is_empty() {
            self.rows.splice(0..0, rows);
            self.look();
        }
    }

    /// The rows what is typed finds, and whether it is a new name.
    fn look(&mut self) {
        let words = query_words(&self.find.text);
        self.shown = self.rows.iter().enumerate().filter(|(_, r)| facet::finds(Facet::Tags, &r.name, &words)).map(|(i, _)| i).collect();
        self.new = tags::name(&self.find.text).ok().filter(|name| !self.rows.iter().any(|r| r.name == *name));
    }

    fn len(&self) -> usize {
        self.shown.len() + usize::from(self.new.is_some())
    }

    /// All of the items have the tag of `r`, or will.
    fn on(&self, r: &Row) -> bool {
        r.turning.unwrap_or(self.there > 0 && r.of >= self.there)
    }

    /// The key of the row at place `n`.
    fn key(&self, n: usize) -> Option<String> {
        match self.shown.get(n) {
            Some(i) => Some(format!("library-tagging-{}", self.rows.get(*i)?.name)),
            None => (n < self.len()).then(|| NEW.to_string()),
        }
    }
}

/// The list of tags for the items selected.
pub fn open(s: &mut App, place: Place, tx: &mut Tx) {
    let items: Vec<PathBuf> = crate::library::targets(s).into_iter().map(|i| i.dir.clone()).collect();
    let Some(d) = s.library.data.clone().filter(|_| !items.is_empty() && crate::library::can_add(s)) else { return };
    let mut t = Tagging { place, root: d.lib.project.root.clone(), items, there: 0, rows: Vec::new(), find: TextEdit::new(""), shown: Vec::new(), new: None, at: 0 };
    t.take(&d);
    s.library.tagging = Some(t);
    tx.focus_when_shown(FIELD, false);
}

fn close(s: &mut App, tx: &mut Tx) {
    s.library.tagging = None;
    tx.focus(TABLE, false);
}

/// Once a frame: what was pressed is written, or couldn't be: the rows say what is.
pub fn poll(s: &mut App) -> bool {
    let Some(t) = s.library.tagging.as_mut().filter(|t| t.rows.iter().any(|r| r.turning.is_some())) else { return false };
    if s.library.backend.moves.borrow().busy() || s.library.backend.scanning(&t.root) {
        return false;
    }
    t.rows.iter_mut().for_each(|r| r.turning = None);
    true
}

/// Typed: the keys are at the tag of that very name, else at the first one found.
fn typed(s: &mut App, tx: &mut Tx) {
    if let Some(t) = &mut s.library.tagging {
        t.look();
        let name = t.find.text.trim();
        t.at = t.shown.iter().position(|&i| t.rows[i].name == name).unwrap_or_default();
    }
    step(s, 0, tx);
}

fn step(s: &mut App, by: isize, tx: &mut Tx) {
    let Some(t) = &mut s.library.tagging else { return };
    if let Some(at) = table::beside(Some(t.at), by, t.len()) {
        t.at = at;
        if let Some(key) = t.key(at) {
            tx.scroll_into_view_in(LIST, key);
        }
    }
}

/// The tag at place `n` given to all of the items, or taken off when all have it.
fn toggle(s: &mut App, n: usize) {
    let Some(d) = s.library.data.clone() else { return };
    let Some(t) = &mut s.library.tagging else { return };
    if n >= t.len() {
        return;
    }
    t.at = n;
    let i = match t.shown.get(n) {
        Some(&i) => i,
        None => {
            let Some(name) = t.new.take() else { return };
            t.rows.insert(0, Row { name, count: 0, of: 0, turning: None });
            t.look();
            t.at = t.shown.iter().position(|&i| i == 0).unwrap_or_default();
            0
        }
    };
    let on = !t.on(&t.rows[i]);
    // Pressed twice in a row: what the items have now isn't what they will when its turn comes.
    let again = t.rows[i].turning.replace(on).is_some();
    let name = t.rows[i].name.clone();
    let (change, how) = if on { (Change { add: vec![name.clone()], remove: Vec::new() }, How::Added(name)) } else { (Change::remove(&name), How::Removed(name)) };
    let items = if again { t.items.iter().map(|dir| (dir.clone(), change.clone())).collect() } else { tags::planned(&t.of(&d), &change) };
    let root = t.root.clone();
    moves::start(s, Todo::Tags(Retag { root, items, how }));
}

/// Return: the row the keys are at. What was typed is selected, for the next name to replace it.
fn toggle_here(s: &mut App, _tx: &mut Tx) {
    let Some(at) = s.library.tagging.as_ref().map(|t| t.at) else { return };
    toggle(s, at);
    if let Some(t) = &mut s.library.tagging {
        let len = t.find.text.len();
        t.find.set_selection(0, len);
    }
}

/// The keys of the field that aren't typing, as the filters' list has them.
fn field_key(s: &mut App, ev: &KeyEvent, tx: &mut Tx) -> bool {
    match &ev.key {
        Key::Escape => close(s, tx),
        Key::Text(t) if t == " " && s.library.tagging.as_ref().is_some_and(|t| t.find.text.is_empty()) => toggle_here(s, tx),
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
    let Some(t) = s.library.tagging.as_ref().filter(|_| shown(s) && s.library.data.is_some()) else { return };
    let here = t.key(t.at).unwrap_or_default();
    let field = table::search(&t.find, FIELD, t::library_find_tag(), |s: &mut App| s.library.tagging.as_mut().map(|t| &mut t.find), typed, step, k)
        .active_descendant(here.clone())
        .on_key_preview(field_key)
        .on_submit(toggle_here);
    let head = col().w_full().padding(8.0).children([table::search_box("library-tagging-search-box", field, k).w_full()]);
    let key_of = |s: &App, n: usize| s.library.tagging.as_ref()?.key(n);
    let rows = (t.len() > 0).then(|| picking::list_box(LIST, t::library_tags(), t.len(), here, key_of, row_el, list_key, k));
    let line = [0.0, 0.0, if rows.is_some() { 1.0 } else { 0.0 }, 0.0];
    let body = col().w_full().max_h(MAX_H).shrink().min_h(0.0).child(head.border_sides(line, k.c.border_weak)).children(rows);
    let p = Popover::new("library-tagging").label(t::library_edit_tags());
    let p = match t.place {
        Place::At(x, y) => p.at(x, y),
        Place::Button => p.anchor_key(BUTTON).gutter(4.0),
    };
    p.placement(Placement::BottomStart).width(W).padding(0.0).open(true).close_on_escape(true).focus_return(false).on_close_tx(close).child(body).build_overlay(k, layer);
}

fn row_el(s: &App, n: usize, k: &Kit) -> Option<El> {
    let t = s.library.tagging.as_ref()?;
    let here = t.at == n;
    let press = move |s: &mut App, _: &mut Tx| toggle(s, n);
    if let Some(&i) = t.shown.get(n) {
        let r = t.rows.get(i)?;
        let on = t.on(r);
        let some = !on && r.turning.is_none() && r.of > 0;
        return Some(picking::option(&r.name, r.count, Checkbox::new(on).indeterminate(some), here, k).checked(on).on_press(press));
    }
    let words = t::library_new_tag(t.new.as_ref()?);
    let c = &k.c;
    let e = row()
        .role("option")
        .label(words.clone())
        .focus_selected(here)
        .w_full()
        .h(picking::ROW_H)
        .px(8.0)
        .gap(8.0)
        .center_y()
        .radius(k.radius.md)
        .preserve_focus_on_press(true)
        .child(icon(&ic::PLUS, 16.0).color(c.icon_muted))
        .child(text(words).font(k.ty.ui).color(c.text_base).truncate().grow(1.0).shrink().min_w(0.0))
        .on_press(press);
    Some(if here { e.fill(c.hover) } else { e.hover(c.hover) })
}
