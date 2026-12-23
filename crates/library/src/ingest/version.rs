//! A PDF put into an item that is there already: given to one that has none, or another version of
//! its arXiv paper.

use super::{Action, AddError, AddOptions, Added, Ingest, Input, NewVersion, PDF, PdfFile, Request, Rule, ToDownload, copy_hashing, dup, looks_like_pdf, remove_path, reserve, temp_in};
use crate::bibtex::Entry;
use crate::ids::EntryIds;
use crate::item::{self, Item};
use crate::lock::{self, LockEntry};
use crate::{Error, key};
use std::mem::DropGuard;
use std::path::{Path, PathBuf};

impl Ingest<'_> {
    /// With `--new-version`, the item an arXiv paper in another version goes to.
    pub(super) fn version_target(&self, ids: &EntryIds, opts: &AddOptions) -> Option<(String, PathBuf, u32, u32)> {
        opts.new_version?;
        let (_, pos) = self.index.by_ids(ids, None)?;
        let item = &self.lib.items[pos];
        let (have, new) = dup::other_version(item, ids)?;
        Some((item.key.clone(), item.dir.clone(), have, new))
    }

    /// A PDF (a file, or what a PDF's URL gives) as an existing item's main attachment,
    /// `<key>.pdf` (spec 7.1: a PDF dropped on an item that has none).
    pub(super) fn attach(&mut self, key: &str, req: &Request, opts: &AddOptions) -> std::result::Result<Added, AddError> {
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
    pub(super) fn add_version(&mut self, key: &str, dir: &Path, pdf: Option<PdfFile>, url: Option<String>, ids: &EntryIds, opts: &AddOptions) -> std::result::Result<Added, AddError> {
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
    pub(super) fn place(&mut self, pos: usize, name: String, pdf: Option<PdfFile>, download: Option<ToDownload>, replace: bool, opts: &AddOptions) -> std::result::Result<LockEntry, AddError> {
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
    pub(super) fn added_to(&self, pos: usize, action: Action, attachment: LockEntry) -> Added {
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
pub(super) fn served_version(id: &str, name: &str) -> Option<u32> {
    let joined = id.replace('/', "");
    let last = id.rsplit('/').next().unwrap_or(id);
    [id, joined.as_str(), last].into_iter().find_map(|p| {
        let v = name.strip_circumfix(p, ".pdf")?.strip_prefix('v')?;
        (!v.is_empty() && v.bytes().all(|c| c.is_ascii_digit())).then(|| v.parse().ok()).flatten()
    })
}
