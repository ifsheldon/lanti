//! One item: a folder holding `ref.bib`, named by its citation key (spec 4.1, 4.2).

use crate::annotation::AnnotationFile;
use crate::bibtex::{self, Entry};
use crate::fsio::{read_opt, read_with_time, write_atomic};
use crate::lock::{Lock, LockEntry};
use crate::metadata::Metadata;
use crate::project::Project;
use crate::scan::{Changed, Places};
use crate::{Collection, Error, ErrorKind, FileKind, Result};
use std::path::{Path, PathBuf};

pub const BIB_FILE: &str = "ref.bib";
pub const METADATA_FILE: &str = "metadata.toml";
pub const LOCK_FILE: &str = "lock.toml";
pub const ANNOTATION_FILE: &str = "annotation.jsonc";
pub const ASSETS_DIR: &str = "assets";
/// An attachment's OCR result sits beside it: `<attachment>.ocr.json`.
pub const OCR_SUFFIX: &str = ".ocr.json";

/// An item's own files: never attachments.
pub fn is_item_file(name: &str) -> bool {
    matches!(name, BIB_FILE | METADATA_FILE | LOCK_FILE | ANNOTATION_FILE) || name.ends_with(OCR_SUFFIX)
}

/// The item folder `path` is an attachment in, and its file name: a file directly in a folder
/// holding `ref.bib` (spec 2: that makes it an item), not one of the item's own files (spec 4.6:
/// every other file there is an attachment), and either inside one of a project's reference
/// directories (the nearest folder above holding the marker file `marker`, which the caller
/// names, says which they are) or, anywhere else, in a folder that holds `metadata.toml` too: an
/// item folder copied out on its own (sent to a colleague) still opens with its annotations and
/// keeps its PDF unchanged. What the commands refuse to write and the app opens with its
/// annotations in the item's file (spec 6).
///
/// `ref.bib` alone outside the reference directories is not enough: a LaTeX paper's folder has
/// `ref.bib` next to `paper.pdf`, often inside a project that is also the paper's repository
/// (`paper/main.pdf`), and treating that PDF as a library attachment would refuse every save of
/// it. `metadata.toml` is written by ingest into every item and has no other common use.
///
/// The project is looked for above the path as given (made absolute, links not followed) and
/// above the real one: a reference directory may be a link out of the project (`refs ->
/// ../ext`), and then only the path as given passes the marker. The folder is in a reference
/// directory when either spelling of it is below either spelling of one.
///
/// Cost: for a file beside a `ref.bib` inside a project, one read and parse of the marker file
/// (tens of bytes) and one `canonicalize` per reference directory, on top of the `stat`s up the
/// path that finding the marker already took; any other file costs what it did.
pub fn attachment_of(path: &Path, marker: &str) -> Option<(PathBuf, String)> {
    let real = crate::fsio::real(path).ok()?;
    if !real.is_file() {
        return None;
    }
    let dir = real.parent()?;
    let name = real.file_name()?.to_string_lossy().into_owned();
    if name.starts_with('.') || is_item_file(&name) || !is_item(dir) {
        return None;
    }
    in_library(path, dir, marker).then(|| (dir.to_path_buf(), name))
}

/// Whether `path` is one of the files the library itself keeps, there yet or not: an item's own
/// ([`is_item_file`]), in a folder that is an item by [`attachment_of`]'s rules, or a link's
/// `link.toml`; or a project's marker file. So is a `ref.bib` or a `link.toml` in a collection's
/// folder: it would make an item or a link of that, and all in it would be gone from the
/// library. What a command's `-o` never writes.
pub fn is_own_file(path: &Path, marker: &str) -> bool {
    let real = crate::fsio::real(path).ok().or_else(|| {
        let given = std::path::absolute(path).ok()?;
        Some(given.parent()?.canonicalize().ok()?.join(given.file_name()?))
    });
    // Without case: on macOS and Windows `REF.BIB`, not there yet, would be that file.
    let Some((dir, name)) = real.as_deref().and_then(|r| Some((r.parent()?, r.file_name()?.to_string_lossy().to_ascii_lowercase()))) else { return false };
    if name == marker.to_ascii_lowercase() {
        return dir.join(marker).is_file();
    }
    let link = name == crate::link::LINK_FILE;
    if if link { crate::link::is_leaf(dir) } else { is_item_file(&name) && is_item(dir) } {
        return in_library(path, dir, marker);
    }
    (link || name == BIB_FILE) && spellings(path, dir).iter().any(|d| project_above(d, marker).is_some_and(|p| Places::new(&p).changed(d, |_| false) == Changed::Collection))
}

