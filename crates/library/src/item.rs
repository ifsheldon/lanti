//! One item: a folder holding `ref.bib`, named by its citation key (spec 4.1, 4.2).

use crate::annotation::AnnotationFile;
use crate::bibtex::Entry;
use crate::fsio::{read_opt, write_atomic};
use crate::lock::{Lock, LockEntry};
use crate::metadata::Metadata;
use crate::{Error, Result};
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
    let real = path.canonicalize().ok()?;
    if !real.is_file() {
        return None;
    }
    let dir = real.parent()?;
    let name = real.file_name()?.to_string_lossy().into_owned();
    if name.starts_with('.') || is_item_file(&name) || !dir.join(BIB_FILE).is_file() {
        return None;
    }
    let given = std::path::absolute(path).ok();
    let given_dir = given.as_deref().and_then(Path::parent).filter(|g| *g != dir);
    let dirs: Vec<&Path> = std::iter::once(dir).chain(given_dir).collect();
    let below = |d: &Path| dirs.iter().any(|x| *x != d && x.starts_with(d));
    let in_refs = |from: &Path| {
        let Some(root) = from.ancestors().skip(1).find(|a| a.join(marker).is_file()) else { return false };
        let Ok(p) = crate::project::Project::open(root, marker) else { return false };
        p.refs_dirs().iter().any(|(_, d)| below(d) || d.canonicalize().is_ok_and(|c| below(&c)))
    };
    (dirs.iter().any(|d| in_refs(d)) || dir.join(METADATA_FILE).is_file()).then(|| (dir.to_path_buf(), name))
}

/// A file that wouldn't read: which, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileError {
    pub file: String,
    pub message: String,
}

/// What a scanned library keeps of an item: what lists, search and the table need. Every
/// edit reads the file it changes again from disk (`Metadata::parse`, `Lock::parse`,
/// `AnnotationFile::parse`), so it starts from what is there now, and the annotations, which
/// can run to thousands per item, stay out of memory until a document is opened. (Keeping the
/// parsed files took 21.7 KB an item, 108 MB for 5000 items with five annotations each; this
/// takes 5.9 KB, `lib list` measured.)
#[derive(Clone, Debug)]
pub struct Item {
    /// The folder's name.
    pub key: String,
    pub dir: PathBuf,
    /// The reference directory it is in, as the project names it (`refs`).
    pub refs: String,
    /// The collection folders between the reference directory and the item.
    pub collection: Vec<String>,
    /// `None` when `ref.bib` doesn't read (see `errors`).
    pub bib: Option<Entry>,
    /// From `metadata.toml`.
    pub tags: Vec<String>,
    pub track: Vec<String>,
    pub added: Option<String>,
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
    pub has_assets: bool,
    /// Which of `metadata.toml`, `lock.toml` and `annotation.jsonc` are there.
    pub has_metadata: bool,
    pub has_lock: bool,
    pub has_annotations: bool,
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
    /// Read one item's folder. Never fails: what doesn't read is in `errors`, so a scan shows
    /// every item and `check` says what is wrong.
    pub fn load(dir: &Path, refs: &str, collection: Vec<String>) -> Item {
        let key = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let mut item = Item {
            key,
            dir: dir.to_path_buf(),
            refs: refs.to_string(),
            collection,
            bib: None,
            tags: Vec::new(),
            track: Vec::new(),
            added: None,
            incomplete: false,
            provisional_key: false,
            lock: Vec::new(),
            annotation_count: 0,
            unlocated_count: 0,
            files: Vec::new(),
            has_assets: false,
            has_metadata: false,
            has_lock: false,
            has_annotations: false,
            errors: Vec::new(),
        };
        let mut err = |file: &str, message: String| item.errors.push(FileError { file: file.to_string(), message });
        let mut files = Vec::new();
        let mut has_assets = false;
        // Which of the item's own files the listing saw: one not there isn't opened (an `open`
        // that fails costs as much as one that works). All of them when the folder didn't list.
        let mut seen = [true; 4];
        const OWN: [&str; 4] = [BIB_FILE, METADATA_FILE, LOCK_FILE, ANNOTATION_FILE];
        match std::fs::read_dir(dir) {
            Ok(rd) => {
                seen = [false; 4];
                for e in rd.flatten() {
                    let name = e.file_name().to_string_lossy().into_owned();
                    if name.starts_with('.') {
                        continue;
                    }
                    let is_dir = match e.file_type() {
                        Ok(t) if t.is_symlink() => std::fs::metadata(e.path()).is_ok_and(|m| m.is_dir()),
                        Ok(t) => t.is_dir(),
                        Err(_) => false,
                    };
                    if is_dir {
                        has_assets |= name == ASSETS_DIR;
                    } else if let Some(k) = OWN.iter().position(|o| *o == name) {
                        seen[k] = true;
                    } else if !is_item_file(&name) {
                        files.push(name);
                    }
                }
            }
            Err(e) => err(".", e.to_string()),
        }
        files.sort();
        let read = |name: &str| if seen[OWN.iter().position(|o| *o == name).unwrap_or(0)] { read_opt(&dir.join(name)).map_err(|e| e.message) } else { Ok(None) };
        let (mut bib, mut meta, mut lock, mut ann) = (None, None, None, None);
        let (mut has_metadata, mut has_lock, mut has_annotations) = (false, false, false);
        match read(BIB_FILE) {
            Ok(Some(s)) => match Entry::parse_one(&s) {
                Ok(e) => bib = Some(e),
                Err(e) => err(BIB_FILE, e.to_string()),
            },
            Ok(None) => err(BIB_FILE, "missing".into()),
            Err(e) => err(BIB_FILE, e),
        }
        match read(METADATA_FILE) {
            Ok(Some(s)) => {
                has_metadata = true;
                match Metadata::parse(&s) {
                    Ok(m) => meta = Some((m.tags(), m.track(), m.added(), m.incomplete(), m.provisional_key())),
                    Err(e) => err(METADATA_FILE, e),
                }
            }
            Ok(None) => {}
            Err(e) => err(METADATA_FILE, e),
        }
        match read(LOCK_FILE) {
            Ok(Some(s)) => {
                has_lock = true;
                match Lock::parse(&s) {
                    Ok(l) => lock = Some(l.entries()),
                    Err(e) => err(LOCK_FILE, e),
                }
            }
            Ok(None) => {}
            Err(e) => err(LOCK_FILE, e),
        }
        match read(ANNOTATION_FILE) {
            Ok(Some(s)) => {
                has_annotations = true;
                match AnnotationFile::parse(&s) {
                    Ok(a) => ann = Some((a.annotations.len(), a.annotations.iter().filter(|a| a.unlocated()).count())),
                    Err(e) => err(ANNOTATION_FILE, e),
                }
            }
            Ok(None) => {}
            Err(e) => err(ANNOTATION_FILE, e),
        }
        item.bib = bib;
        if let Some((tags, track, added, incomplete, provisional_key)) = meta {
            (item.tags, item.track, item.added, item.incomplete, item.provisional_key) = (tags, track, added, incomplete, provisional_key);
        }
        item.lock = lock.unwrap_or_default();
        (item.annotation_count, item.unlocated_count) = ann.unwrap_or((0, 0));
        (item.has_metadata, item.has_lock, item.has_annotations) = (has_metadata, has_lock, has_annotations);
        item.files = files;
        item.has_assets = has_assets;
        item
    }

