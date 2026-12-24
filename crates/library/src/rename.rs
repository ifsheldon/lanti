//! Renaming an item's citation key (spec 4.1): the folder, the files named after the key
//! (`<key>.pdf`, `<key>.pdf.ocr.json`, any `<key>.*`, another version's `<key>-v<n>.pdf`), the key in `ref.bib`, those names in
//! `lock.toml` and the `file` of each annotation, all at once.
//!
//! Everything is worked out and checked before the first change. A file system can't change
//! several files in one step, so the changes are made in an order that keeps the item readable
//! (the folder first, then the files in it) and undone in reverse if one fails.
//! `ref.bib` keeps every byte but the key's; `lock.toml` keeps its formatting (`toml_edit`).
//! Others write to the item meanwhile (a note, an edit by hand), so the plan is a preview:
//! [`RenamePlan::apply`] works it out again under the locks.
//! The links to the item follow it ([`crate::link::relink`]).
//! A rename is the person choosing the key, so `metadata.toml`'s `provisional-key` goes with it.

use crate::collection::folded;
use crate::item::{ANNOTATION_FILE, BIB_FILE, Item, LOCK_FILE, METADATA_FILE};
use crate::link;
use crate::project::Project;
use crate::scan::{self, Library};
use crate::{Error, Result, fsio, guard, key};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct RenamePlan {
    pub old: String,
    pub new: String,
    pub from: PathBuf,
    pub to: PathBuf,
    /// Files in the folder renamed: (old name, new name).
    pub moves: Vec<(String, String)>,
    /// Files in the folder rewritten: (name, new text).
    pub writes: Vec<(String, String)>,
    project: Project,
}

/// The new name of a file named after `old` (`old.pdf` → `new.pdf`), and of another arXiv
/// version kept beside it (`old-v2.pdf` → `new-v2.pdf`, spec 7.2), with its OCR file. Other
/// names that only start with the key (`old-notes.pdf`) are the person's and stay. The item's
/// own files never are, whatever the key: an item keyed `ref` or `metadata` (a PDF called
/// `ref.pdf` gives that key) keeps its `ref.bib` and `metadata.toml`.
fn renamed(name: &str, old: &str, new: &str) -> Option<String> {
    if crate::item::is_item_file(name) && !name.ends_with(crate::item::OCR_SUFFIX) {
        return None;
    }
    let rest = name.strip_prefix(old)?;
    let version = || {
        let pdf = rest.strip_prefix("-v")?.split_once(".pdf")?;
        (!pdf.0.is_empty() && pdf.0.bytes().all(|b| b.is_ascii_digit()) && (pdf.1.is_empty() || pdf.1 == crate::item::OCR_SUFFIX)).then_some(())
    };
    (rest.starts_with('.') || version().is_some()).then(|| format!("{new}{rest}"))
}

/// What a name ends in on its way through [`rename_fresh`].
pub(crate) const RENAMING: &str = ".renaming";

/// Whether `path`'s folder lists that very name. Asked of the path itself, macOS and Windows say
/// yes to the name in another case.
pub(crate) fn listed(path: &Path) -> bool {
    path.parent().and_then(|d| std::fs::read_dir(d).ok()).is_some_and(|rd| rd.flatten().any(|e| Some(e.file_name().as_os_str()) == path.file_name()))
}

/// Rename the file or folder `from` to `to`, never over something else (`key_exists`). A change
/// of the name's case alone goes through a hidden name, as the two are one on macOS and Windows,
/// and back again when the second step fails: `from` is there still after any error, or the error
/// says where it is.
pub(crate) fn rename_fresh(from: &Path, to: &Path) -> Result<()> {
    let exists = |p: &Path| Error::new("key_exists", format!("{} exists", p.display())).at(p);
    let name = |p: &Path| p.file_name().map_or_default(|n| n.to_string_lossy().into_owned());
    if from.parent() != to.parent() || folded(&name(from)) != folded(&name(to)) {
        if std::fs::symlink_metadata(to).is_ok() {
            return Err(exists(to));
        }
        return std::fs::rename(from, to).map_err(|e| Error::io(from, e));
    }
    if listed(to) {
        return Err(exists(to));
    }
    let via = to.with_file_name(format!(".{}{RENAMING}", name(to)));
    if std::fs::symlink_metadata(&via).is_ok() {
        return Err(exists(&via));
    }
    std::fs::rename(from, &via).map_err(|e| Error::io(from, e))?;
    std::fs::rename(&via, to).map_err(|e| {
        let e = Error::io(to, e);
        match std::fs::rename(&via, from) {
            Ok(()) => e,
            Err(back) => e.also(format!("and it couldn't be put back: it is at {} ({back})", via.display())),
        }
    })
}

