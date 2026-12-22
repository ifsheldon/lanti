//! Ingest (spec 7): getting papers into a project. Each input — a PDF, a PDF's URL, an
//! identifier, a BibTeX entry or a record of another reference file — becomes an item folder, built in a hidden folder beside where it
//! goes and renamed into place, so a failure never leaves half an item, and the person's PDF is
//! copied, never moved. Citation keys are made here and nowhere else.
//!
//! The network is reached only through [`crate::net`]'s traits, and the PDF's text only through
//! [`PdfReader`] (this crate doesn't read PDFs; `lanti-library-pdf` does).

mod complete;
pub mod dup;
pub mod fetch;
pub mod web;

pub use complete::Completed;

use crate::bibtex::{self, Entry, Part};
use crate::fsio::is_safe_relative;
use crate::ids::{self, EntryIds, Identifier};
use crate::item::{self, BIB_FILE, Item};
use crate::lock::{self, Lock, LockEntry};
use crate::metadata::Metadata;
use crate::net::{DownloadOptions, Downloader, NetError, NetErrorKind, Recognized, Recognizer, RecognizerInput, Resolver};
use crate::scan::Library;
use crate::{Error, Result, key};
use dup::Rule;
use lanti_ref_formats::audit::{self, Loss};
use lanti_ref_formats::convert::{self, Target};
use lanti_ref_formats::{ReadError, Records};
use std::io::Read;
use std::mem::DropGuard;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// What ingest reads from a PDF before it asks the network.
#[derive(Clone, Debug)]
pub enum FirstLook {
    /// Which arXiv paper, in which version, the file says it is (the stamp up page 1's margin).
    Stamp(ids::ArxivStamp),
    /// No stamp: what the recogniser is sent.
    Input(RecognizerInput),
}

/// Reads from a PDF what ingest needs.
pub trait PdfReader {
    /// Open the file once and look for arXiv's stamp on page 1; without one, go on to the
    /// recogniser's input (page 1 read once for both). `Err` when the file doesn't read.
    fn first_look(&self, path: &Path, file_name: &str) -> std::result::Result<FirstLook, String>;
}

/// The services ingest works through.
pub struct Services<'a> {
    pub recognizer: &'a dyn Recognizer,
    pub resolver: &'a dyn Resolver,
    pub downloader: &'a dyn Downloader,
    pub pdf: &'a dyn PdfReader,
}

/// The extension of a PDF attachment.
const PDF: &str = "pdf";

/// The largest PDF downloaded (arXiv's largest papers are well under 100 MiB).
pub const MAX_PDF_BYTES: u64 = 512 << 20;

/// One thing to add.
#[derive(Clone, Debug)]
pub enum Input {
    Pdf(PathBuf),
    PdfUrl(String),
    Id(Identifier),
    /// A BibTeX entry: one the person gave, or a record of another reference file (RIS, CSL
    /// JSON…) written as BibTeX by `lanti_ref_formats`. Its key is kept when it is valid and
    /// free; an empty key is always made anew.
    Bib(Entry),
    /// A record of a reference file that can't be read: adding it fails with this error, and
    /// the file's other records go in as they would.
    Unreadable(Error),
    /// Text nothing here recognises, added because the person said so ([`as_is`]): the title of
    /// an item left to be completed.
    Text(String),
    /// Any file, likewise: the attachment of an item left to be completed.
    File(PathBuf),
}

/// An input and how it was given (for reports).
#[derive(Clone, Debug)]
pub struct Request {
    pub label: String,
    pub input: Input,
    /// What of a reference file's record isn't in its entry: fields that aren't read, those
    /// BibTeX has no place for, a comment (`lanti_ref_formats::audit`).
    pub lost: Vec<Loss>,
}

impl Request {
    /// Whether it names a PDF by its address: any site's, or arXiv's, which adding reads as the
    /// paper's id.
    pub fn is_pdf_url(&self) -> bool {
        matches!(self.input, Input::PdfUrl(_)) || matches!(self.input, Input::Id(Identifier::Arxiv(_))) && ids::is_arxiv_pdf_url(&self.label)
    }
}

/// The largest file read to see whether it is a reference file (a reference manager's whole
/// library exported as RIS is a few MB); a larger one is taken for a PDF, as any file that
/// isn't a reference file is.
const MAX_REFERENCE_BYTES: u64 = 64 << 20;

/// What one argument is: an existing file (a reference file: `.bib`, RIS, EndNote tagged, CSL
/// JSON…, by its content; else a PDF), an identifier, or an http(s) URL (arXiv's and doi.org's
/// are identifiers; any other is a PDF's).
pub fn classify(arg: &str) -> Result<Vec<Request>> {
    let path = Path::new(arg);
    if path.is_file() {
        let ext = path.extension().map(|e| e.to_string_lossy().to_ascii_lowercase());
        if ext.as_deref() == Some("bib") {
            let text = crate::fsio::read_opt(path)?.unwrap_or_default();
            return from_bib_text(&text, arg).map_err(|e| e.at(path));
        }
        let pdf = || Ok(vec![Request { label: arg.to_string(), input: Input::Pdf(path.to_path_buf()), lost: Vec::new() }]);
        let size = std::fs::metadata(path).map_err(|e| Error::io(path, e))?.len();
        if ext.as_deref() == Some("pdf") || size > MAX_REFERENCE_BYTES || looks_like_pdf(path) {
            return pdf();
        }
        let bytes = std::fs::read(path).map_err(|e| Error::io(path, e))?;
        return match lanti_ref_formats::read(&bytes, ext.as_deref()) {
            Ok(parsed) => requests_of(parsed, arg).map_err(|e| e.at(path)),
            // Nothing says it was meant as a reference file: a PDF, as before (adding it then
            // says it isn't one).
            Err(ReadError::NotRecognised { expected } | ReadError::NotUtf8 { looks_like: None, expected }) if expected.is_empty() => pdf(),
            Err(e) => Err(Error::new("unparseable", format!("{arg}: {e}")).at(path)),
        };
    }
    if let Some(id) = Identifier::parse(arg) {
        return Ok(vec![Request { label: arg.to_string(), input: Input::Id(id), lost: Vec::new() }]);
    }
    let lower = arg.to_ascii_lowercase();
    if lower.starts_with("https://") || lower.starts_with("http://") {
        return Ok(vec![Request { label: arg.to_string(), input: Input::PdfUrl(arg.to_string()), lost: Vec::new() }]);
    }
    if path.exists() {
        return Err(Error::new("invalid_argument", format!("{arg} isn't a file")).at(path));
    }
    Err(Error::new("invalid_argument", format!("{arg}: not a file, DOI, arXiv id, ISBN or URL")))
}

/// `arg` as an item whatever it is, for what [`classify`] and [`from_text`] make nothing of and
/// the person wants all the same: a file as an attachment, anything else as a title.
pub fn as_is(arg: &str) -> Request {
    let path = Path::new(arg);
    let input = if path.is_file() { Input::File(path.to_path_buf()) } else { Input::Text(arg.to_string()) };
    Request { label: arg.to_string(), input, lost: Vec::new() }
}

