//! Links (spec 3): an item in more than one collection. The item is one folder, in one
//! collection; in each other one there is a folder of the same name holding only `link.toml`,
//! which says where the item is:
//!
//! ```toml
//! item = "vaswani2017attention"
//! path = "../../courses/deep-learning/vaswani2017attention"
//! ```
//!
//! Our own file rather than the file system's symbolic link: a sync service copies those twice
//! or not at all, git on Windows writes them out as text, and Windows asks for a privilege to
//! make one. This is a small text file everywhere.
//!
//! `path` is relative to the link's folder, `/`-separated on every system, and is what is
//! followed. `item` is the item's key as the link was made, for a person (or `lib check`) to say
//! what a link that leads nowhere was to: it is never used to find the item again. A link may
//! lead into another project; the item is then shown here and changed there.
//!
//! Every move and rename made here keeps the links right ([`relink`]). One made by hand breaks
//! them, which is said ([`State::Broken`]) and not repaired.

use crate::item::BIB_FILE;
use crate::project::Project;
use crate::scan::Library;
use crate::{Error, Result, fsio};
use std::path::{Component, Path, PathBuf};
use toml_edit::{DocumentMut, value};

pub const LINK_FILE: &str = "link.toml";

/// Where a link leads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// An item of this project.
    Here,
    /// An item of another project.
    Outside,
    /// No item is there, or the file doesn't read.
    Broken,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    /// The link's own folder, the reference directory it is in and its collection.
    pub dir: PathBuf,
    pub refs: String,
    pub collection: Vec<String>,
    /// The key the file gives (the folder's name when the file doesn't read).
    pub item: String,
    /// The path as the file gives it, and the folder it leads to; `None` when it can't be one.
    pub path: String,
    pub target: Option<PathBuf>,
    pub state: State,
    /// Why the file doesn't read.
    pub error: Option<String>,
}

/// Whether the folder `dir` is a link. One that holds `ref.bib` too is an item.
pub fn is_link(dir: &Path) -> bool {
    dir.join(LINK_FILE).is_file() && !dir.join(BIB_FILE).is_file()
}

/// Whether `dir` is an item or a link: a folder nothing is put in as if it were a collection.
pub fn is_leaf(dir: &Path) -> bool {
    dir.join(BIB_FILE).is_file() || dir.join(LINK_FILE).is_file()
}

/// `path` with its `.` and `..` worked out by name alone, no link followed: how a link's path is
/// read, so that it means the same wherever the project's folder is.
fn plain(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in path.components() {
        match c {
            Component::CurDir => {}
            // Above the top is the top.
            Component::ParentDir => {
                out.pop();
            }
            _ => out.push(c),
        }
    }
    out
}

/// The folder `path` leads to from the link folder `dir`. `None` for one that isn't a relative
/// path as we write them: an absolute one, or on Windows a drive or a network share, which
/// opening would send the person's sign-in to.
fn resolve(dir: &Path, path: &str) -> Option<PathBuf> {
    if path.is_empty() || path.starts_with('/') || path.contains(['\\', ':', '\0']) {
        return None;
    }
    let to = plain(&path.split('/').fold(dir.to_path_buf(), |d, p| d.join(p)));
    to.file_name().is_some().then_some(to)
}

/// The folder's real path, links on the way to it followed; one not made yet by its parent's.
fn real(dir: &Path) -> Option<PathBuf> {
    dir.canonicalize().ok().or_else(|| Some(dir.parent()?.canonicalize().ok()?.join(dir.file_name()?)))
}

/// Two spellings of one folder.
pub(crate) fn same_dir(a: &Path, b: &Path) -> bool {
    a == b || matches!((a.canonicalize(), b.canonicalize()), (Ok(x), Ok(y)) if x == y)
}

/// The path a link in `dir` to `to` is written with. By the folders' names as the project is
/// opened, unless that would lead elsewhere when it is opened by its real path (a project
/// reached through a symbolic link, linking out): then between the real paths.
fn path_to(dir: &Path, to: &Path) -> Option<String> {
    let named = relative(dir, to);
    let (Some(d), Some(t)) = (real(dir), real(to)) else { return named };
    if named.as_deref().and_then(|p| resolve(&d, p)).is_some_and(|r| r == t || same_dir(&r, &t)) {
        return named;
    }
    relative(&d, &t).or(named)
}

