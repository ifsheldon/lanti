//! What the library's table is filtered by besides the search and the sidebar: the range of a date
//! column, or the values picked of a facet (`lanti_library::facet`; `picking` is the list they are
//! picked from). Each condition has a cell in a strip over the table, where it can be changed or
//! cleared. They are the window's, and gone when it closes.

use super::{columns, picking};
use crate::app::App;
use crate::library::backend::remember;
use crate::library::{TABLE, narrowed};
use crate::own_menu::{At, Item as MenuItem, Rows};
use lanti_library::columns::{Column, Date, DateRange};
use lanti_library::facet::{Facet, Picked, Value};
use reader_i18n::t;
use rune::{El, Icon, TextEdit, Tx, row, text, text_input};
use rune_kit::{Button, ButtonVariant, ControlSize, IconButton, IconButtonVariant, Kit};
use rune_theme_opencode::icons as ic;
use std::borrow::Cow;

/// The toolbar's button, which its menu opens under.
const BUTTON: &str = "library-filter";

/// Lines that get shorter.
static FILTER: Icon = Icon { name: "library-filter", view: 16.0, body: r#"<path d="M2 4.5h12M4.5 8h7M6.5 11.5h3" fill="none" stroke="currentColor"/>"# };

/// How much of what is picked a cell shows, before how many more there are.
const WORDS_W: f32 = 200.0;

/// What a condition is on.
#[derive(Clone, Copy, PartialEq)]
pub enum By {
    Dates(Column),
    Values(Facet),
}

impl By {
    /// What column `c` is filtered by, if it is.
    pub fn column(c: Column) -> Option<By> {
        if c.is_date() { Some(By::Dates(c)) } else { Facet::ALL.into_iter().find(|f| f.column() == Some(c)).map(By::Values) }
    }

    pub fn name(self) -> &'static str {
        match self {
            By::Dates(c) => columns::name(c),
            By::Values(f) => f.column().map_or_else(t::library_reading_status, columns::name),
        }
    }

    /// The key of its cell in the strip.
    pub fn cell(self) -> String {
        let column = match self {
            By::Dates(c) => Some(c),
            By::Values(f) => f.column(),
        };
        format!("library-filter-{}", column.map_or("status", Column::id))
    }
}

enum Condition {
    /// In a box: its two fields are forty times what the other holds.
    Dates(Box<Range>),
    Values(Picked),
}

impl Condition {
    fn by(&self) -> By {
        match self {
            Condition::Dates(r) => By::Dates(r.column),
            Condition::Values(p) => By::Values(p.facet),
        }
    }

    /// Whether it narrows the list: not before a date is typed or a value picked.
    fn on(&self) -> bool {
        match self {
            Condition::Dates(r) => r.filter().is_some(),
            Condition::Values(p) => !p.values.is_empty(),
        }
    }
}

/// The conditions in the order they were made, one of a kind, and the list open to pick from.
#[derive(Default)]
pub struct Filters {
    conditions: Vec<Condition>,
    pub list: Option<picking::List>,
}

impl Filters {
    /// Whether any of them narrows the list.
    pub fn on(&self) -> bool {
        self.conditions.iter().any(Condition::on)
    }

    pub fn has(&self, by: By) -> bool {
        self.conditions.iter().any(|c| c.by() == by)
    }

    /// Whether any goes by what the app remembers of the papers: when each was last read, and its
    /// status.
    pub fn by_reading(&self) -> bool {
        self.has(By::Dates(Column::LastRead)) || self.has(By::Values(Facet::Status))
    }

    pub fn dates(&self) -> Vec<(Column, DateRange)> {
        self.conditions.iter().filter_map(|c| if let Condition::Dates(r) = c { r.filter() } else { None }).collect()
    }

    pub fn picked(&self) -> Vec<Picked> {
        self.conditions.iter().filter_map(|c| if let Condition::Values(p) = c { Some(p.clone()) } else { None }).collect()
    }

    pub fn picked_mut(&mut self, facet: Facet) -> Option<&mut Picked> {
        self.conditions.iter_mut().find_map(|c| if let Condition::Values(p) = c && p.facet == facet { Some(p) } else { None })
    }

    /// The tag `old` is called `new` now: one that is picked, still is.
    pub fn rename_tag(&mut self, old: &str, new: &str) {
        let Some(p) = self.picked_mut(Facet::Tags) else { return };
        let new = Value::Text(new.to_string());
        let there = p.values.contains(&new);
        if let Some(at) = p.values.iter().position(|v| matches!(v, Value::Text(t) if t == old)) {
            if there { drop(p.values.remove(at)) } else { p.values[at] = new }
        }
    }

    fn range_mut(&mut self, column: Column) -> Option<&mut Range> {
        self.conditions.iter_mut().find_map(|c| if let Condition::Dates(r) = c && r.column == column { Some(&mut **r) } else { None })
    }