/// An item with nothing in it yet, to be filled in by hand: a work of `kind`
/// (`crate::kind::OFFERED`, or any other entry type).
pub fn blank(kind: &str) -> Request {
    Request { label: kind.to_string(), input: Input::Bib(Entry::new(kind, "")), lost: Vec::new() }
}

/// Whether [`blank`] made it.
pub fn is_blank(r: &Request) -> bool {
    matches!(&r.input, Input::Bib(e) if e.key.is_empty() && e.fields.is_empty())
}

/// Whether [`classify`] took a file for a PDF only because nothing says what it is: adding it
/// would fail.
pub fn unsure(r: &Request) -> bool {
    matches!(&r.input, Input::Pdf(p) if !looks_like_pdf(p))
}

/// Text that is a reference file's (pasted, or on stdin): every record, `label` naming the
/// source in reports. `None` when it is no format `lanti_ref_formats` reads.
pub fn from_text(text: &str, label: &str) -> Option<Result<Vec<Request>>> {
    let parsed = lanti_ref_formats::read(text.as_bytes(), None).ok()?;
    Some(requests_of(parsed, label))
}

/// What free text names (pasted, or on stdin): each word that's a DOI, an arXiv id or a URL. A
/// word that is a file's full path isn't what a paper named in text means: left out.
pub fn named_in(text: &str) -> Vec<Request> {
    text.split_whitespace().filter(|w| !Path::new(w).is_absolute()).filter_map(|w| classify(w).ok()).flatten().collect()
}

/// Why text `label` names isn't anything [`from_text`] reads.
pub fn not_references(label: &str) -> Error {
    Error::new("unparseable", format!("{label}: {}", ReadError::NotRecognised { expected: Vec::new() }))
}

/// A reference file's records as requests: BibTeX's entries as they are, any other format's
/// records written as BibTeX, `SOURCE#N` (counted from 1) in reports. One that can't be read
/// is a request that fails; when none can, the file does.
fn requests_of(parsed: lanti_ref_formats::Parsed, label: &str) -> Result<Vec<Request>> {
    let records = match parsed.records {
        Records::Bibtex(text) => return from_bib_text(&text, label),
        Records::Items(r) => r,
    };
    let name = parsed.format.name;
    if records.is_empty() {
        return Err(Error::new("unparseable", format!("{label}: no {name} record")));
    }
    let mut out = Vec::with_capacity(records.len());
    for (n, r) in records.into_iter().enumerate() {
        let label = format!("{label}#{}", n + 1);
        let mut lost = Vec::new();
        let input = match r.and_then(|item| entry_of(&item).map(|e| (item, e))) {
            Ok((item, e)) => {
                lost = losses(&item);
                Input::Bib(e)
            }
            // The report names the record (`SOURCE#N: why`).
            Err(why) => Input::Unreadable(Error::new("unparseable", why)),
        };
        out.push(Request { label, input, lost });
    }
    if let Some(Request { input: Input::Unreadable(first), .. }) = out.first()
        && out.iter().all(|r| matches!(r.input, Input::Unreadable(_)))
    {
        let first = &first.message;
        return Err(Error::new("unparseable", if out.len() == 1 { format!("{label}: {first}") } else { format!("{label}: none of its {} {name} records can be read (the first: {first})", out.len()) }));
    }
    Ok(out)
}

/// A record as the entry `ref.bib` gets. Its key is the record's own (CSL JSON's
/// `citation-key`), kept as a BibTeX entry's is; without one the key is left empty, to be made
/// (spec 4.1): the export's `author_title_year` is no key the person chose.
pub fn entry_of(item: &lanti_ref_formats::Item) -> std::result::Result<Entry, String> {
    let bib = lanti_ref_formats::to_bibtex(item);
    let mut e = bibtex::parse_file(&bib).ok().and_then(|f| f.entries.into_iter().next()).ok_or_else(|| "it doesn't make a BibTeX entry".to_string())?;
    if item.get("citationKey").is_none_or(|k| k != e.key) {
        e.key = String::new();
    }
    Ok(e)
}

/// What of a record its entry hasn't got ([`Request::lost`]).
pub fn losses(item: &lanti_ref_formats::Item) -> Vec<Loss> {
    let mut lost = audit::read(item);
    lost.extend(convert::loses(item, Target::Bibtex));
    lost
}

/// Write the macros the file defines into the fields that use them.
pub fn expand_macros(e: &mut Entry, strings: &[(String, bibtex::Value)]) {
    for p in e.fields.iter_mut().flat_map(|f| &mut f.value.parts) {
        if let Part::Macro(m) = p
            && let Some((_, v)) = strings.iter().find(|(n, _)| n.eq_ignore_ascii_case(m))
        {
            *p = Part::Braced(v.latex().into_owned());
        }
    }
}

/// Every entry of a `.bib` text (`@string` macros written into the fields that use them; a
/// `ref.bib` can't hold them). `label` names the source in reports.
pub fn from_bib_text(text: &str, label: &str) -> Result<Vec<Request>> {
    let f = bibtex::parse_file(text).map_err(|e| Error::new("unparseable", format!("{label}: {e}")))?;
    if f.entries.is_empty() {
        return Err(Error::new("unparseable", format!("{label}: no BibTeX entry")));
    }
    let mut out = Vec::new();
    // `ref.bib` holds the entry alone.
    let comments = bibtex::parse_loose(text).comments;
    let last = f.entries.len() - 1;
    // Added alone or into a file sorted by key, an entry can't lean on another.
    let entries = bibtex::inherit(&f.entries).unwrap_or(f.entries);
    for (n, mut e) in entries.into_iter().enumerate() {
        expand_macros(&mut e, &f.strings);
        out.push(Request { label: format!("{label}#{}", e.key), input: Input::Bib(e), lost: comments.iter().filter(|c| c.entry.min(last) == n).map(|c| Loss { field: "comment".into(), value: c.text.clone(), became: None }).collect() });
    }
    Ok(out)
}

/// When the same arXiv paper is in the project in another version (spec 7.2's question).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NewVersion {
    /// The new PDF replaces the item's main attachment.
    Replace,
    /// The new PDF is added beside it, as `<key>-v<N>.pdf`.
    Attach,
}

#[derive(Clone, Debug, Default)]
pub struct AddOptions {
    /// Collection folders under the reference directory (`transformers/vision`); empty: the top.
    pub collection: String,
    pub tags: Vec<String>,
    /// Add even when it is a duplicate.
    pub force: bool,
    pub new_version: Option<NewVersion>,
    /// Work everything out (the network included) but write nothing and download nothing.
    pub dry_run: bool,
    /// Give the PDF to this existing item (by key) as its main attachment, `<key>.pdf`, instead
    /// of making a new item (spec 7.1: a PDF dropped on an item that has none). Nothing is
    /// recognised or resolved: the item's entry stays as it is.
    pub to: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// A new item.
    Created,
    /// Another version's PDF replaced an item's attachment.
    Replaced,
    /// A PDF was added to an existing item: another arXiv version's, or one given to an item
    /// that had none ([`AddOptions::to`]).
    Attached,
}

