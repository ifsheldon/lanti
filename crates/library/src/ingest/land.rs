//! What is ready going into the project: named, checked against what is there by now, written and
//! put in place, all while the project is held ([`crate::guard::projects`]).

use super::staged::{Staged, copy_hashing};
use super::version::Source;
use super::{Action, AddError, AddOptions, Added, Incomplete, Ingest};
use crate::bibtex::{Entry, Part};
use crate::guard::{self, Projects};
use crate::hidden::{self, Hidden};
use crate::ids::{EntryIds, Identifier};
use crate::item::{self, BIB_FILE, Item};
use crate::kept::{Kept, Of};
use crate::lock::{Lock, LockEntry};
use crate::metadata::Metadata;
use crate::project::Project;
use crate::net::Recognized;
use crate::{Error, ErrorKind, FileKind, Result, collection, key};
use std::path::{Path, PathBuf};

/// How many items are written while the project is held once: enough that catching up with the
/// disk before each batch is nothing beside the writing, few enough that another program waits
/// for a fraction of a second. What a queue gives [`Ingest::add_all`] at a time.
pub const BATCH: usize = 64;

type Outcome = std::result::Result<Added, AddError>;

/// The bytes of a file on its way in.
enum At {
    /// Not here: to be fetched later, or a dry run that downloads nothing.
    Nowhere,
    /// The person's own file: copied, never moved.
    Theirs(PathBuf),
    /// Ours, under a hidden name: moved, and removed when it isn't.
    Ours(Hidden),
}

/// The PDF or the book an item gets (or, for [`super::Input::File`], the file of another kind).
pub(super) struct PaperFile {
    at: At,
    pub(super) hash: Option<String>,
    /// Where it can be had, for `lock.toml`.
    pub(super) url: Option<String>,
    /// The attachment's extension: that of a [`FileKind`], but for a file of another kind (empty: none).
    pub(super) ext: String,
}

impl PaperFile {
    /// One of the person's files.
    pub(super) fn at(path: PathBuf, kind: FileKind, hash: String, url: Option<String>) -> Self {
        PaperFile { at: At::Theirs(path), hash: Some(hash), url, ext: kind.ext().to_string() }
    }

    /// One downloaded to `path`, a name of ours.
    pub(super) fn downloaded(path: Hidden, kind: FileKind, hash: String, url: Option<String>) -> Self {
        PaperFile { at: At::Ours(path), hash: Some(hash), url, ext: kind.ext().to_string() }
    }

    /// One that isn't here, only where it is known: a PDF, unless its address says that it is a book.
    pub(super) fn to_fetch(url: String) -> Self {
        let kind = FileKind::of_name(&super::web::file_name(&url)).unwrap_or(FileKind::Pdf);
        PaperFile { at: At::Nowhere, hash: None, url: Some(url), ext: kind.ext().to_string() }
    }

    pub(super) fn kind(&self) -> Option<FileKind> {
        FileKind::ALL.into_iter().find(|k| k.ext() == self.ext)
    }

    pub(super) fn path(&self) -> Option<&Path> {
        match &self.at {
            At::Nowhere => None,
            At::Theirs(p) => Some(p),
            At::Ours(p) => Some(p),
        }
    }

    /// The same as a file of ours in the folder `dir`, from where a rename puts it in place.
    pub(super) fn copied_into(self, dir: &Path) -> Result<Self> {
        let from = match &self.at {
            At::Nowhere => return Ok(self),
            At::Ours(p) if p.parent() == Some(dir) => return Ok(self),
            At::Theirs(p) => p,
            At::Ours(p) => &**p,
        };
        let to = hidden::file(dir);
        // Ours may be moved; on another file system it is copied after all.
        if !(matches!(self.at, At::Ours(_)) && std::fs::rename(from, &*to).is_ok()) {
            let got = copy_hashing(from, &to).map_err(|e| Error::io(from, e))?;
            if self.hash.as_ref().is_some_and(|h| *h != got) {
                return Err(Error::new(ErrorKind::Io, format!("{} changed while it was being copied", from.display())).at(from));
            }
        }
        Ok(PaperFile { at: At::Ours(to), ..self })
    }
}

