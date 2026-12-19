//! The library tab's body (design.md 7.1): the sidebar on the window's colour, then a frame as
//! the reader's, with the search bar on the window's colour over the table and the details pane
//! on the surface colour.

use super::{Load, Pick, SEARCH, TABLE};
use crate::app::App;
use crate::tokens;
use reader_i18n::t;
use reader_library::listing::{Attached, Column};
use rune::{Align, El, Tx, col, el, icon, row, text, text_input};
use rune_kit::{Button, ButtonVariant, Cell, Kit, SortDir, Table, TableColumn, TableStyle};
use rune_theme_opencode::icons as ic;
use std::borrow::Cow;

/// The frame's corners, as the reader's (`chrome::FRAME_RADIUS`).
const FRAME_RADIUS: f32 = 10.0;
const ROW_H: f32 = 32.0;
/// An empty state's paragraph: at most 64 Latin or 36 CJK characters wide (design.md 3), so
/// about 13 pt × 36 for either.
const PARAGRAPH_W: f32 = 440.0;

pub fn body(s: &App, k: &Kit, dark: bool) -> El {
    let st = &s.library;
    let inner = match &st.load {
        Load::NoProject => return frame(no_project(k), k, false),
        Load::Failed { path, why } => failed(path, why, k),
        Load::Loading(_) => table_area(s, k, dark),
        Load::Ready => table_area(s, k, dark),
    };
    let side = super::sidebar::sidebar(s, k);
    row().key("body").w_full().grow(1.0).min_h(0.0).pt(crate::chrome::INSET).pb(crate::chrome::INSET).instant_changes().child(side).child(frame(inner, k, true))
}

/// The raised frame the reader's pages sit in (`chrome::frame`), holding the library's view.
fn frame(content: El, k: &Kit, sidebar: bool) -> El {
    let c = &k.c;
    let inside = col().key("frame-clip").w_full().grow(1.0).min_h(0.0).clip_rounded(FRAME_RADIUS).child(content);
    let f = col().key("frame").grow(1.0).h_full().min_w(0.0).ml(if sidebar { 0.0 } else { crate::chrome::INSET }).mr(crate::chrome::INSET).radius(FRAME_RADIUS).fill(c.bg_deep).child(inside);
    let f = k.elevate(f, &k.elevation.raised);
    if sidebar { f } else { row().key("body").w_full().grow(1.0).min_h(0.0).pt(crate::chrome::INSET).pb(crate::chrome::INSET).child(f) }
}

/// The search bar, the table and the details pane; the error pill over them.
fn table_area(s: &App, k: &Kit, dark: bool) -> El {
    let st = &s.library;
    let tk = tokens::tokens(dark);
    let mut middle = row().key("library-main").w_full().grow(1.0).min_h(0.0).fill(tk.bg_surface);
    let main = match &st.data {
        None => el().grow(1.0),
        Some(d) if d.rows.is_empty() => empty(t::library_empty_title(), t::library_empty(), None, k),
        Some(_) if st.visible.is_empty() => no_match(s, k),
        Some(_) => table(s, k, dark),
    };
    middle = middle.child(col().key("library-list").grow(1.0).h_full().min_w(0.0).child(main));
    // The details pane once there are items to pick.
    if st.data.as_ref().is_some_and(|d| !d.rows.is_empty()) {
        middle = middle.child(super::detail::panel(s, k, dark));
    }
    let pill = st.failed.as_ref().map(|f| {
        let details = f.details.clone().map(|why| crate::chrome::Details {
            why,
            shown: f.shown,
            toggle: |s: &mut App| {
                if let Some(f) = &mut s.library.failed {
                    f.shown = !f.shown;
                }
            },
        });
        crate::chrome::error_pill(crate::chrome::Failed { key: "library-error", title: f.title.clone(), about: None, fix: None, details, close: |s: &mut App| s.library.failed = None }, k)
    });
    let pills = crate::chrome::pills(&[], pill.into_iter().collect(), 16.0, k);
    col().key("library").w_full().grow(1.0).min_h(0.0).child(toolbar(s, k)).child(middle).children(pills)
}

