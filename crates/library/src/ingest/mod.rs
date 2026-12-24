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
mod request;
mod staged;
mod version;
pub mod web;

pub use complete::Completed;
pub use request::{Input, Request, as_is, blank, classify, entry_of, expand_macros, from_bib_text, from_text, is_blank, losses, named_in, not_references, unsure};
pub use staged::{Staged, copy_hashing, looks_like_pdf, refuse_symlinks};

use crate::bibtex::{self, Entry};
use crate::fsio::is_safe_relative;
use crate::ids::{self, EntryIds, Identifier};
use crate::item::{self, BIB_FILE, Item};
use crate::lock::{self, Lock, LockEntry};
use crate::metadata::Metadata;
use crate::net::{DownloadOptions, Downloader, NetError, NetErrorKind, Recognized, Recognizer, RecognizerInput, Resolver};
use crate::scan::Library;
use crate::{Error, Result, key};
use dup::Rule;
pub(crate) use staged::{remove_path, temp_in};
use staged::reserve;
use std::mem::DropGuard;
use std::path::{Path, PathBuf};
use version::served_version;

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

/// What identifiers given or recognised are compared by. An ISBN beside a DOI or an arXiv id is
/// that of the volume the paper is in; alone, it names a book.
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
    if ids.doi.is_some() || ids.arxiv.is_some() {
        ids.isbns.clear();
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
            let ids = merge_ids(stamped, &dup::entry_ids(&new.entry));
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
        let ids = merge_ids(dup::entry_ids(&new.entry), &new.recognized.as_ref().map_or_default(|r| ids_of(&r.identifiers())));
        if let Some((key, dir, _, _)) = self.version_target(&ids, opts) {
            return self.add_version(&key, &dir, Some(pdf), None, &ids, opts);
        }
        self.duplicate_by_ids(&ids, opts)?;
        new.pdf = Some(pdf);
        self.create(new, parent, opts)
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
        let ids = merge_ids(given, &dup::entry_ids(&entry));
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
        self.duplicate_by_ids(&dup::entry_ids(e), opts)?;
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
}