/// The item whose own PDF or book a new file at `path` would be by its name (`<key>.pdf`, `<key>.epub`):
/// written by a command's `-o`, it would be the item's from then on, unlisted, and come before the one
/// it has. `None` when something is there ([`attachment_of`] tells what).
pub fn main_at(path: &Path, marker: &str) -> Option<String> {
    let given = std::path::absolute(path).ok().filter(|p| !p.exists())?;
    let (dir, name) = (given.parent()?.canonicalize().ok()?, given.file_name()?.to_string_lossy().into_owned());
    let key = dir.file_name()?.to_string_lossy().into_owned();
    let own = FileKind::of_name(&name).is_some() && given.file_stem().is_some_and(|s| crate::key::same(&s.to_string_lossy(), &key));
    (own && is_item(&dir) && in_library(path, &dir, marker)).then_some(key)
}

/// Whether the folder `dir` is an item now (holds `ref.bib`).
pub(crate) fn is_item(dir: &Path) -> bool {
    dir.join(BIB_FILE).is_file()
}

/// The folder `dir`, which `path` leads into, by its real path and as given.
fn spellings(path: &Path, dir: &Path) -> Vec<PathBuf> {
    let given = std::path::absolute(path).ok().and_then(|g| Some(g.parent()?.to_path_buf())).filter(|g| g != dir);
    std::iter::once(dir.to_path_buf()).chain(given).collect()
}

/// The project the folder `dir` is in.
fn project_above(dir: &Path, marker: &str) -> Option<Project> {
    Project::open(dir.ancestors().skip(1).find(|a| a.join(marker).is_file())?, marker).ok()
}

/// Whether the item folder `dir`, which `path` leads into, is one of the library's
/// ([`attachment_of`]).
fn in_library(path: &Path, dir: &Path, marker: &str) -> bool {
    let dirs = spellings(path, dir);
    let below = |d: &Path| dirs.iter().any(|x| x != d && x.starts_with(d));
    let in_refs = |p: Project| p.refs_dirs().iter().any(|(_, d)| below(d) || d.canonicalize().is_ok_and(|c| below(&c)));
    dirs.iter().any(|d| project_above(d, marker).is_some_and(in_refs)) || dir.join(METADATA_FILE).is_file()
}

/// A file that wouldn't read: which, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileError {
    pub file: String,
    pub message: String,
    /// The system's own number for it, when the system said no.
    pub os_error: Option<i32>,
}

impl FileError {
    fn new(file: &str, message: impl Into<String>) -> FileError {
        FileError { file: file.to_string(), message: message.into(), os_error: None }
    }
}

/// What a scanned library keeps of an item: what lists, search and the table need. Every
/// edit reads the file it changes again from disk (`Metadata::parse`, `Lock::parse`,
/// `AnnotationFile::parse`), so it starts from what is there now, and the annotations, which
/// can run to thousands per item, stay out of memory until a document is opened. (Keeping the
/// parsed files took 21.7 KB an item, 108 MB for 5000 items with five annotations each; this
/// takes 5.9 KB, `lib list` measured.)
#[derive(Clone, Debug, Default)]
pub struct Item {
    /// The folder's name.
    pub key: String,
    pub dir: PathBuf,
    /// The reference directory it is in, as the project names it (`refs`).
    pub refs: String,
    /// The collection folders between the reference directory and the item.
    pub collection: Collection,
    /// The other collections it is in, by its links there ([`crate::link`]), sorted. Known to a
    /// scan, which has read the links; an item loaded alone has none.
    pub links: Vec<Collection>,
    /// The item is another project's, here by a link: `refs` and `collection` are the first
    /// link's, `dir` is the item's own folder, there.
    pub outside: bool,
    /// `None` when `ref.bib` doesn't read (see `errors`).
    pub bib: Option<Entry>,
    /// From `metadata.toml`.
    pub tags: Vec<String>,
    pub track: Vec<String>,
    pub added: Option<String>,
    /// When `ref.bib` or `metadata.toml` last changed on disk (Unix seconds): the files' own time,
    /// so a fresh git checkout says when it was made.
    pub modified: Option<i64>,
    /// `metadata.toml` says ingest left it to be completed.
    pub incomplete: bool,
    /// `metadata.toml`'s `provisional-key`: the key was made before the data was known, and the
    /// key the data gives is offered (`rename::suggested`).
    pub provisional_key: bool,
    /// `lock.toml`'s entries.
    pub lock: Vec<LockEntry>,
    pub annotation_count: usize,
    pub unlocated_count: usize,
    /// Files at the top of the folder other than the item's own (`ref.bib`, `*.ocr.json`...),
    /// sorted: the attachments on disk.
    pub files: Vec<String>,
    pub(crate) has_assets: bool,
    /// Which of `metadata.toml`, `lock.toml` and `annotation.jsonc` are there.
    pub has_metadata: bool,
    pub(crate) has_lock: bool,
    pub(crate) has_annotations: bool,
    /// Files that are there but don't read; what they'd give is empty above.
    pub errors: Vec<FileError>,
}