/// The bar over the table, on the window's colour (design.md 7.1): the search field and the
/// number of items shown.
fn toolbar(s: &App, k: &Kit) -> El {
    let c = &k.c;
    let st = &s.library;
    let field = text_input(&st.search, k.ty.ui)
        .key(SEARCH)
        .single_line()
        .label(t::library_search())
        .placeholder(t::library_search().to_string(), c.text_faint)
        .grow(1.0)
        .shrink()
        .min_w(64.0)
        .h(20.0)
        .color(c.text_base)
        .caret(c.text_base, k.selection())
        .on_edit(|s: &mut App| &mut s.library.search)
        .on_input_change(|s: &mut App, _tx: &mut Tx| super::search_changed(s))
        // The arrows move through the rows from the field, Return opens, Esc clears: the search
        // and the table are one place for the keys.
        .on_input_key(|s: &mut App, ev: &rune::KeyEvent, tx: &mut Tx| {
            if ev.mods.cmd || ev.mods.alt || ev.mods.ctrl {
                return false;
            }
            match ev.key {
                rune::Key::Up | rune::Key::Down => {
                    step(s, if ev.key == rune::Key::Down { 1 } else { -1 }, tx);
                    true
                }
                rune::Key::Escape if !s.library.search.text.is_empty() => {
                    s.library.search = rune::TextEdit::new("");
                    super::search_changed(s);
                    true
                }
                _ => false,
            }
        })
        .on_submit(super::open_selected);
    let search = row()
        .key("library-search-box")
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
    let shown = st.data.as_ref().map(|d| if st.visible.len() == d.rows.len() { t::library_items(d.rows.len() as u64) } else { t::library_items_of(st.visible.len() as u64, d.rows.len() as u64) });
    row()
        .key("library-toolbar")
        .role("toolbar")
        .w_full()
        .h(crate::chrome::TOOLBAR_H)
        .px(8.0)
        .gap(12.0)
        .center_y()
        .border_sides([0.0, 0.0, 1.0, 0.0], c.border_weak)
        .child(search)
        .child(el().grow(1.0))
        .children(shown.map(|w| text(w).font(k.ty.small.features(crate::chrome::TNUM)).color(c.text_muted).pr(4.0)))
}

/// Move the selection `by` rows from the search field, as the table's own arrows do.
fn step(s: &mut App, by: isize, tx: &mut Tx) {
    let st = &mut s.library;
    let Some(d) = &st.data else { return };
    if st.visible.is_empty() {
        return;
    }
    let at = st.table.cursor().and_then(|id| d.by_id.get(id)).and_then(|i| st.visible.iter().position(|v| v == i));
    let next = match at {
        None if by > 0 => 0,
        None => st.visible.len() - 1,
        Some(p) => (p as isize + by).clamp(0, st.visible.len() as isize - 1) as usize,
    };
    let id = d.ids[st.visible[next]].clone();
    st.table.select(id.clone());
    st.table.reveal(id, tx);
    super::selected(s);
}