/// Why an item was left to be completed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Incomplete {
    /// `unreadable` (the PDF's text can't be read), `no_text` (no text layer: a scan),
    /// `unrecognized` (the recogniser found nothing), `offline` (the network or a service was
    /// unreachable), `switched_off` (the person switched off what would find it), `unresolved`
    /// (an identifier was found but no source knows it).
    pub reason: &'static str,
    pub message: String,
}

/// What adding one input did (or, in a dry run, would do).
#[derive(Clone, Debug)]
pub struct Added {
    pub key: String,
    /// The item's folder.
    pub dir: PathBuf,
    pub action: Action,
    /// The entry as `ref.bib` has it.
    pub entry: Entry,
    /// The resolver's BibTeX as it came, before its key and form were changed: what a later
    /// update check compares against (the app keeps it in its state; nothing in the project).
    pub fetched: Option<String>,
    /// The identifier the entry was resolved from.
    pub resolved: Option<Identifier>,
    pub recognized: Option<Recognized>,
    pub incomplete: Option<Incomplete>,
    /// The attachment written (in a dry run: would be; its hash unknown for a download).
    pub attachment: Option<LockEntry>,
    /// A PDF that couldn't be downloaded: listed in `lock.toml` with its URL for `lib fetch`.
    pub download_failed: Option<String>,
    /// Items that may be the same paper (title, first author, year).
    pub possible_duplicates: Vec<String>,
    /// A new item, as written (`Item::written`): what a list puts in its row without reading
    /// the folder again. `None` for a dry run and for a PDF put into an existing item.
    pub item: Option<Item>,
}

#[derive(Clone, Debug)]
pub enum AddError {
    /// The same paper is in the project already.
    Duplicate { rule: Rule, key: String, dir: PathBuf },
    /// The same arXiv paper is in the project in another version: [`NewVersion`] decides.
    OtherVersion { key: String, dir: PathBuf, have: u32, new: u32 },
    Failed(Error),
}

impl From<Error> for AddError {
    fn from(e: Error) -> Self {
        AddError::Failed(e)
    }
}

fn net_failed(e: NetError) -> AddError {
    AddError::Failed(Error::new(e.kind.code(), e.message))
}

static TEMP: AtomicU64 = AtomicU64::new(0);

/// A hidden name in `dir` no one else uses: a scan never takes it for an item or a file.
pub(crate) fn temp_in(dir: &Path, what: &str) -> PathBuf {
    dir.join(format!(".{what}-{}-{}.tmp", std::process::id(), TEMP.fetch_add(1, Ordering::Relaxed)))
}

/// Make `path` an empty file of ours before a download is written to it: the name is
/// guessable (this process's id and a counter), and a symlink planted there would take the
/// download wherever it points; `create_new` refuses to follow one.
fn reserve(path: &Path) -> std::io::Result<()> {
    std::fs::OpenOptions::new().write(true).create_new(true).open(path).map(drop)
}

/// Refuse a path under `dir` (`/`-separated, already relative and without `..`) that passes
/// through a symlink: a shared project can carry one (`assets -> /elsewhere`), and the folders
/// made, the temporary file and the rename would all follow it out of the project.
pub fn refuse_symlinks(dir: &Path, rel: &str) -> Result<()> {
    let mut p = dir.to_path_buf();
    for part in rel.split('/') {
        p.push(part);
        match std::fs::symlink_metadata(&p) {
            Ok(m) if m.file_type().is_symlink() => return Err(Error::new("invalid_argument", format!("{} is a symlink: nothing is written through one", p.display())).at(&p)),
            Ok(_) => {}
            // Missing: nothing below it exists either.
            Err(_) => break,
        }
    }
    Ok(())
}

/// Remove a file or folder: what a [`DropGuard`] over a staging folder or a temporary file runs
/// on every way out of an add, unless the add kept it (`DropGuard::dismiss`).
pub(crate) fn remove_path(p: PathBuf) {
    // Undoing an add that failed, whose error is what's reported. What a failure here leaves is
    // a staging folder or a partial file the next add of the same paper replaces; this crate
    // has no log to put it in.
    let removed = if p.is_dir() { std::fs::remove_dir_all(&p) } else { std::fs::remove_file(&p) };
    removed.unwrap_or_default();
}

/// A PDF's header in its first kilobyte (where readers accept it).
pub fn looks_like_pdf(path: &Path) -> bool {
    let mut head = Vec::with_capacity(1024);
    // `read_to_end` reads on after a short read and an interrupted one.
    std::fs::File::open(path).and_then(|f| f.take(1024).read_to_end(&mut head)).is_ok() && head.windows(5).any(|w| w == b"%PDF-")
}

/// Copy `src` to a new file `dst` (a clone where the file system makes one: `crate::clone`) and
/// hash the copy, read back: the hash is of the bytes the item has, whatever happened to `src`
/// meanwhile. Synced before the item's folder is renamed into place, as before: a crash then
/// never leaves a listed attachment without its bytes.
pub fn copy_hashing(src: &Path, dst: &Path) -> std::io::Result<String> {
    crate::clone::copy_file(src, dst)?;
    crate::fsio::sync(dst)?;
    lock::hash_file(dst)
}

fn taken(dir: &Path) -> Error {
    Error::new("key_exists", format!("{} exists", dir.display())).at(dir)
}

/// A new item's folder while its files are put into it: hidden, beside where it goes, and taken
/// away again unless it is put in place, so an item is there whole or not at all.
pub struct Staged {
    stage: DropGuard<PathBuf, fn(PathBuf)>,
    dir: PathBuf,
}

impl Staged {
    /// For the item `key` in the folder `parent`, made if it isn't there. `key_exists` when a
    /// folder has the name.
    pub fn new(parent: &Path, key: &str) -> Result<Staged> {
        std::fs::create_dir_all(parent).map_err(|e| Error::io(parent, e))?;
        let dir = parent.join(key);
        let stage = temp_in(parent, &format!("adding-{key}"));
        if dir.exists() {
            return Err(taken(&dir));
        }
        // Not create_dir_all: the parent is there, and a folder already there is someone
        // else's to keep.
        #[expect(clippy::create_dir, reason = "one folder, made fresh: one already there must be an error")]
        std::fs::create_dir(&stage).map_err(|e| Error::io(&stage, e))?;
        Ok(Staged { stage: DropGuard::new(stage, remove_path), dir })
    }

    /// Where the files go for now.
    pub fn path(&self) -> &Path {
        &self.stage
    }

    /// The folder in its place, with every file in it: its path.
    pub fn place(self) -> Result<PathBuf> {
        if self.dir.exists() {
            return Err(taken(&self.dir));
        }
        std::fs::rename(&*self.stage, &self.dir).map_err(|e| Error::io(&self.dir, e))?;
        DropGuard::dismiss(self.stage);
        Ok(self.dir)
    }
}

/// The PDF a new item gets (or, for [`Input::File`], the file of another kind).
struct PdfFile {
    /// Where it is now: the person's file (copied), or a download in a temporary file (moved).
    path: PathBuf,
    temporary: bool,
    hash: String,
    url: Option<String>,
    /// The attachment's extension: `pdf`, but for a file of another kind (empty: none).
    ext: String,
}