    /// An item that isn't on disk (yet): what a dry run of ingest would make, so the inputs after
    /// it in one call see it.
    pub fn in_memory(dir: PathBuf, refs: &str, collection: Vec<String>, bib: Entry, lock: Vec<LockEntry>, tags: Vec<String>) -> Item {
        Item {
            key: dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
            dir,
            refs: refs.to_string(),
            collection,
            bib: Some(bib),
            tags,
            track: Vec::new(),
            added: None,
            incomplete: false,
            provisional_key: false,
            files: lock.iter().filter(|e| !e.is_asset() && e.hash.is_some()).map(|e| e.name.clone()).collect(),
            has_lock: !lock.is_empty(),
            lock,
            annotation_count: 0,
            unlocated_count: 0,
            has_assets: false,
            has_metadata: true,
            has_annotations: false,
            errors: Vec::new(),
        }
    }

    /// The collection as a path: `transformers/vision`, empty at the top.
    pub fn collection_path(&self) -> String {
        self.collection.join("/")
    }

    /// The folder relative to the project root, `/`-separated.
    pub fn rel_dir(&self) -> String {
        let mut parts = vec![self.refs.clone()];
        parts.extend(self.collection.iter().cloned());
        parts.push(self.key.clone());
        parts.join("/")
    }

    pub fn has_error(&self, file: &str) -> bool {
        self.errors.iter().any(|e| e.file == file)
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
    /// first PDF by name; `None` when it has no PDF.
    ///
    /// The fallback keeps an item usable whose files don't carry its key: a folder renamed by
    /// hand, or brought in from elsewhere with `paper.pdf`. By name, not `lock.toml`'s order or
    /// what happens to be on disk, so every caller picks the same file whatever is fetched.
    ///
    /// Listed in `lock.toml` or on disk alike: a main attachment that isn't on disk (left out of
    /// version control) is still the main one, so opening it says it is missing and points at
    /// `lib fetch` instead of quietly opening another PDF, and the row's reading status (kept by
    /// its hash, which `lock.toml` has) doesn't change when it is fetched.
    pub fn main_attachment(&self) -> Option<&str> {
        let attachments = || self.files.iter().map(String::as_str).chain(self.lock.iter().filter(|e| !e.is_asset()).map(|e| e.name.as_str()));
        let key = self.key.as_str();
        if let Some(main) = attachments().find(|n| n.strip_suffix(".pdf") == Some(key)) {
            return Some(main);
        }
        attachments().filter(|n| is_pdf_name(n)).min()
    }
}

/// Whether a file name ends in `.pdf`, in any case.
fn is_pdf_name(name: &str) -> bool {
    Path::new(name).extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf"))
}

impl Item {