/// An attachment as `show` reports it: listed in `lock.toml`, on disk, or both.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Attachment {
    pub name: String,
    pub on_disk: bool,
    pub locked: bool,
    pub hash: Option<String>,
    pub url: Option<String>,
    /// The main attachment ([`Item::main_attachment`]).
    pub primary: bool,
}

impl Item {
    /// The item of the folder `dir`, with nothing known of it yet but where it is.
    fn at(dir: PathBuf, refs: &str, collection: Collection) -> Item {
        Item { key: dir.file_name().map_or_default(|n| n.to_string_lossy().into_owned()), dir, refs: refs.to_string(), collection, ..Item::default() }
    }

    /// Read one item's folder. Never fails: what doesn't read is in `errors`, so a scan shows
    /// every item and `check` says what is wrong.
    pub fn load(dir: &Path, refs: &str, collection: Collection) -> Item {
        let mut item = Item::at(dir.to_path_buf(), refs, collection);
        let mut err = |file: &str, message: String| item.errors.push(FileError::new(file, message));
        let mut refused: Vec<FileError> = Vec::new();
        // Which of the item's own files the listing saw: one not there isn't opened (an `open`
        // that fails costs as much as one that works). All of them when the folder didn't list.
        let mut seen = [true; 4];
        const OWN: [&str; 4] = [BIB_FILE, METADATA_FILE, LOCK_FILE, ANNOTATION_FILE];
        match std::fs::read_dir(dir) {
            Ok(rd) => {
                seen = [false; 4];
                for e in rd.flatten() {
                    let name = e.file_name();
                    let name = name.to_string_lossy();
                    if name.starts_with('.') {
                        continue;
                    }
                    let is_dir = match e.file_type() {
                        Ok(t) if t.is_symlink() => std::fs::metadata(e.path()).is_ok_and(|m| m.is_dir()),
                        Ok(t) => t.is_dir(),
                        Err(_) => false,
                    };
                    if is_dir {
                        item.has_assets |= name == ASSETS_DIR;
                    } else if let Some(k) = OWN.iter().position(|o| *o == name) {
                        seen[k] = true;
                    } else if !is_item_file(&name) {
                        item.files.push(name.into_owned());
                    }
                }
            }
            Err(e) => refused.push(FileError { os_error: e.raw_os_error(), ..FileError::new(".", e.to_string()) }),
        }
        item.files.sort();
        let mut modified = None;
        let mut read = |name: &str| {
            if !seen[OWN.iter().position(|o| *o == name).unwrap_or(0)] {
                return Ok(None);
            }
            let (text, at) = read_with_time(&dir.join(name)).map_err(|e| FileError { os_error: e.os_error, ..FileError::new(name, e.message) })?.unzip();
            if matches!(name, BIB_FILE | METADATA_FILE) {
                modified = modified.max(at.flatten());
            }
            Ok(text)
        };
        match read(BIB_FILE) {
            Ok(Some(s)) => match Entry::parse_one(&s) {
                Ok(e) => item.bib = Some(e),
                Err(e) => err(BIB_FILE, e.to_string()),
            },
            Ok(None) => err(BIB_FILE, "missing".into()),
            Err(e) => refused.push(e),
        }
        match read(METADATA_FILE) {
            Ok(Some(s)) => {
                item.has_metadata = true;
                match Metadata::parse(&s) {
                    Ok(m) => (item.tags, item.track, item.added, item.incomplete, item.provisional_key) = (m.tags(), m.track(), m.added(), m.incomplete(), m.provisional_key()),
                    Err(e) => err(METADATA_FILE, e),
                }
            }
            Ok(None) => {}
            Err(e) => refused.push(e),
        }
        match read(LOCK_FILE) {
            Ok(Some(s)) => {
                item.has_lock = true;
                match Lock::parse(&s) {
                    Ok(l) => item.lock = l.entries(),
                    Err(e) => err(LOCK_FILE, e),
                }
            }
            Ok(None) => {}
            Err(e) => refused.push(e),
        }
        match read(ANNOTATION_FILE) {
            Ok(Some(s)) => {
                item.has_annotations = true;
                match AnnotationFile::parse(&s) {
                    Ok(a) => (item.annotation_count, item.unlocated_count) = (a.annotations.len(), a.annotations.iter().filter(|a| a.unlocated()).count()),
                    Err(e) => err(ANNOTATION_FILE, e),
                }
            }
            Ok(None) => {}
            Err(e) => refused.push(e),
        }
        item.errors.extend(refused);
        item.modified = modified;
        item
    }

