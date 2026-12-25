//! Ingest (spec 7): getting papers into a project. Each input — a PDF, a PDF's URL, an
//! identifier, a BibTeX entry or a record of another reference file — becomes an item folder, built in a hidden folder of the
//! reference directory and renamed into place, so a failure never leaves half an item, and the person's PDF is
//! copied, never moved. Citation keys are made here and nowhere else.
//!
//! The network is reached only through [`crate::net`]'s traits, and the PDF's text only through
//! [`PdfReader`] (this crate doesn't read PDFs; `lanti-library-pdf` does).

mod complete;
pub mod dup;
pub mod fetch;
pub mod folder;
mod land;
mod request;
mod staged;
mod version;
pub mod web;

pub use complete::Completed;
pub(crate) use request::comments_lost;
pub use request::{Input, Request, as_is, blank, classify, entry_of, from_bib_text, from_text, is_blank, losses, named_in, not_references, unsure};
pub use staged::{Hidden, Staged, copy_hashing, hidden, into_place, looks_like_pdf, refuse_symlinks};
pub use version::{Relocated, Slot};

use crate::bibtex::{self, Entry};
use crate::ids::{self, EntryIds, Identifier};
use crate::item::Item;
use crate::lock::{self, LockEntry};
use crate::net::{Address, Downloader, NetError, NetErrorKind, Recognized, Recognizer, RecognizerInput, Resolver};
use crate::scan::Library;
use crate::{Error, Result, collection};
use dup::Rule;
use land::{BATCH, NewItem, PdfFile, Ready};
pub(crate) use staged::temp_in;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use version::{Source, ToDownload};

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

    /// The annotations of the item in `dir`, whose PDF was replaced, found again in the one there
    /// now and written back (spec 5): the new file may set the text elsewhere. What can't be found
    /// keeps its place and is marked unlocated.
    fn relocate(&self, dir: &Path) -> Result<Relocated>;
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
    /// For [`Action::Replaced`]: what became of its annotations, or why they couldn't be looked
    /// for. The PDF is in either way. `None` in a dry run, which looks for none.
    pub relocated: Option<Result<Relocated>>,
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

