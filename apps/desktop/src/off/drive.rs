//! Google Drive's files without the `web-services` feature (the trial): there are none. The real module is src/drive.

use crate::app::App;
use reader_i18n::Msg;
use rune::{El, Tx};
use rune_kit::Kit;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub struct File {
    pub id: String,
    pub keys: String,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Launch {
    Open { files: Vec<File>, exported: bool, user: Option<String> },
    Create { folder: Option<String>, keys: String, user: Option<String> },
}
pub fn launch(_query: &str) -> Option<Launch> {
    None
}

/// A Drive file's name as the page holds it: one path segment (Drive allows `/` in names), and a
/// PDF's extension, which a Google Docs file's export and many uploads lack.
pub fn file_name(name: &str, untitled: &str) -> String {
    let name: String = name.trim().chars().map(|c| if matches!(c, '/' | '\\') || c.is_control() { '_' } else { c }).take(200).collect();
    let name = if name.is_empty() || name.chars().all(|c| c == '.') { untitled.to_string() } else { name };
    if name.to_ascii_lowercase().ends_with(".pdf") { name } else { format!("{name}.pdf") }
}

pub fn poll(_s: &mut App, _tx: &mut Tx) -> bool { false }
pub fn send(_path: &Path, _bytes: &[u8]) -> bool { false }
pub fn asking(_s: &App) -> bool { false }
pub fn writable(_path: &Path) -> bool { false }
pub fn new_place(_path: &Path) -> bool { false }
pub fn sending() -> bool { false }
pub fn has_unsaved() -> bool { false }
pub fn defer_close(_s: &mut App, _i: usize) -> bool { false }
pub fn tab_closed(_path: &Path, _still_open: bool) {}
pub fn has_places() -> bool { false }
pub fn active_paths() -> Vec<PathBuf> { Vec::new() }
pub fn reclaim(_live: &HashSet<PathBuf>) {}
pub fn on_drive(_path: &Path) -> bool { false }
pub fn read_only(_path: &Path) -> bool { false }
pub fn menu_title(_m: Msg) -> Option<&'static str> { None }
pub fn save_as_offered(_path: &Path) -> bool { false }
pub fn connected() -> bool { false }
pub fn disconnect(_: &mut App) {}
pub fn save_as(_s: &mut App) {}
pub fn name_dialog(_s: &App, _k: &Kit, _layer: &mut Vec<El>) {}
pub fn dialog(_: &App, _k: &Kit, _layer: &mut Vec<El>) {}
pub fn toast(_: &App, _k: &Kit, _window_w: Option<f32>) -> Option<El> { None }
