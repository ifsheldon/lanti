//! A reference file's tab: its bar (search, how many, what is done to the file), the records that
//! couldn't be read, the table and the details of the entry selected. It looks as the library
//! does, without the sidebar: a file has no collections.

use crate::library::table::{self, Whose, columns};
use crate::library::{drop_layer, item_type, kit, notice};
use super::{COLUMNS, Doc, SEARCH, TABLE, detail, doc, doc_mut};
use crate::app::App;
use crate::own_menu::{At, Item as MenuItem, Rows};
use crate::tokens;
use lanti_library::columns::Column;
use lanti_library::export::Target;
use reader_i18n::t;
use rune::{El, Icon, ScrollSpec, Tx, col, el, icon, row, text};
use rune_kit::{Button, ButtonVariant, Cell, ControlSize, IconButton, IconButtonVariant, Kit, ScrollBar, TableState};
use rune_theme_opencode::icons as ic;

/// A page with its lines hanging, as a bibliography's.
pub static ICON: Icon = Icon {
    name: "reference-file",
    view: 16.0,
    body: r#"<path d="M3 2.5H13V13.5H3V2.5ZM5.5 5.5H10.5M7 8H10.5M5.5 10.5H10.5" fill="none" stroke="currentColor" stroke-linecap="square" stroke-linejoin="round"/>"#,
};

const MENU: &str = "file-menu";
const CONVERT: &str = "file-convert";

/// Before an entry's title, its type's icon; after it, the tick on one that is in the project.
const LEAD_W: f32 = item_type::MARK + GAP;
const TICK: f32 = 14.0;
const GAP: f32 = 8.0;

/// The records that couldn't be read, before they scroll.
const UNREAD_H: f32 = 96.0;

pub fn body(s: &App, k: &Kit, dark: bool, width: f32) -> El {
    let tk = tokens::tokens(dark);
    let room = width - 2.0 * crate::chrome::INSET;
    let Some(d) = doc(s) else { return kit::frame(el(), k, false) };
    let p = &s.library.panes;
    let detail = p.detail_open && (width <= 0.0 || room - p.detail >= kit::TABLE_MIN);
    let table_w = room - if detail { p.detail } else { 0.0 };
    let main = match (&d.content, &d.broken) {
        (None, Some(why)) => kit::empty(&t::library_file_couldnt_open(d.name()), why, None, k),
        (None, None) => col().key("file-loading").w_full().grow(1.0).center().child(rune_kit::Spinner::new().size(16.0).color(k.c.icon_muted).build(k)),
        (Some(c), _) if c.now.rows.is_empty() => kit::empty(t::library_file_empty(), t::library_file_empty_about(), None, k),
        (Some(_), _) if d.visible.is_empty() => kit::empty(t::library_no_match_title(), &t::library_no_match(d.search.text.trim()), None, k),
        (Some(_), _) => entries(s, d, k, dark, table_w),
    };
    let list = col().key("file-list").grow(1.0).h_full().min_w(0.0).children(unread(d, k)).children(becomes(d, k)).child(main);
    let mut middle = row().key("file-main").w_full().grow(1.0).min_h(0.0).fill(tk.bg_surface).child(list);
    let entries = d.content.as_ref().is_some_and(|c| !c.now.rows.is_empty());
    if detail && entries {
        middle = middle.child(detail::panel(s, d, k, dark).child(kit::handle("file-detail-handle", true)));
    }
    let below: Vec<El> = notice::pill(s, k).into_iter().chain(kit::failed_pill(s, k)).collect();
    let pills = crate::chrome::pills(&[], below, 16.0, k);
    kit::frame(col().key("file").w_full().grow(1.0).min_h(0.0).child(toolbar(s, d, k, detail)).child(middle).children(pills), k, false)
}