/// The path from the folder `dir` to `to`, both absolute; `None` when there is none (two
/// Windows drives) or a name in it isn't one a link can hold.
fn relative(dir: &Path, to: &Path) -> Option<String> {
    let (dir, to) = (plain(dir), plain(to));
    let (a, b): (Vec<Component<'_>>, Vec<Component<'_>>) = (dir.components().collect(), to.components().collect());
    let same = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    if same == 0 {
        return None;
    }
    let mut parts = vec!["..".to_string(); a.len() - same];
    for c in b.iter().skip(same) {
        parts.push(c.as_os_str().to_str()?.to_string());
    }
    let path = parts.join("/");
    (resolve(&dir, &path)? == to).then_some(path)
}

impl Link {
    /// The link in the folder `dir`, read now, `state` still to be worked out
    /// ([`Library`]'s scan does): `Broken` until then.
    pub(crate) fn load(dir: PathBuf, refs: String, collection: Vec<String>) -> Link {
        let name = dir.file_name().map_or_default(|n| n.to_string_lossy().into_owned());
        let read = fsio::read_opt(&dir.join(LINK_FILE)).map_err(|e| e.message).and_then(|t| {
            let doc: DocumentMut = t.unwrap_or_default().parse().map_err(|e: toml_edit::TomlError| e.message().to_string())?;
            let path = doc.get("path").and_then(toml_edit::Item::as_str).ok_or("it has no `path`")?.to_string();
            Ok((doc.get("item").and_then(toml_edit::Item::as_str).map(str::to_string), path))
        });
        match read {
            Ok((item, path)) => Link { target: resolve(&dir, &path), dir, refs, collection, item: item.unwrap_or(name), path, state: State::Broken, error: None },
            Err(e) => Link { dir, refs, collection, item: name, path: String::new(), target: None, state: State::Broken, error: Some(e) },
        }
    }

    /// The link's folder relative to the project root, `/`-separated.
    pub fn rel_dir(&self) -> String {
        let name = self.dir.file_name().map_or_default(|n| n.to_string_lossy());
        std::iter::once(self.refs.as_str()).chain(self.collection.iter().map(String::as_str)).chain([&*name]).collect::<Vec<_>>().join("/")
    }

    /// Read again from the link's real folder, for a path that leads nowhere from the folder as
    /// the project was opened ([`path_to`]).
    pub(crate) fn real_target(&self) -> Option<PathBuf> {
        resolve(&real(&self.dir)?, &self.path)
    }

    /// Whether it leads out of `project`'s reference directories, there or not.
    pub fn leads_out(&self, project: &Project) -> bool {
        self.target.as_ref().is_some_and(|t| !project.refs_dirs().iter().any(|(_, r)| t.starts_with(plain(r))))
    }
}

/// `link.toml` in `dir` made to lead to the item folder `to`; what else is in it stays.
fn write(dir: &Path, to: &Path) -> Result<()> {
    let path = path_to(dir, to).ok_or_else(|| Error::new("invalid_argument", format!("no relative path leads from {} to {}: a link can't go to another drive", dir.display(), to.display())).at(dir))?;
    let file = dir.join(LINK_FILE);
    let mut doc: DocumentMut = fsio::read_opt(&file)?.and_then(|t| t.parse().ok()).unwrap_or_default();
    doc["item"] = value(to.file_name().map_or_default(|n| n.to_string_lossy().into_owned()));
    doc["path"] = value(path);
    fsio::write_atomic(&file, doc.to_string().as_bytes())
}

/// Make the folder `dir` a link to the item folder `to`. Nothing may be at `dir`.
pub fn create(dir: &Path, to: &Path) -> Result<()> {
    if let Some(parent) = dir.parent() {
        std::fs::create_dir_all(parent).map_err(|e| Error::io(parent, e))?;
    }
    #[expect(clippy::create_dir, reason = "one folder, made fresh: one already there must be an error")]
    std::fs::create_dir(dir).map_err(|e| if e.kind() == std::io::ErrorKind::AlreadyExists { Error::new("key_exists", format!("{} exists", dir.display())).at(dir) } else { Error::io(dir, e) })?;
    write(dir, to).inspect_err(|_| std::fs::remove_dir(dir).unwrap_or_default())
}

