//! A header dragged sideways: its column changes places with the next one as soon as the edge it
//! leads with is past that one's middle, rows and all, so what shows is where it will be; Esc
//! puts the order back. Rune's own header drag moves the column only when it's let go, and only
//! once the *middle* of the dragged header is past its neighbour's: a narrow year held over all
//! of the authors' start looked as if nothing would happen. So the header's content here takes the
//! press (a click sorts, as the table's own does) and the drag.

use super::{CELL_PAD, HEADER_H, Whose, columns, style};
use crate::app::App;
use crate::tokens;
use lanti_library::columns::Column;
use rune::{Direction, Drag, El, Phase, Tx, el, row, text};
use rune_kit::{Kit, TableState};

/// How far the pointer goes before a press is a drag, in points: Rune's own for a header.
const SLOP: f32 = 4.0;

/// The header being dragged.
pub struct ColumnDrag {
    whose: Whose,
    column: Column,
    /// Where its leading edge was as it was pressed, from the first column's.
    start: f32,
    /// The order before, for Esc.
    was: Vec<String>,
    /// How far the header is drawn from its column's place, along the line; `None` until the
    /// press has moved.
    off: Option<f32>,
}

/// The columns shown, in order, and how wide each is laid out.
fn shown(table: &TableState) -> Vec<(Column, f32)> {
    let mut all: Vec<Column> = table.column_order().iter().filter_map(|id| Column::from_id(id)).collect();
    all.extend(Column::ALL.into_iter().filter(|c| !table.column_order().iter().any(|id| id == c.id())));
    all.retain(|c| !table.is_column_hidden(c.id()));
    all.into_iter().map(|c| (c, table.laid_out_width(c.id()).unwrap_or_else(|| columns::start_width(table, c)))).collect()
}

fn dragged(s: &mut App, whose: Whose, column: Column, d: &Drag, tx: &mut Tx) {
    tx.instant();
    if d.phase == Phase::Down {
        let table = whose.table(s);
        let start = shown(table).iter().take_while(|(c, _)| *c != column).map(|(_, w)| w).sum();
        s.library.column_drag = Some(ColumnDrag { whose, column, start, was: table.column_order().to_vec(), off: None });
        return;
    }
    let Some(mut held) = s.library.column_drag.take() else { return };
    let table = whose.table_mut(s);
    // Along the line: the columns run from the right in a right-to-left language.
    let dx = if crate::i18n::direction() == Direction::Rtl { -d.dx } else { d.dx };
    if d.phase == Phase::Up && d.cancelled() {
        table.set_column_order(held.was);
        return;
    }
    if held.off.is_some() || dx.abs() > SLOP {
        let mut cols = shown(table);
        let Some(from) = cols.iter().position(|(c, _)| *c == held.column) else { return };
        let (to, off) = place(&mut cols, from, held.start + dx);
        if to != from {
            let defs = columns::defs(table, 0.0);
            table.move_column(&defs, from, to);
        }
        held.off = Some(off);
    }
    if d.phase == Phase::Up {
        if held.off.is_some() {
            whose.keep(s);
        }
    } else {
        s.library.column_drag = Some(held);
    }
}

/// Where the column at `from` goes with its leading edge held at `x`, and how far from that
/// place it's held. The same edge brings it back, so it never flickers between two places.
fn place(cols: &mut [(Column, f32)], from: usize, x: f32) -> (usize, f32) {
    let w = cols[from].1;
    let mut at = from;
    let mut left: f32 = cols[..from].iter().map(|c| c.1).sum();
    while at > 0 && x < left - cols[at - 1].1 / 2.0 {
        left -= cols[at - 1].1;
        cols.swap(at, at - 1);
        at -= 1;
    }
    while at + 1 < cols.len() && x + w > left + w + cols[at + 1].1 / 2.0 {
        left += cols[at + 1].1;
        cols.swap(at, at + 1);
        at += 1;
    }
    (at, x - left)
}

/// What a header's cell holds: its name as the table draws it, under a layer over the whole cell
/// that takes the press, and while it's dragged the header itself, held over the others.
pub fn header(s: &App, whose: Whose, id: &str, k: &Kit) -> Option<El> {
    let column = Column::from_id(id)?;
    let table = whose.table(s);
    let look = style(k);
    let surface = tokens::tokens(k.dark).bg_surface;
    let sorted = table.sort().is_some_and(|(c, _)| c == id);
    let end = columns::at_end(column);
    let title = || text(columns::name(column)).font(look.header_font).color(if sorted { look.text } else { look.header_text }).truncate().shrink().min_w(0.0);
    let width = table.laid_out_width(id).unwrap_or_else(|| columns::start_width(table, column));
    // Over the cell from its content, which sits inside the cell's padding and, at the line's
    // end, before the sort arrow (the table's own: 14 and a gap of 2). The row's rule stays clear.
    let arrow = if sorted { k.text_size(14.0) + 2.0 } else { 0.0 };
    let over = || {
        let e = if end { el().pin(None, Some(0.0), Some(-CELL_PAD - arrow), Some(1.0)) } else { el().pin(Some(-CELL_PAD), Some(0.0), None, Some(1.0)) };
        e.w(width)
    };
    let press = over()
        .key("press")
        .a11y_hidden()
        .on_press(move |s: &mut App, tx: &mut Tx| {
            let table = whose.table_mut(s);
            let dir = table.next_sort(column.id());
            table.set_sort(column.id(), dir);
            whose.sort_by(s, column.id(), dir, tx);
        })
        .on_drag(move |s: &mut App, d: &mut Drag, tx: &mut Tx| dragged(s, whose, column, d, tx));
    let cell = row().h(HEADER_H).min_w(0.0).shrink().center_y().child(title().key("title").help_when_truncated(columns::name(column)).a11y_hidden());
    let held = s.library.column_drag.as_ref().filter(|d| d.whose == whose && d.column == column).and_then(|d| d.off);
    let Some(off) = held else { return Some(cell.child(press)) };
    let dx = if crate::i18n::direction() == Direction::Rtl { -off } else { off };
    // Its place in the row, empty, and the header over whatever it passes.
    let gap = over().key("gap").fill(surface).raise().a11y_hidden();
    let lifted = row().key("lifted").w_full().h_full().fill(tokens::tokens(k.dark).hover()).px(CELL_PAD).center_y().child(title());
    let lifted = if end { lifted.justify_end() } else { lifted };
    Some(cell.child(gap).child(over().key("held").raise().offset(dx, 0.0).fill(surface).a11y_hidden().child(lifted)).child(press))
}
