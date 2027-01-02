//! Where the reader meets the library: the one door through which code outside this folder reaches
//! what is in it. Every other module here is private, so the compiler holds that. After a merge
//! from upstream this is the list to go through: a new way of upstream's to open, show, move, save
//! or close a tab has to come by here too.
//!
//! First what the reader keeps for us in its own state, then its moments and what of ours happens
//! at each, then what it asks and draws, then what its commands do.
//!
//! Some files outside the folder are ours as well and come in here like upstream's: the windows
//! (`windows`, `documents`: a paper's tab goes to another window whole, the session has each
//! window's project), the tab search (a paper is found by its authors), the settings file's list
//! of settings (`config/every`), the page's own menu of default apps (`default_app`) and the
//! updater (what stays in the background starts again after it).

use super::annotations::{self, list};
use super::backend::remember;
use super::details::editing;
use super::first_run::tour;
use super::ingest::{self, zotero};
use super::settings::default_files;
use super::table::{relating, tagging};
use super::{clip, merging, poll, reffile, titles, without};
#[cfg(not(target_arch = "wasm32"))]
use super::backend::resident;
use crate::app::App;
use crate::edit::Closing;
use rune::Tx;
use std::path::PathBuf;

/// Whether the library is a project's folder on disk. A page in the browser has no folder to keep
/// one in: there it is one paper in memory (`sample`), to look at, for the page on the site where
/// the app can be tried (scripts/try.sh). Whatever would write a file isn't offered, and there is
/// no shelf, as nothing remembers what was read.
pub const ON_DISK: bool = !cfg!(target_arch = "wasm32");

/// Whose the citation styles are, for the acknowledgements: the CSL project asks for its address there.
pub const STYLES_ARE_BY: &str = "Citation styles: the Citation Style Language project (https://citationstyles.org) and the Chinese Zotero community (https://github.com/zotero-chinese/styles), CC BY-SA 3.0";

// ---- What the reader's state has of ours ----

/// A window's library.
pub use super::state::State;
/// What every window's library shares.
pub use super::backend::Backend;
/// An attachment's annotations, in its tab's edit state.
pub use super::annotations::Mode as TabAnnotations;
/// What another view of the document has to show of them.
pub use super::annotations::Drawn;
/// What a tab is called, and the setting for it.
pub use super::titles::{By as TabNamedBy, Name as TabName};
/// Where an attachment was read to, while its tab goes to another window.
pub use super::backend::remember::Open as TabPlace;

// ---- The app and its windows ----

/// The program was started with this argument, to stay in the background for the browser's papers
/// while the app isn't open: it does only that.
#[cfg(not(target_arch = "wasm32"))]
pub use super::backend::resident::{ARG as STAY, run as stay};
/// The app is up: an earlier version's command and skill are brought up to this one.
pub use super::settings::cli_and_skill::start as started;
/// They are all there: each tab gets its name before the first frame.
pub use super::titles::follow as restored;

/// A window's documents are open again, and those the app was started with: the session's reference
/// files too, and the one that showed.
pub fn restoring(s: &mut App, files: &[PathBuf], shown: Option<usize>) {
    reffile::restore(s, files, shown);
    remember::started_with(s);
}

/// Once a frame: what the back end and our threads have is taken in. True when the view changed.
pub fn frame(s: &mut App, tx: &mut Tx) -> bool {
    poll::poll(s, tx) | annotations::poll(s) | titles::follow(s)
}

/// Whether something is still being read or written (`--settle` waits for it).
pub use super::poll::loading as busy;

/// The first page is up: what a session that didn't end had unsaved in its reference files is
/// looked for, with the documents' journals.
pub use super::reffile::recovery::look as recovering;
/// There is some, not answered yet; and its rows in the question about it.
pub use super::reffile::recovery::{found as recovered, rows as recovered_rows};

/// The person came to this window from another of the app's: the next launch starts with its
/// project.
pub use super::table::rows::came_forward as window_switched;

/// The person came back to the app: what they may have changed in the system since is looked at
/// again.
pub fn app_focused(settings_open: bool) {
    #[cfg(not(target_arch = "wasm32"))]
    resident::focused(settings_open);
    default_files::focused(settings_open);
}