fn table(s: &App, k: &Kit, dark: bool) -> El {
    let tk = tokens::tokens(dark);
    let style = TableStyle {
        row_height: ROW_H,
        header_height: 28.0,
        cell_pad: 8.0,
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
    // The header and the rows sit on the table's own colour, the surface (the kit fills them with
    // its base).
    let mut tkit = k.clone();
    tkit.c.bg_base = tk.bg_surface;
    let hover = tk.hover();
    let sel = tokens::selected(dark);
    let faint = tk.text_faint;
    let muted = tk.text_muted;
    let strong = tk.text_strong;
    let title_font = rune::TextStyle { weight: 600.0, ..k.ty.ui };
    let chip_font = rune::TextStyle::new(12.0, 400.0).lh(16.0);
    let chip_fill = tk.hover();
    let chip_ink = tk.text;
    let cols = [
        TableColumn::new(Column::Title.id(), t::library_col_title()).flex(3.0).min(160.0).sortable(),
        TableColumn::new(Column::Authors.id(), t::library_col_authors()).flex(2.0).min(100.0).sortable(),
        TableColumn::new(Column::Year.id(), t::library_col_year()).width(56.0).min(48.0).align(Align::End).sortable(),
        TableColumn::new(Column::Venue.id(), t::library_col_venue()).flex(1.6).min(80.0).sortable(),
        TableColumn::new(Column::Tags.id(), t::library_tags()).flex(1.2).min(64.0).sortable(),
        TableColumn::new(Column::Added.id(), t::library_col_added()).width(104.0).min(96.0).align(Align::End).sortable(),
    ];
    let mut tb = Table::new(|s: &App| &s.library.table, |s: &mut App| &mut s.library.table, |s: &App| s.library.visible.len(), |s: &App, i| row_id(s, i)).key(TABLE).name(t::library_tab()).style(style).scroll_bar(true).cursor_outline(false);
    for col in cols {
        tb = tb.column(col);
    }
    tb.cell(move |s: &App, i, col| {
        let Some(d) = &s.library.data else { return Cell::text("") };
        let Some(r) = s.library.visible.get(i).map(|&r| &d.rows[r]) else { return Cell::text("") };
        match col {
            "title" => {
                // The leading mark: a PDF on disk in the muted ink, one that isn't here faint
                // (design.md 7.1), none for an item with no attachment.
                let mark: El = match r.attached {
                    Attached::OnDisk => icon(&ic::FILE_DOCUMENT, 14.0).color(muted).a11y_hidden(),
                    Attached::Missing => icon(&ic::FILE_DOCUMENT, 14.0).color(faint).opacity(0.6).a11y_hidden(),
                    Attached::None => el().size(14.0, 14.0),
                };
                let words = text(r.title.clone()).font(title_font).color(strong).truncate().help_when_truncated(r.title.clone()).shrink().min_w(0.0);
                // Left by ingest to be completed: a faint pencil after the title, named in its
                // tooltip and to assistive technology.
                let todo = r.incomplete.then(|| icon(&ic::PENCIL_LINE, 12.0).color(faint).help(t::library_incomplete()));
                let label = if r.incomplete { format!("{}, {}", r.title, t::library_incomplete()) } else { r.title.clone() };
                Cell::el(row().gap(8.0).center_y().w_full().min_w(0.0).child(mark).child(words).children(todo)).label(label)
            }
            "authors" => Cell::text(r.authors.clone()).color(muted),
            "year" => Cell::text(r.year.clone()).color(muted),
            "venue" => Cell::text(r.venue.clone()).color(muted),
            "tags" => {
                let tags = &d.lib.items[s.library.visible[i]].tags;
                // Whole chips, as many as fit; the rest are cut at the column's edge.
                let chips = tags.iter().map(|t| row().h(20.0).px(6.0).center().radius(4.0).fill(chip_fill).child(text(t.clone()).font(chip_font).color(chip_ink)));
                Cell::el(row().gap(4.0).center_y().w_full().min_w(0.0).clip_soft(0.0).children(chips)).label(r.tags.clone())
            }
            _ => Cell::text(r.added.clone()).color(muted),
        }
    })
    .row(move |s: &App, i, e| {
        let picked = s.library.visible.get(i).and_then(|&r| s.library.data.as_ref().map(|d| d.ids[r].as_str())).is_some_and(|id| s.library.table.is_selected(id));
        if picked { e.fill(sel) } else { e.hover(hover) }
    })
    .on_sort(|s: &mut App, col, dir: SortDir, _| super::sort_by(s, col, dir))
    .on_select(|s: &mut App, _id, _| super::selected(s))
    .on_open(|s: &mut App, id, _| {
        if let Some(&i) = s.library.data.as_ref().and_then(|d| d.by_id.get(id)) {
            super::open_item(s, i);
        }
    })
    .on_column_resize_end(|s: &mut App, _, _| super::save_prefs(s))
    .build(s, &tkit)
    // Keeps the table's own key (its scrolling into view is by it).
    .w_full()
    .grow(1.0)
    .min_h(0.0)
}

fn row_id(s: &App, i: usize) -> Cow<'_, str> {
    let st = &s.library;
    match (&st.data, st.visible.get(i)) {
        (Some(d), Some(&r)) => Cow::Borrowed(d.ids[r].as_str()),
        _ => Cow::Owned(format!("missing-{i}")),
    }
}

