//! The table's columns: which show, in what order and how wide (`lanti_library::columns` has
//! what each one says), a header's menu to change them (Zotero's column picker: the usual ones,
//! the rest under More columns), fitting a column to every row, and the ranges the date columns
//! are filtered by, in a strip over the table where each can be changed or cleared.

use crate::library::table::{CELL_PAD, title_font};
use crate::library::view::{UNREAD_MARK_W, tag_chips_width};
use crate::library::{Data, State, TABLE};
use crate::app::App;
use crate::own_menu::{At, Item as MenuItem, Rows};
use lanti_library::Item;
use lanti_library::columns::{Column, Date, DateRange};
use lanti_library::listing::Listing;
use reader_i18n::t;
use rune::{Align, El, TextEdit, Tx, el, row, text, text_input};
use rune_kit::{ControlSize, IconButton, IconButtonVariant, Kit, SortDir, TableColumn, TableState};
use rune_theme_opencode::icons as ic;
use std::borrow::Cow;

/// The tags column's width until the person drags it: two short tags, or one and "+N"; in a
/// narrow table it gives way first, down to its narrowest.
const TAGS_W: f32 = 120.0;
const TAGS_MIN: f32 = 48.0;

/// A column's name, in its header and the picker.
pub fn name(c: Column) -> &'static str {
    match c {
        Column::Title => t::library_col_title(),
        Column::Authors => t::library_col_authors(),
        Column::ItemType => t::library_col_item_type(),
        Column::Date => t::library_col_date(),
        Column::Year => t::library_col_year(),
        Column::Venue => t::library_col_venue(),
        Column::Publisher => t::library_col_publisher(),
        Column::Tags => t::library_tags(),
        Column::Added => t::library_col_added(),
        Column::Modified => t::library_col_modified(),
        Column::LastRead => t::library_col_last_read(),
        Column::Attachment => t::library_col_attachment(),
        Column::Annotations => t::library_col_annotations(),
        Column::Extra => t::library_col_extra(),
        Column::CitationKey => t::library_citation_key(),
        Column::JournalAbbreviation => t::library_col_journal_abbreviation(),
        Column::Volume => t::library_col_volume(),
        Column::Issue => t::library_col_issue(),
        Column::Number => t::library_col_number(),
        Column::Pages => t::library_col_pages(),
        Column::Edition => t::library_col_edition(),
        Column::Series => t::library_col_series(),
        Column::SeriesTitle => t::library_col_series_title(),
        Column::Place => t::library_col_place(),
        Column::Language => t::library_col_language(),
        Column::ShortTitle => t::library_col_short_title(),
        Column::Accessed => t::library_col_accessed(),
        Column::Type => t::library_col_type(),
        Column::Medium => t::library_col_medium(),
        Column::System => t::library_col_system(),
        Column::Court => t::library_col_court(),
        Column::Rights => t::library_col_rights(),
        Column::Catalog => t::library_col_catalog(),
        Column::CallNumber => t::library_col_call_number(),
        Column::Archive => t::library_col_archive(),
        Column::ArchiveLocation => t::library_col_archive_location(),
    }
}

/// How wide a column starts, and how narrow it goes.
enum Width {
    /// A share of the room left, from its narrowest to its widest.
    Share { weight: f32, min: f32, max: f32 },
    Fixed { width: f32, min: f32 },
}

/// The title takes the room the others leave (visual.md 7.1); they keep to what their words
/// need: at 1280 pt a typical title shows most of itself beside the details pane.
fn width(c: Column) -> Width {
    let fixed = |width, min| Width::Fixed { width, min };
    match c {
        Column::Title => Width::Share { weight: 4.0, min: 200.0, max: f32::INFINITY },
        Column::Authors => Width::Share { weight: 1.2, min: 80.0, max: 320.0 },
        Column::Venue => Width::Share { weight: 0.9, min: 64.0, max: 280.0 },
        Column::Year | Column::Volume | Column::Issue | Column::Number => fixed(64.0, 44.0),
        Column::Added => fixed(100.0, 92.0),
        Column::Date | Column::Modified | Column::LastRead | Column::Accessed => fixed(100.0, 64.0),
        Column::Tags => fixed(TAGS_W, TAGS_MIN),
        Column::Attachment | Column::Annotations | Column::Edition | Column::Language => fixed(80.0, 44.0),
        Column::Pages => fixed(92.0, 44.0),
        Column::CitationKey => fixed(180.0, 64.0),
        _ => fixed(120.0, 48.0),
    }
}