/// The window is to close or the app to quit (`how`): true to wait. For words in the details pane
/// that can't be written, a question about a reference file, or, as the app goes, for what is
/// still being added, moved or written.
pub fn holds_close(s: &mut App, how: Closing) -> bool {
    // Without its last window the app quits.
    let quits = how == Closing::Quit || s.shared.windows.count() < 2;
    editing::holds(s, how) || reffile::holds(s, how) || quits && ingest::holds_quit(s, how)
}

/// The window is closing: what is being typed in it is written, the places of its attachments are
/// kept, and its reference files are among the recent ones when the app goes on.
pub fn window_closing(s: &mut App) {
    keep_what_is_open(s);
    if s.shared.windows.count() > 1 {
        reffile::window_closed(s);
    }
    annotations::window_closed(s.id);
    #[cfg(not(target_arch = "wasm32"))]
    resident::window_closed(s.shared.windows.count() < 2);
}

/// It is closed: what waited for it goes on in the window last used.
pub fn window_closed(s: &App) {
    s.library.backend.window_closed(s.id);
}

/// The app is quitting, asked of every window: what is being typed is written, the places of its
/// attachments are kept; Deletes still waiting on their Undo go to the trash now.
pub fn quitting(s: &mut App) {
    keep_what_is_open(s);
    // What is still under way: the quit waited for it (`holds_close`), but for one told not to.
    // The first window's to do; the others find nothing left. The trash before the rest: what it
    // forgets goes out with the remembered state's last flush.
    let until = rune::time::Instant::now() + std::time::Duration::from_secs(2);
    s.library.backend.quit_moves(until);
    s.library.backend.quit_trash(until);
    zotero::on_quit(&s.library.backend);
    remember::store(s).flush();
}

fn keep_what_is_open(s: &mut App) {
    poll::catch_up(s);
    reffile::recovery::catch_up(s);
    editing::settle_all(s);
    remember::save_all(s);
}

/// The last window has quit: what stays in the background takes over, if it should.
#[cfg(not(target_arch = "wasm32"))]
pub use super::backend::resident::on_quit as quit;
/// The same with an update to install, whose setup starts it once the update is in place.
#[cfg(windows)]
pub use super::backend::resident::{left_to_updater as stays_after_update, takes_over as stays};

// ---- A tab's life ----

/// A file is to open: true when it is a reference file, which has a tab of ours.
pub use super::reffile::open as opening;
/// A document's tab is to show: ours that shows gives way.
pub use super::tabs::leave as tab_switched;
/// A document's tab is made, not yet read: an attachment opens where it was left.
pub use super::backend::remember::opening as tab_opening;
/// Its document is read, and about to be laid out: where an attachment was left is known by then.
pub use super::backend::remember::laying_out as tab_laying_out;
/// Its document is read: an attachment's annotations are drawn before its first frame.
pub use super::annotations::opened as tab_opened;
/// Its document was read again, or opened anew by the editor: they are drawn on the new one.
pub use super::annotations::reloaded as tab_reloaded;
/// It shows the document another view has changed: with that view's annotations.
pub use super::annotations::{drawn as tab_drawn, take as tab_draws};
/// Its text is about to be shown laid out anew: what is being written on it is kept.
pub use super::annotations::book::lays_out as tab_lays_out;
/// Its text is laid out anew, at another size: a book's marks are drawn on its pages now.
pub use super::annotations::book::laid_out as tab_laid_out;
/// Its file is at another path.
pub use super::annotations::renamed as tab_renamed;
/// Its document was saved at this path: true when that is a copy of an attachment, and the tab goes
/// on as the copy.
pub use super::annotations::leaving as tab_saved;
/// It is to close, or go on as a copy: false to stay, for a comment that can't be written.
pub use super::annotations::list::{leave as tab_may_close, leave_all as tabs_may_close};
/// It is closing: an attachment's place is kept.
pub use super::backend::remember::closing as tab_closing;
/// "Don't Save" was said of the tab `id`, and its window closes now: a reference file's changes go.
pub use super::reffile::let_go as tab_let_go;
/// It goes to another window, and is there: with what an attachment's place is known by.
pub use super::backend::remember::{arrived as tab_arrived, leaving as tab_leaving};
/// The project a window shows, for another window and the session, which open it there; one from
/// the session may be unknown by now.
pub use super::sidebar::projects::{knows as knows_project, open as open_project, shown as project};
/// The reference files a window has, for the session.
pub use super::reffile::saved as session_saving;