/// An attachment still to download (an arXiv paper's PDF).
struct ToDownload {
    url: String,
    /// The id without a version: a version the server names pins the URL.
    arxiv: Option<String>,
    https_only: bool,
}

/// What a new item is made of.
struct NewItem {
    entry: Entry,
    pdf: Option<PdfFile>,
    download: Option<ToDownload>,
    /// The original file name, the key's last resort.
    file_name: Option<String>,
    /// Keep the entry's own key when it is valid and free (BibTeX the person gave).
    keep_key: bool,
    incomplete: Option<Incomplete>,
    fetched: Option<String>,
    resolved: Option<Identifier>,
    recognized: Option<Recognized>,
    possible: Vec<String>,
}

/// An item made of what nothing recognised, to be completed by the person.
fn as_is_item(entry: Entry, file: Option<PdfFile>, why: &str) -> NewItem {
    NewItem { entry, pdf: file, download: None, file_name: None, keep_key: false, incomplete: Some(Incomplete { reason: "unrecognized", message: why.to_string() }), fetched: None, resolved: None, recognized: None, possible: Vec::new() }
}

/// Adds inputs to one project, one at a time; each sees the items the ones before it added.
pub struct Ingest<'a> {
    pub lib: &'a mut Library,
    pub services: Services<'a>,
    /// The duplicate checks' index of `lib`, kept up to date with it.
    index: dup::Index,
}

fn ids_of(list: &[Identifier]) -> EntryIds {
    let mut ids = EntryIds::default();
    for id in list {
        match id {
            Identifier::Doi(d) => {
                if ids.doi.is_none() {
                    ids.doi = Some(ids::doi_key(d));
                }
            }
            Identifier::Arxiv(a) => {
                if ids.arxiv.is_none() {
                    let (b, v) = ids::arxiv_split(a);
                    ids.arxiv = Some((b.to_string(), v));
                }
            }
            Identifier::Isbn(i) => ids.isbns.push(ids::isbn_key(i)),
        }
    }
    ids
}

/// Merge what is known about a paper's identifiers: `b` fills what `a` lacks.
fn merge_ids(mut a: EntryIds, b: &EntryIds) -> EntryIds {
    if a.doi.is_none() {
        a.doi.clone_from(&b.doi);
    }
    match (&mut a.arxiv, &b.arxiv) {
        (None, Some(x)) => a.arxiv = Some(x.clone()),
        (Some((x, v)), Some((y, w))) if x == y && v.is_none() => *v = *w,
        _ => {}
    }
    for i in &b.isbns {
        if !a.isbns.contains(i) {
            a.isbns.push(i.clone());
        }
    }
    a
}

/// The first entry of a resolver's BibTeX.
fn parse_resolved(bibtex: &str) -> std::result::Result<Entry, NetError> {
    let f = bibtex::parse_file(bibtex).map_err(|e| NetError::new(NetErrorKind::Rejected, format!("the resolver's BibTeX doesn't read: {e}")))?;
    f.entries.into_iter().next().ok_or_else(|| NetError::new(NetErrorKind::Rejected, "the resolver gave no BibTeX entry"))
}

/// As Zotero does: the recogniser's abstract and language fill what the source lacked.
fn fill_from_recognized(e: &mut Entry, r: &Recognized) {
    for (field, v) in [("abstract", &r.abstract_), ("language", &r.language)] {
        if e.get(field).is_none()
            && let Some(v) = v
        {
            e.set(field, crate::net::latex_text(v));
        }
    }
}

/// Write the identifiers into an entry that lacks them (an item left to be completed keeps
/// what was found, so it can be completed later).
fn add_id_fields(e: &mut Entry, list: &[Identifier]) {
    for id in list {
        match id {
            Identifier::Doi(d) if e.get("doi").is_none() => e.set("doi", d.clone()),
            Identifier::Arxiv(a) if e.get("eprint").is_none() => {
                e.set("eprint", a.clone());
                e.set("archiveprefix", "arXiv");
            }
            Identifier::Isbn(i) if e.get("isbn").is_none() => e.set("isbn", i.clone()),
            _ => {}
        }
    }
}

impl<'a> Ingest<'a> {
    pub fn new(lib: &'a mut Library, services: Services<'a>) -> Self {
        let index = dup::Index::new(lib);
        Ingest { lib, services, index }
    }

    /// The item at `pos` was made or changed: the duplicate checks see it as it is now.
    fn reindex(&mut self, pos: usize) {
        self.index.set(pos, &self.lib.items[pos]);
    }

    /// Read a PDF before the network: its stamp, or what the recogniser is sent. `Err` is why
    /// it can't be recognised: `unreadable`, or `no_text` (no text layer: Zotero sends nothing
    /// for such a PDF, there is nothing to recognise).
    fn look(&self, path: &Path, file_name: &str) -> std::result::Result<FirstLook, Incomplete> {
        match self.services.pdf.first_look(path, file_name) {
            Err(e) => Err(Incomplete { reason: "unreadable", message: format!("the PDF's text can't be read: {e}") }),
            Ok(FirstLook::Input(input)) if input.pages.iter().all(|p| p.lines.iter().all(std::vec::Vec::is_empty)) => Err(Incomplete { reason: "no_text", message: "the first pages have no text (a scan without OCR?)".into() }),
            Ok(l) => Ok(l),
        }
    }

    /// The first of `list` a source knows: its entry, the BibTeX as it came, and which it was;
    /// else the last error (`None` for an empty list).
    fn resolve_first(&self, list: &[Identifier]) -> std::result::Result<(Entry, String, Identifier), Option<NetError>> {
        let mut last = None;
        for id in list {
            match self.services.resolver.resolve(id).and_then(|res| parse_resolved(&res.bibtex).map(|e| (e, res.bibtex))) {
                Ok((e, raw)) => return Ok((e, raw, id.clone())),
                Err(e) => last = Some(e),
            }
        }
        Err(last)
    }

    /// Add one input.
    pub fn add(&mut self, req: &Request, opts: &AddOptions) -> std::result::Result<Added, AddError> {
        if let Some(key) = &opts.to {
            return self.attach(key, req, opts);
        }
        let parent = self.parent(&opts.collection)?;
        match &req.input {
            Input::Pdf(path) => self.add_pdf_file(path, &parent, opts),
            Input::PdfUrl(url) => self.add_pdf_url(url, &parent, opts),
            Input::Id(id) => self.add_id(id, &parent, opts),
            Input::Bib(e) => self.add_bib(e, &parent, opts),
            Input::Unreadable(e) => Err(AddError::Failed(e.clone())),
            Input::Text(text) => self.add_text(text, &parent, opts),
            Input::File(path) => self.add_any_file(path, &parent, opts),
        }
    }