/// The table's columns, hidden ones too, in the order they're declared, in a table `table_w`
/// wide. A width the person set or fitted isn't held to the one a column stops growing at.
pub fn defs(table: &TableState, table_w: f32) -> Vec<TableColumn> {
    let tags_w = tags_width(table, table_w);
    Column::ALL
        .into_iter()
        .map(|c| {
            let set = table.column_width(c.id()).is_some();
            let col = TableColumn::new(c.id(), name(c));
            let col = match width(c) {
                Width::Share { weight, min, max } => col.flex(weight).min(min).max(if set { f32::INFINITY } else { max }),
                Width::Fixed { min, .. } if c == Column::Tags => col.width(tags_w).min(min),
                Width::Fixed { width, min } => col.width(width).min(min),
            };
            if at_end(c) { col.align(Align::End) } else { col }.sortable()
        })
        .collect()
}

/// Whether column `c` lines up at its end: numbers and dates.
pub fn at_end(c: Column) -> bool {
    c.is_date() || matches!(c, Column::Volume | Column::Issue | Column::Number | Column::Annotations)
}

/// Column `c`'s width before it was ever laid out (it's out of view in a table scrolled sideways).
pub fn start_width(table: &TableState, c: Column) -> f32 {
    table.column_width(c.id()).unwrap_or_else(|| match width(c) {
        Width::Share { min, .. } => min,
        Width::Fixed { width, .. } => width,
    })
}

/// The tags column's width in a table `table_w` wide: the person's, else what the other columns
/// shown leave at their narrowest, from [`TAGS_MIN`] to [`TAGS_W`]. A fixed column doesn't shrink
/// by itself: at 120 the first columns came to 628, and the default window beside both panes
/// (612) cut the date added off.
pub fn tags_width(table: &TableState, table_w: f32) -> f32 {
    if let Some(w) = table.column_width(Column::Tags.id()) {
        return w;
    }
    let others: f32 = Column::ALL
        .into_iter()
        .filter(|c| *c != Column::Tags && !table.is_column_hidden(c.id()))
        .map(|c| start_width(table, c))
        .sum();
    (table_w - others).clamp(TAGS_MIN, TAGS_W)
}

/// Show `shown` (the title always) and hide the rest.
pub fn show_only(table: &mut TableState, shown: &[Column]) {
    for c in Column::ALL {
        table.set_column_hidden(c.id(), c != Column::Title && !shown.contains(&c));
    }
}

/// What the row of item `ix` says in column `c`.
pub fn cell_text<'a>(st: &State, d: &'a Data, ix: usize, c: Column) -> Cow<'a, str> {
    let item = &d.lib.items[ix];
    let read = if c == Column::LastRead { st.backend.remember.borrow().last_read(item) } else { None };
    said(&d.rows[ix], item, c, read)
}

/// The same of any item, `r` its row and `read` when it was last read.
pub fn said<'a>(r: &'a Listing, item: &'a Item, c: Column, read: Option<i64>) -> Cow<'a, str> {
    match c {
        Column::Title => Cow::Borrowed(&r.title),
        Column::Authors => Cow::Borrowed(&r.authors),
        Column::Year => Cow::Borrowed(&r.year),
        Column::Venue => Cow::Borrowed(&r.venue),
        Column::Tags => Cow::Borrowed(&r.tags),
        Column::Added => Cow::Borrowed(&r.added),
        Column::ItemType => item.bib.as_ref().map_or(Cow::Borrowed(""), |e| crate::library::by_hand::name(&e.kind)),
        c => Cow::Owned(c.text(item, read)),
    }
}

// ---- Fitting ----

