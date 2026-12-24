//! A reference file's tab: its bar (search, how many, what is done to the file), the records that
//! couldn't be read, the table and the details of the entry selected. It looks as the library
//! does, without the sidebar: a file has no collections.

use super::super::{columns, view as library};
use super::{COLUMNS, Doc, SEARCH, TABLE, detail, doc, doc_mut};
use crate::app::App;
use crate::own_menu::{At, Item as MenuItem, Rows};
use crate::tokens;
use lanti_library::columns::Column;
use lanti_library::convert::Target;
use reader_i18n::t;
use rune::{El, Icon, ScrollSpec, Tx, col, el, icon, row, text, text_input};
use rune_kit::{Button, ButtonVariant, Cell, ControlSize, IconButton, IconButtonVariant, Kit, ScrollBar, Table, TableStyle};
use rune_theme_opencode::icons as ic;

/// A page with its lines hanging, as a bibliography's.
pub static ICON: Icon = Icon {
    name: "reference-file",
    view: 16.0,
    body: r#"<path d="M3 2.5H13V13.5H3V2.5ZM5.5 5.5H10.5M7 8H10.5M5.5 10.5H10.5" fill="none" stroke="currentColor" stroke-linecap="square" stroke-linejoin="round"/>"#,
};

const MENU: &str = "file-menu";
const CONVERT: &str = "file-convert";

/// The records that couldn't be read, before they scroll.
const UNREAD_H: f32 = 96.0;

pub fn body(s: &App, k: &Kit, dark: bool, width: f32) -> El {
    let tk = tokens::tokens(dark);
    let room = width - 2.0 * crate::chrome::INSET;
    let Some(d) = doc(s) else { return library::frame(el(), k, false) };
    let p = &s.library.panes;
    let detail = p.detail_open && (width <= 0.0 || room - p.detail >= library::TABLE_MIN);
    let table_w = room - if detail { p.detail } else { 0.0 };
    let main = match (&d.content, &d.broken) {
        (None, Some(why)) => library::empty(&t::library_file_couldnt_open(d.name()), why, None, k),
        (None, None) => col().key("file-loading").w_full().grow(1.0).center().child(rune_kit::Spinner::new().size(16.0).color(k.c.icon_muted).build(k)),
        (Some(c), _) if c.now.rows.is_empty() => library::empty(t::library_file_empty(), t::library_file_empty_about(), None, k),
        (Some(_), _) if d.visible.is_empty() => library::empty(t::library_no_match_title(), &t::library_no_match(d.search.text.trim()), None, k),
        (Some(_), _) => table(s, d, k, dark, table_w),
    };
    let list = col().key("file-list").grow(1.0).h_full().min_w(0.0).children(unread(d, k)).children(becomes(d, k)).child(main);
    let mut middle = row().key("file-main").w_full().grow(1.0).min_h(0.0).fill(tk.bg_surface).child(list);
    let entries = d.content.as_ref().is_some_and(|c| !c.now.rows.is_empty());
    if detail && entries {
        middle = middle.child(detail::panel(s, d, k, dark).child(library::handle("file-detail-handle", true)));
    }
    let below: Vec<El> = super::super::notice::pill(s, k).into_iter().chain(library::failed_pill(s, k)).collect();
    let pills = crate::chrome::pills(&[], below, 16.0, k);
    library::frame(col().key("file").w_full().grow(1.0).min_h(0.0).child(toolbar(s, d, k, detail)).child(middle).children(pills), k, false)
}