fn fix_first(e: Error) -> Error {
    Error { message: format!("{}; fix it first (`lib check`)", e.message), ..e }
}

/// Files to rename (old name, new name) and to rewrite (name, new text).
pub(crate) type Rewrites = (Vec<(String, String)>, Vec<(String, String)>);

/// For the item folder `dir` to go from the key `old` to `new`: the files in it to rename (old
/// name, new name) and to rewrite (name, new text): `ref.bib`'s key, `lock.toml`'s names and the
/// annotations' `file`, read now. A rename, and a copy or move that takes a suffix in another
/// project (`transfer`), both work from it.
pub(crate) fn rewrites(dir: &Path, old: &str, new: &str) -> Result<Rewrites> {
    // Read again: the files as they are now, not as the scan saw them.
    let (src, entry) = crate::item::read_bib(dir).map_err(fix_first)?;
    let bib = entry.replace_key_in(&src, new).ok_or_else(|| Error::new("unparseable", "its key couldn't be found in it to replace").at(dir.join(BIB_FILE)))?;
    let mut writes = vec![(BIB_FILE.to_string(), bib)];
    let mut moves = Vec::new();
    let rd = std::fs::read_dir(dir).map_err(|e| Error::io(dir, e))?;
    let mut names: Vec<String> = rd.flatten().filter(|e| e.file_type().is_ok_and(|t| !t.is_dir())).map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    for n in &names {
        if let Some(r) = renamed(n, old, new) {
            // Without case: on macOS and Windows the one would replace the other.
            if let Some(there) = names.iter().find(|m| *m != n && folded(m) == folded(&r)) {
                return Err(Error::new("key_exists", format!("{there} exists beside {n}, which would be {r}")).at(dir.join(there)));
            }
            moves.push((n.clone(), r));
        }
    }
    if dir.join(LOCK_FILE).is_file() {
        let mut l = crate::item::read_lock(dir).map_err(fix_first)?;
        if l.rename(|n| renamed(n, old, new)) > 0 {
            writes.push((LOCK_FILE.to_string(), l.to_string()));
        }
    }
    if let Some(mut a) = crate::item::read_annotations(dir).map_err(fix_first)?
        && a.rename_file(|n| renamed(n, old, new)) > 0
    {
        writes.push((ANNOTATION_FILE.to_string(), a.to_string()));
    }
    // Written through the link, it would take this key in the other item it is of, too.
    if let Some((name, _)) = writes.iter().find(|(name, _)| dir.join(name).is_symlink()) {
        return Err(Error::new("invalid_argument", format!("{name} is a link to a file another item may use, whose key would change too; put a copy in its place first")).at(dir.join(name)));
    }
    Ok((moves, writes))
}

pub fn plan(lib: &Library, old: &str, new: &str) -> Result<RenamePlan> {
    let item = lib.get(old).ok_or_else(|| Error::new("no_such_item", format!("no item {old} in the project")))?;
    // The key as the item spells it, whatever case it was asked for in: the files are named by it.
    let old = item.key.as_str();
    if lib.items.iter().filter(|i| key::same(&i.key, old)).count() > 1 {
        return Err(Error::new("duplicate_key", format!("more than one folder holds the key {old}; `lib check` lists them")));
    }
    if !key::is_valid(new) {
        return Err(Error::new("invalid_key", format!("{new:?} isn't a valid citation key (ASCII letters, digits, _ - and ., starting with a letter or digit)")));
    }
    if new == old {
        return Err(Error::new("invalid_argument", format!("the item is called {old} already")));
    }
    if item.outside {
        return Err(Error::new("outside_project", format!("{old} is another project's, here by a link: rename it in its own ({})", item.dir.display())).at(&item.dir));
    }
    if !key::same(old, new) && lib.is_taken(new) {
        return Err(taken(new));
    }
    let to = item.dir.with_file_name(new);
    let (moves, writes) = changes(&item.dir, &to, old, new)?;
    Ok(RenamePlan { old: old.to_string(), new: new.to_string(), from: item.dir.clone(), to, moves, writes, project: lib.project.clone() })
}

fn taken(new: &str) -> Error {
    Error::new("key_exists", format!("the project has an item {new} already"))
}

