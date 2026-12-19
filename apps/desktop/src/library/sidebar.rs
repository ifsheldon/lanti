//! The library's sidebar (design.md 7.1): the project switcher, All items, the collections as a
//! tree, then the tags with their counts. On the window's colour, as wide as dragged (240 to start), rows 28 high.

use super::{Pick, State};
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
        Some(d) => d.lib.project.display_name(),
        None => st.current.as_ref().map(|p| super::project_name(&reader_library::registry::KnownProject { name: st.projects.iter().find(|k| &k.path == p).and_then(|k| k.name.clone()), path: p.clone() })).unwrap_or_default(),
    };
    let r = row()
        .key("library-projects")
        .role("button")
        .label(t::library_switch_project())
        .description(name.clone())
        .focusable(true)
        .w_full()
        .h(28.0)
        .px(8.0)
        .gap(6.0)
        .center_y()
        .radius(k.radius.md)
        .child(icon(&ic::ARCHIVE, 16.0).color(c.icon_muted).a11y_hidden())
        .child(text(name).font(k.ty.ui_medium).color(c.text_strong).truncate().grow(1.0).shrink().min_w(0.0).a11y_hidden())
        .child(icon(&ic::SELECTOR, 16.0).color(c.icon_muted).a11y_hidden())
        .on_press(super::project_menu);
    k.interactive(r)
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
            let f = &mut s.library.folded;
            if !f.remove(&path) {
                f.insert(path.clone());
            }
        })
}

pub fn sidebar(s: &App, k: &Kit) -> El {
    let st = &s.library;
    let mut side = Sidebar::new().label(t::library_tab()).header(switcher(st, k)).header_padding(8.0, 8.0);
    if let Some(d) = &st.data {
        let count = |n: usize| n.to_string();
        // Items Delete took out of view, still on disk until their Undo's time is up: not counted.
        let hidden: Vec<&reader_library::Item> = if st.trash.is_empty() { Vec::new() } else { d.lib.items.iter().filter(|i| st.trash.hides(&i.dir)).collect() };
        let under = |path: &str| {
            let below = format!("{path}/");
            hidden.iter().filter(|i| {
                let c = i.collection_path();
                c == path || c.starts_with(&below)
            }).count()
        };
        side = side.child(
            SidebarRow::new(t::library_all_items())
                .icon(&ic::FILE_TREE)
                .detail(count(d.rows.len() - hidden.len()))
                .selected(st.pick == Pick::All)
                .on_select(|s: &mut App, _tx: &mut Tx| super::pick(s, Pick::All))
                .build(k)
                .key("lib-all"),
        );
        if !d.tree.is_empty() {
            side = side.child(el().h(8.0)).child(SidebarHeader::new(t::library_collections()).build(k).key("lib-coll-head"));
            // Rows under a folded collection stay out.
            let mut hide_below: Option<usize> = None;
            for n in &d.tree {
                if let Some(depth) = hide_below {
                    if n.depth > depth {
                        continue;
                    }
                    hide_below = None;
                }
                let open = !st.folded.contains(&n.path);
                if !open {
                    hide_below = Some(n.depth);
                }
                let path = n.path.clone();
                let key = format!("lib-c-{}", n.path);
                let picked = st.pick == Pick::Collection(n.path.clone());
                // Files dragged over a collection go into it: it shows picked while they're over.
                let target = st.drop_at.as_deref() == Some(key.as_str());
                let (into, over) = (n.path.clone(), key.clone());
                side = side.child(
                    SidebarRow::new(n.name.clone())
                        .avatar(disclosure(&n.path, open, n.has_children, k))
                        .depth(n.depth.min(u8::MAX as usize) as u8)
                        .detail(count(n.count.saturating_sub(under(&n.path))))
                        .selected(picked || target)
                        .on_select(move |s: &mut App, _tx: &mut Tx| super::pick(s, Pick::Collection(path.clone())))
                        .build(k)
                        .key(key)
                        .on_drop_files(move |s: &mut App, files: &[std::path::PathBuf], _tx: &mut Tx| {
                            s.drop_hover = false;
                            s.library.drop_at = None;
                            super::ingest::drop_files(s, files, Some(into.clone()));
                        })
                        .on_drop_hover(move |s: &mut App, on: bool, tx: &mut Tx| {
                            tx.instant();
                            if on {
                                s.library.drop_at = Some(over.clone());
                            } else if s.library.drop_at.as_deref() == Some(over.as_str()) {
                                s.library.drop_at = None;
                            }
                        }),
                );
            }
        }
        if !d.tags.is_empty() {
            side = side.child(el().h(8.0)).child(SidebarHeader::new(t::library_tags()).build(k).key("lib-tag-head"));
            for (tag, n) in &d.tags {
                let tg = tag.clone();
                side = side.child(
                    SidebarRow::new(tag.clone())
                        .detail(count(n.saturating_sub(hidden.iter().filter(|i| i.tags.contains(tag)).count())))
                        .selected(st.pick == Pick::Tag(tag.clone()))
                        .on_select(move |s: &mut App, _tx: &mut Tx| super::pick(s, Pick::Tag(tg.clone())))
                        .build(k)
                        .key(format!("lib-t-{tag}")),
                );
            }
        }
    }
    col().key("library-sidebar").role("navigation").label(t::library_tab()).w(st.panes.side).h_full().min_h(0.0).child(side.build(k))
}