    /// The item ingest just wrote into `dir`, from what it wrote rather than read back: the text
    /// of its `ref.bib` (parsed as [`Item::load`] parses it, so the entry is the file's), its
    /// metadata and lock as written, and the attachments put in the folder. What `load` would
    /// give for a new folder holding only those (no assets, no annotations).
    pub fn written(dir: PathBuf, refs: &str, collection: Collection, bib_text: &str, meta: &Metadata, lock: Option<&Lock>, mut files: Vec<String>) -> Item {
        files.sort();
        let mut errors = Vec::new();
        let bib = Entry::parse_one(bib_text).inspect_err(|e| errors.push(FileError::new(BIB_FILE, e.to_string()))).ok();
        Item {
            bib,
            tags: meta.tags(),
            track: meta.track(),
            added: meta.added(),
            modified: Some(crate::time::now()),
            incomplete: meta.incomplete(),
            provisional_key: meta.provisional_key(),
            lock: lock.map_or_default(Lock::entries),
            files,
            has_metadata: true,
            has_lock: lock.is_some(),
            errors,
            ..Item::at(dir, refs, collection)
        }
    }

    /// An item that isn't on disk (yet): what a dry run of ingest would make, so the inputs after
    /// it in one call see it.
    pub fn in_memory(dir: PathBuf, refs: &str, collection: Collection, bib: Entry, lock: Vec<LockEntry>, tags: Vec<String>) -> Item {
        Item {
            bib: Some(bib),
            tags,
            files: lock.iter().filter(|e| !e.is_asset() && e.hash.is_some()).map(|e| e.name.clone()).collect(),
            has_lock: !lock.is_empty(),
            lock,
            has_metadata: true,
            ..Item::at(dir, refs, collection)
        }
    }

    /// Every collection it is in: its own, then its links'.
    pub fn collections(&self) -> impl Iterator<Item = &Collection> {
        std::iter::once(&self.collection).chain(&self.links)
    }

    /// Where it is in the collection `within` or one below it: its own place before a link's.
    /// `None` when it isn't in it.
    pub fn place_in(&self, within: &Collection) -> Option<&Collection> {
        self.collections().find(|c| c.starts_with(within))
    }

    /// Whether what shows in the collection `within` is a link, the item itself being elsewhere.
    pub fn is_linked_in(&self, within: &Collection) -> bool {
        self.place_in(within).is_some() && (self.outside || !self.collection.starts_with(within))
    }

    /// The folder relative to the project root, `/`-separated.
    pub fn rel_dir(&self) -> String {
        let mut s = self.refs.clone();
        for part in self.collection.iter().chain([&self.key]) {
            s.push('/');
            s.push_str(part);
        }
        s
    }

    /// Whether a file of `kind` given to it is its attachment: it has none of the kind, or only one
    /// that was never downloaded (listed with its address and no hash). A book may come beside a PDF,
    /// and a PDF beside a book.
    pub fn wants(&self, kind: FileKind) -> bool {
        !self.has(kind)
    }

    /// Whether it has nothing to read, neither a PDF nor a book.
    pub fn is_bare(&self) -> bool {
        !FileKind::ALL.into_iter().any(|k| self.has(k))
    }

