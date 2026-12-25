//! The ranges the date columns are filtered by, in a strip over the table where each can be changed
//! or cleared.

use super::columns;
use crate::app::App;
use crate::library::TABLE;
use lanti_library::columns::{Column, Date, DateRange};
use reader_i18n::t;
use rune::{El, TextEdit, Tx, el, row, text, text_input};
use rune_kit::{ControlSize, IconButton, IconButtonVariant, Kit};
use rune_theme_opencode::icons as ic;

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
pub fn add_range(s: &mut App, c: Column, tx: &mut Tx) {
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
                .child(text(columns::name(col)).font(k.ty.small).color(c.text_muted))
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
        .label(t::library_label_with_state(columns::name(col), hint))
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
