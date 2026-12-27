//! The list the values of a facet are picked from to filter the table by (`filters`): a search
//! field over it where there can be many, a check, the value and how many items picking it leaves.
//! A pick filters at once and the list stays, for the next one.

use super::filters::By;
use crate::app::App;
use crate::library::ingest::by_hand;
use crate::library::{TABLE, narrowed, shown, table};
use lanti_library::facet::{self, Counted, Facet, Value};
use lanti_library::listing::Attached;
use lanti_library::reading::ReadingStatus;
use lanti_library::search::query_words;
use reader_i18n::t;
use rune::{El, GrowthSpec, Key, KeyEvent, ScrollSpec, TextEdit, Tx, col, el, row, text};
use rune_kit::{Checkbox, Kit, Placement, Popover, ScrollBar, SegmentedControl};
use std::borrow::Cow;
use std::cmp::Reverse;
use std::collections::HashMap;

/// How wide it is, how tall it gets, and a row of it (visual.md 7).
pub const W: f32 = 320.0;
pub(super) const MAX_H: f32 = 400.0;
pub(super) const ROW_H: f32 = 28.0;

const FIELD: &str = "library-pick-search";
const LIST: &str = "library-pick-list";

/// The list open. Its rows keep the order they had when it opened, so that a second press is
/// where the first was: only the checks and the counts change.
pub struct List {
    pub facet: Facet,
    rows: Vec<Row>,
    /// Where each name is among them; under "" the items that have none.
    by_name: HashMap<String, usize>,
    find: TextEdit,
    /// The rows `find` leaves, by their index.
    shown: Vec<usize>,
    /// Which of those the keys are at.
    at: usize,
}

/// The values that go by one name: two BibTeX types can (`inproceedings`, `conference`).
struct Row {
    name: String,
    values: Vec<Counted>,
}

impl Row {
    /// It is of the items that have none.
    fn empty(&self) -> bool {
        self.values.iter().any(|v| v.value == Value::Empty)
    }

    fn count(&self) -> usize {
        self.values.iter().map(|v| v.count).sum()
    }

    fn picked(&self) -> bool {
        self.values.iter().any(|v| v.picked)
    }
}

impl List {
    pub fn composing(&self) -> bool {
        self.find.is_composing()
    }

    /// The facet's values as they are now. One that wasn't there yet goes to the end.
    pub fn take(&mut self, values: Vec<Counted>) {
        let before = self.rows.len();
        for v in self.rows.iter_mut().flat_map(|r| &mut r.values) {
            (v.count, v.picked) = (0, false);
        }
        for v in values {
            let name = name(self.facet, &v.value);
            // No text is empty: an item without tags is not one tagged "No tags".
            let key = if v.value == Value::Empty { "" } else { &*name };
            match self.by_name.get(key) {
                Some(&at) => {
                    let r = &mut self.rows[at];
                    match r.values.iter_mut().find(|was| was.value == v.value) {
                        Some(was) => *was = v,
                        None => r.values.push(v),
                    }
                }
                None => {
                    self.by_name.insert(key.to_string(), self.rows.len());
                    self.rows.push(Row { name: name.into_owned(), values: vec![v] });
                }
            }
        }
        if before == 0 && self.facet == Facet::ItemType {
            // The library has them in this order, before the types of one name are together.
            self.rows.sort_by_key(|r| (!r.empty(), !r.picked(), Reverse(r.count())));
            self.by_name = self.rows.iter().enumerate().map(|(i, r)| (if r.empty() { String::new() } else { r.name.clone() }, i)).collect();
        }
        if self.rows.len() != before {
            self.look();
        }
    }

    /// The rows what is typed finds.
    fn look(&mut self) {
        let words = query_words(&self.find.text);
        self.shown = self.rows.iter().enumerate().filter(|(_, r)| facet::finds(self.facet, &r.name, &words)).map(|(i, _)| i).collect();
    }

    fn row(&self, n: usize) -> Option<(usize, &Row)> {
        let i = *self.shown.get(n)?;
        Some((i, self.rows.get(i)?))
    }
}