fn toolbar(s: &App, d: &Doc, k: &Kit, detail: bool) -> El {
    let c = &k.c;
    let field = text_input(&d.search, k.ty.ui)
        .key(SEARCH)
        .single_line()
        .label(t::library_file_search())
        .placeholder(t::library_file_search().to_string(), c.text_faint)
        .grow(1.0)
        .shrink()
        .min_w(64.0)
        .h(20.0)
        .color(c.text_base)
        .caret(c.text_base, k.selection())
        .on_edit(|s: &mut App| {
            // Its field goes with its tab: the library's stands in for the frame between.
            match super::shown_id(s).and_then(|id| s.library.files.open.iter().position(|d| d.id == id)) {
                Some(i) => &mut s.library.files.open[i].search,
                None => &mut s.library.search,
            }
        })
        .on_input_change(|s: &mut App, tx: &mut Tx| super::search_changed(s, tx))
        .on_input_key(|s: &mut App, ev: &rune::KeyEvent, tx: &mut Tx| {
            if ev.mods.cmd || ev.mods.alt || ev.mods.ctrl {
                return false;
            }
            match ev.key {
                rune::Key::Up | rune::Key::Down => {
                    step(s, if ev.key == rune::Key::Down { 1 } else { -1 }, tx);
                    true
                }
                rune::Key::Escape => {
                    let Some(d) = doc_mut(s).filter(|d| !d.search.text.is_empty()) else { return false };
                    // Emptied in place, as the library's is (`library::view`).
                    d.search.set_selection(0, d.search.text.len());
                    d.search.insert("");
                    super::search_changed(s, tx);
                    true
                }
                _ => false,
            }
        });
    let search = row()
        .key("file-search-box")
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
        .child(field);
    let entries = d.content.as_ref().map(|c| c.now.rows.len()).filter(|n| *n > 0);
    let count = entries.map(|n| if d.visible.len() == n { t::library_items(n as u64) } else { t::library_items_of(d.visible.len() as u64, n as u64) });
    let busy = d.busy.then(|| rune_kit::Spinner::new().size(12.0).color(c.icon_muted).build(k));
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
    let toggle = entries.map(|_| library::pane_toggle("file-details-toggle", sign, help, if detail { |s, _| library::set_pane(s, true, false) } else { |s, _| library::set_pane(s, true, true) }, k));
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
    match &s.library.pick {
        super::super::Pick::Collection(c) => t::library_drop_add_in(&project, c.replace('/', " › ")),
        _ => t::library_drop_add(&project),
    }
}

fn convert_menu(s: &mut App) {
    if !super::commit(s) {
        return;
    }
    let from = doc(s).and_then(Doc::file).map(|f| f.format.id);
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
    let bad = d.file().map(|f| &f.unread).filter(|u| !u.is_empty())?;
    let lines = bad.iter().map(|u| {
        let at = match (u.line, u.record) {
            (Some(n), _) => t::library_file_line(n as u64),
            (None, Some(n)) => t::library_file_record(n as u64),
            (None, None) => String::new(),
        };
        row().w_full().gap(8.0).items_start().child(text(at).font(k.ty.small.features(crate::chrome::TNUM)).color(c.text_base)).child(text(u.message.clone()).font(k.ty.small).color(c.text_muted).wrap_anywhere().grow(1.0).shrink().min_w(0.0))
    });
    let lines = col().key("file-unread-lines").w_full().max_h(UNREAD_H).scroll(ScrollSpec::default()).child(col().w_full().gap(2.0).children(lines)).scroll_bar(k);
    let words = col().gap(2.0).grow(1.0).shrink().min_w(0.0).child(text(t::library_file_unread(bad.len() as u64)).font(k.ty.small_medium).color(c.text_base).wrap()).child(lines);
    Some(row().key("file-unread").role("status").w_full().gap(8.0).px(12.0).py(6.0).items_start().border_sides([0.0, 0.0, 1.0, 0.0], c.border_weak).child(icon(&ic::WARNING, 16.0).color(c.warning.icon)).child(words))
}

/// A file of a format that isn't changed where it is, changed: where the changes go.
fn becomes(d: &Doc, k: &Kit) -> Option<El> {
    let c = &k.c;
    let was = &d.origin.as_ref()?.shown.file;
    let words = text(t::library_file_becomes(was.format.name)).font(k.ty.small).color(c.text_muted).wrap().grow(1.0).shrink().min_w(0.0);
    Some(row().key("file-becomes").role("status").w_full().gap(8.0).px(12.0).py(6.0).center_y().border_sides([0.0, 0.0, 1.0, 0.0], c.border_weak).child(icon(&ic::INFO, 16.0).color(c.icon_muted)).child(words))
}

/// The arrows from the search field: the row before or after.
fn step(s: &mut App, by: isize, tx: &mut Tx) {
    let Some(d) = doc_mut(s) else { return };
    let Some(last) = d.visible.len().checked_sub(1) else { return };
    let at = d.table.cursor().and_then(Doc::row).and_then(|i| d.visible.iter().position(|v| *v == i));
    let next = match at {
        None if by > 0 => 0,
        None => last,
        Some(p) => p.saturating_add_signed(by).min(last),
    };
    let id = Doc::row_id(d.visible[next]);
    d.table.reset_selection();
    d.table.select(id.clone());
    d.table.reveal(id, tx);
}

