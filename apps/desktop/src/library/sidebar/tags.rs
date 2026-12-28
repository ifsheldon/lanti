//! The tags at the sidebar's foot: their list, and the menu on one: Rename, typed in its row, and
//! Delete, which takes it off its items and leaves them. Both change this project's own items; one
//! linked here from another project is that one's (`lanti_library::tags`), and how many of those there
//! are is said.

use crate::library::{Data, Pick, State, prefs, save_prefs};
use crate::library::backend::moves::{self, How, Retag, Todo};
use crate::library::field_editor::Typed;
use crate::library::sidebar::{collections, foot, foot_height, list};
use crate::app::App;
use crate::own_menu::{At, Item as MenuItem, Rows};
use lanti_library::tags::{self, Change};
use reader_i18n::t;
use rune::{Cursor, Drag, El, GrowthSpec, Phase, TextEdit, Tx, el};
use rune_kit::Kit;
use rune_kit::shell::{ROW_HEIGHT, SidebarHeader, SidebarRow};
use rune_theme_opencode::icons as ic;

/// The key of the tags' part of the sidebar.
const PART: &str = "library-side-tags";
/// The strip over its line that the pointer drags.
const HANDLE_H: f32 = 7.0;

/// A tag's new name being typed.
pub struct Naming {
    pub old: String,
    pub typed: Typed,
}

#[derive(Default)]
pub struct Tags {
    pub naming: Option<Naming>,
    /// What the field edits once it's closed, for a keystroke already on its way.
    scratch: TextEdit,
    /// How high their part was when its line was taken hold of.
    held: f32,
}

/// The key of the row of the tag `tag`.
pub fn row_key(tag: &str) -> String {
    format!("lib-t-{tag}")
}

/// The tags, at the sidebar's foot: a heading that folds them, and a list that scrolls by itself.
/// Only the rows in view are built, for a library can have thousands. None when there are no tags.
pub(super) fn part(st: &State, d: &Data, k: &Kit) -> Option<El> {
    let n = d.tags.len();
    if n == 0 {
        return None;
    }
    let (open, dark) = (st.panes.tags_open, k.dark);
    let head = SidebarHeader::new(t::library_tags()).collapsed(!open).on_toggle(fold).build(k).key("lib-tag-head");
    let rows = open.then(|| {
        let fill = |l: El| {
            l.growth(GrowthSpec::default()).virtual_rows(
                n,
                k.text_size(ROW_HEIGHT),
                |s: &App, i| s.library.data.as_ref().and_then(|d| d.tags.get(i)).map_or_else(|| format!("lib-t-gone-{i}"), |(tag, _)| row_key(tag)).into(),
                move |s: &App, i| s.library.data.as_ref().and_then(|d| d.tags.get(i)).map_or_else(el, |(tag, n)| row(&s.library, tag, *n, crate::chrome::kit(dark))),
            )
        };
        list("library-tag-list", t::library_tags(), fill, k)
    });
    let part = foot(PART, head, if open { n } else { 0 }, rows, st.panes.tags, k);
    Some(part.child(handle(foot_height(n, k), k.text_size(ROW_HEIGHT))))
}

fn row(st: &State, tag: &str, n: usize, k: &Kit) -> El {
    if let Some(r) = naming_row(st, tag, k) {
        return r;
    }
    let (picked, menu_of) = (tag.to_string(), tag.to_string());
    SidebarRow::new(tag)
        .detail(n.saturating_sub(st.out.tagged(tag)).to_string())
        .selected(matches!(&st.pick, Pick::Tag(t) if t == tag))
        .on_select(move |s: &mut App, tx: &mut Tx| crate::library::pick(s, Pick::Tag(picked.clone()), tx))
        .build(k)
        .on_secondary_press(move |s: &mut App, p: rune::PointerPress, _tx: &mut Tx| menu(s, &menu_of, p.into()))
}

fn fold(s: &mut App, tx: &mut Tx) {
    s.library.panes.tags_open = !s.library.panes.tags_open;
    s.library.tags.naming = None;
    tx.instant();
    save_prefs(s);
}