fn toolbar(s: &App, d: &Doc, k: &Kit, detail: bool) -> El {
    let c = &k.c;
    let field = table::search(&d.search, SEARCH, t::library_file_search(), |s: &mut App| Some(&mut doc_mut(s)?.search), super::search_changed, step, k);
    let search = table::search_box("file-search-box", field, k);
    let entries = d.content.as_ref().map(|c| c.now.rows.len()).filter(|n| *n > 0);
    let count = entries.map(|n| if d.visible.len() == n { t::library_items(n as u64) } else { t::library_items_of(d.visible.len() as u64, n as u64) });
    let busy = (d.busy > 0).then(|| rune_kit::Spinner::new().size(12.0).color(c.icon_muted).build(k));
    let convert = entries.map(|_| {
        Button::new(t::library_file_convert())
            .variant(ButtonVariant::GhostMuted)
            .control_size(ControlSize::Small)
            .label_with(|font, ink| row().gap(2.0).center_y().child(text(t::library_file_convert()).font(font).color(ink)).child(icon(&ic::CHEVRON_DOWN, 12.0).color(ink)))
            .on_press(|s: &mut App, _: &mut Tx| convert_menu(s))
            .build(k)
            .key(CONVERT)
            .expanded(crate::own_menu::open_under(s, CONVERT))
    });
    let more = entries.map(|_| {
        IconButton::new(&ic::OUTLINE_DOTS)
            .variant(IconButtonVariant::GhostMuted)
            .control_size(ControlSize::Small)
            .help(t::library_file_more())
            .expanded(crate::own_menu::open_under(s, MENU))
            .on_press(|s: &mut App| more_menu(s))
            .build(k)
            .key(MENU)
    });
    let add = super::can_add(s).then(|| {
        Button::new(place(s))
            .variant(ButtonVariant::Neutral)
            .control_size(ControlSize::Small)
            .icon(&ic::PLUS)
            .on_press(|s: &mut App, _: &mut Tx| {
                // Several picked: those; else all of the file's.
                let picked = doc(s).map(Doc::targets).filter(|t| t.len() > 1);
                super::add_to_library(s, picked);
            })
            .build(k)
            .key("file-add")
    });
    let (help, sign): (&str, &'static Icon) = if detail { (t::library_hide_details(), &ic::LAYOUT_RIGHT_FULL) } else { (t::library_show_details(), &ic::LAYOUT_RIGHT) };
    let toggle = entries.map(|_| kit::pane_toggle("file-details-toggle", sign, help, if detail { |s, _| kit::set_pane(s, true, false) } else { |s, _| kit::set_pane(s, true, true) }, k));
    row()
        .key("file-toolbar")
        .role("toolbar")
        .w_full()
        .h(crate::chrome::TOOLBAR_H)
        .px(8.0)
        .gap(8.0)
        .center_y()
        .border_sides([0.0, 0.0, 1.0, 0.0], c.border_weak)
        .child(search)
        .child(el().grow(1.0))
        .children(busy)
        .children(count.map(|w| text(w).font(k.ty.small.features(crate::chrome::TNUM)).color(c.text_muted).pr(4.0)))
        .children(convert)
        .children(more)
        .children(add)
        .children(toggle)
}

/// Where Add puts them: the project shown, and the collection picked there.
fn place(s: &App) -> String {
    let project = super::super::shown_project(s).unwrap_or_default();
    drop_layer::add_to(&project, &s.library.pick.parts().unwrap_or_default())
}

fn convert_menu(s: &mut App) {
    if !super::commit(s) {
        return;
    }
    let from = doc(s).and_then(Doc::file).map(|f| f.format().id);
    let rows = Target::ALL.into_iter().filter(|f| Some(f.id()) != from).fold(Rows::new(), |rows, f| rows.item(MenuItem::new(f.id(), f.name())));
    crate::own_menu::open(s, t::library_file_convert(), rows.done(), At::Under(CONVERT.into()), |s, picked, _| {
        if let Some(f) = Target::ALL.into_iter().find(|f| f.id() == picked) {
            super::convert(s, f);
        }
    });
}

fn more_menu(s: &mut App) {
    let rows = Rows::new()
        .item(MenuItem::new("rekey", t::library_file_rekey()))
        .item(MenuItem::new("twins", t::library_file_duplicates()))
        .group()
        .item(MenuItem::new("save", t::save()).shortcut_of("file-save"))
        .item(MenuItem::new("save-as", t::save_as()).shortcut_of("file-save-as"))
        .done();
    crate::own_menu::open(s, t::library_file_more(), rows, At::Under(MENU.into()), |s, picked, tx| match picked {
        "rekey" => super::rekey_command(s, tx),
        "twins" => super::duplicates_command(s, tx),
        "save" => super::save_command(s, tx),
        "save-as" => super::save_as_command(s, tx),
        _ => {}
    });
}

/// The records that couldn't be read: where each is and why. The others show all the same.
fn unread(d: &Doc, k: &Kit) -> Option<El> {
    let c = &k.c;
    let bad = d.file().map(|f| f.unread()).filter(|u| !u.is_empty())?;
    let lines = bad.iter().map(|u| {
        let at = match (u.line, u.record) {
            (Some(n), _) => t::library_file_line(n as u64),
            (None, Some(n)) => t::library_file_record(n as u64),
            (None, None) => String::new(),
        };
        row().w_full().gap(8.0).items_start().child(text(at).font(k.ty.small.features(crate::chrome::TNUM)).color(c.text_base)).child(text(u.message.clone()).font(k.ty.small).color(c.text_muted).wrap_anywhere().grow(1.0).shrink().min_w(0.0))
    });
    let lines = col().key("file-unread-lines").w_full().max_h(UNREAD_H).scroll(ScrollSpec::default()).child(col().w_full().gap(2.0).children(lines)).scroll_bar(k);
    let words = col().gap(2.0).child(text(t::library_file_unread(bad.len() as u64)).font(k.ty.small_medium).color(c.text_base).wrap()).child(lines);
    Some(kit::strip("file-unread", icon(&ic::WARNING, 16.0).color(c.warning.icon), words, k).items_start())
}

/// A file of a format that isn't changed where it is, changed: where the changes go.
fn becomes(d: &Doc, k: &Kit) -> Option<El> {
    let c = &k.c;
    let was = &d.origin.as_ref()?.shown.file;
    let words = text(t::library_file_becomes(was.format().name)).font(k.ty.small).color(c.text_muted).wrap();
    Some(kit::strip("file-becomes", icon(&ic::INFO, 16.0).color(c.icon_muted), words, k))
}

/// Move the selection `by` rows from the search field.
fn step(s: &mut App, by: isize, tx: &mut Tx) {
    let Some(d) = doc_mut(s) else { return };
    let at = d.table.cursor().and_then(|row| d.at(row)).and_then(|i| d.visible.iter().position(|v| *v == i));
    let Some(next) = table::beside(at, by, d.visible.len()) else { return };
    let id = d.row_id(d.visible[next]);
    table::go_to(&mut d.table, id, tx);
}

fn entries(s: &App, d: &Doc, k: &Kit, dark: bool, table_w: f32) -> El {
    let muted = tokens::tokens(dark).text_muted;
    let (key_font, tkit) = (table::style(k).mono, k.clone());
    // Its own table, by the tab's id: another file's row count and cells are never taken for it.
    let id = d.id;
    let of = move |s: &App| s.library.files.open.iter().position(|d| d.id == id);
    let tb = table::table(
        Whose::File(id),
        s,
        table_w,
        move |s: &App| of(s).map_or(0, |i| s.library.files.open[i].visible.len()),
        move |s: &App, n| of(s).map(|i| &s.library.files.open[i]).and_then(|d| Some(d.row_id(*d.visible.get(n)?))).unwrap_or_else(|| format!("none-{n}")).into(),
        k,
    )
    .key(TABLE)
    .name(d.name());
    let entry = move |s: &App, n: usize| of(s).and_then(|i| s.library.files.open[i].visible.get(n).copied());
    let tb = tb.cell(move |s: &App, n, col| {
        let Some(d) = of(s).map(|i| &s.library.files.open[i]) else { return Cell::text("") };
        let (Some(at), Some(c)) = (entry(s, n), &d.content) else { return Cell::text("") };
        let (Some(r), Some(item)) = (c.now.rows.get(at), c.now.items.get(at)) else { return Cell::text("") };
        match Column::from_id(col) {
            Some(Column::Title) => {
                let here = d.here(at).is_some();
                // At the cell's end, as the library's own marks are; room for it only where some
                // entry has it.
                let tick = (!d.here.is_empty()).then(|| if here { icon(&ic::CHECK_SMALL, TICK).color(muted).help(t::library_file_here()) } else { el().size(TICK, TICK) });
                let words = row().grow(1.0).min_w(0.0).child(table::title(&r.title, &tkit));
                let label = item_type::label(r);
                let label = if here { t::library_label_with_state(&label, t::library_file_here()) } else { label };
                Cell::el(row().gap(GAP).center_y().w_full().min_w(0.0).child(item_type::mark(r, muted)).child(words).children(tick)).label(label)
            }
            Some(Column::CitationKey) => Cell::el(text(item.key.clone()).font(key_font).color(muted).truncate().help_when_truncated(item.key.clone()).min_w(0.0)).label(item.key.clone()),
            Some(c) => Cell::text(columns::said(r, item, c, None).into_owned()).color(muted),
            None => Cell::text(""),
        }
    })
    .row(move |s: &App, n, e| {
        let Some(at) = entry(s, n) else { return e };
        let picked = of(s).map(|i| &s.library.files.open[i]).is_some_and(|d| d.table.is_selected(&d.row_id(at)));
        table::filled(e, picked, dark).on_secondary_press(move |s: &mut App, p: rune::PointerPress, _tx: &mut Tx| menu(s, at, p.into()))
    })
    .on_select(|s: &mut App, _id, _| {
        super::commit(s);
    });
    table::laid(tb, s, k)
}

/// How wide each entry the file `id` lists is in column `c`, scrolled out of view or not.
pub fn widths(s: &App, id: u64, c: Column, k: &Kit) -> Vec<f32> {
    let Some((d, held)) = s.library.files.open.iter().find(|d| d.id == id).and_then(|d| Some((d, d.content.as_ref()?))) else { return Vec::new() };
    let look = table::style(k);
    let marks = LEAD_W + if d.here.is_empty() { 0.0 } else { GAP + TICK };
    let width = |at: usize| {
        let (r, item) = (&held.now.rows[at], &held.now.items[at]);
        match c {
            Column::Title => marks + columns::measure(&r.title, table::title_font(k)),
            Column::CitationKey => columns::measure(&item.key, look.mono),
            c => columns::measure(&columns::said(r, item, c, None), look.font),
        }
    };
    d.visible.iter().map(|&at| width(at)).collect()
}

/// What a right-click on an entry offers, for all those selected.
fn menu(s: &mut App, at: usize, where_: At) {
    if !super::commit(s) {
        return;
    }
    let Some(d) = doc_mut(s) else { return };
    if !d.table.is_selected(&d.row_id(at)) {
        d.table.reset_selection();
        d.table.select(d.row_id(at));
    }
    let many = d.targets().len() > 1;
    let here = d.here(at).cloned().filter(|_| !many);
    let add = super::can_add(s);
    // The groups in the order the library's menus have them (`table::row_menu`).
    let rows = Rows::new()
        .item_if(here.is_some(), MenuItem::new("show", t::library_file_show_there()).icon(&ic::ARCHIVE))
        .item_if(add && here.is_none(), MenuItem::new("add", place(s)).icon(&ic::PLUS))
        .group()
        .item(MenuItem::new("keys", if many { t::library_copy_keys() } else { t::library_copy_key() }).icon(&ic::COPY))
        .item(MenuItem::new("bibtex", t::library_copy_bibtex()))
        .group()
        .item(MenuItem::new("delete", t::library_file_delete()).icon(&ic::TRASH).shortcut_of("file-delete").danger())
        .done();
    crate::own_menu::open(s, t::library_file_more(), rows, where_, move |s, picked, tx| match picked {
        "keys" => super::copy_keys(s, tx),
        "bibtex" => super::copy_bibtex(s, tx),
        "show" => {
            if let Some(dir) = &here {
                super::show_there(s, dir, tx);
            }
        }
        "add" => {
            let which = doc(s).map(Doc::targets);
            super::add_to_library(s, which);
        }
        "delete" => super::delete_command(s, tx),
        _ => {}
    });
}

// ---- The columns kept ----

/// Where they are kept (the app's state file).
const KEPT: &str = "reference-file-columns";

/// Every file's table has the columns last chosen in any.
#[derive(serde::Serialize, serde::Deserialize, Default)]
#[serde(default)]
struct Kept {
    shown: Vec<String>,
    widths: Vec<(String, f32)>,
    order: Vec<String>,
}

/// The columns a file's table has at first: the key and the title before the others.
pub fn usual_columns(table: &mut TableState) {
    columns::show_only(table, &COLUMNS);
    let first = [Column::CitationKey, Column::Title];
    table.set_column_order(first.into_iter().chain(Column::ALL.into_iter().filter(|c| !first.contains(c))).map(|c| c.id().to_string()));
}

/// The columns as last left, in a new file's table.
pub fn put_columns(table: &mut TableState) {
    usual_columns(table);
    let Some(kept) = crate::config::state().get::<Kept>(KEPT) else { return };
    let shown: Vec<Column> = kept.shown.iter().filter_map(|id| Column::from_id(id)).collect();
    columns::show_only(table, &shown);
    if !kept.order.is_empty() {
        table.set_column_order(kept.order);
    }
    for (id, w) in kept.widths.into_iter().filter(|(id, w)| w.is_finite() && *w > 0.0 && Column::from_id(id).is_some()) {
        table.set_column_width(id, w);
    }
}

pub fn save_columns(table: &TableState) {
    let shown = Column::ALL.into_iter().filter(|c| !table.is_column_hidden(c.id())).map(|c| c.id().to_string()).collect();
    let widths = Column::ALL.into_iter().filter_map(|c| Some((c.id().to_string(), table.column_width(c.id())?))).collect();
    if let Err(e) = crate::config::state().set(KEPT, &Kept { shown, widths, order: table.column_order().to_vec() }) {
        tracing::warn!("couldn't keep the reference files' columns: {e}");
    }
}

/// What a file's entries can have: nothing of the library's own (when added, read, annotated).
pub fn offers(c: Column) -> bool {
    !matches!(c, Column::Added | Column::Modified | Column::LastRead | Column::Attachment | Column::Annotations)
}