/// What a value is called.
pub fn name(facet: Facet, value: &Value) -> Cow<'_, str> {
    Cow::Borrowed(match value {
        Value::Empty if facet == Facet::Tags => t::library_no_tags(),
        Value::Empty => t::library_no_value(),
        Value::Text(kind) if facet == Facet::ItemType => return by_hand::name(kind),
        Value::Text(words) => words,
        Value::Pdf(Attached::OnDisk) => t::library_has_pdf(),
        Value::Pdf(Attached::None) => t::library_no_pdf(),
        Value::Pdf(Attached::Missing) => t::library_pdf_missing(),
        Value::Annotated(true) => t::library_has_annotations(),
        Value::Annotated(false) => t::library_no_annotations(),
        Value::Status(ReadingStatus::Unread) => t::library_unread(),
        Value::Status(ReadingStatus::Reading) => t::library_reading(),
        Value::Status(ReadingStatus::Read) => t::library_read(),
    })
}

fn key(i: usize) -> String {
    format!("library-pick-{i}")
}

fn list_mut(s: &mut App) -> Option<&mut List> {
    s.library.filters.list.as_mut()
}

/// Open `facet`'s list, under its condition's cell.
pub fn open(s: &mut App, facet: Facet, tx: &mut Tx) {
    s.library.filters.list = Some(List { facet, rows: Vec::new(), by_name: HashMap::new(), find: TextEdit::new(""), shown: Vec::new(), at: 0 });
    // It is filled as the table is filtered.
    s.library.refilter();
    tx.focus_when_shown(if facet.fixed().is_empty() { FIELD } else { LIST }, false);
}

fn close(s: &mut App, tx: &mut Tx) {
    s.library.filters.close_list();
    tx.focus(TABLE, false);
}

fn typed(s: &mut App, tx: &mut Tx) {
    if let Some(l) = list_mut(s) {
        l.look();
        l.at = 0;
    }
    step(s, 0, tx);
}

/// The keys go `by` rows on.
fn step(s: &mut App, by: isize, tx: &mut Tx) {
    let Some(l) = list_mut(s) else { return };
    if let Some(at) = table::beside(Some(l.at), by, l.shown.len()) {
        l.at = at;
        tx.scroll_into_view_in(LIST, key(l.shown[at]));
    }
}

/// Pick row `i`, or let it go.
fn toggle(s: &mut App, i: usize, tx: &mut Tx) {
    let f = &mut s.library.filters;
    let Some((facet, r)) = f.list.as_ref().and_then(|l| Some((l.facet, l.rows.get(i)?))) else { return };
    let was = r.picked();
    let turned: Vec<Value> = r.values.iter().filter(|v| v.picked == was).map(|v| v.value.clone()).collect();
    if let Some(p) = f.picked_mut(facet) {
        turned.iter().for_each(|v| p.toggle(v));
    }
    narrowed(s, tx);
}

fn toggle_here(s: &mut App, tx: &mut Tx) {
    if let Some(i) = list_mut(s).and_then(|l| l.shown.get(l.at).copied()) {
        toggle(s, i, tx);
    }
}

/// The keys of the search field that aren't typing: Esc closes, whatever is typed, and Space picks
/// while nothing is.
fn field_key(s: &mut App, ev: &KeyEvent, tx: &mut Tx) -> bool {
    match &ev.key {
        Key::Escape => close(s, tx),
        Key::Text(t) if t == " " && list_mut(s).is_some_and(|l| l.find.text.is_empty()) => toggle_here(s, tx),
        _ => return false,
    }
    true
}

/// The keys of a list without one.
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
    let Some(l) = s.library.filters.list.as_ref().filter(|_| shown(s) && s.library.data.is_some()) else { return };
    let by = By::Values(l.facet);
    let here = l.row(l.at).map(|(i, _)| key(i)).unwrap_or_default();
    let field = l.facet.fixed().is_empty().then(|| {
        let field = table::search(&l.find, FIELD, t::sys_search(), |s: &mut App| list_mut(s).map(|l| &mut l.find), typed, step, k)
            .active_descendant(here.clone())
            .on_key_preview(field_key)
            .on_submit(toggle_here);
        table::search_box("library-pick-search-box", field, k).w_full()
    });
    let every = (l.facet == Facet::Tags).then(|| {
        let every = s.library.filters.picked().iter().any(|p| p.facet == l.facet && p.every);
        SegmentedControl::new(&[t::library_any_tag(), t::library_all_tags()], Some(usize::from(every))).width(None).label(t::library_tags()).on_pick(|s: &mut App, i, tx: &mut Tx| {
            if let Some(p) = s.library.filters.picked_mut(Facet::Tags) {
                p.every = i == 1;
            }
            narrowed(s, tx);
            // The arrows and what is typed are for the list again.
            tx.focus(FIELD, false);
        })
    });
    let head = [field, every.map(|e| e.build(k))];
    let head = head.iter().any(Option::is_some).then(|| col().w_full().gap(8.0).padding(8.0).border_sides([0.0, 0.0, 1.0, 0.0], k.c.border_weak).children(head.into_iter().flatten()));
    let body = col().w_full().max_h(MAX_H).shrink().min_h(0.0).children(head).child(rows(l, by, here, k));
    Popover::new("library-pick")
        .label(by.name())
        .anchor_key(by.cell())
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

