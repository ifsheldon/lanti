//! Once a frame: what the back end has for this window, taken in and said.

use super::state::{KEEP_SHOWN, Load, Pick, Picked};
use super::*;
use crate::app::App;
use lanti_library::whereabouts;
use rune::Tx;
use std::path::PathBuf;
use std::rc::Rc;

/// A scan is under way (for `--settle`, which waits for the table to fill).
pub fn loading(s: &App) -> bool {
    s.library.current.as_ref().is_some_and(|root| s.library.back.scanning(root)) || s.library.back.moves.borrow().busy() || reffile::loading(s)
}

/// Once a frame: what the back end finished, taken in and said here, and Undo's time.
pub fn poll(s: &mut App, tx: &mut Tx) -> bool {
    let picked = s.library.let_go();
    if let Some(due) = s.library.back.pump() {
        tx.wake_after(due);
    }
    let drawn = s.library.back.drawn();
    let mut changed = std::mem::replace(&mut s.library.drawn, drawn) != drawn;
    s.library.take_projects();
    let landed = take_in(s, picked);
    changed |= landed;
    s.library.hidden_changed();
    s.library.take_rows();
    if landed {
        ingest::reveal_waiting(s, tx);
    }
    changed |= heard(s, tx);
    fields::settle_edits(s);
    changed |= ingest::leave(s, tx);
    changed |= stale(s, tx);
    changed |= remember::poll(s, tx);
    changed |= shelf::poll(s, tx);
    changed |= clip::poll(s, tx);
    changed |= export::poll(s);
    changed |= exchange::poll(s);
    changed |= reffile::poll(s, tx);
    changed |= tour::poll(s);
    changed |= tools::poll(s);
    changed |= default_files::news();
    changed |= super::import::news();
    changed |= notice::poll(s, tx);
    detail::poll(s);
    #[cfg(not(target_arch = "wasm32"))]
    {
        connector::follow(s);
        changed |= connector::show(s, tx);
    }
    changed
}

/// Items' folders are elsewhere now: what shows them, and what is typed in them, goes on there.
fn went(s: &mut App, n: back::News) {
    match n {
        back::News::Renamed(from, to, moves) => {
            s.library.moved(&from, &to);
            s.library.follow_row(&from, &to);
            annotations::moved(s, &from, &to, &moves);
        }
        back::News::Moved(moves) => {
            for (from, to) in &moves {
                s.library.moved(from, to);
            }
            annotations::follow(s, &moves);
        }
        _ => {}
    }
}

/// Before what is typed is written on the way out: folders that moved since this window's last
/// frame, as on its next, which may not come.
pub(crate) fn catch_up(s: &mut App) {
    for n in s.library.back.went(s.library.me) {
        went(s, n);
    }
}

/// What the back end has for this window, said or done.
fn heard(s: &mut App, tx: &mut Tx) -> bool {
    use back::News;
    let news = s.library.back.news(s.library.me);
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
            News::Keyed(k, r) => fields::keyed(s, &k, r, tx),
            News::Named(n, r) => collections::named(s, &n, r, tx),
            n @ (News::Renamed(..) | News::Moved(_)) => went(s, n),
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
    let Some(at) = st.asked.filter(|_| matches!(st.load, Load::Loading(_))) else { return false };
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
    true
}

/// The shown project's items as they are now, when they aren't the ones shown: read for the first
/// time, read again, changed here or in another window. What's selected and the scroll stay: rows
/// are keyed by their folder. `picked`: what [`State::let_go`] gave.
fn take_in(s: &mut App, picked: Option<Rc<Picked>>) -> bool {
    let st = &mut s.library;
    let Some((data, load, rev)) = st.current.as_ref().and_then(|root| st.back.shown(root)) else { return false };
    let first = matches!(st.load, Load::Loading(_));
    if rev == st.data_rev && !first {
        st.data = data;
        return false;
    }
    (st.data, st.load, st.data_rev) = (data, load, rev);
    if let Some(d) = st.data.clone() {
        if let Some(old) = picked.filter(|p| !first && !d.by_id.contains_key(&p.id))
            && let Some(at) = old.hashes.iter().find_map(|(h, before)| whereabouts::went(&d.lib, h, before)).map(|p| d.lib.project.root.join(p))
            && let Some(i) = d.lib.items.iter().position(|it| at.starts_with(&it.dir))
        {
            st.moved(&old.dir, &d.lib.items[i].dir);
            st.table.select(d.ids[i].clone());
        }
        if let Pick::Tag(t) = &st.pick
            && !d.tags.iter().any(|(x, _)| x == t)
        {
            st.pick = Pick::All;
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
    let picked = s.library.let_go();
    s.library.back.reload(&root, dirs);
    take_in(s, picked);
}