/// Take the link in `dir` away: its file, and its folder when nothing else is in it.
pub fn remove(dir: &Path) -> Result<()> {
    let file = dir.join(LINK_FILE);
    std::fs::remove_file(&file).map_err(|e| Error::io(&file, e))?;
    // The macOS Finder leaves one in every folder it showed.
    std::fs::remove_file(dir.join(".DS_Store")).unwrap_or_default();
    // A file the person put beside it keeps the folder.
    std::fs::remove_dir(dir).unwrap_or_default();
    Ok(())
}

/// Where `path` is now that the folders `moved` (from, to) moved.
fn moved_to(path: &Path, moved: &[(PathBuf, PathBuf)]) -> PathBuf {
    let from = moved.iter().filter_map(|(from, to)| Some((from.components().count(), to, path.strip_prefix(from).ok()?))).max_by_key(|(n, _, _)| *n);
    match from {
        Some((_, to, rest)) if rest.is_empty() => to.clone(),
        Some((_, to, rest)) => to.join(rest),
        None => path.to_path_buf(),
    }
}

/// A link that couldn't be made right after a move: its folder, and why.
pub type Unlinked = (PathBuf, Error);

/// After the folders `moved` (from, to: items, or collections with all in them) moved, the links
/// as they were read before are made right: those to an item that moved, and those that moved
/// themselves. A link's folder follows its item's new key.
pub fn relink<'a>(links: impl IntoIterator<Item = &'a Link>, moved: &[(PathBuf, PathBuf)]) -> Vec<Unlinked> {
    let links: Vec<&Link> = links.into_iter().collect();
    // Several at a time: each is one small file synced, 4 s for 1000 links one after another.
    crate::scan::par_map(&links, |l| relink_one(l, moved).err()).into_iter().flatten().collect()
}

fn relink_one(l: &Link, moved: &[(PathBuf, PathBuf)]) -> std::result::Result<(), Unlinked> {
    let Some(target) = &l.target else { return Ok(()) };
    let (mut dir, to) = (moved_to(&l.dir, moved), moved_to(target, moved));
    if (dir == l.dir && to == *target) || !dir.join(LINK_FILE).is_file() {
        return Ok(());
    }
    if to.file_name() != target.file_name() && dir.file_name() == target.file_name() {
        let new = dir.with_file_name(to.file_name().unwrap_or_default());
        // A change of case alone is the same folder on macOS and Windows.
        let free = std::fs::symlink_metadata(&new).is_err() || crate::key::same(&new.to_string_lossy(), &dir.to_string_lossy());
        if free && std::fs::rename(&dir, &new).is_ok() {
            dir = new;
        }
    }
    // One that moved with its item says the same as before.
    if path_to(&dir, &to).as_ref() == Some(&l.path) && to.file_name() == target.file_name() {
        return Ok(());
    }
    write(&dir, &to).map_err(|e| (dir, e))
}

/// What taking an item out of a collection did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Taken {
    /// It was there by a link: the link is gone (its folder), the item is as it was.
    Link(PathBuf),
    /// The item itself was there: it moved to where one of its links was.
    ToLink { from: PathBuf, to: PathBuf, collection: Vec<String> },
    /// The item itself was there and in no other collection: it moved to the project's top.
    ToTop { from: PathBuf, to: PathBuf },
}