/// Make each of `columns` as wide as its widest row in the whole list, scrolled out of view or
/// not, and its header. Rune's own fit measures only the rows on screen in a list this long.
fn fit(s: &mut App, columns: &[Column]) {
    let st = &mut s.library;
    let Some(d) = &st.data else { return };
    let t0 = rune::time::now();
    let k = crate::chrome::kit(false);
    let ui = k.ty.ui.features(crate::chrome::TNUM);
    let widths: Vec<(Column, f32)> = columns
        .iter()
        .map(|&c| {
            let font = if c == Column::Title { title_font(k) } else { ui };
            let widest = st
                .visible
                .iter()
                .map(|&ix| match c {
                    Column::Title => UNREAD_MARK_W + if crate::library::links::where_it_is(st, &d.lib.items[ix]).is_some() { crate::library::links::MARK_W } else { 0.0 } + measure(&d.rows[ix].title, font) + if d.rows[ix].incomplete { 20.0 } else { 0.0 },
                    Column::Tags => tag_chips_width(&d.lib.items[ix].tags),
                    Column::Attachment => 14.0,
                    c => measure(&cell_text(st, d, ix, c), font),
                })
                .fold(0.0, f32::max);
            // The header with room for its sort arrow, so sorting by it later doesn't cut it.
            let header = measure(name(c), k.ty.small_medium) + 16.0;
            (c, (widest.max(header) + 2.0 * CELL_PAD).ceil())
        })
        .collect();
    if st.backend.trace {
        crate::library::trace(format_args!("library fitted {} columns to {} rows in {:.1} ms", widths.len(), st.visible.len(), t0.elapsed().as_secs_f64() * 1000.0));
    }
    for (c, w) in widths {
        st.table.set_column_width(c.id(), w);
    }
    crate::library::save_prefs(s);
}

fn measure(s: &str, font: rune::TextStyle) -> f32 {
    if s.is_empty() { 0.0 } else { rune::text::measure(s, &[], font, None).0 }
}

/// A double-click on a header's divider: the column before it fitted.
pub fn fit_one(s: &mut App, column: &str) {
    if let Some(c) = Column::from_id(column) {
        fit(s, &[c]);
    }
}

// ---- A header's menu ----

/// A right-click on a header: fit it (or all), filter it when it holds dates, then the picker.
pub fn open_menu(s: &mut App, column: &str, at: At) {
    let Some(c) = Column::from_id(column) else { return };
    let st = &s.library;
    let filtered = st.ranges.iter().any(|r| r.column == c);
    let rows = Rows::new()
        .item(MenuItem::new("fit", t::library_fit_column()))
        .item(MenuItem::new("fit-all", t::library_fit_columns()))
        .group()
        .item_if(c.is_date(), MenuItem::new("filter", t::library_filter_range()))
        .item_if(filtered, MenuItem::new("unfilter", t::library_clear_filter()))
        .group();
    let rows = picker(rows, &st.table, |_| true);
    crate::own_menu::open(s, name(c), rows.done(), at, move |s, picked, tx| match picked {
        "fit" => fit(s, &[c]),
        "fit-all" => {
            let shown: Vec<Column> = Column::ALL.into_iter().filter(|c| !s.library.table.is_column_hidden(c.id())).collect();
            fit(s, &shown);
        }
        "filter" => add_range(s, c, tx),
        "unfilter" => clear_range(s, Some(c), tx),
        picked => {
            let table = &mut s.library.table;
            if picked == RESET {
                table.reset_column_order();
            }
            pick(table, picked, &Column::DEFAULT);
            crate::library::save_prefs(s);
        }
    });
}

const RESET: &str = "reset";

/// The columns to show, of those `offered`, under what is in the menu already. The title always
/// shows, so it isn't one of them (as in Zotero).
pub fn picker(rows: Rows, table: &TableState, offered: fn(Column) -> bool) -> Rows {
    let add = |rows: Rows, more: bool| {
        let these = Column::ALL.into_iter().filter(|c| c.is_more() == more && *c != Column::Title && offered(*c));
        these.fold(rows, |rows, c| rows.item(MenuItem::new(format!("col-{}", c.id()), name(c)).checked(!table.is_column_hidden(c.id()))))
    };
    add(rows, false).item(MenuItem::new("more", t::library_more_columns()).submenu(add(Rows::new(), true).done())).group().item(MenuItem::new(RESET, t::library_reset_columns()))
}

/// What was picked there: a column shown or hidden, or the `usual` ones again, as wide as at first.
pub fn pick(table: &mut TableState, picked: &str, usual: &[Column]) {
    if picked == RESET {
        show_only(table, usual);
        for c in Column::ALL {
            table.reset_column_width(c.id());
        }
    } else if let Some(c) = picked.strip_prefix("col-").and_then(Column::from_id) {
        table.set_column_hidden(c.id(), !table.is_column_hidden(c.id()));
    }
}