/// What a new item is made of.
pub(super) struct NewItem {
    pub(super) entry: Entry,
    /// What it is compared with the project's items by.
    pub(super) ids: EntryIds,
    pub(super) pdf: Option<PaperFile>,
    /// Its folder, when a file is in it already.
    pub(super) stage: Option<Staged>,
    /// The original file name, the key's last resort.
    pub(super) file_name: Option<String>,
    /// Keep the entry's own key when it is valid and free (BibTeX the person gave).
    pub(super) keep_key: bool,
    pub(super) incomplete: Option<Incomplete>,
    pub(super) fetched: Option<String>,
    pub(super) resolved: Option<Identifier>,
    pub(super) recognized: Option<Recognized>,
    pub(super) download_failed: Option<String>,
}

impl NewItem {
    pub(super) fn of(entry: Entry) -> Self {
        NewItem { entry, ids: EntryIds::default(), pdf: None, stage: None, file_name: None, keep_key: false, incomplete: None, fetched: None, resolved: None, recognized: None, download_failed: None }
    }
}

/// An input once all that takes time is done.
#[expect(clippy::large_enum_variant, reason = "a batch of at most 64, each moved twice")]
pub(super) enum Ready {
    New(NewItem),
    /// It went into an item that is there already.
    Done(Added),
}

/// A new item with its place, still to be written.
struct Named {
    new: NewItem,
    key: String,
    dir: PathBuf,
    /// Its place in the library, held for it.
    pos: usize,
    /// The collection it goes to.
    to: collection::Place,
    meta: Metadata,
    possible: Vec<String>,
}

/// A PDF that turned out to be another version for the item in `dir`.
struct Version {
    /// Its place among what is added together.
    at: usize,
    pdf: PaperFile,
    dir: PathBuf,
    ids: EntryIds,
    /// The folder the PDF may be in until then.
    _stage: Option<Staged>,
}

/// [`crate::edit::without_controls`] over an entry's fields.
pub(super) fn clean(e: &mut Entry) {
    for p in e.fields.iter_mut().flat_map(|f| f.value.parts.iter_mut()) {
        match p {
            Part::Braced(t) | Part::Quoted(t) | Part::Number(t) | Part::Macro(t) => crate::edit::without_controls(t),
        }
    }
}

