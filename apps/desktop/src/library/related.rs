//! Items that are related (spec 3.3), in the details pane and for those selected: which are, going to
//! one, and making them so or not (`moves`, with Undo). `table::relating` is the list to add from.

use super::backend::moves::{self, Between, Relate, Todo};
use super::table::relating;
use super::{notice, targets};
use crate::app::App;
use crate::own_menu::Item as MenuItem;
use lanti_library::Item;
use lanti_library::listing::Listing;
use lanti_library::related::{Among, MOST};
use reader_i18n::t;
use rune::{El, Tx, col, icon, row, text};
use rune_kit::{ControlSize, IconButton, IconButtonVariant, Kit};
use rune_theme_opencode::icons as ic;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

// ---- Those selected ----

/// Which of the rows that relate items make sense: any two can be related that aren't, and those
/// that are can be parted. Another project's items can't be: their keys mean nothing here.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Offers {
    pub relate: bool,
    pub unrelate: bool,
}

pub fn offers(s: &App, items: &[&Item]) -> Offers {
    let own: Vec<&str> = items.iter().filter(|i| !i.outside).map(|i| i.key.as_str()).collect();
    let Some(d) = s.library.data.as_ref().filter(|_| super::ON_DISK && own.len() > 1) else { return Offers { relate: false, unrelate: false } };
    let among = d.lib.project.config.related.among(&own);
    Offers { relate: among != Among::All, unrelate: among != Among::None }
}

/// The menu's rows of them.
pub fn rows(o: Offers) -> [(bool, MenuItem); 2] {
    [(o.relate, MenuItem::new("relate", t::library_relate()).icon(&ic::OUTLINE_PAIR)), (o.unrelate, MenuItem::new("unrelate", t::library_unrelate()))]
}

/// The items selected related to each other, or no longer (`on`).
pub fn relate(s: &mut App, on: bool) {
    let all = targets(s);
    let outside = all.iter().filter(|i| i.outside).count();
    let keys: Vec<String> = all.iter().filter(|i| !i.outside).map(|i| i.key.clone()).collect();
    if on && keys.len() > MOST {
        return notice::show(s, t::library_relate_most(MOST as u64), None);
    }
    start(s, if on { Between::Joined(keys) } else { Between::Parted(keys) }, outside);
}

/// `keys` related to each other, or no longer (`on`).
pub fn set(s: &App, keys: Vec<String>, on: bool) {
    start(s, if on { Between::Joined(keys) } else { Between::Parted(keys) }, 0);
}

fn start(s: &App, how: Between, outside: usize) {
    if let Some(d) = &s.library.data {
        moves::start(s, Todo::Relate(Relate { root: d.lib.project.root.clone(), how, outside }));
    }
}

// ---- The details pane ----

/// The items related to the one selected, found once per selection and per change to the items: one
/// pass over the project, not one a frame.
#[derive(Default)]
pub struct Found {
    /// The item's folder, and the items' revision they were found at.
    at: Option<(PathBuf, u64)>,
    items: Vec<PathBuf>,
}

/// The keys related in the project that are none of its items' (`related::missing`), at a revision.
#[derive(Default)]
pub struct Missing {
    at: Option<u64>,
    pub keys: Vec<String>,
}

/// Once a frame: found again when the selection or the items changed.
pub fn poll(s: &mut App) {
    let st = &mut s.library;
    let rev = st.data_rev;
    if st.missing.at != Some(rev) {
        st.missing = Missing { at: Some(rev), keys: st.data.as_ref().map_or_default(|d| lanti_library::related::missing(&d.lib)) };
    }
    let Some(item) = st.selected_item() else { return };
    if st.related.at.as_ref().is_some_and(|(dir, at)| *at == rev && *dir == item.dir) {
        return;
    }
    let items = of(st.data.as_deref(), item).into_iter().map(|i| i.dir.clone()).collect();
    st.related = Found { at: Some((item.dir.clone(), rev)), items };
}

