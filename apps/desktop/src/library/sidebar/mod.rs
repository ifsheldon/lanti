//! The library's sidebar (visual.md 7.1): the project switcher, then All items with the collections
//! as a tree, and at its foot the tags with their counts. The two are lists of their own, each with
//! its scroll bar, so that hundreds of tags leave the collections where they are. On the window's
//! colour, as wide as dragged (240 to start), rows 28 high.
//!
//! While files are dragged over the library (`drop_layer`), every collection shows unfolded so
//! each can take the drop, and the other projects take the tags' place. The folds are drawn
//! over, not changed: the tree is as it was when the drag ends.

pub mod collections;
pub mod projects;
pub mod tags;

use super::table::row_drag;
use super::{Data, Pick, State, drop_layer, ingest, prefs};
use crate::app::App;
use reader_i18n::t;
use rune::{El, ScrollFade, ScrollSpec, Tx, col, el, icon, row, text};
use rune_kit::shell::{ROW_HEIGHT, SidebarHeader, SidebarRow};
use rune_kit::{ControlSize, IconButton, IconButtonVariant, Kit, ScrollBar};
use rune_theme_opencode::icons as ic;

/// The sidebar's key.
pub(super) const KEY: &str = "library-sidebar";
/// The key of the list with All items and the collections.
pub(super) const PLACES: &str = "library-places";
/// Points between the sidebar's sides and its rows.
const INSET: f32 = 8.0;
/// Of those, what the scroll bars leave to the sidebar's own edge, which the pointer drags
/// (`kit::handle`).
const EDGE: f32 = 4.0;

/// The key of the row of the collection `path`.
pub(super) fn row_key(path: &str) -> String {
    format!("lib-c-{path}")
}

pub fn sidebar(s: &App, k: &Kit) -> El {
    let st = &s.library;
    let side = col().key(KEY).role("navigation").label(t::library_tab()).w(st.panes.side).h_full().min_h(0.0);
    // On the site's trial, clear of the card that lies over this corner.
    #[cfg(target_arch = "wasm32")]
    let side = side.pb(super::first_run::sample::card());
    let side = side.child(col().key("library-side-head").w_full().padding(INSET).child(switcher(st, k)));
    let Some(d) = &st.data else { return side };
    let files = drop_layer::drag(s).is_some();
    let foot = if files { other_projects(st, k) } else { tags::part(st, d, k) };
    side.child(places(s, d, files, k)).children(foot)
}

/// A list of the sidebar's, `fill` its rows: it scrolls by itself, is one Tab stop, and the arrows
/// move the selection, as in the kit's own (`shell::Sidebar`, which has no scroll bar).
fn list(key: &'static str, label: &str, fill: impl FnOnce(El) -> El, k: &Kit) -> El {
    let rows = fill(col().key("sidebar-list").role("list").label(label).focus_group().focus_follows().w_full().pl(INSET).pr(INSET - EDGE));
    let fade = ScrollFade::strength(k.text_size(ROW_HEIGHT)).below_sticky().with_end(ScrollFade::strength(16.0));
    let list = col().key(key).w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::default()).scroll_fade(fade).child(rows);
    row().w_full().grow(1.0).min_h(0.0).pr(EDGE).child(list.scroll_bar(k))
}

/// The part at the sidebar's foot, under a line: a heading, and `rows` rows in a list. As high as
/// they need, up to `most`; it gives way to the collections where the window is low.
fn foot(key: &'static str, head: El, rows: usize, list: Option<El>, most: f32, k: &Kit) -> El {
    let h = foot_height(rows, k).min(most);
    col().key(key).w_full().h(h).min_h(h.min(prefs::TAGS.1)).shrink().pt(FOOT_PAD).border_sides([1.0, 0.0, 0.0, 0.0], k.c.border_weak).child(head.mx(INSET)).children(list)
}

/// Between the line and the heading.
const FOOT_PAD: f32 = 4.0;

/// How high the foot is with all of `rows` rows in view.
#[expect(clippy::cast_precision_loss, reason = "a height that is cut far below where the count is inexact")]
fn foot_height(rows: usize, k: &Kit) -> f32 {
    FOOT_PAD + (rows + 1) as f32 * k.text_size(ROW_HEIGHT)
}

