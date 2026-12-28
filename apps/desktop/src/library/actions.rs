//! What the commands, the menus and the details pane do with the items selected.

use super::backend::{remember, trash, undo};
use super::details::editing;
#[cfg(target_arch = "wasm32")]
use super::first_run::sample;
use super::*;
use super::ingest::{folder, zotero};
use super::table::{below, tree};
use crate::app::App;
use lanti_library::Item;
use rune::Tx;
use std::path::PathBuf;

/// Paste with no text field focused: into the library where it (or the shelf) shows, else onto
/// the document's page (`edit::text_box`, `edit::picture`), which isn't edited while a paper is being read.
pub fn paste(s: &mut App, content: &rune::ClipboardContent, tx: &mut Tx) {
    if home(s) {
        ingest::paste(s, content, tx);
    } else {
        crate::edit::text_box::on_paste(s, content, tx);
    }
}

/// The item's page on the web, when it is one the browser can be sent to.
pub(super) fn web_page(item: &Item) -> Option<String> {
    item.bib.as_ref().and_then(lanti_library::ids::web_page).filter(|page| crate::open_url::allowed(page))
}

/// Open the item's main attachment in a tab, or say why it can't be.
pub fn open_item(s: &mut App, index: usize, tx: &mut Tx) {
    let Some(item) = s.library.data.as_ref().and_then(|d| d.lib.items.get(index)) else { return };
    match item.main_on_disk() {
        Some(path) => {
            remember::record_search(s);
            #[cfg(target_arch = "wasm32")]
            crate::pwa::call("paperOpened", &[]);
            s.open_path(path);
            // The keys go to the document, as for one opened any other way: the table (or the
            // field) that had them is gone, and the runtime would hand focus to the next stop,
            // the tab strip's +, ring and tooltip showing.
            tx.blur();
        }
        // Only a file of another kind (added though nothing recognised it): shown where it is.
        // Never opened with what the system would: a shared project could carry a program.
        None if item.main_attachment().is_none() && !item.files.is_empty() => reveal(s, tx),
        #[cfg(target_arch = "wasm32")]
        None if sample::wait(item) => {}
        None => {
            let title = if item.main_attachment().is_none() { reader_i18n::t::library_no_attachment() } else { reader_i18n::t::library_attachment_missing() };
            s.library.failed = Some(Failed { title: title.to_string(), details: None, shown: false });
        }
    }
}

/// Open the selected item's attachment, or what the row selected below one shows (Return in the
/// search field, as in the table; the details pane's button).
pub fn open_selected(s: &mut App, tx: &mut Tx) {
    if let Some(i) = s.library.selected() {
        open_item(s, i, tx);
    } else if let Some((under, n)) = below::at_cursor(s) {
        let id = under.id(n).to_string();
        below::open(s, &id, tx);
    }
}

/// The library can be acted on: its tab shows the current project's items, with nothing over them
/// (the welcome, a question of its own, Settings). Every command on it asks this, so none acts on
/// what can't be seen.
pub(super) fn usable(s: &App) -> bool {
    let st = &s.library;
    shown(s) && st.data.is_some() && !st.stale() && st.explaining.is_none() && st.merging.is_none() && st.exporting.is_none() && st.choosing.is_none() && !st.citing.open() && !s.settings.open
}

/// Something is being typed in it, but for the search.
pub(super) fn typing(s: &App) -> bool {
    editing::editing(s) || s.library.ingest.field.is_some() || s.library.collections.naming.is_some() || s.library.tags.naming.is_some()
}

pub fn has_selection(s: &App) -> bool {
    usable(s) && s.library.selected().is_some()
}

/// Move to Trash can run: items are selected, or the keyboard is on a sidebar collection. A row below
/// an item is no item: Delete there would be the item's.
pub fn can_delete(s: &App) -> bool {
    let st = &s.library;
    let items = || st.table.selected().any(|id| !tree::is_below(id)) || st.selected().is_some();
    ON_DISK && usable(s) && !typing(s) && (st.collections.focused.is_some() || items())
}

/// The project that shows can be added to.
pub fn can_add(s: &App) -> bool {
    ON_DISK && usable(s)
}

pub fn delete_selected(s: &mut App, tx: &mut Tx) {
    trash::delete_selected(s, tx);
}

/// Ctrl/Cmd+Z in the library: the latest Delete or take-out still within its Undo time.
pub fn undo_latest(s: &mut App, _tx: &mut Tx) {
    undo::latest(s);
}

pub fn can_undo(s: &App) -> bool {
    usable(s) && undo::can(s)
}

pub fn add_command(s: &mut App, tx: &mut Tx) {
    ingest::open_field(s, tx);
}

