//! A PDF or a book put into an item that is there already: given to one that has none, or another version of
//! its arXiv paper.

use super::land::PaperFile;
use super::staged::{home, put_listed, reserve, without};
use super::{Action, AddError, AddOptions, Added, FirstLook, Ingest, Input, MAX_PAPER_BYTES, NewVersion, PaperReader, Request, Rule, dup, kind_and_hash, web};
use crate::bibtex::Entry;
use crate::guard::{self, ItemFolder, Projects};
use crate::hidden;
use crate::ids::{self, ArxivPaper, EntryIds};
use crate::item::{self, Item, is_item};
use crate::lock::{self, LockEntry};
use crate::net::{Address, DownloadOptions};
use crate::scan::Library;
use crate::{Error, ErrorKind, FileKind, Result, key};
use std::path::{Path, PathBuf};

/// A PDF or a book still to be downloaded.
pub(super) struct ToDownload {
    pub(super) url: String,
    pub(super) from: Address,
}

/// A download, in a hidden file.
pub(super) struct Got {
    pub(super) pdf: PaperFile,
    /// What the server calls it.
    pub(super) file_name: Option<String>,
}

/// Where a file for an existing item comes from.
pub(super) enum Source {
    File(PaperFile),
    Url(ToDownload),
}

impl Source {
    /// What it may turn out to be: an address doesn't always say what it gives.
    fn kinds(&self) -> Vec<FileKind> {
        let known = match self {
            Source::File(p) => p.kind(),
            Source::Url(d) if d.from == Address::Ours => Some(FileKind::Pdf),
            Source::Url(d) => FileKind::of_name(&web::file_name(&d.url)),
        };
        known.map_or_else(|| FileKind::ALL.to_vec(), |k| vec![k])
    }
}

/// Where a PDF or a book goes in an item that is there already.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    /// The PDF, or the book, of an item that has none; refused when it has one, whatever it is called.
    Main,
    /// In place of the one it has, whatever it is called, or as it when there is none.
    Replace,
    /// Beside it, as that arXiv version (`<key>-v<N>.pdf`).
    Version(u32),
}

/// What finding an item's annotations again in its new PDF came to.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Relocated {
    /// Annotations on text looked at.
    pub checked: usize,
    pub moved: usize,
    pub unlocated: usize,
    /// Attachments annotations point at that aren't on disk.
    pub missing: Vec<String>,
}

/// What a file of `kind` put into `item` is called there; `KeyExists` when there is no room for one.
fn name_in(item: &Item, slot: Slot, kind: FileKind) -> Result<String> {
    let (key, ext) = (&item.key, kind.ext());
    let own = item.main_of(kind);
    let name = match slot {
        Slot::Main => format!("{key}.{ext}"),
        // The one the app opens for this item.
        Slot::Replace => return Ok(own.map_or_else(|| format!("{key}.{ext}"), str::to_string)),
        Slot::Version(v) => format!("{key}-v{v}.{ext}"),
    };
    // Its own under another name; one only listed, with an address, was never here.
    let main = |a: &item::Attachment| slot == Slot::Main && own == Some(a.name.as_str()) && a.name != name && (a.on_disk || a.hash.is_some());
    let there = if item.files.contains(&name) || item.dir.join(&name).exists() { Some(name.clone()) } else { item.attachments().into_iter().find(main).map(|a| a.name) };
    there.map_or(Ok(name), |n| Err(Error::new(ErrorKind::KeyExists, format!("{key} has {n} already")).at(item.dir.join(n))))
}

/// An item held to be written to, and the projects its folder and the library are in.
pub(super) struct HeldItem {
    /// Its place in the library.
    pub(super) pos: usize,
    pub(super) item: ItemFolder,
    _projects: Projects,
}