/// The switcher: the current project's name and a chevron, its menu under it.
fn switcher(st: &State, k: &Kit) -> El {
    let c = &k.c;
    // The marker's name once the project is read; till then the registry's, else the folder's.
    let name = match &st.data {
        // The browser's one has no name of its own; the words may come in after it's made.
        Some(_) if !super::ON_DISK => t::library_tab().to_string(),
        Some(d) => d.lib.project.display_name(),
        None => st.current.as_ref().map_or_default(|p| super::project_name(&lanti_library::registry::KnownProject { name: st.projects.iter().find(|k| &k.path == p).and_then(|k| k.name.clone()), path: p.clone() })),
    };
    let r = row()
        .key("library-projects")
        .w_full()
        .h(28.0)
        .px(8.0)
        .gap(6.0)
        .center_y()
        .radius(k.radius.md)
        .child(icon(&ic::ARCHIVE, 16.0).color(c.icon_muted).a11y_hidden())
        .child(text(name.clone()).font(k.ty.ui_medium).color(c.text_strong).truncate().grow(1.0).shrink().min_w(0.0).a11y_hidden());
    // In the browser there's one, and nothing to switch to or add.
    if !super::ON_DISK {
        return r.label(name);
    }
    let r = r.child(icon(&ic::SELECTOR, 16.0).color(c.icon_muted).a11y_hidden());
    k.interactive(r.role("button").label(t::library_switch_project()).description(name).focusable(true).on_press(super::project_menu))
}

/// The collection row's chevron: folds what's under it.
fn disclosure(path: &str, open: bool, has_children: bool, k: &Kit) -> El {
    if !has_children {
        return el().size(16.0, 16.0);
    }
    let path = path.to_string();
    row()
        .key("disclosure")
        .size(16.0, 16.0)
        .center()
        .role("button")
        .label(if open { t::collapse() } else { t::expand() })
        .expanded(open)
        .focusable(false)
        .child(icon(if open { &ic::CHEVRON_DOWN } else { &ic::CHEVRON_RIGHT }, 16.0).color(k.c.icon_muted).mirror_in_rtl())
        .on_press(move |s: &mut App, _tx: &mut Tx| {
            if let Some(root) = s.library.current.clone() {
                let f = s.library.folded.entry(root).or_default();
                if !f.remove(&path) {
                    f.insert(path.clone());
                }
            }
        })
}

/// A row files can be dropped on: `drop` takes them; while they're over it, it shows picked
/// (`State::drop_at` is `key`).
fn drop_target(r: El, key: String, drop: impl Fn(&mut App, &[std::path::PathBuf]) + 'static) -> El {
    r.on_drop_files(move |s: &mut App, files: &[std::path::PathBuf], _tx: &mut Tx| {
        s.drop_hover = false;
        s.library.drop_at = None;
        drop(s, files);
    })
    .on_drop_hover(move |s: &mut App, on: bool, tx: &mut Tx| {
        tx.instant();
        if on {
            s.library.drop_at = Some(key.clone());
        } else if s.library.drop_at.as_deref() == Some(key.as_str()) {
            s.library.drop_at = None;
        }
    })
}

/// During a drag, in the tags' place: the other projects the switcher lists, in its order and
/// with its names, the open one left out; files dropped on one go into its top level
/// (`ingest::drop_on_project`). None when there's no other. Only for the drag: they take no
/// focus, and the switcher is how to go to one otherwise.
fn other_projects(st: &State, k: &Kit) -> Option<El> {
    let others: Vec<_> = st.projects.iter().filter(|p| st.current.as_ref() != Some(&p.path)).collect();
    if others.is_empty() {
        return None;
    }
    let rows = others.iter().map(|p| {
        let key = format!("lib-p-{}", p.path.display());
        let mut r = SidebarRow::new(super::project_name(p)).icon(&ic::ARCHIVE).selected(st.drop_at.as_deref() == Some(key.as_str()));
        if st.global.as_ref() == Some(&p.path) {
            r = r.detail(t::library_global_project().to_string());
        }
        let path = p.path.clone();
        drop_target(r.build(k).key(key.clone()).focusable(false), key, move |s, files| ingest::drop_on_project(s, files, path.clone()))
    });
    let words = t::library_drop_other_projects();
    let list = list("library-other-projects", words, |l| l.children(rows), k);
    let head = SidebarHeader::new(words).build(k).key("lib-proj-head");
    Some(foot("library-side-projects", head, others.len(), Some(list), st.panes.tags.max(prefs::TAGS.0), k))
}

/// The collections' heading, which stays in view as they scroll: with a button that adds one at the
/// top level, and the same menu as All items.
fn collections_head(k: &Kit) -> El {
    let head = SidebarHeader::new(t::library_collections());
    let head = if super::ON_DISK {
        let add = IconButton::new(&ic::PLUS_SMALL).variant(IconButtonVariant::GhostMuted).control_size(ControlSize::Small).help(t::library_new_collection()).on_press(collections::new_at_top).build(k);
        // Not among what the arrows go through in the list: File ▸ New collection is the keyboard's.
        head.action(add.key("library-add-collection").focusable(false).preserve_focus_on_press(true))
    } else {
        head
    };
    head.build(k).key("lib-coll-head").sticky_top(0.0).on_secondary_press(|s: &mut App, p: rune::PointerPress, _tx: &mut Tx| collections::top_menu(s, p.into()))
}

