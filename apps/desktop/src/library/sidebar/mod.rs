//! The library's sidebar (visual.md 7.1): the project switcher, All items, the collections as a
//! tree, then the tags with their counts. On the window's colour, as wide as dragged (240 to start), rows 28 high.
//!
//! While files are dragged over the library (`drop_layer`), every collection shows unfolded so
//! each can take the drop, and the other projects take the tags' place. The folds are drawn
//! over, not changed: the tree is as it was when the drag ends.

pub mod collections;
pub mod projects;
pub mod tags;

use super::table::row_drag;
use super::{Pick, State, drop_layer, ingest};
use crate::app::App;
use reader_i18n::t;
use rune::{El, Tx, col, el, icon, row, text};
use rune_kit::shell::{Sidebar, SidebarHeader, SidebarRow};
use rune_kit::Kit;
use rune_theme_opencode::icons as ic;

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
/// focus, and the switcher is how to go to one otherwise. A long list scrolls with the sidebar.
fn other_projects(st: &State, mut side: Sidebar, k: &Kit) -> Sidebar {
    let others: Vec<_> = st.projects.iter().filter(|p| st.current.as_ref() != Some(&p.path)).collect();
    if others.is_empty() {
        return side;
    }
    side = side.child(el().h(8.0)).child(SidebarHeader::new(t::library_drop_other_projects()).build(k).key("lib-proj-head"));
    for p in others {
        let key = format!("lib-p-{}", p.path.display());
        let mut r = SidebarRow::new(super::project_name(p)).icon(&ic::ARCHIVE).selected(st.drop_at.as_deref() == Some(key.as_str()));
        if st.global.as_ref() == Some(&p.path) {
            r = r.detail(t::library_global_project().to_string());
        }
        let path = p.path.clone();
        side = side.child(drop_target(r.build(k).key(key.clone()).focusable(false), key, move |s, files| ingest::drop_on_project(s, files, path.clone())));
    }
    side
}

/// The sidebar's key.
pub(super) const KEY: &str = "library-sidebar";

/// The key of the row of the collection `path`.
pub(super) fn row_key(path: &str) -> String {
    format!("lib-c-{path}")
}

pub fn sidebar(s: &App, k: &Kit) -> El {
    let st = &s.library;
    let mut side = Sidebar::new().label(t::library_tab()).header(switcher(st, k)).header_padding(8.0, 8.0);
    if let Some(d) = &st.data {
        let count = |n: usize| n.to_string();
        // Items Delete took out of view, still on disk until their Undo's time is up: not counted
        // (counted once per change, `trash::Counts`).
        let hidden = &st.out;
        let trash = st.backend.trash.borrow();
        let files = drop_layer::drag(s).is_some();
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
        side = side.child(drop_target(all, row_drag::ALL.to_string(), |s, files| ingest::drop_files(s, files, Some(lanti_library::Collection::default()))));
        let naming = st.collections.naming.as_ref();
        if !d.tree.is_empty() || naming.is_some() {
            let head = SidebarHeader::new(t::library_collections()).build(k).key("lib-coll-head");
            side = side.child(el().h(8.0)).child(head.on_secondary_press(|s: &mut App, p: rune::PointerPress, _tx: &mut Tx| collections::top_menu(s, p.into())));
            // A new collection at the top level: its field first.
            if naming.is_some_and(|n| n.old.is_none() && n.parent.is_empty())
                && let Some(r) = collections::naming_row(st, 0, k)
            {
                side = side.child(r);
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
                    if let Some(r) = collections::naming_row(st, n.depth, k) {
                        side = side.child(r);
                    }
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
                side = side.child(drop_target(r, key, move |s, files| ingest::drop_files(s, files, Some(into.clone()))));
                // A new collection inside this one: its field right under it.
                if naming.is_some_and(|m| m.old.is_none() && m.parent == n.path)
                    && let Some(r) = collections::naming_row(st, n.depth + 1, k)
                {
                    side = side.child(r);
                }
            }
        }
        if files {
            side = other_projects(st, side, k);
        } else if !d.tags.is_empty() {
            side = side.child(el().h(8.0)).child(SidebarHeader::new(t::library_tags()).build(k).key("lib-tag-head"));
            for (tag, n) in &d.tags {
                if let Some(r) = tags::naming_row(st, tag, k) {
                    side = side.child(r);
                    continue;
                }
                let (tg, menu) = (tag.clone(), tag.clone());
                side = side.child(
                    SidebarRow::new(tag.clone())
                        .detail(count(n.saturating_sub(hidden.tagged(tag))))
                        .selected(matches!(&st.pick, Pick::Tag(t) if t == tag))
                        .on_select(move |s: &mut App, tx: &mut Tx| super::pick(s, Pick::Tag(tg.clone()), tx))
                        .build(k)
                        .key(tags::row_key(tag))
                        .on_secondary_press(move |s: &mut App, p: rune::PointerPress, _tx: &mut Tx| tags::menu(s, &menu, p.into())),
                );
            }
        }
    }
    col().key(KEY).role("navigation").label(t::library_tab()).w(st.panes.side).h_full().min_h(0.0).child(side.build(k))
}
