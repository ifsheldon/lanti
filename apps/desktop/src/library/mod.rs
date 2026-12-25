//! The library tab: the window's first tab, always there and never closed, showing the current
//! project's items (docs/design/visual.md 7). Everything it knows about projects and items comes
//! from `lanti-library`; this module only keeps what the view needs between frames (which
//! project, the filter, the search, the table's state) and turns presses into the crate's calls.
//!
//! What is read, watched and queued is the back end's (`backend::Backend`), one for every window; a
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
mod annotation_list;
mod annotations;
mod areas;
mod ask;
#[path = "back.rs"]
mod backend;
#[path = "blank.rs"]
mod by_hand;
mod clip;
mod collections;
mod column_drag;
mod columns;
mod complete;
#[cfg(not(target_arch = "wasm32"))]
mod connector;
#[cfg_attr(not(feature = "fs"), path = "../off/library_default_files.rs")]
mod default_files;
#[path = "detail.rs"]
mod details;
#[path = "detail_fields.rs"]
mod shown_fields;
mod edit_mode;
mod drop_layer;
mod exchange;
mod export;
mod field_editor;
#[path = "fields.rs"]
mod editing;
mod first_run;
mod folder;
#[path = "follow.rs"]
mod changes;
pub mod hooks;
#[cfg_attr(target_arch = "wasm32", path = "../off/library_import.rs")]
#[cfg_attr(not(target_arch = "wasm32"), path = "import.rs")]
mod zotero;
mod ingest;
mod jobs;
mod links;
#[path = "menu.rs"]
mod row_menu;
mod moves;
#[path = "narrow.rs"]
mod rows;
mod network;
mod notice;
#[cfg(feature = "ocr-native")]
mod ocr;
mod platform;
mod prefs;
mod projects;
mod poll;
mod reffile;
mod remember;
#[cfg(not(target_arch = "wasm32"))]
mod resident;
mod row_drag;
mod shelf;
#[cfg(target_arch = "wasm32")]
mod sample;
mod sidebar;
mod state;
#[path = "strip.rs"]
mod tabs;
mod table;
mod titles;
#[path = "tools.rs"]
mod cli_and_skill;
mod tour;
mod trash;
mod undo;
#[path = "unread.rs"]
mod unreadable;
mod view;
mod watch;
mod watched_files;
mod welcome;
#[path = "went.rs"]
mod moved;
#[path = "why.rs"]
mod errors;

use actions::{can_add, copy_bibtex, copy_key, import_folder, import_zotero, main_attachment, open_item, open_selected, reveal, reveal_path, targets, toggle_read};
use first_run::user_name;
use hooks::ON_DISK;
use rows::{narrowed, pick, save_prefs, search_changed, selected, sort_by};
use poll::{catch_up, reload_items};
use projects::{choose_folder, project_menu, project_name, switch};
use state::{Failed, KEEP_SHOWN, Load, Pick, State};
use tabs::{home, show, shown, shown_project};

use crate::windows::wake;
use lanti_library::index::Index as Data;
use lanti_library::registry::KnownProject;
use std::path::Path;

/// The library tab's id in the tab strip (a document's is its number).
const TAB: &str = "library";

/// The table's key: its rows are keyed inside it.
const TABLE: &str = "library-table";
/// The search field's key (the find shortcut focuses it).
const SEARCH: &str = "library-search";

/// A file's or folder's name, to show.
fn name_of(path: &Path) -> String {
    path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned())
}

/// A `READER_TRACE` line: on stderr with upstream's, where the timings are read.
#[expect(clippy::print_stderr, reason = "READER_TRACE's lines go to stderr, as upstream's do: that is where they are read")]
fn trace(line: std::fmt::Arguments<'_>) {
    eprintln!("trace: {line}");
}
