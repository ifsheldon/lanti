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
use crate::{Error, Item, Result, fsio, guard};
use std::collections::{HashMap, HashSet};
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
pub(crate) fn is_leaf(dir: &Path) -> bool {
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
fn path_to(dir: &Path, to: &Path) -> Result<String> {
    let named = relative(dir, to);
    let (Some(d), Some(t)) = (real(dir), real(to)) else { return named };
    if named.as_deref().ok().and_then(|p| resolve(&d, p)).is_some_and(|r| r == t || same_dir(&r, &t)) {
        return named;
    }
    relative(&d, &t).or(named)
}

/// The path from the folder `dir` to `to`, both absolute. An error when there is none (two
/// Windows drives) or a folder on the way has a name a link can't hold.
fn relative(dir: &Path, to: &Path) -> Result<String> {
    let no = |why: String| Error::new("invalid_argument", format!("{} can't be linked from {}: {why}", to.display(), dir.display())).at(dir);
    let (dir, to) = (plain(dir), plain(to));
    let (a, b): (Vec<Component<'_>>, Vec<Component<'_>>) = (dir.components().collect(), to.components().collect());
    let same = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    if same == 0 {
        return Err(no("a link can't go to another drive".into()));
    }
    let mut parts = vec!["..".to_string(); a.len() - same];
    for c in b.iter().skip(same) {
        let name = c.as_os_str().to_str().filter(|n| !n.contains(['\\', ':']));
        parts.push(name.ok_or_else(|| no(format!("a link can't go through a folder called {} (\\, : or a name that isn't text)", c.as_os_str().display())))?.to_string());
    }
    let path = parts.join("/");
    if resolve(&dir, &path).is_some_and(|p| p == to) { Ok(path) } else { Err(no(format!("{path} doesn't lead there"))) }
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
    pub(crate) fn leads_out(&self, project: &Project) -> bool {
        self.target.as_ref().is_some_and(|t| !project.refs_dirs().iter().any(|(_, r)| t.starts_with(plain(r))))
    }
}

/// `link.toml` in `dir` made to lead to the item folder `to`; what else is in it stays.
pub(crate) fn write(dir: &Path, to: &Path) -> Result<()> {
    let path = path_to(dir, to)?;
    let file = dir.join(LINK_FILE);
    let mut doc: DocumentMut = fsio::read_opt(&file)?.and_then(|t| t.parse().ok()).unwrap_or_default();
    doc["item"] = value(to.file_name().map_or_default(|n| n.to_string_lossy().into_owned()));
    doc["path"] = value(path);
    fsio::write_atomic(&file, doc.to_string().as_bytes())
}

/// Something is at `dir` already.
pub(crate) fn taken(dir: &Path) -> Error {
    Error::new("key_exists", format!("{} exists", dir.display())).at(dir)
}

/// Make the folder `dir` a link to the item folder `to`. Nothing may be at `dir`. For a caller that
/// holds the project ([`guard::projects`]).
pub fn create(dir: &Path, to: &Path) -> Result<()> {
    if let Some(parent) = dir.parent() {
        std::fs::create_dir_all(parent).map_err(|e| Error::io(parent, e))?;
    }
    #[expect(clippy::create_dir, reason = "one folder, made fresh: one already there must be an error")]
    std::fs::create_dir(dir).map_err(|e| if e.kind() == std::io::ErrorKind::AlreadyExists { taken(dir) } else { Error::io(dir, e) })?;
    write(dir, to).inspect_err(|_| std::fs::remove_dir(dir).unwrap_or_default())
}

/// Take the link in `dir` away: its file, and its folder when nothing else is in it. For a caller
/// that holds the project ([`guard::projects`]).
pub fn remove(dir: &Path) -> Result<()> {
    let file = dir.join(LINK_FILE);
    std::fs::remove_file(&file).map_err(|e| Error::io(&file, e))?;
    // A file the person put beside it keeps the folder.
    remove_empty(dir);
    Ok(())
}

/// What the macOS Finder leaves in every folder it showed.
pub(crate) const DS_STORE: &str = ".DS_Store";

/// The folder `dir` removed when nothing is in it, or what the Finder left alone ([`DS_STORE`]).
/// Whether it was.
pub(crate) fn remove_empty(dir: &Path) -> bool {
    if std::fs::read_dir(dir).is_ok_and(|mut d| d.all(|e| e.is_ok_and(|e| e.file_name() == DS_STORE))) {
        std::fs::remove_file(dir.join(DS_STORE)).unwrap_or_default();
    }
    std::fs::remove_dir(dir).is_ok()
}

/// The links to each item, by its folder, in one pass over them: for work on many items.
pub(crate) fn by_item(links: &[Link]) -> HashMap<&Path, Vec<&Link>> {
    let mut by: HashMap<&Path, Vec<&Link>> = HashMap::new();
    for l in links.iter().filter(|l| l.state != State::Broken) {
        if let Some(t) = &l.target {
            by.entry(t).or_default().push(l);
        }
    }
    by
}

/// Folders that moved: from where to where.
type Moved<'a> = HashMap<&'a Path, &'a Path>;

/// Where `path` is now that the folders `moved` did: the innermost of them it is in says.
fn moved_to(path: &Path, moved: &Moved<'_>) -> PathBuf {
    match path.ancestors().find_map(|a| Some((moved.get(a)?, path.strip_prefix(a).ok()?))) {
        Some((to, rest)) if rest.is_empty() => to.to_path_buf(),
        Some((to, rest)) => to.join(rest),
        None => path.to_path_buf(),
    }
}

/// A link that couldn't be made right after a move: its folder, and why.
pub type Unlinked = (PathBuf, Error);

/// After the folders `moved` (from, to: items, or collections with all in them) moved, the links
/// as they were read before are made right: those to an item that moved, and those that moved
/// themselves. A link's folder follows its item's new key.
pub fn relink<'a>(links: impl IntoIterator<Item = &'a Link>, moved: &[(PathBuf, PathBuf)]) -> Vec<Unlinked> {
    if moved.is_empty() {
        return Vec::new();
    }
    let links: Vec<&Link> = links.into_iter().collect();
    let moved: Moved<'_> = moved.iter().map(|(from, to)| (from.as_path(), to.as_path())).collect();
    // Several at a time: each is one small file synced, 4 s for 1000 links one after another.
    crate::scan::par_map(&links, |l| relink_one(l, &moved).err()).into_iter().flatten().collect()
}