impl Ingest<'_> {
    /// The project held, and the library and its index in step with the disk.
    pub(super) fn hold_project(&mut self) -> Result<Projects> {
        let held = guard::projects([self.lib.project.root.as_path()])?;
        self.catch_up(&held);
        Ok(held)
    }

    pub(super) fn catch_up(&mut self, held: &Projects) {
        self.lib.catch_up(held);
        self.index.follow(self.lib);
    }

    pub(super) fn land_one(&mut self, ready: std::result::Result<Ready, AddError>, opts: &AddOptions) -> Outcome {
        self.land(vec![(ready, opts)]).pop().unwrap_or_else(|| Err(Error::new(ErrorKind::Io, "nothing was added").into()))
    }

    /// Put what is ready in place: what became of each, in order.
    pub(super) fn land(&mut self, ready: Vec<(std::result::Result<Ready, AddError>, &AddOptions)>) -> Vec<Outcome> {
        let mut out: Vec<Option<Outcome>> = Vec::with_capacity(ready.len());
        let mut left: Vec<(usize, NewItem, &AddOptions)> = Vec::new();
        let mut versions = Vec::new();
        for (at, (r, opts)) in ready.into_iter().enumerate() {
            out.push(match r {
                Ok(Ready::New(new)) => {
                    left.push((at, new, opts));
                    None
                }
                Ok(Ready::Done(added)) => Some(Ok(added)),
                Err(e) => Some(Err(e)),
            });
        }
        // A dry run writes nothing: nobody waits for it, and its items aren't on disk to be found.
        if left.iter().any(|(_, _, o)| !o.dry_run) {
            match guard::projects([self.lib.project.root.as_path()]) {
                Ok(held) => {
                    while !left.is_empty() {
                        self.catch_up(&held);
                        left = self.land_some(Some(&held), left, &mut out, &mut versions);
                    }
                }
                Err(e) => left.into_iter().for_each(|(at, _, _)| out[at] = Some(Err(e.clone().into()))),
            }
        } else {
            self.land_some(None, left, &mut out, &mut versions);
        }
        // An item there already may be another project's, by a link: that one is to be held.
        for (Version { at, pdf, dir, ids, _stage }, opts) in versions {
            out[at] = Some(self.add_version(&dir, Source::File(pdf), &ids, opts));
        }
        out.into_iter().flatten().collect()
    }

    /// Name `news` and write them side by side, with the project `held` (`None`: all are dry runs);
    /// those that are another version for an item there go to `versions`. Given back are those taken
    /// for the same paper as one that then couldn't be written: they are to be tried without it.
    fn land_some<'o>(&mut self, held: Option<&Projects>, news: Vec<(usize, NewItem, &'o AddOptions)>, out: &mut [Option<Outcome>], versions: &mut Vec<(Version, &'o AddOptions)>) -> Vec<(usize, NewItem, &'o AddOptions)> {
        let mut named = Vec::with_capacity(news.len());
        let mut twice = Vec::new();
        for (at, mut new, opts) in news {
            if let Some(dir) = self.version_target(&new.ids, opts)
                && let Some(pdf) = new.pdf.take_if(|p| p.path().is_some())
            {
                versions.push((Version { at, pdf, dir, ids: new.ids, _stage: new.stage }, opts));
                continue;
            }
            let hash = new.pdf.as_ref().and_then(|p| p.hash.clone());
            if let Err(e) = hash.map_or(Ok(()), |h| self.duplicate_by_hash(&h, opts)).and_then(|()| self.duplicate_by_ids(&new.ids, opts)) {
                twice.push((at, new, opts, e));
                continue;
            }
            match self.name(new, opts) {
                Ok(n) => named.push((at, n, opts)),
                Err(e) => out[at] = Some(Err(e.into())),
            }
        }
        let real = |o: &AddOptions| held.filter(|_| !o.dry_run);
        let written = lanti_files::parallel::at_once(&named, |(_, n, opts)| real(opts).map(|held| Ok((held, write(n)?))).transpose());
        let mut failed: Vec<PathBuf> = Vec::new();
        for ((at, mut n, opts), written) in named.into_iter().zip(written) {
            let own = n.new.stage.take();
            let made = written.and_then(|w| w.map(|(held, (stage, item))| stage.or(own).map_or(Ok(()), |s| s.place_as(held, &n.dir)).map(|()| item)).transpose());
            out[at] = Some(match made {
                Ok(item) => {
                    if let Some(i) = &item {
                        self.lib.items[n.pos] = i.clone();
                        self.reindex(n.pos);
                        self.there.insert(opts.collection.folded());
                    }
                    Ok(n.added(&self.lib.project, item))
                }
                Err(e) => {
                    failed.push(n.dir);
                    Err(e.into())
                }
            });
        }
        let mut again = Vec::new();
        for (at, new, opts, e) in twice {
            if matches!(&e, AddError::Duplicate { dir, .. } | AddError::OtherVersion { dir, .. } if failed.contains(dir)) {
                again.push((at, new, opts));
            } else {
                out[at] = Some(Err(e));
            }
        }
        if let Some(held) = held
            && !failed.is_empty()
            && again.is_empty()
        {
            // The places held for what isn't there are given up.
            self.catch_up(held);
        }
        again
    }

    /// The key and the folder of a new item, and its place in the library, so the ones after it
    /// see it.
    fn name(&mut self, mut new: NewItem, opts: &AddOptions) -> Result<Named> {
        clean(&mut new.entry);
        let to = self.target(&opts.collection)?;
        let possible = self.index.possible(&new.entry).iter().map(|&p| self.lib.items[p].key.clone()).collect();
        // A folder that isn't an item (a collection) holds its name too, and a name Windows
        // reserves (`aux`) can't be a folder there: the person's key is then made anew, as a taken one.
        let taken = |k: &str| self.index.is_taken(k) || to.dir.join(k).exists();
        let kept = new.keep_key && key::is_valid(&new.entry.key) && !key::is_reserved(&new.entry.key) && !taken(&new.entry.key);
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
        let dir = to.dir.join(&key);
        let pos = self.lib.items.len();
        let mut meta = Metadata::for_new_item(&crate::time::now_utc());
        meta.set_tags(&opts.tags);
        if new.incomplete.is_some() {
            meta.set_incomplete(true);
        }
        if temporary {
            meta.set_provisional_key(true);
        }
        let n = Named { new, key, dir, pos, to, meta, possible };
        self.lib.items.push(Item::in_memory(n.dir.clone(), &n.to.refs, n.to.collection.clone(), n.new.entry.clone(), n.attachment().into_iter().collect(), n.meta.tags()));
        self.reindex(pos);
        Ok(n)
    }
}

