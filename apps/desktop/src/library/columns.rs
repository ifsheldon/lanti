//! The table's columns: which show, in what order and how wide (`lanti_library::columns` has
//! what each one says), a header's menu to change them (Zotero's column picker: the usual ones,
//! the rest under More columns), and fitting a column to every row.

use super::view::{CELL_PAD, UNREAD_MARK_W, tag_chips_width};
use super::{Data, State};
use crate::app::App;
use crate::own_menu::{At, Item as MenuItem, Rows};
use lanti_library::columns::Column;
use reader_i18n::t;
use rune::Align;
use rune_kit::{SortDir, TableColumn, TableState};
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

/// The title takes the room the others leave (design.md 7.1); they keep to what their words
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
            // Numbers and dates line up at their end.
            let numbers = c.is_date() || matches!(c, Column::Volume | Column::Issue | Column::Number | Column::Annotations);
            if numbers { col.align(Align::End) } else { col }.sortable()
        })
        .collect()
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
        .map(|c| {
            table.column_width(c.id()).unwrap_or_else(|| match width(c) {
                Width::Share { min, .. } => min,
                Width::Fixed { width, .. } => width,
            })
        })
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
    let r = &d.rows[ix];
    match c {
        Column::Title => Cow::Borrowed(&r.title),
        Column::Authors => Cow::Borrowed(&r.authors),
        Column::Year => Cow::Borrowed(&r.year),
        Column::Venue => Cow::Borrowed(&r.venue),
        Column::Tags => Cow::Borrowed(&r.tags),
        Column::Added => Cow::Borrowed(&r.added),
        c => {
            let item = &d.lib.items[ix];
            let read = if c == Column::LastRead { st.remember.last_read(item) } else { None };
            Cow::Owned(c.text(item, read))
        }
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
            let font = if c == Column::Title { super::view::title_font(k) } else { ui };
            let widest = st
                .visible
                .iter()
                .map(|&ix| match c {
                    Column::Title => UNREAD_MARK_W + measure(&d.rows[ix].title, font) + if d.rows[ix].incomplete { 20.0 } else { 0.0 },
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
    if st.trace {
        super::trace(format_args!("library fitted {} columns to {} rows in {:.1} ms", widths.len(), st.visible.len(), t0.elapsed().as_secs_f64() * 1000.0));
    }
    for (c, w) in widths {
        st.table.set_column_width(c.id(), w);
    }
    super::save_prefs(s);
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

/// A header dragged from one place among the columns shown to another.
pub fn reorder(s: &mut App, from: usize, to: usize) {
    let all = defs(&s.library.table, 0.0);
    s.library.table.move_column(&all, from, to);
    super::save_prefs(s);
}

// ---- A header's menu ----

/// A right-click on a header: fit it (or all), then the picker.
pub fn open_menu(s: &mut App, column: &str, at: At) {
    let Some(c) = Column::from_id(column) else { return };
    let st = &s.library;
    let shown = |c: Column| !st.table.is_column_hidden(c.id());
    let pick = |c: Column| MenuItem::new(format!("col-{}", c.id()), name(c)).checked(shown(c));
    let mut rows = Rows::new()
        .item(MenuItem::new("fit", t::library_fit_column()))
        .item(MenuItem::new("fit-all", t::library_fit_columns()))
        .group();
    // The title always shows, so it isn't in the picker (as in Zotero).
    for c in Column::ALL.into_iter().filter(|c| !c.is_more() && *c != Column::Title) {
        rows = rows.item(pick(c));
    }
    let mut more = Rows::new();
    for c in Column::ALL.into_iter().filter(|c| c.is_more()) {
        more = more.item(pick(c));
    }
    let rows = rows.item(MenuItem::new("more", t::library_more_columns()).submenu(more.done())).group().item(MenuItem::new("reset", t::library_reset_columns())).done();
    crate::own_menu::open(s, name(c), rows, at, move |s, picked, _| match picked {
        "fit" => fit(s, &[c]),
        "fit-all" => {
            let shown: Vec<Column> = Column::ALL.into_iter().filter(|c| !s.library.table.is_column_hidden(c.id())).collect();
            fit(s, &shown);
        }
        "reset" => {
            let table = &mut s.library.table;
            show_only(table, &Column::DEFAULT);
            table.reset_column_order();
            for c in Column::ALL {
                table.reset_column_width(c.id());
            }
            super::save_prefs(s);
        }
        id => {
            if let Some(c) = id.strip_prefix("col-").and_then(Column::from_id) {
                let table = &mut s.library.table;
                let hide = !table.is_column_hidden(c.id());
                table.set_column_hidden(c.id(), hide);
                super::save_prefs(s);
            }
        }
    });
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