// ---- Typing, keys and drops ----

/// What is typed is to be in the document before what comes next: a comment in its file.
pub use super::annotations::list::commit_all as commit_typing;
/// A comment is typed and not written yet.
#[cfg(any(test, feature = "updates"))]
pub use super::annotations::list::has_uncommitted;

/// One of the library's fields holds words an input method hasn't finished: Alt is the input
/// method's then, not the menu's (`keymap::composing`).
pub fn composing(s: &App) -> bool {
    let l = &s.library;
    l.search.is_composing()
        || l.edits.composing()
        || l.filters.composing()
        || l.collections.naming.as_ref().is_some_and(|n| n.typed.edit.is_composing())
        || l.tags.naming.as_ref().is_some_and(|n| n.typed.edit.is_composing())
        || l.tagging.as_ref().is_some_and(tagging::Tagging::composing)
        || l.relating.as_ref().is_some_and(relating::Relating::composing)
        || l.merging.as_ref().is_some_and(merging::Merging::composing)
        || l.citing.composing()
        || l.choosing.as_ref().is_some_and(without::Choosing::composing)
        || l.ingest.field.as_ref().is_some_and(|f| f.edit.is_composing())
        || [&l.first.folder, &l.first.name, &l.first.settings_name].iter().any(|e| e.is_composing())
        || l.files.composing()
        || s.tab().and_then(|t| t.edit.library.as_ref()?.typing.as_ref()).is_some_and(list::Typing::composing)
}

/// A question of ours is open: the keys are its own.
pub fn asks(s: &App) -> bool {
    s.library.asks.get()
}

/// Esc, with nothing of the reader's to close: a cut is dropped, its rows no longer dimmed, or the
/// tips are skipped. A field's Esc is its own.
pub fn escape(s: &mut App, tx: &mut Tx) -> bool {
    if clip::has_cut(s) {
        clip::drop_cut(s, tx);
        return true;
    }
    !tx.text_focused() && tour::escape(s)
}

/// Rows are being dragged, and Alt went down or up meanwhile: it is theirs then, not the menu bar's.
pub use super::table::row_drag::{alt as alt_changed, on as dragging_rows};
/// Something was pasted with no field focused: into the library, or on the document's page.
pub use super::actions::paste as pasted;
/// Files were dropped on the pages: true when they were annotations for the attachment there.
pub use super::annotations::exchange::dropped_on_page;

// ---- Files ----

/// A file is to be written: refused when it is a library attachment, which never changes. Every
/// save, replace and export passes here.
pub use super::annotations::guard as writing;
/// A file has no place to be saved to: the item and the name of the attachment it is.
pub use super::annotations::attachment_of;
/// The save dialog is to open: an attachment's starts in its item's folder, and says what a copy
/// there is.
pub use super::annotations::ask_save as asking_where;
/// The same for a copy that has a name and a title of its own: signed, converted, repaired, print-ready.
pub use super::annotations::ask_copy as asking_where_copied;
/// Which files are reference files: by what is in it, or by its name; and the Open dialog with
/// them in it.
pub use super::reffile::{is as is_reference_file, named as named_as_references, none_unsaved, openable, window_with};
#[cfg(target_arch = "wasm32")]
pub use super::first_run::sample::{came as sample_came, path_of as sample_path, paths as sample_paths};

// ---- Changing a document ----

/// An edit is to be applied: an attachment's mark goes to its annotation file instead.
pub use super::annotations::{Routed, intercept as applying};
/// Undo and redo: true when it was an attachment's annotation.
pub use super::annotations::{can_redo, can_undo, redo, undo};
/// Tab `i`'s attachment, and whether the tab in view shows one.
pub use super::annotations::{in_view as on_attachment, mode as attachment_in};
/// The document in view isn't a PDF but takes marks: an attachment that is a book. They are made on a
/// sheet over it, which the editor has open: that is no document to save, print or send.
pub use super::annotations::book::in_view as on_book;
/// Tab `i` is one, and its pages are all known.
pub use super::annotations::book::takes_marks as book_takes_marks;
/// A page's drawing scale is asked for: an attachment's isn't in the PDF.
pub use super::annotations::page_scale;
/// The PDF's own annotations of an attachment, never changed.
pub use super::annotations::{own_at, read_only};
/// A page is to be recognised (an attachment's may be known already), or was; the document in view
/// has pages to recognise, or closed.
#[cfg(feature = "ocr-native")]
pub use super::annotations::ocr::{forget as recognition_forgotten, keep as page_recognized, known as page_known, shows as recognition_shows, unread as pages_unread};