    /// Whether a file of `kind` is among its attachments, or was.
    fn has(&self, kind: FileKind) -> bool {
        self.files.iter().any(|f| FileKind::of_name(f) == Some(kind)) || self.lock.iter().any(|e| !e.is_asset() && e.hash.is_some() && FileKind::of_name(&e.name) == Some(kind))
    }

    /// Attachments: those `lock.toml` lists (in its order), then files on disk it doesn't.
    pub fn attachments(&self) -> Vec<Attachment> {
        let main = self.main_attachment();
        let mut out: Vec<Attachment> = self
            .lock
            .iter()
            .filter(|e| !e.is_asset())
            .map(|e| Attachment { on_disk: self.files.contains(&e.name), locked: true, primary: Some(e.name.as_str()) == main, name: e.name.clone(), hash: e.hash.clone(), url: e.url.clone() })
            .collect();
        for f in &self.files {
            if !out.iter().any(|a| &a.name == f) {
                out.push(Attachment { name: f.clone(), on_disk: true, locked: false, hash: None, url: None, primary: Some(f.as_str()) == main });
            }
        }
        out
    }

    /// The item's main attachment, by name: what `@KEY` names, what the app opens from a row,
    /// whose reading status a row shows and what completing an item recognises, so all four
    /// always agree. `<key>.pdf` when the item has it (spec 4.2, 11.1); without it, the item's
    /// first PDF by name; without a PDF, the same of its books (EPUB); `None` when it has neither.
    ///
    /// The fallback keeps an item usable whose files don't carry its key: a folder renamed by
    /// hand, or brought in from elsewhere with `paper.pdf`. By name, not `lock.toml`'s order or
    /// what happens to be on disk, so every caller picks the same file whatever is fetched.
    ///
    /// Listed in `lock.toml` or on disk alike: a main attachment that isn't on disk (left out of
    /// version control) is still the main one, so opening it says it is missing and points at
    /// `lib fetch` instead of quietly opening another PDF, and the row's reading status (kept by
    /// its hash, which `lock.toml` has) doesn't change when it is fetched. Only a PDF that was never
    /// downloaded gives way to a book that is there.
    pub fn main_attachment(&self) -> Option<&str> {
        FileKind::ALL.into_iter().filter(|k| self.has(*k)).chain(FileKind::ALL).find_map(|k| self.main_of(k))
    }

    /// The main attachment of `kind`, by name: what one of the kind is to an item that has both.
    pub fn main_of(&self, kind: FileKind) -> Option<&str> {
        let attachments = self.files.iter().map(String::as_str).chain(self.lock.iter().filter(|e| !e.is_asset()).map(|e| e.name.as_str()));
        let by_key = |n: &str| n.strip_suffix(kind.ext()).and_then(|n| n.strip_suffix('.')) == Some(self.key.as_str());
        attachments.filter(|n| FileKind::of_name(n) == Some(kind)).min_by_key(|n| (!by_key(n), *n))
    }

    /// The main attachment's name, when it was on disk at the scan.
    pub(crate) fn main_here(&self) -> Option<&str> {
        self.main_attachment().filter(|n| self.files.iter().any(|f| f == n))
    }

    /// The main attachment, when it was on disk at the scan.
    pub fn main_on_disk(&self) -> Option<PathBuf> {
        self.main_here().map(|n| self.dir.join(n))
    }

    /// The attachments' content hashes, as `lock.toml` lists them.
    pub(crate) fn hashes(&self) -> impl Iterator<Item = &str> {
        self.lock.iter().filter(|e| !e.is_asset()).filter_map(|e| e.hash.as_deref())
    }

    /// The main attachment's hash, as `lock.toml` has it: what the app's state is kept under
    /// (spec 8). `None` without one, or with one `lock.toml` doesn't hash.
    pub fn main_hash(&self) -> Option<&str> {
        let main = self.main_attachment()?;
        self.lock.iter().find(|e| e.name == main)?.hash.as_deref()
    }
}

impl Item {
    /// Whether the item has this attachment (listed or on disk).
    pub fn has_attachment(&self, name: &str) -> bool {
        self.files.iter().any(|f| f == name) || self.lock.iter().any(|e| e.name == name && !e.is_asset())
    }

    /// The annotation file, read now (`None` when there is none).
    pub(crate) fn read_annotations(&self) -> Result<Option<AnnotationFile>> {
        read_annotations(&self.dir)
    }

