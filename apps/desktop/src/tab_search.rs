//! Search tabs (the 🔍 at the tab bar's end, ⇧⌘A): the open documents of every window in the command
//! palette's place (`palette.rs`, which draws them and hears its keys). A tab is found by its name
//! and its file's, and a paper by what the library's own search finds it by: its authors, its key.

use crate::app::App;
use crate::palette;
use crate::windows::{self, Id};
use lanti_library::search;
use reader_i18n::t;
use rune::{El, Tx, icon, row, text};
use rune_kit::{ControlSize, IconButton, IconButtonVariant, Kit};
use rune_theme_opencode::icons as ic;
use std::path::PathBuf;

/// An open document's tab.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub window: Id,
    pub id: u64,
    pub name: String,
    pub file: String,
    /// The paper it is the PDF of: its item's folder.
    pub paper: Option<PathBuf>,
}

/// The command and the button: opens it, or closes it.
pub fn open(s: &mut App, tx: &mut Tx) {
    if s.palette.open && s.palette.tabs {
        return palette::close(s);
    }
    palette::show(s, true, tx);
}

/// This window's documents, in the strip's order.
pub fn mine(s: &App) -> impl Iterator<Item = Found> {
    s.tabs.iter().filter(|t| !t.start).map(|t| Found { window: s.id, id: t.id, name: t.name().to_string(), file: t.title.clone(), paper: t.name.paper().map(PathBuf::from) })
}

/// The tabs `query` finds, best first; all of them with none, this window's first.
pub fn listed(s: &App, query: &str) -> Vec<Found> {
    let all = mine(s).chain(s.shared.exchange.tabs_elsewhere(s));
    if query.is_empty() {
        return all.collect();
    }
    let (q, words) = (query.to_lowercase(), search::query_words(query));
    let best = |f: &Found| {
        let name = palette::score(&q, &f.name.to_lowercase());
        let file = palette::score(&q, &f.file.to_lowercase()).map(|n| n - 150);
        // Under every tab that says it: a paper whose author or key it is.
        let paper = || f.paper.as_ref().is_some_and(|dir| s.shared.library.paper(dir, |_, row| search::hay_matches(&row.hay, &words)) == Some(true)).then_some(i32::MIN);
        name.max(file).or_else(paper)
    };
    let mut hits: Vec<(i32, Found)> = all.filter_map(|f| Some((best(&f)?, f))).collect();
    hits.sort_by_key(|h| std::cmp::Reverse(h.0));
    hits.into_iter().map(|h| h.1).collect()
}

/// Shows the tab, in its own window.
pub fn go(s: &mut App, found: &Found) {
    palette::close(s);
    let id = found.id;
    if found.window == s.id {
        show(s, id);
    } else if let Some(h) = windows::handle(found.window) {
        h.update(move |s: &mut App, _: &mut Tx| show(s, id));
        h.open();
    }
}

fn show(s: &mut App, id: u64) {
    if let Some(i) = s.tabs.iter().position(|t| t.id == id) {
        crate::settings::close(s);
        s.activate(i);
    }
}

/// A row of the list, without its fill and press (`palette::layer`).
pub fn line(s: &App, k: &Kit, f: &Found) -> El {
    let small = |words: &str| text(words.to_string()).font(k.ty.small).color(k.c.text_faint);
    row()
        .label(f.name.clone())
        .child(icon(&ic::FILE_DOCUMENT, 16.0).color(k.c.icon_base))
        .child(text(f.name.clone()).font(k.ty.ui).color(k.c.text_base).truncate().grow(1.0).shrink().min_w(0.0))
        .children((f.file != f.name).then(|| small(&f.file).truncate_middle().max_w(180.0)))
        .children((f.window != s.id).then(|| small(t::tab_elsewhere())))
}

pub fn button(k: &Kit) -> El {
    IconButton::new(&ic::MAGNIFYING_GLASS)
        .variant(IconButtonVariant::GhostMuted)
        .control_size(ControlSize::Large)
        .help(t::search_tabs())
        .shortcut(crate::keymap::label("search-tabs"))
        .on_press(open)
        .build(k)
        .key("search-tabs")
        .preserve_focus_on_press(true)
}