// ---- What the window draws ----

/// Our tabs in the strip, before the documents'; and what an attachment's own has in its menu.
pub use super::tabs::{menu_items as tab_menu_items, menu_pick as tab_menu_pick};
pub use super::tabs::{before_documents, home, move_tab, row_tabs, select_tab, step_tab, tab_items, tab_name, tab_shown, window_title};
/// Those of them that close, the reference files'.
pub use super::reffile::{close_tab, count as reference_tabs};
/// The body while one of them shows, and the reading shelf, which a new tab is.
pub use super::view::{body, sidebar_shown};
pub use super::shelf::show as show_shelf;
/// Over the window: the tips under all that opens, our questions among the dialogs, and over the
/// pages what came of an import or an export.
pub use super::first_run::tour::layers as tips;
pub use super::view::layers as dialogs;
pub use super::annotations::exchange::pills;
/// The notes sidebar on an attachment, and the toolbar's count.
pub use super::annotations::list::{count as note_count, sidebar as notes_sidebar};
/// Settings ▸ General: our sections.
pub use super::settings::general as settings;

/// The rows under the default app's in Settings.
#[cfg(feature = "fs")]
pub use super::settings::default_files::setting as default_files_setting;
#[cfg(all(feature = "fs", not(windows)))]
pub use super::settings::default_files::take_pdf;

/// The toolbar's second row on an attachment, with the tools that change the PDF itself.
pub mod edit_mode {
    pub use crate::library::annotations::edit_mode::{button, button_w, changed, customizing, customizing_room, default_ids, follow, group, ids, load, reading, reset, row_el, save, shown, takes, with_hidden};
}

/// What the commands run, and when each can (`commands` has their names, places and keys).
pub mod commands {
    pub use crate::library::actions::{add_command as add, can_add, can_delete, can_undo, copy_bibtex, copy_key, delete_selected as delete, export_bib, has_selection, import_folder, import_zotero, undo_latest as undo};
    pub use crate::library::annotations::active as can_edit_pdf;
    /// A command for PDFs is there for a book of the library too, and can run on it.
    pub use crate::library::annotations::book::{offers as on_book, runs as runs_on_book};
    pub use crate::library::citing::{can_create as can_create_bibliography, copy_bibliography, copy_citation, create as create_bibliography};
    pub use crate::library::ingest::by_hand::add_command as new_item;
    pub use crate::library::item_type::{command as item_type, name as item_type_name};
    pub use crate::library::clip::{can_paste, can_paste_link, can_take, copy, cut, paste_command as paste, paste_link_command as paste_link};
    pub use crate::library::sidebar::collections::{can_create as can_add_collection, new_command as new_collection};
    pub use crate::library::annotations::edit_mode::toggle as edit_pdf;
    pub use crate::library::annotations::exchange::{bring_own as bring_own_annotations, can as can_export_marked, can_bring_own, can_xfdf, export as export_xfdf, import as import_annotations, marked as export_marked};
    pub use crate::library::table::rows::{focus_search as search, searchable as can_search};
    pub use crate::library::sidebar::projects::{can_switch as can_switch_project, switch_project};
    pub use crate::library::shelf::{show as show_shelf, shown as shelf_shown};
    pub use crate::library::tabs::{show, shown};
    pub use crate::library::first_run::tour::{again as tips, can_show as can_show_tips};
    pub use crate::library::backend::trash::words::{MOVE, UNDO};
    pub use crate::library::first_run::welcome::again as welcome;
}

/// The same for a reference file, while its tab shows.
pub mod reference_file {
    pub use crate::library::reffile::{can_copy, can_delete, can_redo, can_save, can_undo, close_shown, copy_bibtex as copy, delete_command as delete, duplicates_command as duplicates, has_entries, redo, rekey_command as rename_keys, save_as_command as save_as, save_command as save, shown, undo};
}

/// The day it was here at a time as a note has it, which is mostly written by Greenwich: what was marked
/// this morning in Singapore was marked today.
pub fn local_day(iso: &str) -> String {
    lanti_library::columns::Date::of_time(iso).map_or_else(|| iso.to_string(), lanti_library::columns::Date::text)
}