/// What the item in `from` going to `to` changes in it, from its files as they are now.
/// Something at `to` already is an error.
fn changes(from: &Path, to: &Path, old: &str, new: &str) -> Result<Rewrites> {
    if if key::same(old, new) { listed(to) } else { to.exists() } {
        return Err(Error::new("key_exists", format!("{} exists", to.display())).at(to));
    }
    let (moves, mut writes) = rewrites(from, old, new)?;
    if from.join(METADATA_FILE).is_file() {
        let mut m = crate::item::read_metadata(from).map_err(fix_first)?;
        if m.provisional_key() {
            m.set_provisional_key(false);
            writes.push((METADATA_FILE.to_string(), m.to_string()));
        }
    }
    Ok((moves, writes))
}

/// The key to offer an item whose key was made before its data was known (`provisional-key`):
/// what its data gives now, as ingest would name it, when that isn't its key. Worked out from
/// the item as read (its `ref.bib` and marker as the scan or the last reload of it found them),
/// without reading a file: the app asks on every frame the details pane shows.
pub fn suggested(lib: &Library, item: &Item) -> Option<String> {
    if !item.provisional_key {
        return None;
    }
    let entry = item.bib.as_ref()?;
    key::of_entry(entry)?;
    // Taken: another item's key, or a collection beside the item (the folder it would be renamed
    // to), as the scan listed them. A loose file of that name beside it isn't known without
    // looking: the rename then refuses it (`key_exists`) and says so.
    let beside = |k: &str| lib.collections.iter().any(|c| c.len() == item.collection.len() + 1 && c.starts_with(&item.collection) && c.last().is_some_and(|n| key::same(n, k)));
    let k = key::generate(Some(entry), None, |k| !key::same(k, &item.key) && (lib.is_taken(k) || beside(k)));
    (!key::same(&k, &item.key)).then_some(k)
}

enum Done {
    Moved(PathBuf, PathBuf),
    Wrote(PathBuf, Vec<u8>),
}

/// Put back what a rename did before it failed; what couldn't be put back, said.
fn undo(done: Vec<Done>) -> Vec<String> {
    let mut failed = Vec::new();
    for d in done.into_iter().rev() {
        match d {
            Done::Moved(a, b) => {
                if let Err(e) = rename_fresh(&b, &a) {
                    failed.push(format!("{} couldn't be moved back to {} ({})", b.display(), a.display(), e.message));
                }
            }
            Done::Wrote(p, old) => {
                if let Err(e) = fsio::write_atomic(&p, &old) {
                    failed.push(format!("{} couldn't be put back ({})", p.display(), e.message));
                }
            }
        }
    }
    failed
}

impl RenamePlan {
    /// Do it, on the project as it is now: others may have written since the plan was made (a
    /// note on the item, another item with the key), so what changes is worked out again while
    /// no one else can, and `moves` and `writes` are then what was done. The links to the item
    /// that couldn't be made right after, with why: the rename itself is done.
    pub fn apply(&mut self) -> Result<Vec<link::Unlinked>> {
        let _project = guard::projects([self.project.root.as_path()])?;
        let now = scan::folders(&self.project);
        if !now.items.contains(&self.from) {
            return Err(Error::new("no_such_item", format!("{} moved or was renamed meanwhile", self.old)).at(&self.from));
        }
        if !key::same(&self.old, &self.new) && now.keys().any(|k| key::same(&k, &self.new)) {
            return Err(taken(&self.new));
        }
        {
            let _item = guard::item(&self.from)?;
            (self.moves, self.writes) = changes(&self.from, &self.to, &self.old, &self.new)?;
            rename_item(&self.from, &self.to, &self.moves, &self.writes)?;
        }
        Ok(link::relink(&now.links, &[(self.from.clone(), self.to.clone())]))
    }
}

/// The item folder `from` renamed to `to`, then its files as [`rewrites`] says; all put back when
/// one step fails. For a caller that holds the project and the item.
pub(crate) fn rename_item(from: &Path, to: &Path, moves: &[(String, String)], writes: &[(String, String)]) -> Result<()> {
    let mut done = Vec::new();
    let mut all = || -> Result<()> {
        let mut step = |a: PathBuf, b: PathBuf| -> Result<()> {
            rename_fresh(&a, &b)?;
            done.push(Done::Moved(a, b));
            Ok(())
        };
        step(from.to_path_buf(), to.to_path_buf())?;
        for (a, b) in moves {
            step(to.join(a), to.join(b))?;
        }
        for (name, text) in writes {
            let p = to.join(name);
            let old = std::fs::read(&p).map_err(|e| Error::io(&p, e))?;
            fsio::write_atomic(&p, text.as_bytes())?;
            done.push(Done::Wrote(p, old));
        }
        Ok(())
    };
    all().map_err(|e| {
        let failed = undo(done);
        if failed.is_empty() { e } else { e.also(format!("putting it back failed too: {}; `lib check` shows what is where", failed.join("; "))) }
    })
}
