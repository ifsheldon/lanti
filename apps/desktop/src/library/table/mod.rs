//! What the library's table and a reference file's have in common: how they look, and the search
//! field over each, whose arrows move through its rows.

pub mod below;
pub mod column_drag;
pub mod columns;
pub mod filters;
pub mod items;
pub mod picking;
pub mod relating;
pub mod row_drag;
pub mod row_menu;
pub mod rows;
pub mod tagging;
pub mod tree;
pub mod unreadable;

use super::reffile;
use crate::app::App;
use crate::tokens;
use lanti_library::columns::Column;
use rune::{El, Key, KeyEvent, TextEdit, Tx, icon, row, text, text_input};
use rune_kit::{Kit, SortDir, Table, TableState, TableStyle};
use rune_theme_opencode::icons as ic;
use std::borrow::Cow;
use std::rc::Rc;

const ROW_H: f32 = 32.0;
/// The table's header row.
pub const HEADER_H: f32 = 28.0;
/// The cells' inset either side.
pub const CELL_PAD: f32 = 8.0;

/// Whose table it is: the library's, or that of the reference file whose tab has this id.
#[derive(Clone, Copy, PartialEq)]
pub enum Whose {
    Library,
    File(u64),
}

impl Whose {
    /// A file's that has closed is the library's, for the frame that still asks.
    pub fn table(self, s: &App) -> &TableState {
        let st = &s.library;
        match self {
            Whose::Library => &st.table,
            Whose::File(id) => st.files.table(id).unwrap_or(&st.table),
        }
    }

    pub fn table_mut(self, s: &mut App) -> &mut TableState {
        let st = &mut s.library;
        match self {
            Whose::Library => &mut st.table,
            Whose::File(id) => st.files.table_mut(id).unwrap_or(&mut st.table),
        }
    }

    /// Whether column `c` has anything to say of its rows.
    fn offers(self, c: Column) -> bool {
        self == Whose::Library || reffile::offers(c)
    }

    /// The columns it has at first, in their order.
    fn reset(self, s: &mut App) {
        match self {
            Whose::Library => {
                s.library.table.reset_column_order();
                columns::show_only(&mut s.library.table, &Column::DEFAULT);
            }
            Whose::File(_) => reffile::usual_columns(self.table_mut(s)),
        }
    }

    /// The columns as they are now are what the next start has.
    fn keep(self, s: &App) {
        match self {
            Whose::Library => rows::save_prefs(s),
            Whose::File(_) => reffile::save_columns(self.table(s)),
        }
    }

    /// A click on a header.
    fn sort_by(self, s: &mut App, column: &str, dir: SortDir, tx: &mut Tx) {
        match self {
            Whose::Library => rows::sort_by(s, column, dir, tx),
            Whose::File(_) => reffile::sort_by(s, column, dir, tx),
        }
    }
}

// ---- The rows ----

pub fn style(k: &Kit) -> TableStyle {
    let tk = tokens::tokens(k.dark);
    TableStyle {
        row_height: ROW_H,
        header_height: HEADER_H,
        cell_pad: CELL_PAD,
        font: k.ty.ui.features(crate::chrome::TNUM),
        mono: k.ty.mono.features(crate::chrome::TNUM),
        header_font: k.ty.small_medium,
        text: tk.text,
        muted: tk.text_muted,
        header_text: tk.text_muted,
        rule: tk.border_weak,
        selected: tokens::selected(k.dark),
        stripe: rune::Color::TRANSPARENT,
    }
}