    /// The list closes; a condition nothing was picked for goes.
    pub fn close_list(&mut self) {
        self.list = None;
        self.conditions.retain(|c| !matches!(c, Condition::Values(p) if p.values.is_empty()));
    }

    pub fn composing(&self) -> bool {
        self.conditions.iter().any(|c| matches!(c, Condition::Dates(r) if r.composing())) || self.list.as_ref().is_some_and(picking::List::composing)
    }
}

/// A date column's range, as typed: either end may be empty.
struct Range {
    column: Column,
    from: TextEdit,
    to: TextEdit,
}

impl Range {
    fn composing(&self) -> bool {
        self.from.is_composing() || self.to.is_composing()
    }

    /// What it filters by, `None` while neither end says a date yet.
    fn filter(&self) -> Option<(Column, DateRange)> {
        let r = DateRange { from: Date::parse(&self.from.text), to: Date::parse(&self.to.text) };
        (r != DateRange::default()).then_some((self.column, r))
    }
}

/// Whether `t` can't become a date by typing on (`2017-13`, `spring`), rather than not being one
/// yet (`20`, `2017-`): only then is the field marked.
fn wrong(t: &str) -> bool {
    let t = t.trim();
    let digits = t.len() < 4 && t.bytes().all(|b| b.is_ascii_digit());
    !(digits || Date::parse(t).is_some() || Date::parse(t.trim_end_matches(['-', '/', '.'])).is_some() || Date::parse(&format!("{t}1")).is_some())
}

/// Filter by `by`, or go to the condition there is: a range's first field is ready to type in, a
/// facet's list opens.
pub fn start(s: &mut App, by: By, tx: &mut Tx) {
    let conditions = &mut s.library.filters.conditions;
    if !conditions.iter().any(|c| c.by() == by) {
        conditions.push(match by {
            By::Dates(column) => Condition::Dates(Box::new(Range { column, from: TextEdit::new(""), to: TextEdit::new("") })),
            By::Values(facet) => Condition::Values(Picked::any(facet, Vec::new())),
        });
    }
    match by {
        By::Dates(c) => tx.focus_when_shown(field_key(c, false), true),
        By::Values(f) => picking::open(s, f, tx),
    }
}

/// Drop the condition on `by`, or every one.
pub fn clear(s: &mut App, by: Option<By>, tx: &mut Tx) {
    let f = &mut s.library.filters;
    f.close_list();
    f.conditions.retain(|c| by.is_some_and(|by| c.by() != by));
    narrowed(s, tx);
    tx.focus(TABLE, false);
}

/// The button that clears them all, named for how many there are.
pub fn clear_all(s: &App, key: &'static str, size: ControlSize, k: &Kit) -> El {
    let words = if s.library.filters.conditions.len() > 1 { t::library_clear_filters() } else { t::library_clear_filter() };
    Button::new(words).variant(ButtonVariant::Ghost).control_size(size).on_press(|s: &mut App, tx: &mut Tx| clear(s, None, tx)).build(k).key(key)
}

// ---- The toolbar's button ----

/// The button beside the search: what there is to filter by, columns that don't show too. It
/// stays lit while a filter is on.
pub fn button(s: &App, k: &Kit) -> El {
    IconButton::new(&FILTER)
        .variant(IconButtonVariant::GhostMuted)
        .control_size(ControlSize::Small)
        .help(t::library_filter())
        .pressed(s.library.filters.on())
        .expanded(crate::own_menu::open_under(s, BUTTON))
        .on_press(|s: &mut App| menu(s))
        .build(k)
        .key(BUTTON)
}

fn menu(s: &mut App) {
    // Without the store no paper has a status.
    let status = remember::store(s).available();
    let facets: Vec<By> = Facet::ALL.into_iter().filter(|f| status || *f != Facet::Status).map(By::Values).collect();
    let dates: Vec<By> = Column::ALL.into_iter().filter(|c| c.is_date()).map(By::Dates).collect();
    let rows = |rows: Rows, by: &[By]| by.iter().fold(rows, |rows, by| rows.item(MenuItem::new(by.cell(), by.name()).checked(s.library.filters.has(*by))));
    let rows = rows(rows(Rows::new(), &facets).group(), &dates).done();
    crate::own_menu::open(s, t::library_filter(), rows, At::Under(BUTTON.into()), move |s, picked, tx| {
        if let Some(by) = facets.iter().chain(&dates).find(|by| by.cell() == picked) {
            start(s, *by, tx);
        }
    });
}

// ---- The strip ----