/// The line over the tags, dragged up and down, 1:1: `whole` is their part's height with all of them
/// in view, past which there is nothing to show. Dragged under its lowest it folds, and up from
/// there it opens. `row`: a row's height.
fn handle(whole: f32, row: f32) -> El {
    el().key("library-tags-handle").pin(Some(0.0), Some(-HANDLE_H / 2.0), Some(0.0), None).h(HANDLE_H).cursor(Cursor::ResizeNs).on_drag(move |s: &mut App, d: &mut Drag, tx: &mut Tx| {
        if d.phase == Phase::Down {
            // As drawn: in a low window that's less than it was once dragged to.
            tx.read_layout(PART, |s: &mut App, rect, tx| {
                s.library.tags.held = rect.map_or(0.0, |r| r[3]);
                tx.live_only();
            });
            tx.live_only();
            return;
        }
        let want = s.library.tags.held - d.dy;
        let p = &mut s.library.panes;
        p.tags_open = want > prefs::TAGS.1 - row;
        if p.tags_open {
            // At its whole height it stays free to grow with more tags.
            p.tags = if want < whole { want.max(prefs::TAGS.1) } else { p.tags.max(whole) };
        }
        tx.instant();
        if d.phase == Phase::Up {
            save_prefs(s);
        }
    })
}

/// The menu of the tag `tag`. None where every item that has it is another project's.
pub fn menu(s: &mut App, tag: &str, at: At) {
    let ours = s.library.data.as_ref().is_some_and(|d| !d.lib.tagged(tag).own.is_empty());
    if !ours || !crate::library::can_add(s) || !crate::library::ON_DISK {
        return;
    }
    let rows = Rows::new().item(MenuItem::new("rename", t::library_rename_tag())).group().item(MenuItem::new("delete", t::library_delete_tag()).icon(&ic::TRASH).danger()).done();
    let tag = tag.to_string();
    crate::own_menu::open(s, t::library_tags(), rows, at, move |s, picked, tx| match picked {
        "rename" => {
            s.library.tags.naming = Some(Naming { old: tag.clone(), typed: Typed::selected(tag.clone()) });
            tx.focus_when_shown(collections::FIELD, false);
        }
        "delete" => change(s, &tag, &Change::remove(&tag), |outside| How::RemovedAll { tag: tag.clone(), outside }),
        _ => {}
    });
}

/// `what` on every item of the project's own tagged `tag`.
fn change(s: &App, tag: &str, what: &Change, how: impl FnOnce(usize) -> How) {
    let Some(d) = &s.library.data else { return };
    let tagged = d.lib.tagged(tag);
    moves::start(s, Todo::Tags(Retag { root: d.lib.project.root.clone(), items: tags::planned(&tagged.own, what), how: how(tagged.outside.len()) }));
}

fn edit_of(s: &mut App) -> &mut TextEdit {
    let t = &mut s.library.tags;
    match &mut t.naming {
        Some(n) => &mut n.typed.edit,
        None => &mut t.scratch,
    }
}

fn cancel(s: &mut App, tx: &mut Tx) {
    if let Some(n) = s.library.tags.naming.take() {
        // To the tag again: the kit would give the focus back to the sidebar's first list.
        tx.focus(row_key(&n.old), false);
    }
}

/// Return in the field, or it was left: the tag renamed on a thread (`moves`). An empty name, or
/// the same, changes nothing.
fn commit(s: &mut App, tx: &mut Tx) {
    let Some(n) = s.library.tags.naming.take() else { return };
    tx.focus(row_key(&n.old), false);
    let Ok(what) = Change::rename(&n.old, n.typed.words()) else { return };
    let Some(new) = what.add.first().cloned() else { return };
    let fresh = s.library.data.as_ref().is_some_and(|d| !d.tags.iter().any(|(t, _)| *t == new));
    change(s, &n.old, &what, |outside| How::Renamed { old: n.old.clone(), new, fresh, outside });
}

/// The row of `tag`, its new name being typed in it.
fn naming_row(st: &State, tag: &str, k: &Kit) -> Option<El> {
    let n = st.tags.naming.as_ref().filter(|n| n.old == tag)?;
    Some(SidebarRow::new(t::library_rename_tag()).renaming(&n.typed.edit, edit_of, commit, cancel).build(k))
}
