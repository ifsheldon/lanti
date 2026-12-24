//! Editing the selected item in the details pane: a field of its `ref.bib`, its citation key,
//! its tags. Each writes at once (spec 10: no Save) and reloads the item's row.

use super::{Failed, TABLE, detail, reload_items, remember, selected};
use crate::app::App;
use rune::{TextEdit, Tx};

/// Write one item's field and reload its row; the editor stays open with the text on failure.
/// True when the editor closed (written, or its item gone).
pub fn commit_field(s: &mut App) -> bool {
    let Some(f) = &s.library.field else { return true };
    let Some(d) = &s.library.data else { return true };
    let Some(&i) = d.by_id.get(&f.item) else {
        s.library.field = None;
        return true;
    };
    let dir = d.lib.items[i].dir.clone();
    match lanti_library::edit::set_field(&dir, &f.field, &f.edit.text) {
        Ok(()) => {
            s.library.field = None;
            reload_items(s, &[dir]);
            true
        }
        Err(e) => {
            tracing::warn!("couldn't write {}: {e}", dir.display());
            let words = if e.code == "invalid_argument" { reader_i18n::t::library_braces() } else { reader_i18n::t::library_couldnt_save() };
            if let Some(f) = &mut s.library.field {
                f.error = Some(words.to_string());
            }
            false
        }
    }
}

/// Return in a field: written, the keys go back to the table (as Esc and a key's rename do),
/// rather than to whatever control comes next; a failure keeps the field and its focus.
pub fn submit_field(s: &mut App, tx: &mut Tx) {
    if commit_field(s) {
        tx.focus(TABLE, false);
    }
}

/// Rename the selected item's citation key to what's typed (`lanti_library::rename`), and keep
/// it selected under its new name; a key that can't be had says why under the field.
pub fn commit_key(s: &mut App, tx: &mut Tx) {
    use reader_i18n::t;
    let Some(f) = &s.library.key_edit else { return };
    let Some(d) = &s.library.data else { return };
    let Some(&i) = d.by_id.get(&f.item) else {
        s.library.key_edit = None;
        return;
    };
    let old = d.lib.items[i].key.clone();
    let new = f.edit.text.trim().to_string();
    if new == old {
        s.library.key_edit = None;
        tx.focus(TABLE, false);
        return;
    }
    let r = lanti_library::rename::plan(&d.lib, &old, &new).and_then(|mut p| p.apply().map(|bad| (p, bad)));
    match r {
        Ok((p, bad)) => {
            s.library.key_edit = None;
            // Links to it follow; those that couldn't are said.
            s.library.back.unlinked(s.library.me, &bad);
            if let Some(root) = s.library.data.as_ref().map(|d| d.lib.project.root.clone()) {
                remember::renamed(s, &root, &old, &new);
            }
            // Tabs on its files go on there (spec 10), rather than stay on a path that's gone.
            s.library.blank.renamed(&p.from, &p.to);
            super::annotations::moved(s, &p.from, &p.to, &p.moves);
            s.library.back.tell_others(Some(s.library.me), || super::back::News::Renamed(p.from.clone(), p.to.clone(), p.moves.clone()));
            // Read here; the watcher seeing the old folder go is told it was ours.
            s.library.back.own([p.from.clone(), p.to.clone()]);
            reload_items(s, &[p.from.clone(), p.to.clone()]);
            let st = &mut s.library;
            if let Some(id) = st.data.as_ref().and_then(|d| d.lib.items.iter().position(|it| it.dir == p.to).map(|i| d.ids[i].clone())) {
                st.table.reset_selection();
                st.table.select(id.clone());
                st.table.reveal(id, tx);
            } else if let Some(root) = st.current.clone() {
                // Linked elsewhere: the whole project is being read again, and it's selected then.
                st.reveal_after = Some((root, p.to.clone()));
            }
            selected(s);
            tx.focus(TABLE, false);
        }
        Err(e) => {
            tracing::warn!("couldn't rename {old} to {new}: {e}");
            let words = match e.code {
                "invalid_key" => t::library_key_invalid().to_string(),
                "key_exists" => t::library_key_taken(&new),
                // The library's own words (English, a path) go to the log above, not under the field.
                _ => t::library_couldnt_rename().to_string(),
            };
            if let Some(f) = &mut s.library.key_edit {
                f.error = Some(words);
            }
        }
    }
}

/// Add the typed tag to the selected item; the box stays, empty, ready for another.
pub fn commit_tag(s: &mut App, tx: &mut Tx) {
    if add_typed_tag(s) {
        tx.focus_when_shown(detail::TAG_FIELD, false);
    }
}

/// The tag typed in the box added to the selected item: true when one was, the box emptied for
/// another. An empty box closes; a write that fails says why under it, the words kept.
pub(super) fn add_typed_tag(s: &mut App) -> bool {
    let Some((edit, _)) = &s.library.tag else { return false };
    let tag = edit.text.trim().to_string();
    if tag.is_empty() {
        s.library.tag = None;
        return false;
    }
    let Some(dir) = s.library.selected_item().map(|i| i.dir.clone()) else { return false };
    match lanti_library::edit::add_tag(&dir, &tag) {
        Ok(()) => {
            reload_items(s, &[dir]);
            s.library.tag = Some((TextEdit::new(""), None));
            true
        }
        Err(e) => {
            tracing::warn!("couldn't write {}: {e}", dir.display());
            if let Some((_, err)) = &mut s.library.tag {
                *err = Some(reader_i18n::t::library_couldnt_save().to_string());
            }
            false
        }
    }
}

pub fn remove_tag(s: &mut App, tag: &str) {
    let Some(dir) = s.library.selected_item().map(|i| i.dir.clone()) else { return };
    match lanti_library::edit::remove_tag(&dir, tag) {
        Ok(()) => reload_items(s, &[dir]),
        Err(e) => s.library.failed = Some(Failed { title: reader_i18n::t::library_couldnt_save().to_string(), details: Some(super::why::why_at(&e)), shown: false }),
    }
}