fn table(s: &App, d: &Doc, k: &Kit, dark: bool, table_w: f32) -> El {
    let tk = tokens::tokens(dark);
    let style = TableStyle {
        row_height: library::ROW_H,
        header_height: library::HEADER_H,
        cell_pad: library::CELL_PAD,
        font: k.ty.ui.features(crate::chrome::TNUM),
        mono: k.ty.mono.features(crate::chrome::TNUM),
        header_font: k.ty.small_medium,
        text: tk.text,
        muted: tk.text_muted,
        header_text: tk.text_muted,
        rule: tk.border_weak,
        selected: tokens::selected(dark),
        stripe: rune::Color::TRANSPARENT,
    };
    let mut tkit = k.clone();
    tkit.c.bg_base = tk.bg_surface;
    let (hover, sel) = (tk.hover(), tokens::selected(dark));
    let (muted, strong) = (tk.text_muted, tk.text_strong);
    let (title_font, key_font) = (library::title_font(k), style.mono);
    // Its own table, by the tab's id: another file's row count and cells are never taken for it.
    let id = d.id;
    let of = move |s: &App| s.library.files.open.iter().position(|d| d.id == id);
    let mut tb = Table::new(
        move |s: &App| of(s).map_or(&s.library.table, |i| &s.library.files.open[i].table),
        move |s: &mut App| match of(s) {
            Some(i) => &mut s.library.files.open[i].table,
            None => &mut s.library.table,
        },
        move |s: &App| of(s).map_or(0, |i| s.library.files.open[i].visible.len()),
        move |s: &App, n| of(s).and_then(|i| s.library.files.open[i].visible.get(n).copied()).map_or_else(|| format!("none-{n}"), Doc::row_id).into(),
    )
    .key(TABLE)
    .name(d.name())
    .style(style)
    .scroll_bar(true)
    .cursor_outline(false)
    .scroll_wide(true)
    .virtual_columns(true);
    for c in columns::defs(&d.table, table_w) {
        tb = tb.column(c);
    }
    let entry = move |s: &App, n: usize| of(s).and_then(|i| s.library.files.open[i].visible.get(n).copied());
    tb.cell(move |s: &App, n, col| {
        let Some(d) = of(s).map(|i| &s.library.files.open[i]) else { return Cell::text("") };
        let (Some(at), Some(c)) = (entry(s, n), &d.content) else { return Cell::text("") };
        let (Some(r), Some(item)) = (c.now.rows.get(at), c.now.items.get(at)) else { return Cell::text("") };
        match Column::from_id(col) {
            Some(Column::Title) => {
                // Room for the mark only where some entry has it.
                let marks = d.here.iter().any(Option::is_some);
                let here = d.here.get(at).is_some_and(Option::is_some);
                let mark = marks.then(|| if here { icon(&ic::CHECK_SMALL, 14.0).color(muted).help(t::library_file_here()) } else { el().size(14.0, 14.0) });
                let words = text(r.title.clone()).font(title_font).color(strong).truncate().help_when_truncated(r.title.clone()).shrink().min_w(0.0);
                let label = if here { t::library_label_with_state(&r.title, t::library_file_here()) } else { r.title.clone() };
                Cell::el(row().gap(6.0).center_y().w_full().min_w(0.0).children(mark).child(words)).label(label)
            }
            Some(Column::CitationKey) => Cell::el(text(item.key.clone()).font(key_font).color(muted).truncate().help_when_truncated(item.key.clone()).min_w(0.0)).label(item.key.clone()),
            Some(Column::Authors) => Cell::text(r.authors.clone()).color(muted),
            Some(Column::Year) => Cell::text(r.year.clone()).color(muted),
            Some(Column::Venue) => Cell::text(r.venue.clone()).color(muted),
            Some(Column::Tags) => Cell::text(r.tags.clone()).color(muted),
            Some(Column::ItemType) => Cell::text(item.bib.as_ref().map_or_default(|e| super::super::blank::name(&e.kind).into_owned())).color(muted),
            Some(c) => Cell::text(c.text(item, None)).color(muted),
            None => Cell::text(""),
        }
    })
    .row(move |s: &App, n, e| {
        let Some(at) = entry(s, n) else { return e };
        let picked = of(s).is_some_and(|i| s.library.files.open[i].table.is_selected(&Doc::row_id(at)));
        let e = if picked { e.fill(sel) } else { e.hover(hover) };
        e.on_secondary_press(move |s: &mut App, p: rune::PointerPress, _tx: &mut Tx| menu(s, at, p.into()))
    })
    .on_sort(|s: &mut App, col, dir, tx| super::sort_by(s, col, dir, tx))
    .on_select(|s: &mut App, _id, _| {
        super::commit(s);
    })
    .on_column_resize_end(|s: &mut App, _, _| save_columns(s))
    .on_header_secondary_press(|s: &mut App, col, p, _| columns_menu(s, col, p.into()))
    .build(s, &tkit)
    .w_full()
    .grow(1.0)
    .min_h(0.0)
}

