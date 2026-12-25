//! The recent searches of a project: one counts as used when an item is picked from what it found,
//! or when it is left still.

use super::{Cmd, store_mut};
use crate::app::App;
use lanti_library::reading;
use rune::Tx;
use rune::time::Instant;
use std::time::Duration;

/// A search left this long with results counts as used, and goes in the recent ones.
const STILL: Duration = Duration::from_secs(3);

/// The search changed: it counts as used once left still (`poll`), or when an item is picked.
pub fn search_changed(s: &mut App) {
    s.library.reading.search_at = (!s.library.search.text.trim().is_empty()).then(Instant::now);
}

/// The search in the field was used (an item picked or opened from what it found, or it was left
/// still): it goes to the front of the project's recent searches.
pub fn record_search(s: &mut App) {
    let q = s.library.search.text.trim().to_string();
    let Some(root) = s.library.data.as_ref().map(|d| d.lib.project.root.clone()) else { return };
    if q.is_empty() {
        return;
    }
    s.library.reading.search_at = None;
    let mut r = store_mut(s);
    if !r.available() {
        return;
    }
    let list = r.searches.entry(root.clone()).or_default();
    list.retain(|x| *x != q);
    list.insert(0, q.clone());
    list.truncate(reading::RECENT_SEARCHES);
    r.send(Cmd::Search(root, q));
}

/// Once a frame: a search left still with results counts as used.
pub(super) fn poll(s: &mut App, tx: &mut Tx) {
    let Some(at) = s.library.reading.search_at else { return };
    let left = STILL.saturating_sub(at.elapsed());
    if !left.is_zero() {
        return tx.wake_after(left);
    }
    if !s.library.visible.is_empty() {
        record_search(s);
    }
    s.library.reading.search_at = None;
}