/// The strip over the table, a cell for each condition. It stays while there is one, whether or
/// not its column shows, so a filter is never out of sight.
pub fn strip(s: &App, k: &Kit) -> Option<El> {
    let f = &s.library.filters;
    if f.conditions.is_empty() {
        return None;
    }
    let cells = f.conditions.iter().map(|c| {
        let by = c.by();
        let clear = IconButton::new(&ic::XMARK_SMALL).variant(IconButtonVariant::GhostMuted).control_size(ControlSize::Small).help(t::library_clear_filter()).on_press(move |s: &mut App, tx: &mut Tx| clear(s, Some(by), tx));
        let cell = row().key(by.cell()).center_y();
        let cell = match c {
            Condition::Dates(r) => cell.pl(6.0).gap(6.0).child(text(by.name()).font(k.ty.small).color(k.c.text_muted)).child(field(r, false, k)).child(text("–").font(k.ty.small).color(k.c.text_muted).a11y_hidden()).child(field(r, true, k)),
            Condition::Values(p) => picks(cell, p, f.list.as_ref().is_some_and(|l| l.facet == p.facet), k),
        };
        cell.child(clear.build(k).key(format!("{}-clear", by.cell())))
    });
    let all = (f.conditions.len() > 1).then(|| clear_all(s, "library-filters-clear", ControlSize::Small, k));
    Some(row().key("library-filters").w_full().flex_wrap().gap(8.0).px(6.0).py(6.0).center_y().border_sides([0.0, 0.0, 1.0, 0.0], k.c.border_weak).children(cells).children(all))
}

/// What is picked of a facet, in its `cell`: a press opens the list again.
fn picks(cell: El, p: &Picked, open: bool, k: &Kit) -> El {
    let c = &k.c;
    let by = By::Values(p.facet);
    let mut names: Vec<Cow<str>> = Vec::new();
    for v in &p.values {
        let name = picking::name(p.facet, v);
        // Two types can go by one name.
        if !names.contains(&name) {
            names.push(name);
        }
    }
    let name = if p.every && names.len() > 1 { t::library_all_tags() } else { by.name() };
    // As the details pane has them: names and venues have commas of their own.
    let first = names.iter().take(2).map(|n| &**n).collect::<Vec<_>>().join("; ");
    let more = names.len().checked_sub(2).filter(|n| *n > 0).map(t::library_filter_more);
    let all = names.join("\n");
    let press = row()
        .key(format!("{}-picked", by.cell()))
        .role("button")
        .label(name)
        .description(names.join("; "))
        .expanded(open)
        .focusable(true)
        .h(24.0)
        .shrink()
        .min_w(0.0)
        .grow(1.0)
        .pl(6.0)
        .gap(6.0)
        .center_y()
        .child(text(name).font(k.ty.small).color(c.text_muted))
        .child(text(first).font(k.ty.small).color(c.text_base).truncate().shrink().min_w(0.0).max_w(WORDS_W))
        .children(more.map(|w| text(w).font(k.ty.small).color(c.text_base)))
        .on_press(move |s: &mut App, tx: &mut Tx| start(s, by, tx));
    let press = if names.is_empty() { press } else { press.help(all) };
    let cell = cell.radius(k.radius.md).hover(c.hover).child(press);
    // While its list is open it is as wide: what is picked grows and shrinks at each press, and
    // the cell wrapping to another line would take the list from under the pointer.
    if open { cell.w(picking::W).fill(c.hover) } else { cell }
}

fn field_key(c: Column, to: bool) -> String {
    format!("library-range-{}-{}", c.id(), if to { "to" } else { "from" })
}

/// One end of a range. What's typed filters at once; Return and Esc go back to the table.
fn field(r: &Range, to: bool, k: &Kit) -> El {
    let c = &k.c;
    let col = r.column;
    let edit = if to { &r.to } else { &r.from };
    let hint = if to { t::library_range_to() } else { t::library_range_from() };
    let input = text_input(edit, k.ty.small.features(crate::chrome::TNUM))
        .key(field_key(col, to))
        .single_line()
        .label(t::library_label_with_state(columns::name(col), hint))
        .placeholder(hint.to_string(), c.text_faint)
        .w_full()
        .color(c.text_base)
        .caret(c.text_base, k.selection())
        .on_edit_opt(move |s: &mut App| s.library.filters.range_mut(col).map(|r| if to { &mut r.to } else { &mut r.from }))
        .on_input_change(|s: &mut App, tx: &mut Tx| crate::library::narrowed(s, tx))
        .on_input_key(|_s: &mut App, ev: &rune::KeyEvent, tx: &mut Tx| {
            let done = matches!(ev.key, rune::Key::Escape | rune::Key::Enter);
            if done {
                tx.focus(TABLE, false);
            }
            done
        });
    row()
        .w(if col == Column::Year { 64.0 } else { 96.0 })
        .h(22.0)
        .px(6.0)
        .center_y()
        .radius(k.radius.sm)
        .fill(c.bg_base)
        .border(1.0, if wrong(&edit.text) { c.danger.fg } else { c.border_base })
        .help(t::library_range_help())
        .child(input)
}
