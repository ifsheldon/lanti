//! A PDF put into an item that is there already: given to one that has none, or another version of
//! its arXiv paper.

use super::land::PdfFile;
use super::staged::{home, put_listed, reserve, without};
use super::{Action, AddError, AddOptions, Added, FirstLook, Ingest, Input, MAX_PDF_BYTES, NewVersion, PdfReader, Request, Rule, dup, looks_like_pdf, pdf_hash, web};
use crate::bibtex::Entry;
use crate::guard::{self, ItemFolder, Projects};
use crate::hidden;
use crate::ids::{self, ArxivPaper, EntryIds};
use crate::item::{self, Item, is_item};
use crate::lock::{self, LockEntry};
use crate::net::{Address, DownloadOptions};
use crate::scan::Library;
use crate::{Error, ErrorKind, Result, key};
use std::path::{Path, PathBuf};

/// A PDF still to be downloaded.
pub(super) struct ToDownload {
    pub(super) url: String,
    pub(super) from: Address,
}

/// A download, in a hidden file.
pub(super) struct Got {
    pub(super) pdf: PdfFile,
    /// What the server calls it.
    pub(super) file_name: Option<String>,
}

/// Where a PDF for an existing item comes from.
pub(super) enum Source {
    File(PdfFile),
    Url(ToDownload),
}

/// Where a PDF goes in an item that is there already.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    /// The main attachment of an item that has none; refused when it has one, whatever it is called.
    Main,
    /// In place of the main attachment, whatever it is called, or as it when there is none.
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

/// What a PDF put into `item` is called there; `KeyExists` when there is no room for one.
fn name_in(item: &Item, slot: Slot) -> Result<String> {
    let key = &item.key;
    let name = match slot {
        Slot::Main => format!("{key}.pdf"),
        // The one the app opens for this item.
        Slot::Replace => return Ok(item.main_attachment().map_or_else(|| format!("{key}.pdf"), str::to_string)),
        Slot::Version(v) => format!("{key}-v{v}.pdf"),
    };
    // Its main PDF under another name; one only listed, with an address, was never here.
    let main = |a: &item::Attachment| slot == Slot::Main && a.primary && a.name != name && (a.on_disk || a.hash.is_some());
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

    /// A PDF (a file, or what a PDF's URL gives) as an existing item's main attachment,
    /// `<key>.pdf` (spec 7.1: a PDF dropped on an item that has none).
    pub(super) fn attach(&mut self, key: &str, req: &Request, opts: &AddOptions) -> std::result::Result<Added, AddError> {
        let pos = self.position(key)?;
        let from = match &req.input {
            Input::Pdf(path) => Source::File(PdfFile::at(path.clone(), pdf_hash(path)?, None)),
            Input::PdfUrl(u) => Source::Url(ToDownload { url: u.clone(), from: Address::Given }),
            // An arXiv PDF's address is read as the paper's id.
            Input::Id(id) if req.is_pdf_url() => Source::Url(ToDownload { url: ids::arxiv_pdf_url(id.value()), from: Address::Ours }),
            _ => return Err(Error::new(ErrorKind::InvalidArgument, format!("{}: only a PDF can be given to an item", req.label)).into()),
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
        let got = self.services.downloader.download(&d.url, &DownloadOptions { max_bytes: MAX_PDF_BYTES, from: d.from }, &to)?;
        if !looks_like_pdf(&to)? {
            return Err(Error::new(ErrorKind::NotAPdf, format!("{} didn't give a PDF", d.url)));
        }
        let url = web::public_url(&d.url).map(|u| pinned(self.services.pdf, u, &to, got.file_name.as_deref()));
        Ok(Got { pdf: PdfFile::downloaded(to, lock::hash_text(&got.hash), url), file_name: got.file_name })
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

    /// Put a PDF into the existing item at `pos` (in a dry run it isn't downloaded: its hash is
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
        let mut name = name_in(&item, slot)?;
        if let Source::File(p) = &from {
            self.same_file(p.hash.as_deref(), &item.dir, &name, opts)?;
        }
        // The PDF first, in a hidden folder.
        let wait = if opts.dry_run { None } else { Some(hidden::folder(&home(&self.lib.project, &item.dir).refs, &item.dir)?) };
        let mut pdf = match (from, &wait) {
            (Source::File(p), None) => p,
            (Source::File(p), Some(w)) => p.copied_into(w)?,
            (Source::Url(d), None) => PdfFile::to_fetch(d.url),
            (Source::Url(d), Some(w)) => self.download(&d, w)?.pdf,
        };
        // The item as it is now, and nobody moves it or writes in it meanwhile.
        let held = if opts.dry_run {
            None
        } else {
            let held = self.hold(&item)?;
            pos = held.pos;
            name = name_in(&self.lib.items[pos], slot)?;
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
        // Another file may set the text elsewhere: the annotations follow it (spec 5). Reading the
        // PDF takes its time, so nothing is held any more.
        let relocated = (replaced && !opts.dry_run).then(|| if item.has_annotations { self.services.pdf.relocate(&dir) } else { Ok(Relocated::default()) });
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
pub(super) fn pinned(reader: &dyn PdfReader, url: String, pdf: &Path, name: Option<&str>) -> String {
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
