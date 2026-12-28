//! Once a frame: what the back end has for this window, taken in and said.

use super::annotations::exchange;
#[cfg(not(target_arch = "wasm32"))]
use super::backend::connector;
use super::*;
use super::backend::{moved, remember, undo};
use super::details::editing;
use super::first_run::tour;
use super::ingest::{folder, zotero};
use super::settings::{cli_and_skill, default_files};
use super::sidebar::{collections, projects};
use super::table::{relating, tagging};
use super::state::{KEEP_SHOWN, Load, Pick};
use crate::app::App;
use rune::Tx;
use std::path::PathBuf;

/// A scan is under way (for `--settle`, which waits for the table to fill).
pub fn loading(s: &App) -> bool {
    s.library.current.as_ref().is_some_and(|root| s.library.backend.scanning(root)) || s.library.contents.busy() || details::child::busy(s) || s.library.backend.moves.borrow().busy() || reffile::loading(s) || citing::loading(s)
}

/// Once a frame: what the back end finished, taken in and said here, and Undo's time.
pub fn poll(s: &mut App, tx: &mut Tx) -> bool {
    s.library.let_go();
    if let Some(due) = s.library.backend.pump() {
        tx.wake_after(due);
    }
    let drawn = s.library.backend.drawn();
    let mut changed = std::mem::replace(&mut s.library.drawn, drawn) != drawn;
    s.library.take_projects();
    let landed = take_in(s);
    changed |= landed;
    s.library.hidden_changed();
    s.library.take_rows();
    if landed {
        ingest::reveal_waiting(s, tx);
    }
    changed |= heard(s, tx);
    editing::settle_edits(s);
    changed |= ingest::leave(s, tx);
    changed |= stale(s, tx);
    changed |= contents::poll(s);
    changed |= parts::poll(s, tx);
    changed |= remember::poll(s, tx);
    changed |= shelf::poll(s, tx);
    changed |= clip::poll(s, tx);
    changed |= projects::poll(s);
    changed |= first_run::poll(s, tx);
    changed |= export::poll(s);
    changed |= exchange::poll(s);
    changed |= folder::poll(s, tx);
    changed |= reffile::poll(s, tx);
    changed |= tour::poll(s);
    changed |= cli_and_skill::poll(s);
    changed |= default_files::news();
    changed |= zotero::news();
    changed |= notice::poll(s, tx);
    changed |= tagging::poll(s);
    changed |= relating::poll(s);
    changed |= merging::poll(s, tx);
    changed |= citing::poll(s, tx);
    undo::poll(s, tx);
    changed |= details::child::poll(s);
    related::poll(s);
    #[cfg(not(target_arch = "wasm32"))]
    {
        connector::follow(s);
        changed |= connector::show(s, tx);
    }
    #[cfg(target_arch = "wasm32")]
    {
        changed |= super::first_run::sample::follow(s);
        changed |= super::first_run::sample::follow_card();
    }
    changed
}

/// Before what is typed is written on the way out: what is elsewhere since this window's last
/// frame, as on its next, which may not come. And before its rows are others: what goes by those
/// it has.
pub fn catch_up(s: &mut App) {
    for w in s.library.backend.elsewhere(s.library.me) {
        moved::take(s, &w);
    }
}

/// What the back end has for this window, said or done.
fn heard(s: &mut App, tx: &mut Tx) -> bool {
    use backend::News;
    let news = s.library.backend.news(s.library.me);
    if news.is_empty() {
        return false;
    }
    for n in news {
        match n {
            News::Failed(f) => s.library.failed = Some(f),
            News::Notice(words, action) => notice::show(s, words, action),
            News::Added(d) => ingest::landed(s, *d, tx),
            News::Left(l) => ingest::left_out(s, *l),
            News::Again(job) => ingest::after_trash(s, *job),
            News::Keyed(k, r) => editing::keyed(s, &k, r, tx),
            News::Named(n, r) => collections::named(s, &n, r, tx),
            News::Merged(of, r) => merging::landed(s, &of, r, tx),
            News::Moved(w) => moved::take(s, &w),
            News::Trashed(dirs) => {
                s.library.edits.trashed(&dirs);
                annotations::trashed(s, &dirs);
            }
        }
    }
    ingest::settle(s, tx);
    true
}

/// The project shown before a switch, past [`KEEP_SHOWN`] with the next not in yet, goes: the
/// table shows progress instead.
fn stale(s: &mut App, tx: &mut Tx) -> bool {
    let st = &mut s.library;
    let Some(at) = st.asked.filter(|_| matches!(st.load, Load::Loading)) else { return false };
    let since = at.elapsed();
    if since < KEEP_SHOWN {
        tx.wake_after(KEEP_SHOWN.saturating_sub(since));
        return false;
    }
    if st.data.is_none() {
        return false;
    }
    st.data = None;
    st.data_rev = 0;
    st.visible.clear();
    st.shown_at.clear();
    st.tree.clear();
    true
}

/// The shown project's items as they are now, when they aren't the ones shown: read for the first
/// time, read again, changed here or in another window. What's selected and the scroll stay: rows
/// are keyed by their folder.
fn take_in(s: &mut App) -> bool {
    catch_up(s);
    let st = &mut s.library;
    let Some((data, load, rev)) = st.current.as_ref().and_then(|root| st.backend.shown(root)) else { return false };
    let first = matches!(st.load, Load::Loading);
    if rev == st.data_rev && !first {
        st.data = data;
        return false;
    }
    (st.data, st.load, st.data_rev) = (data, load, rev);
    if let Some(d) = st.data.clone() {
        if !first {
            st.follow_row();
        }
        if let Pick::Tag(t) = &st.pick
            && !d.tags.iter().any(|(x, _)| x == t)
        {
            st.pick = Pick::All;
        }
        // A folder that moved shows only once all of the project is read again.
        if !st.current.as_ref().is_some_and(|root| st.backend.scanning(root)) {
            st.edits.caught_up();
            st.tree.prune(&d.lib.project.root, |dir| d.at(dir).is_some());
            // One that is gone, from outside or in another window: up to what it was in, as a
            // Delete here goes.
            while let Some(c) = st.pick.collection().filter(|c| !d.tree.iter().any(|n| n.path == *c)) {
                st.pick = collections::parent(c).map_or(Pick::All, |up| Pick::Collection(up.to_string()));
            }
        }
    }
    st.shelf.stale = true;
    st.resort();
    true
}

/// Read again the items of the shown project whose folders an edit here changed, in every window
/// that shows them.
pub fn reload_items(s: &mut App, dirs: &[PathBuf]) {
    let Some(root) = s.library.data.as_ref().map(|d| d.lib.project.root.clone()) else { return };
    s.library.let_go();
    s.library.backend.reload(&root, dirs);
    take_in(s);
}
