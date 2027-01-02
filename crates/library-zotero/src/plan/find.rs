//! An attachment's file: where it is on this disk, what it is called, and what kind it is.

use crate::names;
use crate::source::{BASE, Attachment, Held, Location};
use lanti_library::FileKind;
use std::path::{Path, PathBuf};

/// Kinds of file that go into `assets/` whatever Zotero says they are: media, what goes with
/// them, and saved web pages. Papers and data stay attachments.
pub(super) const ASSET_EXT: &[&str] = &[
    "mp4", "m4v", "mov", "mkv", "webm", "avi", "wmv", "flv", "mpg", "mpeg", "ogv", "3gp", "mp3", "m4a", "m4b", "aac", "wav", "flac", "ogg", "oga", "opus", "aiff", "aif", "wma", "srt", "vtt", "ass", "lrc", "png", "jpg", "jpeg", "gif", "webp", "svg", "bmp", "heic", "avif", "tif", "tiff", "html", "htm", "xhtml",
    "mhtml", "mht", "webarchive", "md",
];

/// Titles Zotero and its translators give a file, which say less than its name.
pub(super) const PLAIN_TITLES: &[&str] = &["pdf", "epub", "full text", "full text pdf", "fulltext", "full-text pdf", "snapshot", "submitted version", "accepted version", "published version", "attachment", "video", "audio", "image", "preprint pdf", "arxiv.org snapshot", "arxiv fulltext pdf"];

/// A PDF or a book, when it is one: what is read here.
pub(super) fn kind(a: &Attachment, name: &str) -> Option<FileKind> {
    let is = |mime: &str, kind: FileKind| (a.mime == mime || names::split(name).1.eq_ignore_ascii_case(kind.ext())).then_some(kind);
    is("application/pdf", FileKind::Pdf).or_else(|| is("application/epub+zip", FileKind::Epub))
}

pub(super) fn is_html(a: &Attachment, name: &str) -> bool {
    a.mime == "text/html" || a.mime == "application/xhtml+xml" || matches!(names::split(name).1.to_ascii_lowercase().as_str(), "html" | "htm" | "xhtml")
}

pub(super) fn web(url: &str) -> Option<String> {
    let u = url.trim();
    let scheme = u.get(..8).unwrap_or(u).to_ascii_lowercase();
    (scheme.starts_with("http://") || scheme.starts_with("https://")).then(|| u.to_string())
}

/// The last part of a path written on any system.
pub(super) fn last_part(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

impl Attachment {
    /// Its file's name, of a path as Zotero has it.
    pub(super) fn file_name(&self) -> &str {
        last_part(self.path.trim_prefix("storage:").trim_prefix(BASE))
    }
}

/// Every file under `dir` by relative path but the hidden ones (Zotero's own notes on the file:
/// `.zotero-ft-cache`) and anything reached through a link.
fn files_in(dir: &Path, prefix: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let name = e.file_name();
        let Ok(t) = e.file_type() else { continue };
        if name.as_encoded_bytes().starts_with(b".") {
            continue;
        }
        let rel = prefix.join(&name);
        if t.is_dir() && depth < 16 {
            files_in(&e.path(), &rel, depth + 1, out);
        } else if !t.is_dir() && !t.is_symlink() {
            out.push(rel);
        }
    }
}

/// Where an attachment's file is, its name, and the others in its folder.
#[derive(Default)]
pub(super) struct Found {
    /// `None` when it isn't on this disk, or is somewhere that isn't looked in: then `why`.
    pub(super) from: Option<PathBuf>,
    pub(super) name: String,
    pub(super) rest: Vec<PathBuf>,
    pub(super) why: String,
}

impl Found {
    fn missing(name: &str, why: impl Into<String>) -> Found {
        Found { name: name.to_string(), why: why.into(), ..Found::default() }
    }
}

pub(super) fn find(a: &Attachment, at: &Location) -> Found {
    let name = a.file_name();
    let called = if name.is_empty() { a.title.trim() } else { name };
    let gone = || Found::missing(name, format!("{called} isn't on this computer"));
    if a.held == Held::Linked {
        let path = match a.path.strip_prefix(BASE) {
            Some(rel) => match &at.linked_base {
                Some(b) => b.join(rel.replace('\\', "/")),
                None => return Found::missing(name, format!("{rel} is a linked file, and Zotero has no folder set for those")),
            },
            None => PathBuf::from(&a.path),
        };
        // The person's own link to a file is followed; a folder or a device is no attachment.
        if !std::fs::metadata(&path).is_ok_and(|m| m.is_file()) {
            return gone();
        }
        return Found { from: Some(path), name: name.to_string(), ..Found::default() };
    }
    // A name only: one with a path in it (a shared library's database could hold one) must
    // not reach outside the attachment's own folder.
    let key_ok = !a.object.key.is_empty() && a.object.key.bytes().all(|b| b.is_ascii_alphanumeric());
    if !key_ok || name == ".." || name == "." {
        return Found::missing("", format!("{:?} isn't a stored file's name", a.path));
    }
    // `storage` itself can be a link of the person's, to a larger disk. Zotero makes none inside
    // it, and one in a data folder someone else made could lead anywhere.
    let linked = |p: &Path| std::fs::symlink_metadata(p).is_ok_and(|m| m.is_symlink());
    let dir = at.data.join("storage").join(&a.object.key);
    let own = dir.join(name);
    if linked(&dir) || (!name.is_empty() && linked(&own)) {
        return Found::missing(name, format!("{called} is a link to somewhere else in Zotero's storage folder, and isn't followed"));
    }
    let mut all = Vec::new();
    files_in(&dir, Path::new(""), 0, &mut all);
    all.sort();
    if !name.is_empty() && std::fs::metadata(&own).is_ok_and(|m| m.is_file()) {
        all.retain(|r| *r != Path::new(name));
        return Found { from: Some(own), name: name.to_string(), rest: all, ..Found::default() };
    }
    // Zotero looks for the name in the other Unicode form too, and a file renamed by hand is
    // still the only one there.
    match all.as_slice() {
        [one] => Found { from: Some(dir.join(one)), name: one.to_string_lossy().into_owned(), ..Found::default() },
        _ => gone(),
    }
}
