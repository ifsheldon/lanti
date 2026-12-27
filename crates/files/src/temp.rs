//! A hidden name for a file or folder on its way to its place.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static TEMP: AtomicU64 = AtomicU64::new(0);

/// What every such name ends in. Who cleans up after a killed program knows them by it, and by
/// what they start with.
pub const END: &str = ".tmp";

/// A hidden name in `dir` no one else uses, for `what`.
pub fn temp_in(dir: &Path, what: &str) -> PathBuf {
    dir.join(format!(".{what}-{}-{}{END}", std::process::id(), TEMP.fetch_add(1, Ordering::Relaxed)))
}
