//! The library tab: the window's first tab, always there and never closed, showing the current
//! project's items (docs/design/visual.md 7). Everything it knows about projects and items comes
//! from `lanti-library`; this module only keeps what the view needs between frames (which
//! project, the filter, the search, the table's state) and turns presses into the crate's calls.
//!
//! What is read, watched and queued is the back end's (`back::Back`), one for every window; a
//! window's [`State`] is what it shows of it. The scan runs on a thread of its own and hands back
//! the library with each item's row already worked out (`lanti_library::index`), so the window shows at once and the table fills in
//! when the scan lands. Rows are sorted once per sort; a keystroke in the search field only
//! filters the sorted order against each row's folded haystack (spec 13.1: one frame).
//!
//! The other tabs' code sees no document while the library shows: `App::tab` answers `None`, so
//! the page commands, the toolbar and the keymap's document layer stand down as they do with no
//! tab open.

// The library crates' non-default lints (their Cargo.toml; docs/dev/rust.md), for our code in
// this shared app: upstream's modules beside it don't take them.
#![forbid(unsafe_code)]
#![warn(
    clippy::string_slice,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::unreachable,
    clippy::panic,
    clippy::todo,
    clippy::unimplemented,
    clippy::get_unwrap,
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    clippy::cast_lossless,
    clippy::cast_precision_loss,
    clippy::lossy_float_literal,
    clippy::float_cmp,
    clippy::needless_type_cast,
    clippy::unchecked_time_subtraction,
    clippy::let_underscore_must_use,
    clippy::map_err_ignore,
    clippy::significant_drop_tightening,
    clippy::significant_drop_in_scrutinee,
    clippy::rc_mutex,
    clippy::mutex_atomic,
    clippy::redundant_clone,
    clippy::assigning_clones,
    clippy::or_fun_call,
    clippy::format_push_string,
    clippy::cloned_instead_of_copied,
    clippy::clone_on_ref_ptr,
    clippy::implicit_clone,
    clippy::redundant_closure_for_method_calls,
    clippy::iter_over_hash_type,
    clippy::naive_bytecount,
    clippy::string_add,
    clippy::rc_buffer,
    clippy::large_types_passed_by_value,
    clippy::needless_collect,
    clippy::inefficient_to_string,
    clippy::verbose_file_reads,
    clippy::overly_complex_bool_expr,
    clippy::search_is_some,
    clippy::create_dir,
    clippy::filetype_is_file,
    clippy::path_buf_push_overwrite,
    clippy::infinite_loop,
    clippy::mem_forget,
    clippy::dbg_macro,
    clippy::print_stdout,
    clippy::allow_attributes,
    clippy::allow_attributes_without_reason,
    clippy::print_stderr
)]

mod actions;
pub mod annotation_list;
pub mod annotations;
pub mod areas;
mod ask;
pub mod back;
pub mod blank;
pub mod clip;
pub mod collections;
mod column_drag;
mod columns;
mod complete;
#[cfg(not(target_arch = "wasm32"))]
pub mod connector;
#[cfg_attr(not(feature = "fs"), path = "../off/library_default_files.rs")]
pub mod default_files;
mod detail;
mod detail_fields;
pub mod edit_mode;
mod drop_layer;
pub mod exchange;
mod export;
mod fields;
pub mod first_run;
mod folder;
mod follow;
#[cfg_attr(target_arch = "wasm32", path = "../off/library_import.rs")]
mod import;
pub mod ingest;
mod jobs;
mod links;
mod menu;
mod moves;
mod narrow;
mod network;
mod notice;
#[cfg(feature = "ocr-native")]
pub mod ocr;
mod platform;
mod prefs;
mod projects;
mod poll;
pub mod reffile;
pub mod remember;
#[cfg(not(target_arch = "wasm32"))]
pub mod resident;
pub mod row_drag;
pub mod shelf;
#[cfg(target_arch = "wasm32")]
pub mod sample;
mod sidebar;
mod state;
mod strip;
pub mod titles;
pub mod tools;
pub mod tour;
pub(crate) mod trash;
mod undo;
mod unread;
pub mod view;
mod watch;
pub mod welcome;
mod went;
mod why;

pub use actions::{add_command, can_add, can_delete, can_undo, copy_bibtex, copy_key, delete_selected, export_bib, has_selection, import_folder, import_zotero, main_attachment, open_item, open_selected, paste, reveal, targets, toggle_read, undo_latest};
pub use first_run::user_name;
pub use narrow::{came_forward, focus_search, pick, save_prefs, search_changed, searchable, selected, sort_by};
pub use poll::{loading, poll, reload_items};
pub(crate) use poll::catch_up;
pub(crate) use projects::use_folder;
pub use projects::{choose_folder, project_menu, project_name, switch, switch_project};
pub use state::{Failed, Load, Pick, State};
pub use strip::{before_documents, home, leave, move_tab, select_tab, show, shown, shown_project, step_tab, tab_items, tab_name, tab_shown};

