//! Which rows show, in what order, and which is picked.

use crate::library::backend::remember;
use crate::library::{Pick, SEARCH, TABLE, ingest, prefs, reffile, shown};
use super::columns;
use crate::app::App;
use lanti_library::columns::Column;
use rune::Tx;
use rune_kit::SortDir;
use std::borrow::Cow;

/// The list starts at its top again: sorted another way, another collection's or tag's, or what a
/// search found. Kept on
/// the row it was at, as when the list is read again, a list turned round looks as if nothing had
/// happened, and a collection opens somewhere in its middle.
fn to_top(s: &App, tx: &mut Tx) {
    if !s.library.visible.is_empty() {
        // Not `TableState::reveal`, which selects the row too.
        tx.scroll_into_view_in(TABLE, row_id(s, 0).into_owned());
    }
}

/// The table's sort changed (a header click).
pub fn sort_by(s: &mut App, column: &str, dir: SortDir, tx: &mut Tx) {
    let Some(c) = Column::from_id(column) else { return };
    let dir = columns::sort_dir(&mut s.library.table, Some(s.library.sort.0), c, dir);
    s.library.sort = (c, dir == SortDir::Descending);
    s.library.resort();
    to_top(s, tx);
    save_prefs(s);
}

pub fn pick(s: &mut App, p: Pick, tx: &mut Tx) {
    if s.library.pick != p {
        s.library.pick = p;
        s.library.went_on();
        s.library.refilter();
        to_top(s, tx);
    }
}

pub fn search_changed(s: &mut App, tx: &mut Tx) {
    narrowed(s, tx);
    remember::search_changed(s);
}

/// The search or a range of dates changed: the list starts at the top of what is found. With
/// neither left it is at the item that is selected, which was found that way, if there is one.
pub fn narrowed(s: &mut App, tx: &mut Tx) {
    s.library.went_on();
    s.library.refilter();
    let st = &s.library;
    let all = st.search.text.trim().is_empty() && st.ranges.iter().all(|r| r.filter().is_none());
    match st.data.as_ref().zip(st.selected()).filter(|_| all) {
        Some((d, i)) => tx.scroll_into_view_in(TABLE, d.ids[i].clone()),
        None => to_top(s, tx),
    }
}

/// The cursor moved to another item: the copied mark goes. (What was being typed in the one
/// before is written as it goes out of view, `editing::settle_edits`.)
pub fn selected(s: &mut App) {
    let st = &mut s.library;
    st.copied = None;
    st.went_on();
    let cursor = st.table.cursor();
    // An item picked from what the search found: the search was used.
    if cursor.is_some() && !st.search.text.trim().is_empty() {
        remember::record_search(s);
    }
}

/// The person came to this window, with several open: the next launch starts with its project.
pub fn came_forward(s: &App) {
    if s.shared.windows.count() > 1 {
        save_prefs(s);
    }
}

pub fn save_prefs(s: &App) {
    let st = &s.library;
    let widths = Column::ALL.iter().filter_map(|c| st.table.column_width(c.id()).map(|w| (c.id().to_string(), w))).collect();
    let shown = Column::ALL.into_iter().filter(|c| !st.table.is_column_hidden(c.id())).collect();
    prefs::save(&prefs::Prefs { sort: st.sort.0, descending: st.sort.1, widths, shown, order: st.table.column_order().to_vec(), fields: st.fields.clone(), project: st.current.clone(), panes: st.panes });
}

/// There is a search field to go to: the library's, or a reference file's.
pub fn searchable(s: &App) -> bool {
    shown(s) || reffile::shown(s)
}

/// The find shortcut in the library: the search field.
pub fn focus_search(s: &mut App, tx: &mut Tx) {
    if reffile::shown(s) {
        return reffile::focus_search(s, tx);
    }
    tx.focus(SEARCH, true);
    tx.select_all_text(SEARCH);
}

/// The rows "recognising…" the table shows: none while the project shown is the one before a
/// switch, kept in view for a moment (`State::stale`), as they're the next one's.
pub fn pending(s: &App) -> &[std::sync::Arc<ingest::Row>] {
    if s.library.stale() { &[] } else { &s.library.ingest.rows }
}

/// The item a table row shows: the rows "recognising…" come first.
pub fn item_at(s: &App, i: usize) -> Option<usize> {
    s.library.visible.get(i.checked_sub(pending(s).len())?).copied()
}

/// The key of row `i`.
pub fn row_id(s: &App, i: usize) -> Cow<'_, str> {
    let st = &s.library;
    if let Some(p) = pending(s).get(i) {
        return Cow::Owned(format!("pending-{}", p.id));
    }
    match (&st.data, item_at(s, i)) {
        (Some(d), Some(r)) => Cow::Borrowed(d.ids[r].as_str()),
        _ => Cow::Owned(format!("missing-{i}")),
    }
}

/// Move the selection `by` rows from the search field.
pub fn step(s: &mut App, by: isize, tx: &mut Tx) {
    let st = &mut s.library;
    let Some(d) = &st.data else { return };
    let at = st.table.cursor().and_then(|id| d.by_id.get(id)).and_then(|i| st.visible.iter().position(|v| v == i));
    let Some(next) = super::beside(at, by, st.visible.len()) else { return };
    super::go_to(&mut st.table, d.ids[st.visible[next]].clone(), tx);
    selected(s);
}