/// All items and the collections, in the room the foot leaves. `files`: files are being dragged.
fn places(s: &App, d: &Data, files: bool, k: &Kit) -> El {
    let st = &s.library;
    let count = |n: usize| n.to_string();
    // Items Delete took out of view, still on disk until their Undo's time is up: not counted
    // (counted once per change, `trash::Counts`).
    let hidden = &st.out;
    let trash = st.backend.trash.borrow();
    // Files or the table's rows: every collection shows, to be dropped on.
    let dragging = files || row_drag::on(s);
    // Files dropped on All items go to the project's top level.
    let all = SidebarRow::new(t::library_all_items())
        .icon(&ic::FILE_TREE)
        .detail(count(d.rows.len().saturating_sub(hidden.total)))
        .selected(st.pick == Pick::All || st.drop_at.as_deref() == Some(row_drag::ALL) || row_drag::is_over(s, row_drag::ALL))
        .on_select(|s: &mut App, tx: &mut Tx| super::pick(s, Pick::All, tx))
        .build(k)
        .key(row_drag::ALL)
        .on_secondary_press(|s: &mut App, p: rune::PointerPress, _tx: &mut Tx| collections::top_menu(s, p.into()));
    let all = row_drag::target(all, row_drag::Target { collection: lanti_library::Collection::default(), key: row_drag::ALL.to_string() });
    let mut rows = vec![drop_target(all, row_drag::ALL.to_string(), |s, files| ingest::drop_files(s, files, Some(lanti_library::Collection::default())))];
    let naming = st.collections.naming.as_ref();
    // In the browser, where none can be added, only over those there are.
    if super::ON_DISK || !d.tree.is_empty() {
        rows.push(el().h(8.0));
        rows.push(collections_head(k));
    }
    // A new collection at the top level: its field first.
    if naming.is_some_and(|n| n.old.is_none() && n.parent.is_empty()) {
        rows.extend(collections::naming_row(st, 0, k));
    }
    // Rows under a folded collection stay out.
    let mut hide_below: Option<usize> = None;
    let folded = st.folded.get(&d.lib.project.root);
    for n in &d.tree {
        // Deleted, its Undo still possible: out of view with what's under it.
        if trash.hides_collection(&d.lib.project.root, &n.path) {
            continue;
        }
        if let Some(depth) = hide_below {
            if n.depth > depth {
                continue;
            }
            hide_below = None;
        }
        let open = dragging || folded.is_none_or(|f| !f.contains(&n.path));
        if !open {
            hide_below = Some(n.depth);
        }
        let path = n.path.clone();
        let key = row_key(&n.path);
        let picked = matches!(&st.pick, Pick::Collection(c) if *c == n.path);
        // Files dragged over a collection go into it: it shows picked while they're over.
        let target = st.drop_at.as_deref() == Some(key.as_str()) || row_drag::is_over(s, &key);
        let into = collections::parts(&n.path);
        // Being renamed: the field in its place.
        if naming.is_some_and(|m| m.old.as_deref() == Some(n.path.as_str())) {
            rows.extend(collections::naming_row(st, n.depth, k));
            continue;
        }
        let r = SidebarRow::new(n.name.clone())
            .avatar(disclosure(&n.path, open, n.has_children, k))
            .depth(u8::try_from(n.depth).unwrap_or(u8::MAX))
            .detail(count(n.count.saturating_sub(hidden.under(&n.path))))
            .selected(picked || target)
            .on_select(move |s: &mut App, tx: &mut Tx| super::pick(s, Pick::Collection(path.clone()), tx))
            .build(k)
            .key(key.clone());
        let r = collections::row_events(r, &n.path);
        let r = row_drag::target(r, row_drag::Target { collection: into.clone(), key: key.clone() });
        rows.push(drop_target(r, key, move |s, files| ingest::drop_files(s, files, Some(into.clone()))));
        // A new collection inside this one: its field right under it.
        if naming.is_some_and(|m| m.old.is_none() && m.parent == n.path) {
            rows.extend(collections::naming_row(st, n.depth + 1, k));
        }
    }
    let least = 5.0 * k.text_size(ROW_HEIGHT);
    list(PLACES, t::library_tab(), |l| l.pb(INSET).children(rows), k).min_h(least)
}