use actions::reveal_path;
use narrow::narrowed;
use state::KEEP_SHOWN;

use crate::app::App;
use crate::windows::wake;
use lanti_library::index::Index as Data;
use lanti_library::registry::KnownProject;
use rune::TextEdit;
use std::path::Path;

/// The library tab's id in the tab strip (a document's is its number).
pub const TAB: &str = "library";

/// Whether the library is a project's folder on disk. A page in the browser has no folder to keep
/// one in: there it is one paper in memory (`sample`), to look at, for the page on the site where
/// the app can be tried (scripts/try.sh). Whatever would write a file isn't offered, and there is
/// no shelf, as nothing remembers what was read.
pub const ON_DISK: bool = !cfg!(target_arch = "wasm32");

/// The table's key: its rows are keyed inside it.
pub const TABLE: &str = "library-table";
/// The search field's key (the find shortcut focuses it).
pub const SEARCH: &str = "library-search";

/// A file's or folder's name, to show.
fn name_of(path: &Path) -> String {
    path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned())
}

/// A field of a reference file's entry being edited in place (`reffile`), and why the last write
/// failed. An item's are [`fields::Editing`].
pub struct FieldEdit {
    pub item: String,
    pub field: String,
    pub edit: TextEdit,
    pub error: Option<String>,
}

/// One of the library's fields holds words an input method hasn't finished: Alt is the input
/// method's then, not the menu's (`keymap::composing`).
pub fn composing(s: &App) -> bool {
    let l = &s.library;
    l.search.is_composing()
        || l.edits.composing()
        || l.ranges.iter().any(columns::Range::composing)
        || l.collections.naming.as_ref().is_some_and(|n| n.edit.is_composing())
        || l.ingest.field.as_ref().is_some_and(|(e, _)| e.is_composing())
        || [&l.first.folder, &l.first.name, &l.first.settings_name].iter().any(|e| e.is_composing())
        || l.files.composing()
        || s.tab().and_then(|t| t.edit.library.as_ref()?.typing.as_ref()).is_some_and(annotation_list::Typing::composing)
}

/// Settings ▸ General: the Library section, the command line and the agents' skill, and what may
/// use the network.
pub fn settings(s: &App, k: &rune_kit::Kit) -> rune::El {
    rune::col().w_full().gap(24.0).child(first_run::settings(s, k)).child(tools::settings(k)).child(network::settings(k))
}

/// Closing the window or quitting (`how`) waits: for words in the details pane that can't be
/// written, or a question about a reference file.
pub fn holds(s: &mut App, how: crate::edit::Closing) -> bool {
    fields::holds(s, how) || reffile::holds(s, how)
}

/// The app quitting: what is being typed written, the places of library attachments kept; Deletes still waiting on their Undo
/// go to the trash now.
pub fn on_quit(s: &mut App) {
    catch_up(s);
    fields::settle_all(s);
    remember::save_all(s);
    // What is still under way: the quit waited for it (`ingest::holds_quit`), but for one told
    // not to. The first window's to do; the others find nothing left. The trash before the rest:
    // what it forgets goes out with the remembered state's last flush.
    let until = rune::time::Instant::now() + std::time::Duration::from_secs(2);
    s.library.back.quit_moves(until);
    s.library.back.quit_trash(until);
    import::on_quit(&s.library.back);
    remember::store(s).flush();
}

/// The window closed: what is being typed in it written, the places of its library attachments kept,
/// its reference files among the recent ones when the app goes on.
pub fn on_close(s: &mut App) {
    catch_up(s);
    fields::settle_all(s);
    remember::save_all(s);
    if s.shared.windows.count() > 1 {
        reffile::window_closed(s);
    }
    annotations::window_closed(s.id);
}

/// A tab is opening a file (`App::open_path`): a library attachment's place, as remembered.
pub fn opening(s: &mut App) {
    remember::opening(s);
}

/// Tab `i` is closing: a library attachment's place kept.
pub fn closing(s: &mut App, i: usize) {
    remember::closing(s, i);
}

/// A `READER_TRACE` line: on stderr with upstream's, where the timings are read.
#[expect(clippy::print_stderr, reason = "READER_TRACE's lines go to stderr, as upstream's do: that is where they are read")]
fn trace(line: std::fmt::Arguments<'_>) {
    eprintln!("trace: {line}");
}