/// Which way a header click sorts: a date column the latest first when it wasn't the one sorted
/// by, as Zotero does (the kit starts every column ascending).
pub fn sort_dir(st: &mut State, c: Column, dir: SortDir) -> SortDir {
    if c.is_date() && st.sort.0 != c && dir == SortDir::Ascending {
        st.table.set_sort(c.id(), SortDir::Descending);
        return SortDir::Descending;
    }
    dir
}

// ---- Ranges ----

/// A date column's range, as typed: either end may be empty.
pub struct Range {
    pub column: Column,
    from: TextEdit,
    to: TextEdit,
}

impl Range {
    pub fn composing(&self) -> bool {
        self.from.is_composing() || self.to.is_composing()
    }

    /// What it filters by, `None` while neither end says a date yet.
    pub fn filter(&self) -> Option<(Column, DateRange)> {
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

/// Start a range on column `c` (or go to the one it has), its first field ready to type in.
fn add_range(s: &mut App, c: Column, tx: &mut Tx) {
    if !s.library.ranges.iter().any(|r| r.column == c) {
        s.library.ranges.push(Range { column: c, from: TextEdit::new(""), to: TextEdit::new("") });
    }
    tx.focus_when_shown(field_key(c, false), true);
}

/// Drop the range on `c`, or every one.
pub fn clear_range(s: &mut App, c: Option<Column>, tx: &mut Tx) {
    s.library.ranges.retain(|r| c.is_some_and(|c| r.column != c));
    crate::library::narrowed(s, tx);
}

fn field_key(c: Column, to: bool) -> String {
    format!("library-range-{}-{}", c.id(), if to { "to" } else { "from" })
}

/// The strip over the table: each range with its two fields, and what clears it. It stays while
/// a range is there, whether or not its column shows, so a filter is never out of sight.
pub fn strip(s: &App, k: &Kit) -> Option<El> {
    let st = &s.library;
    if st.ranges.is_empty() {
        return None;
    }
    let c = &k.c;
    let mut strip = row().key("library-ranges").w_full().flex_wrap().gap(12.0).px(12.0).py(6.0).center_y().border_sides([0.0, 0.0, 1.0, 0.0], c.border_weak);
    for r in &st.ranges {
        let col = r.column;
        let clear = IconButton::new(&ic::XMARK_SMALL).variant(IconButtonVariant::GhostMuted).control_size(ControlSize::Small).help(t::library_clear_filter()).on_press(move |s: &mut App, tx: &mut Tx| {
            clear_range(s, Some(col), tx);
            tx.focus(TABLE, false);
        });
        strip = strip.child(
            row()
                .key(format!("library-range-{}", col.id()))
                .gap(6.0)
                .center_y()
                .child(text(name(col)).font(k.ty.small).color(c.text_muted))
                .child(field(r, false, k))
                .child(text("–").font(k.ty.small).color(c.text_muted).a11y_hidden())
                .child(field(r, true, k))
                .child(clear.build(k).key(format!("library-range-{}-clear", col.id()))),
        );
    }
    Some(strip)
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
        .label(t::library_label_with_state(name(col), hint))
        .placeholder(hint.to_string(), c.text_faint)
        .w_full()
        .h(16.0)
        .color(c.text_base)
        .caret(c.text_base, k.selection())
        .on_edit_opt(move |s: &mut App| s.library.ranges.iter_mut().find(|r| r.column == col).map(|r| if to { &mut r.to } else { &mut r.from }))
        .on_input_change(|s: &mut App, tx: &mut Tx| crate::library::narrowed(s, tx))
        .on_input_key(|_s: &mut App, ev: &rune::KeyEvent, tx: &mut Tx| {
            let done = matches!(ev.key, rune::Key::Escape | rune::Key::Enter);
            if done {
                tx.focus(TABLE, false);
            }
            done
        });
    el().w(if col == Column::Year { 64.0 } else { 96.0 })
        .px(6.0)
        .py(3.0)
        .radius(k.radius.sm)
        .fill(c.bg_base)
        .border(1.0, if wrong(&edit.text) { c.danger.fg } else { c.border_base })
        .help(t::library_range_help())
        .child(input)
}
