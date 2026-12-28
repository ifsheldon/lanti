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
//! The links to the item follow it ([`crate::link::relink`]), what it is related to ([`crate::related`]),
//! and the `crossref` and `xref` of the project's other items.
//! A rename is the person choosing the key, so `metadata.toml`'s `provisional-key` goes with it.

use crate::guard::{self, ItemFolder, Projects};
use crate::item::{ANNOTATION_FILE, BIB_FILE, Item, LOCK_FILE, METADATA_FILE};
use crate::kept::{Kept, Of};
use crate::link;
use crate::project::Project;
use crate::scan::{self, Library};
use crate::tree::{self, Move, folded, listed, rename_fresh};
use crate::{Error, ErrorKind, Result, bibtex, edit, fsio, item, key, related};
use ref_formats::bibtex_edit;
use std::path::{Path, PathBuf};

/// An item going from one key to another: what a rename would do, or did.
#[derive(Clone, Debug)]
pub struct Rename {
    pub old: String,
    pub new: String,
    /// Its folder, before and after.
    pub from: PathBuf,
    pub to: PathBuf,
    /// Files in the folder renamed.
    pub moves: Vec<Move<String>>,
    /// Files in the folder rewritten (`ref.bib` always).
    pub rewritten: Vec<String>,
    /// The folders of the other items whose `crossref` or `xref` names it, with the new key now.
    pub naming: Vec<PathBuf>,
}

/// A rename still to be done.
#[derive(Clone, Debug)]
pub struct RenamePlan {
    what: Rename,
    project: Project,
}

/// What [`RenamePlan::apply`] did.
#[derive(Debug)]
pub struct Renamed {
    /// As it was done: others may have written to the item since the plan was made.
    pub what: Rename,
    /// The links that couldn't be made right, with why; the project's file too, when what the item is
    /// related to couldn't be written there, and another item's `ref.bib` whose `crossref` couldn't be.
    pub unlinked: Vec<link::Unlinked>,
    pub kept: Vec<Kept>,
}