    /// The folder new items go in: the project's first reference directory, then the collection.
    fn parent(&self, collection: &str) -> Result<(PathBuf, String, Vec<String>)> {
        let (refs, refs_dir) = self.lib.project.refs_dirs().into_iter().next().ok_or_else(|| Error::new("invalid_project", "the project has no reference directory"))?;
        let collection = collection.trim_matches('/');
        if collection.is_empty() {
            return Ok((refs_dir, refs, Vec::new()));
        }
        if !is_safe_relative(collection) || collection.split('/').any(|p| p.starts_with('.')) {
            return Err(Error::new("invalid_argument", format!("{collection:?} isn't a collection path (folders under the reference directory, `/`-separated)")));
        }
        let parts: Vec<String> = collection.split('/').map(str::to_string).collect();
        // A collection that is a symlink would take the new item out of the project (and the
        // scan, which doesn't follow one, would never list it).
        refuse_symlinks(&refs_dir, collection)?;
        let mut dir = refs_dir;
        for p in &parts {
            dir.push(p);
            if crate::link::is_leaf(&dir) {
                return Err(Error::new("invalid_argument", format!("{} is an item, not a collection", dir.display())).at(&dir));
            }
        }
        Ok((dir, refs, parts))
    }

    fn duplicate_by_ids(&self, ids: &EntryIds, opts: &AddOptions) -> std::result::Result<(), AddError> {
        if opts.force {
            return Ok(());
        }
        if let Some((rule, pos)) = self.index.by_ids(ids, None) {
            let item = &self.lib.items[pos];
            if matches!(rule, Rule::Doi | Rule::Arxiv)
                && let Some((have, new)) = dup::other_version(item, ids)
            {
                // With --new-version the caller takes it to that item.
                if opts.new_version.is_some() {
                    return Ok(());
                }
                return Err(AddError::OtherVersion { key: item.key.clone(), dir: item.dir.clone(), have, new });
            }
            return Err(AddError::Duplicate { rule, key: item.key.clone(), dir: item.dir.clone() });
        }
        Ok(())
    }

    fn duplicate_by_hash(&self, hash: &str, opts: &AddOptions) -> std::result::Result<(), AddError> {
        if !opts.force
            && let Some(&pos) = self.index.by_hash(hash).first()
        {
            let i = &self.lib.items[pos];
            return Err(AddError::Duplicate { rule: Rule::Hash, key: i.key.clone(), dir: i.dir.clone() });
        }
        Ok(())
    }

    fn add_pdf_file(&mut self, path: &Path, parent: &(PathBuf, String, Vec<String>), opts: &AddOptions) -> std::result::Result<Added, AddError> {
        if !path.is_file() {
            return Err(Error::new("invalid_argument", format!("{} isn't a file", path.display())).at(path).into());
        }
        if !looks_like_pdf(path) {
            return Err(Error::new("not_a_pdf", format!("{} isn't a PDF", path.display())).at(path).into());
        }
        let hash = lock::hash_file(path).map_err(|e| Error::io(path, e))?;
        self.duplicate_by_hash(&hash, opts)?;
        let file_name = path.file_name().map_or_default(|n| n.to_string_lossy().into_owned());
        self.add_pdf(PdfFile { path: path.to_path_buf(), temporary: false, hash, url: None, ext: PDF.to_string() }, file_name, parent, opts)
    }

    fn add_pdf_url(&mut self, url: &str, parent: &(PathBuf, String, Vec<String>), opts: &AddOptions) -> std::result::Result<Added, AddError> {
        // A dry run writes nothing into the project: its download goes to the system's temporary
        // folder. Otherwise beside the items, so the item's folder takes it by a rename.
        let dir = if opts.dry_run { std::env::temp_dir() } else { parent.0.clone() };
        if !opts.dry_run {
            std::fs::create_dir_all(&dir).map_err(|e| Error::io(&dir, e))?;
        }
        let tmp = temp_in(&dir, "download");
        let guard = DropGuard::new(tmp.clone(), remove_path);
        reserve(&tmp).map_err(|e| Error::io(&tmp, e))?;
        let got = self.services.downloader.download(url, &DownloadOptions { max_bytes: MAX_PDF_BYTES, https_only: false }, &tmp).map_err(net_failed)?;
        if !looks_like_pdf(&tmp) {
            return Err(Error::new("not_a_pdf", format!("{url} didn't give a PDF")).into());
        }
        let hash = got.hash.clone();
        self.duplicate_by_hash(&hash, opts)?;
        let file_name = got.file_name.unwrap_or_else(|| url.split(['?', '#']).next().unwrap_or_default().trim_end_matches('/').rsplit('/').next().unwrap_or_default().to_string());
        let r = self.add_pdf(PdfFile { path: tmp, temporary: true, hash, url: Some(url.to_string()), ext: PDF.to_string() }, file_name, parent, opts);
        // Moved into the item when it was made; removed otherwise.
        if r.is_ok() && !opts.dry_run {
            DropGuard::dismiss(guard);
        }
        r
    }

