//! The sidebar's menu on a tag: Rename, typed in its row, and Delete, which takes it off its items
//! and leaves them. Both change this project's own items; one linked here from another project is
//! that one's (`lanti_library::tags`), and how many of those there are is said.

use crate::library::State;
use crate::library::backend::moves::{self, How, Retag, Todo};
use crate::library::field_editor::Typed;
use crate::library::sidebar::collections;
use crate::app::App;
use crate::own_menu::{At, Item as MenuItem, Rows};
use lanti_library::tags::{self, Change};
use reader_i18n::t;
use rune::{El, TextEdit, Tx};
use rune_theme_opencode::icons as ic;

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
}

/// The key of the row of the tag `tag`.
pub fn row_key(tag: &str) -> String {
    format!("lib-t-{tag}")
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

fn cancel(s: &mut App, _tx: &mut Tx) {
    s.library.tags.naming = None;
}

/// Return in the field, or it was left: the tag renamed on a thread (`moves`). An empty name, or
/// the same, changes nothing.
fn commit(s: &mut App, _tx: &mut Tx) {
    let Some(n) = s.library.tags.naming.take() else { return };
    let Ok(what) = Change::rename(&n.old, n.typed.words()) else { return };
    let Some(new) = what.add.first().cloned() else { return };
    let fresh = s.library.data.as_ref().is_some_and(|d| !d.tags.iter().any(|(t, _)| *t == new));
    change(s, &n.old, &what, |outside| How::Renamed { old: n.old.clone(), new, fresh, outside });
}

/// The row of `tag`, its new name being typed in it.
pub fn naming_row(st: &State, tag: &str, k: &rune_kit::Kit) -> Option<El> {
    let n = st.tags.naming.as_ref().filter(|n| n.old == tag)?;
    Some(rune_kit::shell::SidebarRow::new(t::library_rename_tag()).renaming(&n.typed.edit, edit_of, commit, cancel).build(k).key("lib-tag-naming"))
}