/// Adds inputs to one project; each sees the items the ones before it added, and what other programs
/// did meanwhile.
///
/// Whatever takes time comes first: lookups, downloads, a PDF copied to the disk it goes to. Only
/// then is the project held ([`crate::guard::projects`]), caught up with, looked through for the
/// same paper once more, and the item named and put in place (`land`).
pub struct Ingest<'a> {
    pub lib: &'a mut Library,
    pub services: Services<'a>,
    /// The duplicate checks' index of `lib`, kept up to date with it.
    index: dup::Index,
    /// The collections things went to, as they were named, that are there or were: one renamed or
    /// deleted while a paper is looked up isn't made again.
    there: HashSet<String>,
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
                    ids.arxiv = Some(ids::arxiv_key(a));
                }
            }
            Identifier::Isbn(i) => ids.isbns.push(lanti_ref_formats::item::to_isbn13(i)),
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
        Self::with_index(lib, dup::Index::default(), services)
    }

    /// With the index an earlier one of this library left ([`Ingest::into_index`]): making it anew
    /// reads every entry's identifiers, 18 ms for 5,000 items. A default one is made whole here.
    pub fn with_index(lib: &'a mut Library, mut index: dup::Index, services: Services<'a>) -> Self {
        index.follow(lib);
        Ingest { lib, services, index, there: HashSet::new() }
    }

    /// The index, for the next one on the same library.
    pub fn into_index(self) -> dup::Index {
        self.index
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
        let ready = self.ready(req, opts);
        self.land_one(ready, opts)
    }

    /// Add many, each with its options; `done` is told what became of each, in order, as soon as it
    /// is known. Those that need nothing looked up (a reference file's records) go in [`BATCH`] at a time, their files written side
    /// by side: 1,000 records one by one spent 7 s waiting for the disk.
    pub fn add_all(&mut self, reqs: &[(&Request, &AddOptions)], mut done: impl FnMut(std::result::Result<Added, AddError>)) {
        let at_once = |(req, opts): &(&Request, &AddOptions)| opts.to.is_none() && matches!(req.input, Input::Bib(_) | Input::Unreadable(_) | Input::Text(_));
        for group in reqs.chunk_by(|a, b| at_once(a) && at_once(b)) {
            for some in group.chunks(BATCH) {
                let ready = some.iter().map(|(req, opts)| (self.ready(req, opts), *opts)).collect();
                self.land(ready).into_iter().for_each(&mut done);
            }
        }
    }

    /// All of adding `req` that needs no hold on the project: what is known of it, its PDF copied
    /// or downloaded. A duplicate is refused here already when it shows, so that nothing is
    /// looked up or downloaded for one.
    fn ready(&mut self, req: &Request, opts: &AddOptions) -> std::result::Result<Ready, AddError> {
        match self.look_up(req, opts) {
            // Of an item that has moved or gone since the library was read. (A dry run's own
            // aren't on disk.)
            Err(AddError::Duplicate { dir, .. } | AddError::OtherVersion { dir, .. }) if !opts.dry_run && !crate::transfer::is_item(&dir) => {
                self.catch_up();
                self.look_up(req, opts)
            }
            r => r,
        }
    }

    fn look_up(&mut self, req: &Request, opts: &AddOptions) -> std::result::Result<Ready, AddError> {
        if let Some(key) = &opts.to {
            return self.attach(key, req, opts).map(Ready::Done);
        }
        // A collection that can't be is refused before anything is asked for.
        self.target(&opts.collection)?;
        match &req.input {
            Input::Pdf(path) => {
                let hash = pdf_hash(path)?;
                let file_name = path.file_name().map_or_default(|n| n.to_string_lossy().into_owned());
                self.ready_pdf(PdfFile::at(path.clone(), hash, None), None, file_name, opts)
            }
            Input::PdfUrl(url) => self.ready_pdf_url(url, opts),
            Input::Id(id) => self.ready_id(id, opts),
            Input::Bib(e) => Ok(Ready::New(NewItem { keep_key: true, ids: dup::entry_ids(e), ..NewItem::of(e.clone()) })),
            Input::Unreadable(e) => Err(AddError::Failed(e.clone())),
            Input::Text(text) => ready_text(text),
            Input::File(path) => self.ready_any_file(path, opts),
        }
    }

    /// The item at `pos` was made or changed: the duplicate checks see it as it is now.
    fn reindex(&mut self, pos: usize) {
        self.index.set(pos, &self.lib.items[pos]);
    }

    /// Where new items go: the collection ([`collection::target`]), perhaps still to be made.
    /// `no_such_collection` when it was there and isn't any more.
    fn target(&mut self, collection: &str) -> Result<collection::Target> {
        let t = collection::target(&self.lib.project, &crate::transfer::parse_collection(collection)?)?;
        if t.parts.is_empty() {
            return Ok(t);
        }
        if t.dir.is_dir() {
            self.there.insert(collection.to_string());
        } else if self.there.contains(collection) {
            return Err(Error::new("no_such_collection", format!("the collection {collection} was renamed or removed meanwhile")).at(&t.dir));
        }
        Ok(t)
    }

    /// A hidden folder for an item whose PDF comes before its key; a dry run's is in the system's
    /// temporary folder, for it writes nothing into the project.
    fn stage(&mut self, opts: &AddOptions) -> Result<Staged> {
        if opts.dry_run {
            let temp = std::env::temp_dir();
            return Staged::within(&temp, &temp);
        }
        let to = self.target(&opts.collection)?;
        Staged::within(to.root(), &to.dir)
    }

    fn duplicate_by_ids(&self, ids: &EntryIds, opts: &AddOptions) -> std::result::Result<(), AddError> {
        if opts.force {
            return Ok(());
        }
        let Some((rule, pos)) = self.index.by_ids(ids, None) else { return Ok(()) };
        let item = &self.lib.items[pos];
        let (key, dir) = (item.key.clone(), item.dir.clone());
        match dup::other_version(item, ids).filter(|_| matches!(rule, Rule::Doi | Rule::Arxiv)) {
            Some((have, new)) => Err(AddError::OtherVersion { key, dir, have, new }),
            None => Err(AddError::Duplicate { rule, key, dir }),
        }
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

    /// Download a PDF and add it as one of the person's own files is added.
    fn ready_pdf_url(&mut self, url: &str, opts: &AddOptions) -> std::result::Result<Ready, AddError> {
        let stage = self.stage(opts)?;
        let got = self.download(&ToDownload { url: url.to_string(), from: Address::Given }, stage.path())?;
        let file_name = got.file_name.unwrap_or_else(|| web::file_name(url));
        self.ready_pdf(got.pdf, Some(stage), file_name, opts)
    }

    /// A PDF: recognise it, resolve what was recognised, and what is known makes the item. In
    /// `stage` already when it was downloaded; one of the person's is copied there at the end.
    ///
    /// An arXiv PDF says itself which paper and version it is, in the stamp up page 1's margin:
    /// then that id is resolved and the recogniser isn't asked (no page text leaves the machine,
    /// and it works with recognition switched off), and the version is compared as one given in
    /// the input is (spec 7.2's question). The stamp is the file's own statement, so its id wins
    /// over any the resolved entry names. Its arXiv URL, version and all, goes in `lock.toml` for
    /// a local file: where those bytes are published, and what the next comparison reads.
    fn ready_pdf(&mut self, mut pdf: PdfFile, stage: Option<Staged>, file_name: String, opts: &AddOptions) -> std::result::Result<Ready, AddError> {
        if let Some(hash) = &pdf.hash {
            self.duplicate_by_hash(hash, opts)?;
        }
        let offline_or = |e: &NetError, other: &'static str| match e.kind {
            NetErrorKind::Network | NetErrorKind::Unavailable => "offline",
            NetErrorKind::SwitchedOff => e.kind.code(),
            _ => other,
        };
        let mut new = NewItem::of(Entry::new("misc", "new"));
        let mut stamped = false;
        let list = match self.look(pdf.path().unwrap_or_else(|| Path::new("")), &file_name) {
            Err(why) => {
                new.incomplete = Some(why);
                Vec::new()
            }
            Ok(FirstLook::Stamp(stamp)) => {
                stamped = true;
                pdf.url.get_or_insert_with(|| ids::arxiv_pdf_url(&stamp.versioned()));
                vec![Identifier::Arxiv(stamp.versioned())]
            }
            Ok(FirstLook::Input(input)) => match self.services.recognizer.recognize(&input) {
                Err(e) => {
                    new.incomplete = Some(Incomplete { reason: offline_or(&e, "unrecognized"), message: format!("recognition failed: {e}") });
                    Vec::new()
                }
                Ok(None) => {
                    new.incomplete = Some(Incomplete { reason: "unrecognized", message: "the recogniser didn't recognise it".into() });
                    Vec::new()
                }
                Ok(Some(r)) => {
                    let list = r.identifiers();
                    new.recognized = Some(r);
                    list
                }
            },
        };
        let known = ids_of(&list);
        if let Some(dir) = self.version_target(&known, opts) {
            return self.add_version(&dir, Source::File(pdf), &known, opts).map(Ready::Done);
        }
        self.duplicate_by_ids(&known, opts)?;
        if !list.is_empty() || new.recognized.is_some() {
            match self.resolve_first(&list) {
                Ok((e, raw, id)) => {
                    new.entry = e;
                    if let Some(r) = &new.recognized {
                        fill_from_recognized(&mut new.entry, r);
                    }
                    new.fetched = Some(raw);
                    new.resolved = Some(id);
                }
                Err(last) => {
                    if let Some(r) = &new.recognized {
                        new.entry = r.to_entry();
                    }
                    add_id_fields(&mut new.entry, &list);
                    if let Some(e) = last {
                        let what = list.iter().map(|i| format!("{} {}", i.kind(), i.value())).collect::<Vec<_>>().join(", ");
                        new.incomplete = Some(Incomplete { reason: offline_or(&e, "unresolved"), message: format!("{what} couldn't be resolved: {e}") });
                    }
                }
            }
        }
        // The entry's own identifiers, and those the file gave: checked again now they're known.
        let of_entry = dup::entry_ids(&new.entry);
        new.ids = if stamped { merge_ids(known, &of_entry) } else { merge_ids(of_entry, &known) };
        new.file_name = Some(file_name);
        self.with_file(new, pdf, stage, opts)
    }

    /// `new` with its attachment, copied to the disk the item goes to unless it is there already.
    fn with_file(&mut self, mut new: NewItem, mut pdf: PdfFile, stage: Option<Staged>, opts: &AddOptions) -> std::result::Result<Ready, AddError> {
        if stage.is_none() && !opts.dry_run {
            // One that is there by now isn't copied for nothing.
            if self.version_target(&new.ids, opts).is_none() {
                self.duplicate_by_ids(&new.ids, opts)?;
            }
            let own = self.stage(opts)?;
            pdf = pdf.copied_into(own.path())?;
            new.stage = Some(own);
        } else {
            new.stage = stage;
        }
        new.pdf = Some(pdf);
        Ok(Ready::New(new))
    }

    fn ready_id(&mut self, id: &Identifier, opts: &AddOptions) -> std::result::Result<Ready, AddError> {
        let given = ids_of(std::slice::from_ref(id));
        if let Some(dir) = self.version_target(&given, opts) {
            let from = Source::Url(ToDownload { url: ids::arxiv_pdf_url(id.value()), from: Address::Ours });
            return self.add_version(&dir, from, &given, opts).map(Ready::Done);
        }
        self.duplicate_by_ids(&given, opts)?;
        let mut new = NewItem::of(Entry::new("misc", "new"));
        match self.services.resolver.resolve(id) {
            Ok(res) => {
                new.entry = parse_resolved(&res.bibtex).map_err(net_failed)?;
                new.fetched = Some(res.bibtex);
                new.resolved = Some(id.clone());
            }
            // Trying again wouldn't help, as it may when the network fails: the item is made, to be
            // completed once looking up is on.
            Err(e) if e.kind == NetErrorKind::SwitchedOff => {
                add_id_fields(&mut new.entry, std::slice::from_ref(id));
                new.incomplete = Some(Incomplete { reason: e.kind.code(), message: e.message });
            }
            Err(e) => return Err(net_failed(e)),
        }
        new.ids = merge_ids(given, &dup::entry_ids(&new.entry));
        self.duplicate_by_ids(&new.ids, opts)?;
        // Only arXiv's PDFs are known to be free to fetch; for a DOI the item has no attachment.
        if let Identifier::Arxiv(a) = id {
            let d = ToDownload { url: ids::arxiv_pdf_url(a), from: Address::Ours };
            if opts.dry_run {
                new.pdf = Some(PdfFile::to_fetch(d.url));
            } else {
                let stage = self.stage(opts)?;
                new.pdf = Some(self.download(&d, stage.path()).map(|got| got.pdf).unwrap_or_else(|e| {
                    // Listed with its address, for `lib fetch`.
                    new.download_failed = Some(e.message);
                    PdfFile::to_fetch(d.url)
                }));
                new.stage = Some(stage);
            }
        }
        Ok(Ready::New(new))
    }

    /// A file that is neither a PDF nor references: a copy of it, named by its title.
    fn ready_any_file(&mut self, path: &Path, opts: &AddOptions) -> std::result::Result<Ready, AddError> {
        if !path.is_file() {
            return Err(Error::new("invalid_argument", format!("{} isn't a file", path.display())).at(path).into());
        }
        let hash = lock::hash_file(path).map_err(|e| Error::io(path, e))?;
        self.duplicate_by_hash(&hash, opts)?;
        let mut entry = Entry::new("misc", "new");
        entry.set("title", crate::net::latex_text(&path.file_stem().map_or_default(|n| n.to_string_lossy())));
        let ext = path.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).filter(|e| e.bytes().all(|b| b.is_ascii_alphanumeric())).unwrap_or_default();
        let mut file = PdfFile::at(path.to_path_buf(), hash, None);
        file.ext = ext;
        self.with_file(as_is_item(entry, "the file isn't a PDF or a reference file"), file, None, opts)
    }
}

/// An item made of what nothing recognised, to be completed by the person.
fn as_is_item(entry: Entry, why: &str) -> NewItem {
    NewItem { incomplete: Some(Incomplete { reason: "unrecognized", message: why.to_string() }), ..NewItem::of(entry) }
}

/// Text nothing recognised: its first line is the title, a web address the `url` too, and
/// what doesn't fit in the title is kept whole in `note`.
fn ready_text(text: &str) -> std::result::Result<Ready, AddError> {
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
    Ok(Ready::New(as_is_item(entry, "it was added as text")))
}

/// The hash of a PDF the person gave: an error when it isn't one.
fn pdf_hash(path: &Path) -> Result<String> {
    if !path.is_file() {
        return Err(Error::new("invalid_argument", format!("{} isn't a file", path.display())).at(path));
    }
    if !looks_like_pdf(path) {
        return Err(Error::new("not_a_pdf", format!("{} isn't a PDF", path.display())).at(path));
    }
    lock::hash_file(path).map_err(|e| Error::io(path, e))
}