/// The items the selection's actions act on (the details pane, the copies, the reading status,
/// Delete): the rows selected that show, else the one the cursor is on if it shows, in the
/// table's order. Never a row the search or the sidebar hides: after Ctrl+A and a search, what
/// the person can see is what they act on.
pub fn targets(s: &App) -> Vec<&Item> {
    let st = &s.library;
    let Some(d) = &st.data else { return Vec::new() };
    let shown = |i: &usize| st.shown_at.get(*i).is_some_and(|&at| at != u32::MAX);
    // Few selected (the usual one or two): looked up by id and put in the table's order, instead
    // of asking about every shown row (0.45 ms a cursor move on 5,000 rows).
    let picked: Vec<&Item> = if st.table.selected_len() * 4 < st.visible.len() {
        let mut at: Vec<usize> = st.table.selected().filter_map(|id| d.by_id.get(id).copied()).filter(shown).collect();
        at.sort_unstable_by_key(|&i| st.shown_at[i]);
        at.into_iter().map(|i| &d.lib.items[i]).collect()
    } else {
        st.visible.iter().filter(|&&i| st.table.is_selected(&d.ids[i])).map(|&i| &d.lib.items[i]).collect()
    };
    if !picked.is_empty() {
        return picked;
    }
    st.selected().map(|i| &d.lib.items[i]).into_iter().collect()
}

/// The library shows, with the item in `dir` of the project at `root` selected: now, or once that
/// project is read.
pub(super) fn go_to(s: &mut App, root: &Path, dir: &Path, tx: &mut Tx) {
    show(s);
    let here = s.library.data.as_ref().is_some_and(|d| d.lib.project.root == root) && !s.library.stale();
    if here && s.library.data.as_ref().is_some_and(|d| d.at(dir).is_some()) {
        return ingest::reveal(s, dir, tx);
    }
    if !here {
        switch(s, root.to_path_buf());
    }
    s.library.reveal_after = Some((root.to_path_buf(), dir.to_path_buf()));
}

/// Mark the selected items read, or unread once they all are (the details pane, the row's menu).
pub fn toggle_read(s: &mut App, _tx: &mut Tx) {
    let items = targets(s);
    let to = if remember::all_read(s, &items) == Some(true) { remember::Status::Unread } else { remember::Status::Read };
    let known: Vec<String> = items.into_iter().filter(|it| remember::item_status(s, it).is_some()).filter_map(|it| remember::item_hash(s, it)).collect();
    for hash in known {
        remember::set_status(s, &hash, to);
    }
}

/// The selected items' citation keys, joined by commas as `\cite{}` takes them; a confirmation
/// pill says so (interaction.md: a confirmation is a neutral hint pill).
pub fn copy_key(s: &mut App, tx: &mut Tx) {
    let keys: Vec<String> = targets(s).iter().map(|i| i.key.clone()).collect();
    if keys.is_empty() {
        return;
    }
    tx.copy(keys.join(","));
    s.library.copied = Some("key");
    notice::show(s, reader_i18n::t::library_copied_keys(keys.len() as u64), None);
}

/// The selected items' `ref.bib` as they are on disk, a blank line between.
pub fn copy_bibtex(s: &mut App, tx: &mut Tx) {
    clip::copy_text(s, tx);
}

/// Export BibTeX…: the project's `.bib`, where the person chooses (`lib bib -o`).
pub fn export_bib(s: &mut App, tx: &mut Tx) {
    show(s);
    export::start(s, tx);
}

/// Import from Zotero…: a Zotero library copied into the project shown.
pub fn import_zotero(s: &mut App, tx: &mut Tx) {
    zotero::start(s, tx);
}

/// Import a folder of PDFs…: every PDF in it copied into the project shown.
pub fn import_folder(s: &mut App, tx: &mut Tx) {
    folder::choose(s, tx);
}

/// Show in Finder: inside the item's folder with its paper selected, not the folder selected in
/// its parent. An item with no attachment on disk shows its `ref.bib`, and one without that the
/// folder itself.
pub fn reveal(s: &mut App, tx: &mut Tx) {
    if let Some(path) = s.library.selected_item().map(paper_path) {
        reveal_path(s, &path, tx);
    }
}

/// What Show in folder selects: the paper's file, else another of the item's, else `ref.bib`.
fn paper_path(item: &Item) -> PathBuf {
    let bib = item.dir.join(lanti_library::item::BIB_FILE);
    let file = item.main_on_disk().or_else(|| item.files.first().map(|f| item.dir.join(f))).filter(|p| p.is_file()).or_else(|| bib.is_file().then_some(bib));
    file.unwrap_or_else(|| item.dir.clone())
}

pub(super) fn reveal_path(s: &mut App, path: &std::path::Path, tx: &mut Tx) {
    if let Err(e) = tx.reveal_path(path) {
        s.library.failed = Some(Failed { title: reader_i18n::t::library_couldnt_reveal().to_string(), details: Some(e.to_string()), shown: false });
    }
}