/// `whose` table, `w` wide, of `count` rows each known by its `id`, as every table here is: its
/// columns are sorted, dragged, fitted and picked from its headers.
pub fn table(whose: Whose, s: &App, w: f32, count: impl Fn(&App) -> usize + 'static, id: impl for<'a> Fn(&'a App, usize) -> Cow<'a, str> + 'static, k: &Kit) -> Table<App> {
    let tb = Table::new(move |s: &App| whose.table(s), move |s: &mut App| whose.table_mut(s), count, id)
        .style(style(k))
        .scroll_bar(true)
        .cursor_outline(false)
        .scroll_wide(true)
        .virtual_columns(true)
        .header_cell(move |s: &App, id, k| column_drag::header(s, whose, id, k))
        .on_sort(move |s: &mut App, column, dir, tx| whose.sort_by(s, column, dir, tx))
        .on_column_resize_end(move |s: &mut App, _, _| whose.keep(s))
        .on_column_fit(move |s: &mut App, column, _| columns::fit_one(s, whose, column))
        .on_header_secondary_press(move |s: &mut App, column, p, _| columns::open_menu(s, whose, column, p.into()));
    columns::defs(whose.table(s), w).into_iter().fold(tb, Table::column)
}

/// `tb` built, in the room its pane leaves it.
pub fn laid(tb: Table<App>, s: &App, k: &Kit) -> El {
    // The header and the rows sit on the table's own colour, the surface: the kit fills them with
    // its base.
    let mut kit = k.clone();
    kit.c.bg_base = tokens::tokens(k.dark).bg_surface;
    // Keeps the table's own key (its scrolling into view is by it).
    tb.build(s, &kit).w_full().grow(1.0).min_h(0.0)
}

/// A row, `picked` or not.
pub fn filled(e: El, picked: bool, dark: bool) -> El {
    if picked { e.fill(tokens::selected(dark)) } else { e.hover(tokens::tokens(dark).hover()) }
}

/// The title: the font it's measured in to fit its column, too.
pub fn title_font(k: &Kit) -> rune::TextStyle {
    rune::TextStyle { weight: 600.0, ..k.ty.ui }
}

/// An item's title in its cell.
pub fn title(words: &str, k: &Kit) -> El {
    text(words.to_string()).font(title_font(k)).color(tokens::tokens(k.dark).text_strong).truncate().help_when_truncated(words.to_string()).shrink().min_w(0.0)
}

/// The row `by` from row `at`, of `n`, as the table's own arrows go.
pub fn beside(at: Option<usize>, by: isize, n: usize) -> Option<usize> {
    let last = n.checked_sub(1)?;
    Some(match at {
        None if by > 0 => 0,
        None => last,
        Some(at) => at.saturating_add_signed(by).min(last),
    })
}

/// Row `id` alone selected, and in view.
pub fn go_to(table: &mut TableState, id: String, tx: &mut Tx) {
    table.reset_selection();
    table.select(id.clone());
    table.reveal(id, tx);
}

// ---- The search field ----

/// The search field `key` over a table, typing in what `of` finds. The arrows move through the rows
/// from it (`step`) and Esc empties it: the search and the table are one place for the keys.
pub fn search<F>(edit: &TextEdit, key: &'static str, words: &str, of: F, changed: fn(&mut App, &mut Tx), step: fn(&mut App, isize, &mut Tx), k: &Kit) -> El
where
    F: for<'a> Fn(&'a mut App) -> Option<&'a mut TextEdit> + 'static,
{
    let c = &k.c;
    let of = Rc::new(of);
    let typed = Rc::clone(&of);
    text_input(edit, k.ty.ui)
        .key(key)
        .single_line()
        // What a person would look for; a book pasted here held the window for seconds.
        .max_len(1000)
        .label(words)
        .placeholder(words.to_string(), c.text_faint)
        .grow(1.0)
        .shrink()
        .min_w(64.0)
        .h(20.0)
        .color(c.text_base)
        .caret(c.text_base, k.selection())
        .on_edit_opt(rune::edit_access_opt(move |s: &mut App| typed(s)))
        .on_input_change(changed)
        .on_input_key(move |s: &mut App, ev: &KeyEvent, tx: &mut Tx| {
            if ev.mods.cmd || ev.mods.alt || ev.mods.ctrl {
                return false;
            }
            match ev.key {
                Key::Up | Key::Down => {
                    step(s, if ev.key == Key::Down { 1 } else { -1 }, tx);
                    true
                }
                Key::Escape => {
                    let Some(e) = of(s).filter(|e| !e.text.is_empty()) else { return false };
                    // Emptied in place: a new `TextEdit` is another model to the runtime, which
                    // drops the field's focus, and the next Down went nowhere.
                    e.set_selection(0, e.text.len());
                    e.insert("");
                    changed(s, tx);
                    true
                }
                _ => false,
            }
        })
}

/// The box around it, with the glass.
pub fn search_box(key: &'static str, field: El, k: &Kit) -> El {
    let c = &k.c;
    row()
        .key(key)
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
        .child(field)
}