/// What a right-click on an entry offers, for all those selected.
fn menu(s: &mut App, at: usize, where_: At) {
    if !super::commit(s) {
        return;
    }
    let Some(d) = doc_mut(s) else { return };
    if !d.table.is_selected(&Doc::row_id(at)) {
        d.table.reset_selection();
        d.table.select(Doc::row_id(at));
    }
    let many = d.targets().len() > 1;
    let here = d.here.get(at).cloned().flatten().filter(|_| !many);
    let add = super::can_add(s);
    let rows = Rows::new()
        .item(MenuItem::new("keys", if many { t::library_copy_keys() } else { t::library_copy_key() }).icon(&ic::COPY))
        .item(MenuItem::new("bibtex", t::library_copy_bibtex()))
        .group()
        .item_if(here.is_some(), MenuItem::new("show", t::library_file_show_there()).icon(&ic::ARCHIVE))
        .item_if(add && here.is_none(), MenuItem::new("add", place(s)).icon(&ic::PLUS))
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
}

/// The columns as last left, in a new file's table.
pub fn put_columns(table: &mut rune_kit::TableState) {
    let kept: Option<Kept> = crate::config::state().get(KEPT);
    let shown: Vec<Column> = kept.as_ref().map_or_else(|| COLUMNS.to_vec(), |c| c.shown.iter().filter_map(|id| Column::from_id(id)).collect());
    columns::show_only(table, &shown);
    let first = [Column::CitationKey, Column::Title];
    table.set_column_order(first.into_iter().chain(Column::ALL.into_iter().filter(|c| !first.contains(c))).map(|c| c.id().to_string()));
    for (id, w) in kept.into_iter().flat_map(|c| c.widths).filter(|(id, w)| w.is_finite() && *w > 0.0 && Column::from_id(id).is_some()) {
        table.set_column_width(id, w);
    }
}

fn save_columns(s: &App) {
    let Some(d) = doc(s) else { return };
    let shown = Column::ALL.into_iter().filter(|c| !d.table.is_column_hidden(c.id())).map(|c| c.id().to_string()).collect();
    let widths = Column::ALL.into_iter().filter_map(|c| Some((c.id().to_string(), d.table.column_width(c.id())?))).collect();
    if let Err(e) = crate::config::state().set(KEPT, &Kept { shown, widths }) {
        tracing::warn!("couldn't keep the reference files' columns: {e}");
    }
}

/// What a file's entries can have: nothing of the library's own (when added, read, annotated).
fn offered(c: Column) -> bool {
    !matches!(c, Column::Title | Column::Added | Column::Modified | Column::LastRead | Column::Attachment | Column::Annotations)
}

fn columns_menu(s: &mut App, column: &str, at: At) {
    let Some(d) = doc(s) else { return };
    let pick = |c: Column| MenuItem::new(c.id(), columns::name(c)).checked(!d.table.is_column_hidden(c.id()));
    let rows = Column::ALL.into_iter().filter(|c| offered(*c) && !c.is_more()).fold(Rows::new(), |r, c| r.item(pick(c)));
    let more = Column::ALL.into_iter().filter(|c| offered(*c) && c.is_more()).fold(Rows::new(), |r, c| r.item(pick(c)));
    let rows = rows.item(MenuItem::new("more", t::library_more_columns()).submenu(more.done())).group().item(MenuItem::new("reset", t::library_reset_columns())).done();
    let label = Column::from_id(column).map_or_default(columns::name);
    crate::own_menu::open(s, label, rows, at, |s, picked, _| {
        let Some(d) = doc_mut(s) else { return };
        if picked == "reset" {
            columns::show_only(&mut d.table, &COLUMNS);
            for c in Column::ALL {
                d.table.reset_column_width(c.id());
            }
        } else if let Some(c) = Column::from_id(picked) {
            let hide = !d.table.is_column_hidden(c.id());
            d.table.set_column_hidden(c.id(), hide);
        }
        save_columns(s);
    });
}
