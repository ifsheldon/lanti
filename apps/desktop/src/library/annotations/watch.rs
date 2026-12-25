//! The annotation files and attachments that tabs show, watched.

use crate::library::backend::watched_files::WatchedFiles;
use crate::windows;
use lanti_library::item::ANNOTATION_FILE;
use std::path::PathBuf;
use std::time::Duration;

/// A change an agent makes shows within this.
const EVERY: Duration = Duration::from_millis(250);

pub(super) static FILES: WatchedFiles = WatchedFiles::new("annotation-watch", EVERY, false);

/// What a window's tabs were last looked at for.
#[derive(Default)]
pub struct Followed {
    /// The attachments they show.
    pub(super) attachments: Vec<PathBuf>,
    /// The revision of the open projects' items (`Backend::revision`) at the last `check_moved`.
    pub(super) rev: Option<u64>,
}

/// Window `id` shows these attachments: they and their annotation files are watched. The attachment
/// is for its going, renamed or moved from outside (`check_moved`).
pub(super) fn shows(id: windows::Id, attachments: &[PathBuf]) {
    FILES.show(id, attachments.iter().flat_map(|a| [a.with_file_name(ANNOTATION_FILE), a.clone()]).collect());
}

pub fn window_closed(id: windows::Id) {
    shows(id, &[]);
}