    /// A PDF: recognise it, resolve what was recognised, make the item from what is known.
    ///
    /// An arXiv PDF says itself which paper and version it is, in the stamp up page 1's margin:
    /// then that id is resolved and the recogniser isn't asked (no page text leaves the machine,
    /// and it works with recognition switched off), and the version is compared as one given in
    /// the input is (spec 7.2's question). The stamp is the file's own statement, so its id wins
    /// over any the resolved entry names. Its arXiv URL, version and all, goes in `lock.toml` for
    /// a local file: where those bytes are published, and what the next comparison reads.
    fn add_pdf(&mut self, mut pdf: PdfFile, file_name: String, parent: &(PathBuf, String, Vec<String>), opts: &AddOptions) -> std::result::Result<Added, AddError> {
        let mut new = NewItem { entry: Entry::new("misc", "new"), pdf: None, download: None, file_name: Some(file_name.clone()), keep_key: false, incomplete: None, fetched: None, resolved: None, recognized: None, possible: Vec::new() };
        let incomplete = |reason: &'static str, message: String| Some(Incomplete { reason, message });
        let offline_or = |e: &NetError, other: &'static str| match e.kind {
            NetErrorKind::Network | NetErrorKind::Unavailable => "offline",
            NetErrorKind::SwitchedOff => e.kind.code(),
            _ => other,
        };
        let look = match self.look(&pdf.path, &file_name) {
            Ok(l) => Some(l),
            Err(why) => {
                new.incomplete = Some(why);
                None
            }
        };
        if let Some(FirstLook::Stamp(stamp)) = look {
            let id = Identifier::Arxiv(stamp.versioned());
            if pdf.url.is_none() {
                pdf.url = Some(ids::arxiv_pdf_url(id.value()));
            }
            let stamped = ids_of(std::slice::from_ref(&id));
            if let Some((key, dir, _, _)) = self.version_target(&stamped, opts) {
                return self.add_version(&key, &dir, Some(pdf), None, &stamped, opts);
            }
            self.duplicate_by_ids(&stamped, opts)?;
            match self.resolve_first(std::slice::from_ref(&id)) {
                Ok((e, raw, id)) => {
                    new.entry = e;
                    new.fetched = Some(raw);
                    new.resolved = Some(id);
                }
                Err(e) => {
                    add_id_fields(&mut new.entry, std::slice::from_ref(&id));
                    let e = e.unwrap_or_else(|| NetError::new(NetErrorKind::NotFound, "no source knows it"));
                    new.incomplete = incomplete(offline_or(&e, "unresolved"), format!("arxiv {} couldn't be resolved: {e}", id.value()));
                }
            }
            let ids = merge_ids(stamped, &ids::of_entry(&new.entry));
            if let Some((key, dir, _, _)) = self.version_target(&ids, opts) {
                return self.add_version(&key, &dir, Some(pdf), None, &ids, opts);
            }
            self.duplicate_by_ids(&ids, opts)?;
            new.pdf = Some(pdf);
            return self.create(new, parent, opts);
        }
        if let Some(FirstLook::Input(input)) = look {
            match self.services.recognizer.recognize(&input) {
                Err(e) => new.incomplete = incomplete(offline_or(&e, "unrecognized"), format!("recognition failed: {e}")),
                Ok(None) => new.incomplete = incomplete("unrecognized", "the recogniser didn't recognise it".into()),
                Ok(Some(r)) => {
                    let list = r.identifiers();
                    self.duplicate_by_ids(&ids_of(&list), opts)?;
                    match self.resolve_first(&list) {
                        Ok((mut e, raw, id)) => {
                            fill_from_recognized(&mut e, &r);
                            new.entry = e;
                            new.fetched = Some(raw);
                            new.resolved = Some(id);
                        }
                        Err(last_err) => {
                            new.entry = r.to_entry();
                            add_id_fields(&mut new.entry, &list);
                            if let Some(e) = last_err {
                                new.incomplete = incomplete(offline_or(&e, "unresolved"), format!("{} couldn't be resolved: {e}", list.iter().map(|i| format!("{} {}", i.kind(), i.value())).collect::<Vec<_>>().join(", ")));
                            }
                        }
                    }
                    new.recognized = Some(r);
                }
            }
        }
        // The entry's own identifiers (and those recognised): checked again now they're known.
        let ids = merge_ids(ids::of_entry(&new.entry), &new.recognized.as_ref().map_or_default(|r| ids_of(&r.identifiers())));
        if let Some((key, dir, _, _)) = self.version_target(&ids, opts) {
            return self.add_version(&key, &dir, Some(pdf), None, &ids, opts);
        }
        self.duplicate_by_ids(&ids, opts)?;
        new.pdf = Some(pdf);
        self.create(new, parent, opts)
    }

    /// With `--new-version`, the item an arXiv paper in another version goes to.
    fn version_target(&self, ids: &EntryIds, opts: &AddOptions) -> Option<(String, PathBuf, u32, u32)> {
        opts.new_version?;
        let (_, pos) = self.index.by_ids(ids, None)?;
        let item = &self.lib.items[pos];
        let (have, new) = dup::other_version(item, ids)?;
        Some((item.key.clone(), item.dir.clone(), have, new))
    }

    fn add_id(&mut self, id: &Identifier, parent: &(PathBuf, String, Vec<String>), opts: &AddOptions) -> std::result::Result<Added, AddError> {
        let given = ids_of(std::slice::from_ref(id));
        if let Some((key, dir, _, _)) = self.version_target(&given, opts) {
            let url = ids::arxiv_pdf_url(id.value());
            return self.add_version(&key, &dir, None, Some(url), &given, opts);
        }
        self.duplicate_by_ids(&given, opts)?;
        let (entry, fetched, incomplete) = match self.services.resolver.resolve(id) {
            Ok(res) => (parse_resolved(&res.bibtex).map_err(net_failed)?, Some(res.bibtex), None),
            // Trying again wouldn't help, as it may when the network fails: the item is made, to be
            // completed once looking up is on.
            Err(e) if e.kind == NetErrorKind::SwitchedOff => {
                let mut entry = Entry::new("misc", "new");
                add_id_fields(&mut entry, std::slice::from_ref(id));
                (entry, None, Some(Incomplete { reason: e.kind.code(), message: e.message }))
            }
            Err(e) => return Err(net_failed(e)),
        };
        let ids = merge_ids(given, &ids::of_entry(&entry));
        self.duplicate_by_ids(&ids, opts)?;
        // Only arXiv's PDFs are known to be free to fetch; for a DOI the item has no attachment.
        let download = match id {
            Identifier::Arxiv(a) => Some(ToDownload { url: ids::arxiv_pdf_url(a), arxiv: (ids::arxiv_split(a).1.is_none()).then(|| a.clone()), https_only: true }),
            _ => None,
        };
        let new = NewItem { entry, pdf: None, download, file_name: None, keep_key: false, incomplete, resolved: fetched.is_some().then(|| id.clone()), fetched, recognized: None, possible: Vec::new() };
        self.create(new, parent, opts)
    }

    fn add_bib(&mut self, e: &Entry, parent: &(PathBuf, String, Vec<String>), opts: &AddOptions) -> std::result::Result<Added, AddError> {
        self.duplicate_by_ids(&ids::of_entry(e), opts)?;
        let new = NewItem { entry: e.clone(), pdf: None, download: None, file_name: None, keep_key: true, incomplete: None, fetched: None, resolved: None, recognized: None, possible: Vec::new() };
        self.create(new, parent, opts)
    }

    /// Text nothing recognised: its first line is the title, a web address the `url` too, and
    /// what doesn't fit in the title is kept whole in `note`.
    fn add_text(&mut self, text: &str, parent: &(PathBuf, String, Vec<String>), opts: &AddOptions) -> std::result::Result<Added, AddError> {
        /// Longer than nearly any title, and short enough for a table's cell.
        const TITLE_BYTES: usize = 300;
        let text = text.trim();
        let line = text.lines().next().unwrap_or_default().trim();
        if line.is_empty() {
            return Err(Error::new("invalid_argument", "there's no text to add").into());
        }
        let title = line.get(..line.floor_char_boundary(TITLE_BYTES)).unwrap_or(line);
        let mut entry = Entry::new("misc", "new");
        entry.set("title", crate::net::latex_text(title));
        if ["http://", "https://"].iter().any(|p| text.starts_with(p)) && !text.contains(char::is_whitespace) {
            entry.set("url", text);
        }
        if title != text {
            entry.set("note", crate::net::latex_text(text));
        }
        self.create(as_is_item(entry, None, "it was added as text"), parent, opts)
    }

    /// A file that is neither a PDF nor references: a copy of it, named by its title.
    fn add_any_file(&mut self, path: &Path, parent: &(PathBuf, String, Vec<String>), opts: &AddOptions) -> std::result::Result<Added, AddError> {
        if !path.is_file() {
            return Err(Error::new("invalid_argument", format!("{} isn't a file", path.display())).at(path).into());
        }
        let hash = lock::hash_file(path).map_err(|e| Error::io(path, e))?;
        self.duplicate_by_hash(&hash, opts)?;
        let mut entry = Entry::new("misc", "new");
        entry.set("title", crate::net::latex_text(&path.file_stem().map_or_default(|n| n.to_string_lossy())));
        let ext = path.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).filter(|e| e.bytes().all(|b| b.is_ascii_alphanumeric())).unwrap_or_default();
        self.create(as_is_item(entry, Some(PdfFile { path: path.to_path_buf(), temporary: false, hash, url: None, ext }), "the file isn't a PDF or a reference file"), parent, opts)
    }

    /// Make the item: its key, then its folder built hidden beside where it goes and renamed in.
    fn create(&mut self, mut new: NewItem, parent: &(PathBuf, String, Vec<String>), opts: &AddOptions) -> std::result::Result<Added, AddError> {
        let (parent_dir, refs, collection) = parent;
        new.possible = self.index.possible(&new.entry).iter().map(|&p| self.lib.items[p].key.clone()).collect();
        let index = &self.index;
        // A folder that isn't an item (a collection) holds its name too, and a name Windows
        // reserves (`aux`) can't be a folder there: the person's key is then made anew, as a taken one.
        let kept = new.keep_key && key::is_valid(&new.entry.key) && !key::is_reserved(&new.entry.key) && !index.is_taken(&new.entry.key) && !parent_dir.join(&new.entry.key).exists();
        let taken = |k: &str| index.is_taken(k) || parent_dir.join(k).exists();
        // Nothing to make one of (an item made by hand, empty): a name for now, and one is
        // offered once there is.
        let temporary = !kept && new.file_name.is_none() && key::of_entry(&new.entry).is_none();
        let key = if kept {
            new.entry.key.clone()
        } else if temporary {
            key::temporary(taken)
        } else {
            key::generate(Some(&new.entry), new.file_name.as_deref(), taken)
        };
        new.entry.key.clone_from(&key);
        let dir = parent_dir.join(&key);
        let pdf_name = match new.pdf.as_ref().map(|p| p.ext.as_str()) {
            Some("") => key.clone(),
            ext => format!("{key}.{}", ext.unwrap_or(PDF)),
        };
        let mut attachment = new.pdf.as_ref().map(|p| LockEntry { name: pdf_name.clone(), hash: Some(p.hash.clone()), url: p.url.clone() });
        let mut download_failed = None;
        // The files the new folder gets, for its item (`Item::written`).
        let (mut bib_text, mut lock_written, mut files) = (String::new(), None, Vec::new());
        let mut meta = Metadata::for_new_item(&crate::time::now_utc());
        meta.set_tags(&opts.tags);
        if new.incomplete.is_some() {
            meta.set_incomplete(true);
        }
        if temporary {
            meta.set_provisional_key(true);
        }
        if opts.dry_run {
            if let Some(d) = &new.download {
                attachment = Some(LockEntry { name: pdf_name, hash: None, url: Some(d.url.clone()) });
            }
        } else {
            let staged = Staged::new(parent_dir, &key)?;
            let stage = staged.path();
            let target = stage.join(&pdf_name);
            if let Some(p) = &new.pdf {
                if p.temporary {
                    std::fs::rename(&p.path, &target).map_err(|e| Error::io(&p.path, e))?;
                } else {
                    let got = copy_hashing(&p.path, &target).map_err(|e| Error::io(&p.path, e))?;
                    if got != p.hash {
                        return Err(Error::new("io", format!("{} changed while it was being copied", p.path.display())).at(&p.path).into());
                    }
                }
                files.push(pdf_name.clone());
            }
            if let Some(d) = &new.download {
                attachment = Some(match self.download_pdf(d, &target) {
                    Ok((hash, url)) => {
                        files.push(pdf_name.clone());
                        LockEntry { name: pdf_name, hash: Some(hash), url: Some(url) }
                    }
                    Err(e) => {
                        // A partial file, if any: `lib fetch` writes it again either way.
                        download_failed = Some(match std::fs::remove_file(&target) {
                            Err(rm) if rm.kind() != std::io::ErrorKind::NotFound => {
                                files.push(pdf_name.clone());
                                format!("{}; and the partial {} is left ({rm})", e.message, target.display())
                            }
                            _ => e.message,
                        });
                        LockEntry { name: pdf_name, hash: None, url: Some(d.url.clone()) }
                    }
                });
            }
            bib_text = new.entry.to_canonical();
            crate::fsio::write_atomic(&stage.join(BIB_FILE), bib_text.as_bytes())?;
            item::write_metadata(stage, &meta)?;
            if let Some(a) = &attachment {
                let mut l = Lock::new();
                l.upsert(a);
                item::write_lock(stage, &l)?;
                lock_written = Some(l);
            }
            staged.place()?;
        }
        // Made from what was just written, not read back from the folder (`Item::load` there
        // was 13-73 us an add, and the app read the folder a second time for its row).
        let item = if opts.dry_run {
            Item::in_memory(dir.clone(), refs, collection.clone(), new.entry.clone(), attachment.iter().cloned().collect(), meta.tags())
        } else {
            Item::written(dir.clone(), refs, collection.clone(), &bib_text, &meta, lock_written.as_ref(), files)
        };
        let made = (!opts.dry_run).then(|| item.clone());
        self.lib.items.push(item);
        self.reindex(self.lib.items.len() - 1);
        Ok(Added {
            item: made,
            key,
            dir,
            action: Action::Created,
            entry: new.entry,
            fetched: new.fetched,
            resolved: new.resolved,
            recognized: new.recognized,
            incomplete: new.incomplete,
            attachment,
            download_failed,
            possible_duplicates: new.possible,
        })
    }

    /// Download an attachment to `target`: its hash and the URL its lock entry gets. A version
    /// the server names (arXiv's `1706.03762v7.pdf`) pins the URL, so `lib fetch` later gets
    /// these bytes, not a newer version's.
    fn download_pdf(&self, d: &ToDownload, target: &Path) -> Result<(String, String)> {
        let got = self.services.downloader.download(&d.url, &DownloadOptions { max_bytes: MAX_PDF_BYTES, https_only: d.https_only }, target).map_err(|e| Error::new(e.kind.code(), e.message))?;
        if !looks_like_pdf(target) {
            return Err(Error::new("not_a_pdf", format!("{} didn't give a PDF", d.url)));
        }
        let hash = got.hash.clone();
        let mut url = d.url.clone();
        if let (Some(id), Some(name)) = (&d.arxiv, &got.file_name)
            && let Some(v) = served_version(id, name)
        {
            url = ids::arxiv_pdf_url(&format!("{id}v{v}"));
        }
        Ok((hash, url))
    }

    /// A PDF (a file, or what a PDF's URL gives) as an existing item's main attachment,
    /// `<key>.pdf` (spec 7.1: a PDF dropped on an item that has none).
    fn attach(&mut self, key: &str, req: &Request, opts: &AddOptions) -> std::result::Result<Added, AddError> {
        let pos = self.lib.items.iter().position(|i| key::same(&i.key, key)).ok_or_else(|| Error::new("no_such_item", format!("no item {key} in the project")))?;
        let name = format!("{}.pdf", self.lib.items[pos].key);
        let (pdf, download) = match &req.input {
            Input::Pdf(path) => {
                if !path.is_file() {
                    return Err(Error::new("invalid_argument", format!("{} isn't a file", path.display())).at(path).into());
                }
                if !looks_like_pdf(path) {
                    return Err(Error::new("not_a_pdf", format!("{} isn't a PDF", path.display())).at(path).into());
                }
                let hash = lock::hash_file(path).map_err(|e| Error::io(path, e))?;
                (Some(PdfFile { path: path.clone(), temporary: false, hash, url: None, ext: PDF.to_string() }), None)
            }
            Input::PdfUrl(u) => (None, Some(ToDownload { url: u.clone(), arxiv: None, https_only: false })),
            _ => return Err(Error::new("invalid_argument", format!("{}: only a PDF can be given to an item", req.label)).into()),
        };
        let attachment = self.place(pos, name, pdf, download, false, opts)?;
        Ok(self.added_to(pos, Action::Attached, attachment))
    }

    /// Another version of an arXiv paper the project has: replace the item's PDF with it, or
    /// add it beside (`<key>-v<N>.pdf`). The PDF is the one given (`pdf`) or downloaded (`url`).
    fn add_version(&mut self, key: &str, dir: &Path, pdf: Option<PdfFile>, url: Option<String>, ids: &EntryIds, opts: &AddOptions) -> std::result::Result<Added, AddError> {
        let mode = opts.new_version.unwrap_or(NewVersion::Attach);
        let version = ids.arxiv.as_ref().and_then(|(_, v)| *v).unwrap_or(0);
        let name = match mode {
            NewVersion::Replace => format!("{key}.pdf"),
            NewVersion::Attach => format!("{key}-v{version}.pdf"),
        };
        let pos = self.lib.items.iter().position(|i| i.dir == dir).ok_or_else(|| Error::new("no_such_item", format!("no item {key}")))?;
        let download = url.map(|url| ToDownload { url, arxiv: None, https_only: true });
        let replace = mode == NewVersion::Replace;
        let attachment = self.place(pos, name, pdf, download, replace, opts)?;
        Ok(self.added_to(pos, if replace { Action::Replaced } else { Action::Attached }, attachment))
    }

    /// Put a PDF into the existing item at `pos` as `name`: the one given (`pdf`) or downloaded
    /// (in a dry run, not downloaded: its hash is then unknown). With `replace` it takes the
    /// place of the file there (another arXiv version's). Otherwise it goes only where there is
    /// none: a name the item has on disk is refused, and so is one `lock.toml` lists with another
    /// file's hash (then it's that file that is missing, for `lib fetch`); one it lists with
    /// this hash, or with none, is filled in and keeps its URL. The same bytes as any other
    /// attachment in the project are a duplicate, unless forced. Its lock entry.
    fn place(&mut self, pos: usize, name: String, pdf: Option<PdfFile>, download: Option<ToDownload>, replace: bool, opts: &AddOptions) -> std::result::Result<LockEntry, AddError> {
        let (dir, key) = (self.lib.items[pos].dir.clone(), self.lib.items[pos].key.clone());
        if !replace && self.lib.items[pos].files.contains(&name) {
            return Err(Error::new("key_exists", format!("{key} has {name} already")).at(dir.join(&name)).into());
        }
        let listed = if replace { None } else { self.lib.items[pos].lock.iter().find(|e| e.name == name).cloned() };
        // The PDF in a temporary file beside where it goes (a dry run's in the system's).
        let system;
        let tmp = temp_in(if opts.dry_run { system = std::env::temp_dir(); &system } else { &dir }, "attach");
        let guard = DropGuard::new(tmp.clone(), remove_path);
        let mut attachment = LockEntry { name: name.clone(), hash: None, url: None };
        let pdf = match (pdf, download) {
            (Some(p), _) => Some(p),
            (None, Some(d)) if opts.dry_run => {
                attachment.url = Some(d.url);
                None
            }
            (None, Some(d)) => {
                reserve(&tmp).map_err(|e| Error::io(&tmp, e))?;
                let (hash, url) = self.download_pdf(&d, &tmp)?;
                Some(PdfFile { path: tmp.clone(), temporary: true, hash, url: Some(url), ext: PDF.to_string() })
            }
            (None, None) => return Err(Error::new("invalid_argument", "no PDF to add").into()),
        };
        if let Some(p) = &pdf {
            if let Some(want) = listed.as_ref().and_then(|e| e.hash.as_ref())
                && *want != p.hash
            {
                return Err(Error::new("hash_mismatch", format!("{key}'s lock.toml lists {name} as another file ({want}, not {})", p.hash)).at(dir.join(&name)).into());
            }
            // The entry being filled in holds this hash already: not a duplicate of itself.
            if !opts.force
                && let Some(other) = self.index.by_hash(&p.hash).iter().map(|&q| &self.lib.items[q]).find(|i| i.lock.iter().any(|e| !e.is_asset() && e.hash.as_deref() == Some(p.hash.as_str()) && !(i.dir == dir && e.name == name)))
            {
                return Err(AddError::Duplicate { rule: Rule::Hash, key: other.key.clone(), dir: other.dir.clone() });
            }
            attachment.hash = Some(p.hash.clone());
            attachment.url.clone_from(&p.url);
        }
        attachment.url = attachment.url.or_else(|| listed.and_then(|e| e.url));
        if let Some(p) = pdf.filter(|_| !opts.dry_run) {
            if p.path != tmp {
                if p.temporary {
                    std::fs::rename(&p.path, &tmp).map_err(|e| Error::io(&p.path, e))?;
                } else {
                    let got = copy_hashing(&p.path, &tmp).map_err(|e| Error::io(&p.path, e))?;
                    if got != p.hash {
                        return Err(Error::new("io", format!("{} changed while it was being copied", p.path.display())).at(&p.path).into());
                    }
                }
            }
            let target = dir.join(&name);
            if !replace && target.exists() {
                return Err(Error::new("key_exists", format!("{} appeared meanwhile", target.display())).at(&target).into());
            }
            let mut l = self.lib.items[pos].read_lock()?;
            l.upsert(&attachment);
            std::fs::rename(&tmp, &target).map_err(|e| Error::io(&target, e))?;
            DropGuard::dismiss(guard);
            item::write_lock(&dir, &l)?;
            let (refs, coll) = (self.lib.items[pos].refs.clone(), self.lib.items[pos].collection.clone());
            self.lib.items[pos] = Item::load(&dir, &refs, coll);
            self.reindex(pos);
        }
        Ok(attachment)
    }

    /// The report of a PDF put into the existing item at `pos`.
    fn added_to(&self, pos: usize, action: Action, attachment: LockEntry) -> Added {
        let item = &self.lib.items[pos];
        Added {
            item: None,
            key: item.key.clone(),
            dir: item.dir.clone(),
            action,
            entry: item.bib.clone().unwrap_or_else(|| Entry::new("misc", &item.key)),
            fetched: None,
            resolved: None,
            recognized: None,
            incomplete: None,
            attachment: Some(attachment),
            download_failed: None,
            possible_duplicates: Vec::new(),
        }
    }
}

/// The version in the file name arXiv serves a paper's PDF under, `id` given without one:
/// `1706.03762v7.pdf`, and for an old-style id (`hep-th/9901001`) the name without the slash
/// (`hep-th9901001v1.pdf`) or its number alone (`9901001v1.pdf`).
fn served_version(id: &str, name: &str) -> Option<u32> {
    let joined = id.replace('/', "");
    let last = id.rsplit('/').next().unwrap_or(id);
    [id, joined.as_str(), last].into_iter().find_map(|p| {
        let v = name.strip_circumfix(p, ".pdf")?.strip_prefix('v')?;
        (!v.is_empty() && v.bytes().all(|c| c.is_ascii_digit())).then(|| v.parse().ok()).flatten()
    })
}
