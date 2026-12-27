//! Why something failed, in the interface's language. The library's errors are English, for the
//! CLI, logs and agents; what the system refuses (no permission, a full or read-only disk, a file
//! that's gone) is the part a person meets and can do something about, so it is said in words
//! here. The rest keeps the library's own message.

use super::backend::jobs;
use lanti_library::{Error, key};
use reader_i18n::t;
use std::io::ErrorKind;
use std::path::Path;

/// `e` in words, or its own message.
pub fn why(e: &Error) -> String {
    known(e).unwrap_or_else(|| e.message.clone())
}

/// `e` in words, or its own message after the file it is about.
pub fn why_at(e: &Error) -> String {
    known(e).unwrap_or_else(|| e.to_string())
}

/// An I/O error at `path`, as [`why`].
pub fn why_io(path: &Path, e: std::io::Error) -> String {
    why(&Error::io(path, e))
}

/// `e` in words, when it is one of those said here: for where the library's own words (English, a
/// path) have no place, such as under a field.
pub fn known(e: &Error) -> Option<String> {
    match e.code {
        jobs::PANICKED => return Some(t::library_why_broke(crate::i18n::display_name())),
        "invalid_project" => return e.path.as_deref().map(|p| t::library_why_project_file(name(p))),
        "project_busy" => return Some(t::library_why_busy().to_string()),
        "not_a_pdf" => return e.path.as_deref().filter(|p| p.is_file()).map(|p| t::drive_not_pdf(name(p))),
        "read_only_file" => return e.path.as_deref().map(|p| t::library_why_read_only_file(name(p))),
        "no_such_item" | "no_such_collection" => return e.path.as_deref().map(|p| t::library_why_gone(name(p))),
        _ => {}
    }
    let path = e.path.as_deref();
    let of = |p: Option<&Path>| p.map(name).unwrap_or_default();
    if e.is_in_use() {
        return Some(t::library_why_in_use(of(path)));
    }
    let kind = std::io::Error::from_raw_os_error(e.os_error?).kind();
    // What's refused is the folder, for something that was to be made in it.
    let refused = || of(path.map(|p| p.parent().filter(|_| p.symlink_metadata().is_err_and(|e| e.kind() == ErrorKind::NotFound)).unwrap_or(p)));
    Some(match kind {
        ErrorKind::PermissionDenied if e.is_privacy() => t::library_why_privacy(crate::i18n::display_name(), refused()),
        ErrorKind::PermissionDenied => t::library_why_denied(crate::i18n::display_name(), refused()),
        ErrorKind::StorageFull | ErrorKind::QuotaExceeded => t::library_why_full().to_string(),
        ErrorKind::ReadOnlyFilesystem => t::library_why_read_only().to_string(),
        ErrorKind::NotFound => t::library_why_gone(of(path)),
        _ => return None,
    })
}

/// Why `typed` can't be a citation key (the library's `invalid_key`), for under the field: only what
/// is wrong with this one.
pub fn not_a_key(typed: &str) -> String {
    if typed.len() > key::MAX_LEN {
        t::library_key_too_long(key::MAX_LEN as u64)
    } else if typed.ends_with('.') {
        t::library_key_dot().to_string()
    } else if key::is_reserved(typed) {
        t::library_key_reserved(typed)
    } else {
        t::library_key_invalid().to_string()
    }
}

/// The file's or folder's name; the folder's for a hidden temporary file in it, which the person
/// never sees.
fn name(path: &Path) -> String {
    let shown = |p: &Path| p.file_name().map(|n| n.to_string_lossy().into_owned()).filter(|n| !n.starts_with('.'));
    shown(path).or_else(|| path.parent().and_then(shown)).unwrap_or_else(|| path.display().to_string())
}