impl Ingest<'_> {
    /// With `--new-version`, the folder of the item an arXiv paper in another version goes to.
    pub(super) fn version_target(&self, ids: &EntryIds, opts: &AddOptions) -> Option<PathBuf> {
        opts.new_version?;
        let (_, pos) = self.index.by_ids(ids, None)?;
        let item = &self.lib.items[pos];
        dup::other_version(item, ids).map(|_| item.dir.clone())
    }

    /// Where the item `key` is in the library, which is brought in step first when the item isn't
    /// where it was.
    pub(super) fn position(&mut self, key: &str) -> Result<usize> {
        let find = |lib: &Library| lib.items.iter().position(|i| key::same(&i.key, key));
        if let Some(pos) = find(self.lib).filter(|&p| is_item(&self.lib.items[p].dir)) {
            return Ok(pos);
        }
        // Held: between its folder's one name and the next, an item being moved is nowhere.
        drop(self.hold_project()?);
        find(self.lib).ok_or_else(|| Error::new(ErrorKind::NoSuchItem, format!("no item {key} in the project")))
    }

    /// `item` held to be written to, with the project its folder is in and the library's own, which is
    /// in step with the disk again, the item read anew. One that moved to another collection meanwhile
    /// is found there.
    pub(super) fn hold(&mut self, item: &Item) -> Result<HeldItem> {
        let own = &self.lib.project;
        let projects = guard::projects([own.root.as_path(), home(own, &item.dir).root.as_path()])?;
        self.catch_up(&projects);
        let same = |i: &Item| i.outside == item.outside && key::same(&i.key, &item.key) && i.added == item.added && is_item(&i.dir);
        let items = &self.lib.items;
        let pos = items.iter().position(|i| i.dir == item.dir && same(i)).or_else(|| items.iter().position(same));
        let pos = pos.ok_or_else(|| Error::new(ErrorKind::NoSuchItem, format!("{} was renamed or removed meanwhile", item.key)).at(&item.dir))?;
        let held = guard::item(&items[pos].dir)?;
        self.read_again(pos);
        Ok(HeldItem { pos, item: held, _projects: projects })
    }

    /// The item at `pos` as its files are now.
    pub(super) fn read_again(&mut self, pos: usize) {
        let i = &mut self.lib.items[pos];
        *i = Item { links: std::mem::take(&mut i.links), outside: i.outside, ..Item::load(&i.dir, &i.refs, i.collection.clone()) };
        self.reindex(pos);
    }

    /// A PDF or a book (a file, or what its URL gives) as an existing item's own, `<key>.pdf` or
    /// `<key>.epub` (spec 7.1: one dropped on an item that has none).
    pub(super) fn attach(&mut self, key: &str, req: &Request, opts: &AddOptions) -> std::result::Result<Added, AddError> {
        let pos = self.position(key)?;
        let from = match &req.input {
            Input::Paper(path) => {
                let (kind, hash) = kind_and_hash(path)?;
                Source::File(PaperFile::at(path.clone(), kind, hash, None))
            }
            Input::PaperUrl(u) => Source::Url(ToDownload { url: u.clone(), from: Address::Given }),
            // An arXiv PDF's address is read as the paper's id.
            Input::Id(id) if req.is_paper_url() => Source::Url(ToDownload { url: ids::arxiv_pdf_url(id.value()), from: Address::Ours }),
            _ => return Err(Error::new(ErrorKind::InvalidArgument, format!("{}: only a PDF or an EPUB can be given to an item", req.label)).into()),
        };
        self.place(pos, Slot::Main, from, opts)
    }

    /// Another version of the arXiv paper of the item in `dir`: in place of its PDF or beside it.
    pub(super) fn add_version(&mut self, dir: &Path, from: Source, ids: &EntryIds, opts: &AddOptions) -> std::result::Result<Added, AddError> {
        let version = ids.arxiv.as_ref().and_then(|a| a.version).unwrap_or(0);
        let slot = match opts.new_version {
            Some(NewVersion::Replace) => Slot::Replace,
            _ => Slot::Version(version),
        };
        let pos = self.lib.items.iter().position(|i| i.dir == dir).ok_or_else(|| Error::new(ErrorKind::NoSuchItem, format!("no item at {}", dir.display())))?;
        self.place(pos, slot, from, opts)
    }

    /// Download `d` to a hidden file in `dir`. The address kept is one others may read
    /// ([`web::public_url`]), and for an arXiv paper the version's own, so `lib fetch` later gets
    /// these bytes, not a newer version's.
    pub(super) fn download(&self, d: &ToDownload, dir: &Path) -> Result<Got> {
        let to = hidden::file(dir);
        reserve(&to).map_err(|e| Error::io(&*to, e))?;
        let got = self.services.downloader.download(&d.url, &DownloadOptions { max_bytes: MAX_PAPER_BYTES, from: d.from }, &to)?;
        let Some(kind) = FileKind::of_file(&to)? else {
            return Err(Error::new(ErrorKind::NotAPdf, format!("{} didn't give a PDF or an EPUB", d.url)));
        };
        let url = web::public_url(&d.url).map(|u| pinned(self.services.reader, u, &to, got.file_name.as_deref()));
        Ok(Got { pdf: PaperFile::downloaded(to, kind, lock::hash_text(&got.hash), url), file_name: got.file_name })
    }

    /// Refuse bytes the project has already, other than as `name` in `dir` itself.
    fn same_file(&self, hash: Option<&str>, dir: &Path, name: &str, opts: &AddOptions) -> std::result::Result<(), AddError> {
        let Some(hash) = hash.filter(|_| !opts.force) else { return Ok(()) };
        let holds = |i: &Item| i.lock.iter().any(|e| !e.is_asset() && e.hash.as_deref() == Some(hash) && !(i.dir == dir && e.name == name));
        match self.index.by_hash(hash).iter().map(|&q| &self.lib.items[q]).find(|i| holds(i)) {
            Some(other) => Err(AddError::Duplicate { rule: Rule::Hash, key: other.key.clone(), dir: other.dir.clone() }),
            None => Ok(()),
        }
    }

    /// Put a PDF or a book into the existing item at `pos` (in a dry run it isn't downloaded: its hash is
    /// then unknown). [`Slot::Replace`] takes the place of the file there. The others go only
    /// where there is none: a name the item has on disk is refused, and so is one `lock.toml`
    /// lists with another file's hash (then it's that file that is missing, for `lib fetch`); one
    /// it lists with this hash, or with none, is filled in and keeps its URL. The same bytes as
    /// any other attachment in the project are a duplicate, unless forced.
    pub(super) fn place(&mut self, mut pos: usize, slot: Slot, from: Source, opts: &AddOptions) -> std::result::Result<Added, AddError> {
        // Gone from there, it may have moved: `hold` looks for it.
        if !opts.dry_run && is_item(&self.lib.items[pos].dir) {
            self.read_again(pos);
        }
        let item = self.lib.items[pos].clone();
        // What an address gives is known when it is here: there has to be room for one of what it may be.
        let names = from.kinds().into_iter().map(|k| name_in(&item, slot, k));
        let mut name = names.reduce(|a, b| if a.is_ok() || b.is_err() { a } else { b }).unwrap_or_else(|| name_in(&item, slot, FileKind::Pdf))?;
        if let Source::File(p) = &from {
            self.same_file(p.hash.as_deref(), &item.dir, &name, opts)?;
        }
        // The file first, in a hidden folder.
        let wait = if opts.dry_run { None } else { Some(hidden::folder(&home(&self.lib.project, &item.dir).refs, &item.dir)?) };
        let mut pdf = match (from, &wait) {
            (Source::File(p), None) => p,
            (Source::File(p), Some(w)) => p.copied_into(w)?,
            (Source::Url(d), None) => PaperFile::to_fetch(d.url),
            (Source::Url(d), Some(w)) => self.download(&d, w)?.pdf,
        };
        // The item as it is now, and nobody moves it or writes in it meanwhile.
        let held = if opts.dry_run {
            None
        } else {
            let held = self.hold(&item)?;
            pos = held.pos;
            name = name_in(&self.lib.items[pos], slot, pdf.kind().unwrap_or(FileKind::Pdf))?;
            Some(held)
        };
        let (dir, key) = (self.lib.items[pos].dir.clone(), item.key);
        self.same_file(pdf.hash.as_deref(), &dir, &name, opts)?;
        let target = dir.join(&name);
        let mut lock = item::read_lock(&dir)?;
        let listed = lock.get(&name);
        let replaced = slot == Slot::Replace && (listed.is_some() || target.exists());
        if let Some(listed) = listed.filter(|_| slot != Slot::Replace) {
            if let (Some(want), Some(got)) = (&listed.hash, &pdf.hash)
                && want != got
            {
                return Err(Error::new(ErrorKind::HashMismatch, format!("{key}'s lock.toml lists {name} as another file ({want}, not {got})")).at(&target).into());
            }
            pdf.url = pdf.url.or(listed.url);
        }
        let attachment = LockEntry { name, hash: pdf.hash.clone(), url: pdf.url.clone() };
        if let Some((from, held)) = pdf.path().zip(held.as_ref()) {
            lock.upsert(&attachment);
            let put = || put_listed(&held.item, from, &attachment.name, &lock);
            if replaced {
                // What was recognised on the pages of the one before: other words may be there now.
                without(&dir.join(format!("{}{}", attachment.name, item::OCR_SUFFIX)), put)?;
            } else {
                put()?;
            }
            self.read_again(pos);
        }
        drop(held);
        let item = &self.lib.items[pos];
        // Another file may set the text elsewhere: the annotations follow it (spec 5), as do those on a
        // book that wasn't here yet. Reading the PDF takes its time, so nothing is held any more.
        let waited_for = || item.has_annotations && item.read_annotations().is_ok_and(|f| f.is_some_and(|f| f.annotations.iter().any(|a| a.unlocated() && a.file() == Some(attachment.name.as_str()))));
        let relocated = (!opts.dry_run && (replaced || waited_for())).then(|| if item.has_annotations { self.services.reader.relocate(&dir) } else { Ok(Relocated::default()) });
        Ok(Added {
            item: None,
            entry: item.bib.clone().unwrap_or_else(|| Entry::new("misc", &key)),
            key,
            dir,
            action: if replaced { Action::Replaced } else { Action::Attached },
            kept: Vec::new(),
            resolved: None,
            recognized: None,
            incomplete: None,
            attachment: Some(attachment),
            download_failed: None,
            possible_duplicates: Vec::new(),
            relocated,
        })
    }
}