fn relink_one(l: &Link, moved: &Moved<'_>) -> std::result::Result<(), Unlinked> {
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
    if path_to(&dir, &to).is_ok_and(|p| p == l.path) && to.file_name() == target.file_name() {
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

/// What [`take_out`] did.
#[derive(Debug, Default)]
pub struct TookOut {
    /// Each item, by the key it was asked for with: its folder as it was, and how it was taken
    /// out; or why it wasn't.
    pub results: Vec<(String, Result<(PathBuf, Taken)>)>,
    /// The links that couldn't be made right after.
    pub unlinked: Vec<Unlinked>,
}

/// Take the items `keys` out of the collection `parts` (exactly that one), without deleting any:
/// an item's link there is removed; the item itself moves to the place of its first link, or to
/// the top when it has none. One named twice is taken out once. `lib` is brought up to date first.
pub fn take_out(lib: &mut Library, keys: &[String], parts: &[String], dry_run: bool) -> Result<TookOut> {
    if parts.is_empty() {
        return Err(Error::new("invalid_argument", "every item is in the project: name a collection to take it out of"));
    }
    let _held = if dry_run { None } else { Some(guard::projects([lib.project.root.as_path()])?) };
    if !dry_run {
        lib.catch_up();
    }
    let lib = &*lib;
    let links = by_item(&lib.links);
    let mut out = TookOut::default();
    let (mut seen, mut gone, mut moved) = (HashSet::new(), HashSet::new(), Vec::new());
    for k in keys {
        let item = match crate::transfer::find_item(lib, k) {
            Ok(i) if !seen.insert(&i.dir) => continue,
            Ok(i) => i,
            Err(e) => {
                out.results.push((k.clone(), Err(e)));
                continue;
            }
        };
        let mine = links.get(item.dir.as_path()).map_or(&[][..], Vec::as_slice);
        let r = take_one(lib, item, mine, parts, dry_run);
        if let Ok(Taken::ToLink { from, to, .. } | Taken::ToTop { from, to }) = &r {
            moved.push((from.clone(), to.clone()));
            // The link whose place it took.
            gone.extend(mine.first().map(|l| &l.dir));
        }
        out.results.push((k.clone(), r.map(|t| (item.dir.clone(), t))));
    }
    if !dry_run {
        out.unlinked = relink(lib.links.iter().filter(|l| !gone.contains(&l.dir)), &moved);
    }
    Ok(out)
}

pub(crate) fn not_in(item: &Item, parts: &[String]) -> Error {
    Error::new("not_in_collection", format!("{} isn't in the collection {}", item.key, parts.join("/")))
}

/// `item` out of the collection `parts`; `mine` are its links.
fn take_one(lib: &Library, item: &Item, mine: &[&Link], parts: &[String], dry_run: bool) -> Result<Taken> {
    let not_there = || not_in(item, parts);
    if item.outside || item.collection != parts {
        let l = mine.iter().find(|l| l.collection == parts).ok_or_else(not_there)?;
        if !dry_run {
            remove(&l.dir)?;
        }
        return Ok(Taken::Link(l.dir.clone()));
    }
    let from = item.dir.clone();
    let name = from.file_name().unwrap_or_default();
    let next = mine.first();
    let to = match next {
        Some(l) => l.dir.with_file_name(name),
        None => lib.project.refs_dirs().into_iter().find(|(n, _)| *n == item.refs).map(|(_, r)| r.join(name)).ok_or_else(not_there)?,
    };
    check_free(&to, next.map(|l| l.dir.as_path()))?;
    if !dry_run {
        in_place_of(next.map(|l| l.dir.as_path()), || crate::transfer::move_item(&from, &to))?;
    }
    Ok(match next {
        Some(l) => Taken::ToLink { from, to, collection: l.collection.clone() },
        None => Taken::ToTop { from, to },
    })
}

/// Whether an item can be put at `to`: nothing is there, or only the link in `there`, which
/// [`in_place_of`] takes away.
pub(crate) fn check_free(to: &Path, there: Option<&Path>) -> Result<()> {
    let goes = |l: &Path| same_dir(l, to) && std::fs::read_dir(l).is_ok_and(|mut d| d.all(|e| e.is_ok_and(|e| e.file_name() == LINK_FILE || e.file_name() == DS_STORE)));
    if std::fs::symlink_metadata(to).is_err() || there.is_some_and(goes) { Ok(()) } else { Err(taken(to)) }
}

/// `f`, which puts an item where the link in `there` is, with that link out of the way. When `f`
/// fails the link is there again, byte for byte.
pub(crate) fn in_place_of<T>(there: Option<&Path>, f: impl FnOnce() -> Result<T>) -> Result<T> {
    let Some(dir) = there else { return f() };
    let file = dir.join(LINK_FILE);
    let kept = std::fs::read(&file).map_err(|e| Error::io(&file, e))?;
    remove(dir)?;
    f().map_err(|e| {
        // The folder is still there where the collection can't be written to, which is what
        // stopped `f`, or where the person put a file beside the link.
        let back = std::fs::create_dir_all(dir).map_err(|e| Error::io(dir, e)).and_then(|()| fsio::write_atomic(&file, &kept));
        match back {
            Ok(()) => e,
            Err(b) => e.also(format!("and the link {} couldn't be put back ({})", dir.display(), b.message)),
        }
    })
}

/// What [`put_back`] did.
#[derive(Debug, Default)]
pub struct PutBack {
    /// Item folders that moved back (from, to).
    pub moved: Vec<(PathBuf, PathBuf)>,
    pub failed: Vec<Error>,
    /// The links that couldn't be made right after.
    pub unlinked: Vec<Unlinked>,
}

/// Undo [`take_out`]: each item's folder as it was then, and how it was taken out. The link is
/// made again, or the item moved back where it was, its link again where it is now. `lib` is
/// brought up to date first.
pub fn put_back(lib: &mut Library, took: &[(PathBuf, Taken)]) -> Result<PutBack> {
    let _held = guard::projects([lib.project.root.as_path()])?;
    lib.catch_up();
    let mut out = PutBack::default();
    let mut again = Vec::new();
    for (item, t) in took {
        match t {
            Taken::Link(_) if !crate::transfer::is_item(item) => {
                let key = item.file_name().unwrap_or_default().display();
                out.failed.push(Error::new("no_such_item", format!("{key} was moved, renamed or removed meanwhile")).at(item));
            }
            Taken::Link(dir) => out.failed.extend(create(dir, item).err()),
            Taken::ToLink { from, to, .. } | Taken::ToTop { from, to } => match crate::transfer::move_item(to, from) {
                Ok(()) => {
                    out.moved.push((to.clone(), from.clone()));
                    if matches!(t, Taken::ToLink { .. }) {
                        again.push((to, from));
                    }
                }
                Err(e) => out.failed.push(e),
            },
        }
    }
    out.unlinked = relink(&lib.links, &out.moved);
    out.unlinked.extend(again.into_iter().filter_map(|(link, item)| Some((link.clone(), create(link, item).err()?))));
    Ok(out)
}

/// What [`rescue`] did: the folders that moved (from, to), the links that couldn't be made right
/// after, and the error that stopped it, if one did. The folders are then not to be deleted.
#[derive(Debug, Default)]
pub(crate) struct Rescued {
    pub moved: Vec<(PathBuf, PathBuf)>,
    pub unlinked: Vec<Unlinked>,
    pub stopped: Option<Error>,
}

/// Of `items`, those in the collection folders `folders` that are in another collection too, by a
/// link outside them: each with that link and the folder it would have in its place.
pub(crate) fn elsewhere<'a>(items: impl Iterator<Item = &'a Path>, links: &'a [Link], folders: &[PathBuf]) -> Vec<(&'a Path, &'a Link, PathBuf)> {
    let within = |p: &Path| folders.iter().any(|f| p.starts_with(f));
    let by = by_item(links);
    items.filter(|d| within(d)).filter_map(|d| by.get(d)?.iter().find(|l| !within(&l.dir)).map(|l| (d, *l, l.dir.with_file_name(d.file_name().unwrap_or_default())))).collect()
}

/// Before the collection folders `folders` are deleted: those of `items` that are [`elsewhere`]
/// too moved there, so deleting a collection never takes a paper out of another. For a caller
/// that holds the project ([`guard::projects`]), with its items and links as they are now.
pub(crate) fn rescue<'a>(items: impl Iterator<Item = &'a Path>, links: &'a [Link], folders: &[PathBuf]) -> Rescued {
    let mut r = Rescued::default();
    for (dir, l, to) in elsewhere(items, links, folders) {
        if let Err(e) = in_place_of(Some(&l.dir), || crate::transfer::move_item(dir, &to)) {
            r.stopped = Some(e);
            break;
        }
        r.moved.push((dir.to_path_buf(), to));
    }
    // Those inside too when it stopped: they stay, and what they lead to may have moved.
    r.unlinked = relink(links.iter().filter(|l| r.stopped.is_some() || !folders.iter().any(|f| l.dir.starts_with(f))), &r.moved);
    r
}