/// The rows: thousands of authors, so only those in view are built.
fn rows(l: &List, by: By, here: String, k: &Kit) -> El {
    let n = l.shown.len();
    if n == 0 {
        return no_match(k);
    }
    let key_of = |s: &App, n: usize| s.library.filters.list.as_ref().and_then(|l| l.row(n)).map(|(i, _)| key(i));
    let row_of = |s: &App, n: usize, k: &Kit| s.library.filters.list.as_ref().and_then(|l| l.row(n).map(|(i, r)| row_el(i, r, l.at == n, k)));
    list_box(LIST, by.name(), n, here, key_of, row_of, list_key, k)
}

/// In the rows' place, when what is typed finds none.
pub(super) fn no_match(k: &Kit) -> El {
    row().w_full().h(ROW_H + 8.0).px(12.0).center_y().child(text(t::find_no_matches()).font(k.ty.ui).color(k.c.text_muted))
}

/// A list of `n` rows to pick from, `here` the key of the one the keys are at: each row's key, and
/// the row, by its place.
#[expect(clippy::too_many_arguments, reason = "each is said once, by the lists there are")]
pub(super) fn list_box(id: &'static str, label: &str, n: usize, here: String, key_of: fn(&App, usize) -> Option<String>, row_of: fn(&App, usize, &Kit) -> Option<El>, on_key: fn(&mut App, &KeyEvent, &mut Tx) -> bool, k: &Kit) -> El {
    let dark = k.dark;
    let rows = col().w_full().growth(GrowthSpec::default()).virtual_rows(n, ROW_H, move |s: &App, n| key_of(s, n).unwrap_or_else(|| format!("{id}-gone-{n}")).into(), move |s: &App, n| row_of(s, n, crate::chrome::kit(dark)).unwrap_or_else(el));
    #[expect(clippy::cast_precision_loss, reason = "a height that is cut at MAX_H, far below where the count is inexact")]
    let h = (n as f32 * ROW_H + 8.0).min(MAX_H);
    let list = col()
        .key(id)
        .role("listbox")
        .label(label)
        .focusable(true)
        // The row the keys are at is marked.
        .focus_ring(0.0, 0.0, rune::Color::TRANSPARENT)
        .active_descendant(here)
        .on_key(on_key)
        .w_full()
        .h(h)
        .shrink()
        .min_h(ROW_H)
        .padding(4.0)
        .scroll_padding(4.0)
        .scroll(ScrollSpec::default())
        .child(rows);
    list.scroll_bar(k)
}

fn row_el(i: usize, r: &Row, here: bool, k: &Kit) -> El {
    let on = r.picked();
    option(&r.name, r.count(), Checkbox::new(on), here, k).checked(on).on_press(move |s: &mut App, tx: &mut Tx| {
        if let Some(l) = list_mut(s) {
            l.at = l.shown.iter().position(|x| *x == i).unwrap_or(l.at);
        }
        toggle(s, i, tx);
    })
}

/// A row to pick: its check, its name and how many items have it.
pub(super) fn option(name: &str, count: usize, check: Checkbox, here: bool, k: &Kit) -> El {
    let c = &k.c;
    let e = row()
        .role("option")
        .label(name)
        .description(t::library_items(count as u64))
        .focus_selected(here)
        .w_full()
        .h(ROW_H)
        .px(8.0)
        .gap(8.0)
        .center_y()
        .radius(k.radius.md)
        .preserve_focus_on_press(true)
        .child(check.build(k).inert().a11y_hidden())
        .child(text(name.to_string()).font(k.ty.ui).color(c.text_base).truncate().grow(1.0).shrink().min_w(0.0).help_when_truncated(name.to_string()))
        .child(text(count.to_string()).font(k.ty.small.features(crate::chrome::TNUM)).color(c.text_faint));
    if here { e.fill(c.hover) } else { e.hover(c.hover) }
}