    /// `metadata.toml` read now, for an edit (an empty one when there is none).
    pub fn read_metadata(&self) -> Result<Metadata> {
        read_metadata(&self.dir)
    }

    /// `ref.bib`'s text and entry, read now.
    pub(crate) fn read_bib(&self) -> Result<(String, Entry)> {
        read_bib(&self.dir)
    }

    /// Every file under `assets/`, relative to it, `/`-separated, sorted.
    pub fn assets(&self) -> Vec<String> {
        let mut out = Vec::new();
        if self.has_assets {
            walk(&self.dir.join(ASSETS_DIR), "", &mut out);
        }
        out.sort();
        out
    }
}

fn walk(dir: &Path, prefix: &str, out: &mut Vec<String>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        let rel = if prefix.is_empty() { name } else { format!("{prefix}/{name}") };
        match e.file_type() {
            Ok(t) if t.is_dir() => walk(&e.path(), &rel, out),
            Ok(_) => out.push(rel),
            Err(_) => {}
        }
    }
}

/// One of the item's files in `dir`, read and parsed now: `None` when it isn't there, an
/// `Unparseable` error at the file when it doesn't parse. What every edit starts from.
fn read_parsed<T>(dir: &Path, name: &str, parse: impl FnOnce(&str) -> std::result::Result<T, String>) -> Result<Option<T>> {
    let path = dir.join(name);
    match read_opt(&path)? {
        Some(s) => parse(&s).map(Some).map_err(|e| Error::new(ErrorKind::Unparseable, e).at(&path)),
        None => Ok(None),
    }
}

/// The annotation file in the item folder `dir`, read now (`None` when there is none).
pub(crate) fn read_annotations(dir: &Path) -> Result<Option<AnnotationFile>> {
    read_parsed(dir, ANNOTATION_FILE, AnnotationFile::parse)
}

/// `metadata.toml` in `dir` read now, for an edit (an empty one when there is none).
pub fn read_metadata(dir: &Path) -> Result<Metadata> {
    Ok(read_parsed(dir, METADATA_FILE, Metadata::parse)?.unwrap_or_default())
}

/// `lock.toml` in `dir` read now, for an edit (an empty one when there is none).
pub fn read_lock(dir: &Path) -> Result<Lock> {
    Ok(read_parsed(dir, LOCK_FILE, Lock::parse)?.unwrap_or_else(Lock::new))
}

/// `ref.bib` in `dir`: its text and entry, read now.
pub fn read_bib(dir: &Path) -> Result<(String, Entry)> {
    read_parsed(dir, BIB_FILE, |s| Entry::parse_one(s).map(|e| (s.to_string(), e)).map_err(|e| e.to_string()))?.ok_or_else(|| Error::new(ErrorKind::Unparseable, "missing").at(dir.join(BIB_FILE)))
}

/// Write an item's `ref.bib`: the entry in the canonical form, and whatever the file has around it
/// (comments: spec 4.4) where it was.
pub fn write_bib(dir: &Path, entry: &Entry) -> Result<()> {
    let path = dir.join(BIB_FILE);
    let now = read_opt(&path)?.unwrap_or_default();
    write_atomic(&path, bib_text(&now, entry).as_bytes())
}

/// `entry` as a `ref.bib` has it that is `now` so far.
pub(crate) fn bib_text(now: &str, entry: &Entry) -> String {
    let text = entry.to_canonical();
    if let [e] = bibtex::parse_loose(now).entries.as_slice()
        && let (Some(before), Some(after)) = (now.get(..e.span.0), now.get(e.span.1..))
        && !(before.trim().is_empty() && after.trim().is_empty())
    {
        return format!("{before}{}{after}", text.trim_end());
    }
    text
}

pub fn write_metadata(dir: &Path, m: &Metadata) -> Result<()> {
    write_atomic(&dir.join(METADATA_FILE), m.to_string().as_bytes())
}

pub fn write_lock(dir: &Path, l: &Lock) -> Result<()> {
    write_atomic(&dir.join(LOCK_FILE), l.to_string().as_bytes())
}

/// Refused (`InvalidArgument`) with a number that isn't finite: it wouldn't read again.
pub fn write_annotations(dir: &Path, a: &AnnotationFile) -> Result<()> {
    crate::annotate::check_numbers(&a.annotations)?;
    write_atomic(&dir.join(ANNOTATION_FILE), a.to_string().as_bytes())
}
