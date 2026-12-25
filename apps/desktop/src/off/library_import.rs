//! Import from Zotero in the browser build: no disk to read Zotero's library from, or to import
//! it to. The names the rest of the library uses, doing nothing; the real module is
//! src/library/import.rs.

use crate::app::App;
use crate::library::backend::Backend;
use crate::windows::Id;
use rune::{El, Tx};
use rune_kit::Kit;
use std::path::Path;
use std::time::Duration;

pub struct Import;

pub fn start(_s: &mut App, _tx: &mut Tx) {}
pub(super) fn from_welcome(_s: &mut App) {}
pub(super) fn find() {}
pub(super) fn here() -> bool {
    false
}
pub(super) fn news() -> bool {
    false
}
pub(super) fn button(_k: &Kit) -> Option<El> {
    None
}
pub(super) fn layer(_s: &App, _k: &Kit, _layer: &mut Vec<El>) {}
pub(super) fn on_quit(_backend: &Backend) {}

impl Backend {
    pub(super) fn importing(&self, _root: &Path) -> bool {
        false
    }
    pub(super) fn left_to_import(&self) -> usize {
        0
    }
    pub(super) fn hand_over_import(&self, _from: Id, _to: Id) {}
    pub(super) fn pump_import(&self) -> Option<Duration> {
        None
    }
}