/// The new name of a file named after `old` (`old.pdf` → `new.pdf`), and of another arXiv
/// version kept beside it (`old-v2.pdf` → `new-v2.pdf`, spec 7.2), with its OCR file. Other
/// names that only start with the key (`old-notes.pdf`) are the person's and stay. The item's
/// own files never are, whatever the key: an item keyed `ref` or `metadata` (a PDF called
/// `ref.pdf` gives that key) keeps its `ref.bib` and `metadata.toml`.
pub(crate) fn renamed(name: &str, old: &str, new: &str) -> Option<String> {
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

/// What another key changes in an item's folder.
#[derive(Debug, Default)]
pub(crate) struct Rewrites {
    /// Files that get another name.
    pub(crate) moves: Vec<Move<String>>,
    /// Then files with another text, by their new names.
    pub(crate) writes: Vec<Rewritten>,
}

#[derive(Debug)]
pub(crate) struct Rewritten {
    pub(crate) name: String,
    pub(crate) text: String,
}

/// For the item folder `dir` to go from the key `old` to `new`: the files named after the key, and
/// where it is written: `ref.bib`, the names in `lock.toml` and the annotations' `file`, read now. A
/// rename, and a copy or move that takes a suffix in another project (`transfer`), both work from it.
pub(crate) fn rewrites(dir: &Path, old: &str, new: &str) -> Result<Rewrites> {
    // Read again: the files as they are now, not as the scan saw them.
    let (src, _) = crate::item::read_bib(dir).map_err(Error::fix_first)?;
    let bib = bibtex_edit::rekey(&src, &bibtex::parse_loose(&src), &[(0, new.to_string())]).map_err(|e| Error::new(ErrorKind::Unparseable, e.to_string()).at(dir.join(BIB_FILE)))?;
    let mut writes = vec![Rewritten { name: BIB_FILE.to_string(), text: bib }];
    let mut moves = Vec::new();
    let entries = tree::entries_of(dir)?;
    let mut names: Vec<String> = entries.iter().filter(|e| e.file_type().is_ok_and(|t| !t.is_dir())).map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    for n in &names {
        if let Some(r) = renamed(n, old, new) {
            // Without case: on macOS and Windows the one would replace the other.
            if let Some(there) = names.iter().find(|m| *m != n && folded(m) == folded(&r)) {
                return Err(Error::new(ErrorKind::KeyExists, format!("{there} exists beside {n}, which would be {r}")).at(dir.join(there)));
            }
            moves.push(Move { from: n.clone(), to: r });
        }
    }
    if dir.join(LOCK_FILE).is_file() {
        let mut l = crate::item::read_lock(dir).map_err(Error::fix_first)?;
        if l.rename(|n| renamed(n, old, new)) > 0 {
            writes.push(Rewritten { name: LOCK_FILE.to_string(), text: l.to_string() });
        }
    }
    if let Some(mut a) = crate::item::read_annotations(dir).map_err(Error::fix_first)?
        && a.rename_file(|n| renamed(n, old, new)) > 0
    {
        writes.push(Rewritten { name: ANNOTATION_FILE.to_string(), text: a.to_string() });
    }
    // Written through the link, it would take this key in the other item it is of, too.
    if let Some(Rewritten { name, .. }) = writes.iter().find(|w| dir.join(&w.name).is_symlink()) {
        return Err(Error::new(ErrorKind::InvalidArgument, format!("{name} is a link to a file another item may use, whose key would change too; put a copy in its place first")).at(dir.join(name)));
    }
    Ok(Rewrites { moves, writes })
}

pub fn plan(lib: &Library, old: &str, new: &str) -> Result<RenamePlan> {
    let item = lib.find(old)?;
    // The key as the item spells it, whatever case it was asked for in: the files are named by it.
    let old = item.key.as_str();
    if !key::is_valid(new) {
        return Err(Error::new(ErrorKind::InvalidKey, format!("{new:?} isn't a valid citation key (ASCII letters, digits, _ - and ., starting with a letter or digit)")));
    }
    if key::is_reserved(new) {
        return Err(Error::new(ErrorKind::InvalidKey, format!("{new} is a name Windows reserves: no folder can have it there")));
    }
    if new == old {
        return Err(Error::new(ErrorKind::InvalidArgument, format!("the item is called {old} already")));
    }
    if item.outside {
        return Err(Error::new(ErrorKind::OutsideProject, format!("{old} is another project's, here by a link: rename it in its own ({})", item.dir.display())).at(&item.dir));
    }
    if !key::same(old, new) && lib.is_taken(new) {
        return Err(taken(new));
    }
    let to = item.dir.with_file_name(new);
    let Rewrites { moves, writes } = changes(&item.dir, &to, old, new)?;
    let naming = lib.items.iter().filter(|i| !i.outside && i.dir != item.dir && i.bib.as_ref().is_some_and(|e| edit::names(e, old))).map(|i| i.dir.clone()).collect();
    let what = Rename { old: old.to_string(), new: new.to_string(), from: item.dir.clone(), to, moves, rewritten: names_of(writes), naming };
    Ok(RenamePlan { what, project: lib.project.clone() })
}

fn names_of(writes: Vec<Rewritten>) -> Vec<String> {
    writes.into_iter().map(|w| w.name).collect()
}

fn taken(new: &str) -> Error {
    Error::new(ErrorKind::KeyExists, format!("the project has an item {new} already"))
}

/// What the item in `from` going to `to` changes in it, from its files as they are now.
/// Something at `to` already is an error.
fn changes(from: &Path, to: &Path, old: &str, new: &str) -> Result<Rewrites> {
    if if key::same(old, new) { listed(to) } else { to.exists() } {
        return Err(tree::taken(to));
    }
    let mut out = rewrites(from, old, new)?;
    if from.join(METADATA_FILE).is_file() {
        let mut m = crate::item::read_metadata(from).map_err(Error::fix_first)?;
        if m.provisional_key() {
            m.set_provisional_key(false);
            out.writes.push(Rewritten { name: METADATA_FILE.to_string(), text: m.to_string() });
        }
    }
    Ok(out)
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
    // looking: the rename then refuses it (`KeyExists`) and says so.
    let beside = |k: &str| lib.collections.iter().any(|c| c.len() == item.collection.len() + 1 && c.starts_with(&item.collection) && c.last().is_some_and(|n| key::same(n, k)));
    let k = key::generate(Some(entry), None, |k| !key::same(k, &item.key) && (lib.is_taken(k) || beside(k)));
    (!key::same(&k, &item.key)).then_some(k)
}

enum Done {
    Moved(Move),
    Wrote(PathBuf, Vec<u8>),
}

/// Put back what a rename did before it failed; what couldn't be put back, said.
fn undo(done: Vec<Done>) -> Vec<String> {
    let mut failed = Vec::new();
    for d in done.into_iter().rev() {
        match d {
            Done::Moved(Move { from, to }) => {
                if let Err(e) = rename_fresh(&to, &from) {
                    failed.push(format!("{} couldn't be moved back to {} ({})", to.display(), from.display(), e.message));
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
    /// What it would do, as the item was when it was made.
    pub fn what(&self) -> &Rename {
        &self.what
    }

    /// Do it, on the project as it is now: others may have written since the plan was made (a
    /// note on the item, another item with the key), so what changes is worked out again while
    /// no one else can. The links to the item that couldn't be made right after are said, with
    /// why: the rename itself is done.
    pub fn apply(self) -> Result<Renamed> {
        let RenamePlan { mut what, project } = self;
        let held = guard::projects([project.root.as_path()])?;
        let now = scan::folders(&project);
        if !now.items.contains(&what.from) {
            return Err(Error::new(ErrorKind::NoSuchItem, format!("{} moved or was renamed meanwhile", what.old)).at(&what.from));
        }
        if !key::same(&what.old, &what.new) && now.keys().any(|k| key::same(&k, &what.new)) {
            return Err(taken(&what.new));
        }
        {
            let item = guard::item(&what.from)?;
            let changes = changes(&what.from, &what.to, &what.old, &what.new)?;
            rename_item(&held, &item, &what.to, &changes)?;
            (what.moves, what.rewritten) = (changes.moves, names_of(changes.writes));
        }
        let of = |key: &str| Of::new(&project.root, key);
        let mut unlinked = link::relink(&held, &now.links, &[Move { from: what.from.clone(), to: what.to.clone() }]);
        unlinked.extend(related::renamed(&project, &what.old, &what.new));
        // One gone meanwhile has nothing to change.
        what.naming.retain(|dir| item::is_item(dir));
        what.naming.retain(|dir| match edit::name_anew(dir, &what.old, &what.new) {
            Ok(()) => true,
            Err(e) => {
                unlinked.push((dir.join(BIB_FILE), e));
                false
            }
        });
        Ok(Renamed { unlinked, kept: vec![Kept::Moved { from: of(&what.old), to: of(&what.new) }], what })
    }
}

/// The folder of `item` renamed to `to`, then its files as [`rewrites`] says; all put back when
/// one step fails.
pub(crate) fn rename_item(held: &Projects, item: &ItemFolder, to: &Path, changes: &Rewrites) -> Result<()> {
    held.must_cover(to);
    let mut done = Vec::new();
    let mut all = || -> Result<()> {
        let mut step = |from: PathBuf, to: PathBuf| -> Result<()> {
            rename_fresh(&from, &to)?;
            done.push(Done::Moved(Move { from, to }));
            Ok(())
        };
        step(item.dir().to_path_buf(), to.to_path_buf())?;
        for m in &changes.moves {
            step(to.join(&m.from), to.join(&m.to))?;
        }
        for Rewritten { name, text } in &changes.writes {
            let p = to.join(name);
            let old = std::fs::read(&p).map_err(|e| Error::io(&p, e))?;
            fsio::write_atomic(&p, text.as_bytes())?;
            done.push(Done::Wrote(p, old));
        }
        Ok(())
    };
    all().map_err(|e| {
        let failed = undo(done);
        if failed.is_empty() { e } else { e.half_done(format!("putting it back failed too: {}", failed.join("; "))) }
    })
}