    /// Whether the item has this attachment (listed or on disk).
    pub fn has_attachment(&self, name: &str) -> bool {
        self.files.iter().any(|f| f == name) || self.lock.iter().any(|e| e.name == name && !e.is_asset())
    }

    /// The annotation file, read now (`None` when there is none).
    pub fn read_annotations(&self) -> Result<Option<AnnotationFile>> {
        read_annotations(&self.dir)
    }

    /// `metadata.toml` read now, for an edit (an empty one when there is none).
    pub fn read_metadata(&self) -> Result<Metadata> {
        read_metadata(&self.dir)
    }

    /// `lock.toml` read now, for an edit (an empty one when there is none).
    pub fn read_lock(&self) -> Result<Lock> {
        read_lock(&self.dir)
    }

    /// `ref.bib`'s text and entry, read now.
    pub fn read_bib(&self) -> Result<(String, Entry)> {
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
        let rel = if prefix.is_empty() { name.clone() } else { format!("{prefix}/{name}") };
        match e.file_type() {
            Ok(t) if t.is_dir() => walk(&e.path(), &rel, out),
            Ok(_) => out.push(rel),
            Err(_) => {}
        }
    }
}

/// One of the item's files in `dir`, read and parsed now: `None` when it isn't there, an
/// `unparseable` error at the file when it doesn't parse. What every edit starts from.
fn read_parsed<T>(dir: &Path, name: &str, parse: impl FnOnce(&str) -> std::result::Result<T, String>) -> Result<Option<T>> {
    let path = dir.join(name);
    match read_opt(&path)? {
        Some(s) => parse(&s).map(Some).map_err(|e| Error::new("unparseable", e).at(&path)),
        None => Ok(None),
    }
}

/// The annotation file in the item folder `dir`, read now (`None` when there is none).
pub fn read_annotations(dir: &Path) -> Result<Option<AnnotationFile>> {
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
    read_parsed(dir, BIB_FILE, |s| Entry::parse_one(s).map(|e| (s.to_string(), e)).map_err(|e| e.to_string()))?.ok_or_else(|| Error::new("unparseable", "missing").at(dir.join(BIB_FILE)))
}

/// Write an item's `ref.bib` in the canonical form.
pub fn write_bib(dir: &Path, entry: &Entry) -> Result<()> {
    write_atomic(&dir.join(BIB_FILE), entry.to_canonical().as_bytes())
}

pub fn write_metadata(dir: &Path, m: &Metadata) -> Result<()> {
    write_atomic(&dir.join(METADATA_FILE), m.to_string().as_bytes())
}

pub fn write_lock(dir: &Path, l: &Lock) -> Result<()> {
    write_atomic(&dir.join(LOCK_FILE), l.to_string().as_bytes())
}

pub fn write_annotations(dir: &Path, a: &AnnotationFile) -> Result<()> {
    write_atomic(&dir.join(ANNOTATION_FILE), a.to_string().as_bytes())
}

/// A new item's folder: `ref.bib` (its key set to the folder's name) and `metadata.toml`.
/// Fails if the folder exists. The seam `lib add` builds on.
pub fn create(parent: &Path, key: &str, entry: &Entry, added_utc: &str) -> Result<PathBuf> {
    if !crate::key::is_valid(key) {
        return Err(Error::new("invalid_key", format!("{key:?} isn't a valid citation key")));
    }
    let dir = parent.join(key);
    // Making the folder claims the key: a folder of that name already there is an error, which
    // create_dir_all would pass over.
    #[expect(clippy::create_dir, reason = "making the folder claims the key: it must fail when one is there")]
    std::fs::create_dir(&dir).map_err(|e| if e.kind() == std::io::ErrorKind::AlreadyExists { Error::new("key_exists", format!("{key} exists")).at(&dir) } else { Error::io(&dir, e) })?;
    let mut entry = entry.clone();
    entry.key = key.to_string();
    write_bib(&dir, &entry)?;
    write_metadata(&dir, &Metadata::for_new_item(added_utc))?;
    Ok(dir)
}