/// The address of an arXiv PDF with its version, when `url` leaves it out: the server's name
/// for the file says it (`1706.03762v7.pdf`), else the stamp on its first page.
pub(super) fn pinned(reader: &dyn PaperReader, url: String, pdf: &Path, name: Option<&str>) -> String {
    let Some(id) = ids::is_arxiv_pdf_url(&url).then(|| ids::parse_arxiv(&url)).flatten().filter(|i| ids::arxiv_unversioned(i) == i) else { return url };
    let stamped = || match reader.first_look(pdf, "") {
        Ok(FirstLook::Stamp(s)) if ArxivPaper::of(&s.id).id == ArxivPaper::of(&id).id => Some(s.version),
        _ => None,
    };
    name.and_then(|n| served_version(&id, n)).or_else(stamped).map_or(url, |v| ids::arxiv_pdf_url(&format!("{id}v{v}")))
}

/// The version in the file name arXiv serves a paper's PDF under, `id` given without one:
/// `1706.03762v7.pdf`, and for an old-style id (`hep-th/9901001`) the name without the slash
/// (`hep-th9901001v1.pdf`) or its number alone (`9901001v1.pdf`).
pub(super) fn served_version(id: &str, name: &str) -> Option<u32> {
    let joined = id.replace('/', "");
    let last = id.rsplit('/').next().unwrap_or(id);
    [id, joined.as_str(), last].into_iter().find_map(|p| {
        let v = name.strip_circumfix(p, ".pdf")?.strip_prefix('v')?;
        (!v.is_empty() && v.bytes().all(|c| c.is_ascii_digit())).then(|| v.parse().ok()).flatten()
    })
}