/// Take the item `k` out of the collection `parts` (exactly that one), without deleting it: its
/// link there is removed; the item itself moves to the place of its first link, or to the top
/// when it has none. The links that couldn't be made right after a move.
pub fn take_out(lib: &Library, k: &str, parts: &[String], dry_run: bool) -> Result<(Taken, Vec<Unlinked>)> {
    let item = crate::transfer::find_item(lib, k)?;
    let not_there = || Error::new("not_in_collection", format!("{} isn't in the collection {}", item.key, parts.join("/")));
    if parts.is_empty() {
        return Err(Error::new("invalid_argument", "every item is in the project: name a collection to take it out of"));
    }
    let mine = || lib.links_to(item);
    if item.outside || item.collection != parts {
        let l = mine().find(|l| l.collection == parts).ok_or_else(not_there)?;
        if !dry_run {
            remove(&l.dir)?;
        }
        return Ok((Taken::Link(l.dir.clone()), Vec::new()));
    }
    let from = item.dir.clone();
    let name = from.file_name().unwrap_or_default();
    let next = mine().next();
    let to = match next {
        Some(l) => l.dir.with_file_name(name),
        None => lib.project.refs_dirs().into_iter().find(|(n, _)| *n == item.refs).map(|(_, r)| r.join(name)).ok_or_else(not_there)?,
    };
    let mut failed = Vec::new();
    if !dry_run {
        move_onto(&from, &to, next)?;
        failed = relink(lib.links.iter().filter(|l| Some(&l.dir) != next.map(|n| &n.dir)), &[(from.clone(), to.clone())]);
    }
    Ok((match next {
        Some(l) => Taken::ToLink { from, to, collection: l.collection.clone() },
        None => Taken::ToTop { from, to },
    }, failed))
}

/// Move the item folder `from` to `to`, in the place of its link `there`. When it can't be, the
/// link is there again as it was.
fn move_onto(from: &Path, to: &Path, there: Option<&Link>) -> Result<()> {
    let Some(l) = there else { return crate::transfer::move_item(from, to) };
    let file = l.dir.join(LINK_FILE);
    let kept = fsio::read_opt(&file)?;
    remove(&l.dir)?;
    crate::transfer::move_item(from, to).inspect_err(|_| {
        // The move's error is the one to report. Its folder is still there where the collection
        // can't be written to, which is what stopped the move.
        if std::fs::create_dir_all(&l.dir).is_ok() {
            fsio::write_atomic(&file, kept.unwrap_or_default().as_bytes()).unwrap_or_default();
        }
    })
}

/// Undo [`take_out`] of the item now in the folder `item`: the link made again, or the item moved
/// back where it was, its link again where it is now. `lib` as it is now, after the taking out.
/// The links that couldn't be made right.
pub fn put_back(lib: &Library, item: &Path, taken: &Taken) -> Result<Vec<Unlinked>> {
    let (from, to, linked) = match taken {
        Taken::Link(dir) => return create(dir, item).map(|()| Vec::new()),
        Taken::ToLink { from, to, .. } => (from, to, true),
        Taken::ToTop { from, to } => (from, to, false),
    };
    crate::transfer::move_item(to, from)?;
    let mut failed = relink(&lib.links, &[(to.clone(), from.clone())]);
    if linked && let Err(e) = create(to, from) {
        failed.push((to.clone(), e));
    }
    Ok(failed)
}

/// What [`rescue`] did: the folders that moved (from, to), the links that couldn't be made right
/// after, and the error that stopped it, if one did. The folders are then not to be deleted.
#[derive(Debug, Default)]
pub struct Rescued {
    pub moved: Vec<(PathBuf, PathBuf)>,
    pub unlinked: Vec<Unlinked>,
    pub stopped: Option<Error>,
}

/// Before the collection folders `folders` are deleted: the items in them that are in another
/// collection too, by a link outside `folders`, moved there, so deleting a collection never
/// takes a paper out of another.
pub fn rescue(lib: &Library, folders: &[PathBuf]) -> Rescued {
    let within = |p: &Path| folders.iter().any(|f| p.starts_with(f));
    let mut r = Rescued::default();
    for i in lib.items.iter().filter(|i| !i.outside && within(&i.dir)) {
        let Some(l) = lib.links_to(i).find(|l| !within(&l.dir)) else { continue };
        let to = l.dir.with_file_name(i.dir.file_name().unwrap_or_default());
        if let Err(e) = move_onto(&i.dir, &to, Some(l)) {
            r.stopped = Some(e);
            break;
        }
        r.moved.push((i.dir.clone(), to));
    }
    // Those inside too when it stopped: they stay, and what they lead to may have moved.
    r.unlinked = relink(lib.links.iter().filter(|l| r.stopped.is_some() || !within(&l.dir)), &r.moved);
    r
}
