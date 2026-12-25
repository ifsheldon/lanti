//! Import from Zotero in the browser build: no disk to read Zotero's library from, or to import
//! it to. The names the rest of the library uses, doing nothing; the real module is
//! src/library/ingest/zotero.rs.

use crate::app::App;
use crate::library::backend::Backend;
use crate::windows::Id;
use rune::{El, Tx};
use rune_kit::Kit;
use std::path::Path;
use std::time::Duration;

pub struct Import;

pub fn start(_s: &mut App, _tx: &mut Tx) {}
pub fn from_welcome(_s: &mut App) {}
pub fn find() {}
pub fn here() -> bool {
    false
}
pub fn news() -> bool {
    false
}
pub fn button(_k: &Kit) -> Option<El> {
    None
}
pub fn layer(_s: &App, _k: &Kit, _layer: &mut Vec<El>) {}
pub fn on_quit(_backend: &Backend) {}

impl Backend {
    pub(in crate::library) fn importing(&self, _root: &Path) -> bool {
        self.import.borrow().is_some()
    }
    pub(in crate::library) fn left_to_import(&self) -> usize {
        0
    }
    pub(in crate::library) fn hand_over_import(&self, _from: Id, _to: Id) {}
    pub(in crate::library) fn pump_import(&self) -> Option<Duration> {
        None
    }
}