/// An empty view: what goes here, in a headline and a sentence, and the one action, if any.
fn empty(title: &str, words: &str, action: Option<El>, k: &Kit) -> El {
    let c = &k.c;
    col()
        .key("library-empty")
        .w_full()
        .grow(1.0)
        .center()
        .gap(8.0)
        .px(24.0)
        .child(text(title.to_string()).font(rune::TextStyle::new(20.0, 600.0).lh(28.0)).color(c.text_strong).wrap().align(Align::Center).max_w(PARAGRAPH_W))
        .child(text(words.to_string()).font(k.ty.ui).color(c.text_muted).wrap().align(Align::Center).max_w(PARAGRAPH_W))
        .children(action.map(|a| a.mt(8.0)))
}

/// Nothing matches the search, or the collection has nothing yet.
fn no_match(s: &App, k: &Kit) -> El {
    let st = &s.library;
    let q = st.search.text.trim();
    if q.is_empty() {
        return empty(t::library_nothing_here_title(), t::library_nothing_here(), None, k);
    }
    let clear = Button::new(t::clear_search())
        .variant(ButtonVariant::Ghost)
        .on_press(|s: &mut App, tx: &mut Tx| {
            s.library.search = rune::TextEdit::new("");
            super::search_changed(s);
            tx.focus(SEARCH, false);
        })
        .build(k)
        .key("library-clear-search");
    let in_pick = !matches!(st.pick, Pick::All);
    let words = if in_pick { t::library_no_match_here(q) } else { t::library_no_match(q) };
    empty(t::library_no_match_title(), &words, Some(clear), k)
}

/// No project registered: the place for the first-run screen. One sentence and the folder
/// picker, which opens a folder that is a project or makes one in any other.
pub fn no_project(k: &Kit) -> El {
    let choose = Button::new(t::library_choose_folder()).variant(ButtonVariant::Submit).on_press(|s: &mut App, tx: &mut Tx| super::choose_folder(s, tx, true)).build(k).key("library-choose");
    empty(t::library_no_project_title(), t::library_no_project(), Some(choose), k)
}

/// The project that couldn't be opened: why, its path, and another to choose.
fn failed(path: &std::path::Path, why: &str, k: &Kit) -> El {
    let c = &k.c;
    let choose = Button::new(t::library_choose_folder()).on_press(|s: &mut App, tx: &mut Tx| super::choose_folder(s, tx, false)).build(k).key("library-choose");
    col()
        .key("library-failed")
        .w_full()
        .grow(1.0)
        .fill(c.layer_01)
        .center()
        .gap(8.0)
        .px(24.0)
        .child(text(t::library_couldnt_open_project().to_string()).font(rune::TextStyle::new(20.0, 600.0).lh(28.0)).color(c.text_strong).wrap().align(Align::Center).max_w(PARAGRAPH_W))
        .child(text(why.to_string()).font(k.ty.ui).color(c.text_muted).wrap().align(Align::Center).max_w(PARAGRAPH_W))
        // The path, unless the error already says it.
        .children((!why.contains(&*path.to_string_lossy())).then(|| text(path.display().to_string()).font(k.ty.mono).color(c.text_muted).wrap_anywhere().align(Align::Center).max_w(PARAGRAPH_W).selectable(true)))
        .child(choose.mt(8.0))
}