/// The project's items related to `item`, by title.
fn of<'a>(d: Option<&'a lanti_library::index::Index>, item: &Item) -> Vec<&'a Item> {
    let Some(d) = d.filter(|_| !item.outside) else { return Vec::new() };
    let keys: HashSet<String> = d.lib.project.config.related.of(&item.key).iter().map(|k| k.to_ascii_lowercase()).collect();
    if keys.is_empty() {
        return Vec::new();
    }
    let mut out: Vec<(&Item, &Listing)> = d.lib.items.iter().zip(&d.rows).filter(|(i, _)| !i.outside && keys.contains(&i.key.to_ascii_lowercase())).collect();
    out.sort_by_cached_key(|(_, r)| r.title.to_lowercase());
    out.into_iter().map(|(i, _)| i).collect()
}

/// Whether the pane has the part at all: another project's item is related to others there.
pub fn has(s: &App, item: &Item) -> bool {
    !item.outside && (super::ON_DISK || !shown(s, item).is_empty())
}

/// The ones to show, by their rows: not those Delete took out of view.
fn shown(s: &App, item: &Item) -> Vec<usize> {
    let (Some(d), f) = (&s.library.data, &s.library.related) else { return Vec::new() };
    let trash = s.library.backend.trash.borrow();
    match &f.at {
        Some((dir, rev)) if *rev == s.library.data_rev && *dir == item.dir => f.items.iter().filter(|dir| !trash.hides(dir)).filter_map(|dir| d.at(dir)).collect(),
        // A frame built before the poll caught up.
        _ => Vec::new(),
    }
}

/// The part's body: each of them, a press away, with its ×, and Add.
pub fn section(s: &App, item: &Item, k: &Kit) -> El {
    let c = &k.c;
    let mut list = col().key("library-related").w_full().gap(2.0);
    let Some(d) = &s.library.data else { return list };
    for (other, r) in shown(s, item).into_iter().filter_map(|i| Some((d.lib.items.get(i)?, d.rows.get(i)?))) {
        let to = other.dir.clone();
        let words = col()
            .grow(1.0)
            .shrink()
            .min_w(0.0)
            .child(text(r.title.clone()).font(k.ty.ui).color(c.text_base).truncate().help_when_truncated(r.title.clone()).a11y_hidden())
            .children(Some(by(r)).filter(|b| !b.is_empty()).map(|b| text(b).font(k.ty.small).color(c.text_muted).truncate().a11y_hidden()));
        let name = row()
            .role("button")
            .focusable(true)
            .grow(1.0)
            .shrink()
            .min_w(0.0)
            .min_h(28.0)
            .px(6.0)
            .ml(-6.0)
            .py(4.0)
            .center_y()
            .radius(k.radius.md)
            .label(r.title.clone())
            .child(words)
            .on_press(move |s: &mut App, tx: &mut Tx| go(s, &to, tx));
        let pair = vec![item.key.clone(), other.key.clone()];
        let part = super::ON_DISK.then(|| {
            IconButton::new(&ic::XMARK_SMALL)
                .variant(IconButtonVariant::GhostMuted)
                .control_size(ControlSize::Small)
                .help(t::library_remove_related(&r.title))
                .on_press(move |s: &mut App| set(s, pair.clone(), false))
                .build(k)
                .key(format!("library-unrelate-{}", other.key))
        });
        list = list.child(row().w_full().gap(4.0).center_y().child(k.interactive(name).key(format!("library-related-{}", other.key))).children(part));
    }
    let add = super::ON_DISK.then(|| {
        row()
            .key(relating::BUTTON)
            .role("button")
            .label(t::library_add_related())
            .focusable(true)
            .h(24.0)
            .px(6.0)
            .ml(-6.0)
            .gap(4.0)
            .center_y()
            // As Add tag, above.
            .radius(4.0)
            .hover(c.hover)
            .child(icon(&ic::PLUS_SMALL, 12.0).color(c.icon_muted))
            .child(text(t::library_add_related()).font(rune::TextStyle::new(12.0, 400.0).lh(16.0)).color(c.text_muted))
            .on_press(relating::open)
    });
    list.children(add.map(|a| row().child(a)))
}

/// When it is from and whose, under its title: the year first, for the names are what is cut.
pub fn by(r: &Listing) -> String {
    [&r.year, &r.authors].into_iter().filter(|w| !w.is_empty()).cloned().collect::<Vec<_>>().join(" · ")
}

fn go(s: &mut App, dir: &Path, tx: &mut Tx) {
    let Some(root) = s.library.data.as_ref().map(|d| d.lib.project.root.clone()) else { return };
    super::go_to(s, &root, dir, tx);
}