/// A new item's files written into a hidden folder (made here and given back, unless its PDF is
/// in one already), and the item they make.
fn write(n: &Named) -> Result<(Option<Staged>, Item)> {
    let made = if n.new.stage.is_none() { Some(Staged::within(n.to.root(), &n.to.dir)?) } else { None };
    let Some(stage) = n.new.stage.as_ref().or(made.as_ref()).map(Staged::path) else { return Err(Error::new(ErrorKind::Io, "no folder to write in")) };
    let attachment = n.attachment();
    let mut files = Vec::new();
    if let (Some(from), Some(a)) = (n.new.pdf.as_ref().and_then(PaperFile::path), &attachment) {
        std::fs::rename(from, stage.join(&a.name)).map_err(|e| Error::io(from, e))?;
        files.push(a.name.clone());
    }
    let bib = n.new.entry.to_canonical();
    crate::fsio::write_atomic(&stage.join(BIB_FILE), bib.as_bytes())?;
    item::write_metadata(stage, &n.meta)?;
    let lock = attachment.map(|a| {
        let mut l = Lock::new();
        l.upsert(&a);
        l
    });
    if let Some(l) = &lock {
        item::write_lock(stage, l)?;
    }
    // Made from what was just written, not read back from the folder (`Item::load` there
    // was 13-73 us an add, and the app read the folder a second time for its row).
    let item = Item::written(n.dir.clone(), &n.to.refs, n.to.collection.clone(), &bib, &n.meta, lock.as_ref(), files);
    Ok((made, item))
}

impl Named {
    /// Its attachment as `lock.toml` lists it, named by the key.
    fn attachment(&self) -> Option<LockEntry> {
        let p = self.new.pdf.as_ref()?;
        let name = if p.ext.is_empty() { self.key.clone() } else { format!("{}.{}", self.key, p.ext) };
        Some(LockEntry { name, hash: p.hash.clone(), url: p.url.clone() })
    }

    fn added(self, project: &Project, item: Option<Item>) -> Added {
        let made = Of::new(&project.root, &self.key);
        Added {
            attachment: self.attachment(),
            kept: self.new.fetched.filter(|_| item.is_some()).map(|bib| Kept::Fetched(made, bib)).into_iter().collect(),
            item,
            key: self.key,
            dir: self.dir,
            action: Action::Created,
            entry: self.new.entry,
            resolved: self.new.resolved,
            recognized: self.new.recognized,
            incomplete: self.new.incomplete,
            download_failed: self.new.download_failed,
            possible_duplicates: self.possible,
            relocated: None,
        }
    }
}
