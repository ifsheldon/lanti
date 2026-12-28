//! Making and renaming a collection (spec 3: a collection is a folder below a reference
//! directory), the name checked as every system the project may be opened on would take it. The
//! command line makes one by putting something in it, and renames it (`lib collection rename`):
//! the links into it and out of it follow, which a folder renamed by hand breaks.

use crate::fsio::is_safe_relative;
use crate::link;
use crate::project::Project;
use crate::tree::{folded, listed, rename_fresh};
use crate::{Error, ErrorKind, Result, guard, key, scan};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use unicode_normalization::UnicodeNormalization;

/// Why a name can't be a collection's folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameProblem {
    Empty,
    /// `/ \ : * ? " < > |` or a control character: not in a folder name on every system.
    Character,
    /// Starts with a dot (hidden: a scan skips it), or ends with a dot or a space (Windows drops them).
    Edges,
    /// A name Windows keeps for devices (`con`, `aux`, `com1`…).
    Reserved,
    /// Longer than file systems take (255 bytes).
    TooLong,
    /// A folder or file of that name is beside it already (case ignored: macOS and Windows).
    Taken,
}

impl NameProblem {
    /// Said of `name`, for a caller that only checks ([`check_rename`]).
    fn error(self, name: &str) -> Error {
        let why = match self {
            NameProblem::Empty => "a collection needs a name",
            NameProblem::Character => "a folder name can't have / \\ : * ? \" < > | or control characters",
            NameProblem::Edges => "a folder name can't start with a dot or end with a dot or a space",
            NameProblem::Reserved => "Windows keeps this name for itself",
            NameProblem::TooLong => "the name is longer than file systems take (255 bytes)",
            NameProblem::Taken => "a collection, item or file of this name is there already",
        };
        Error::new(if self == NameProblem::Taken { ErrorKind::KeyExists } else { ErrorKind::InvalidArgument }, format!("{name:?}: {why}"))
    }
}

/// Whether `name` can be a folder's name on macOS, Linux and Windows alike.
fn check_name(name: &str) -> std::result::Result<(), NameProblem> {
    if name.is_empty() {
        return Err(NameProblem::Empty);
    }
    if name.chars().any(|c| c.is_control() || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')) {
        return Err(NameProblem::Character);
    }
    if name.starts_with('.') || name.ends_with('.') || name.ends_with(' ') || name.starts_with(' ') {
        return Err(NameProblem::Edges);
    }
    if key::is_reserved(name.trim_end()) {
        return Err(NameProblem::Reserved);
    }
    if name.len() > 255 {
        return Err(NameProblem::TooLong);
    }
    Ok(())
}

/// The longest name written, in bytes: file systems stop at 255, but Windows counts the whole
/// path (260), and a name this long says no more than its first part.
pub const NAME_MAX: usize = 120;

/// `s` as a name on every system: composed as one form, the characters none allows replaced or
/// dropped, no dot or space at its ends, cut to `max` bytes. Empty when nothing is left.
pub fn clean(s: &str, max: usize) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.nfc().peekable();
    while let Some(c) = chars.next() {
        let c = match c {
            '/' | '\\' | '|' => '-',
            ':' => {
                // `Attention: a survey` reads best as `Attention - a survey`, `5:30` as `5-30`.
                if !out.ends_with(' ') && chars.peek().is_some_and(|c| c.is_whitespace()) {
                    out.push(' ');
                }
                '-'
            }
            '"' => '\'',
            '<' | '>' | '*' | '?' => continue,
            c if c.is_control() || c.is_whitespace() => ' ',
            c => c,
        };
        if c != ' ' || !(out.ends_with(' ') || out.is_empty()) {
            out.push(c);
        }
    }
    let edge = |c: char| c == '.' || c == ' ';
    let s = out.trim_matches(edge);
    let s = s.get(..s.floor_char_boundary(max)).unwrap_or(s).trim_end_matches(edge);
    s.to_string()
}

/// A folder's name for a collection called `name` elsewhere: in Zotero, or in a folder of PDFs.
pub fn folder(name: &str) -> String {
    let s = clean(name, NAME_MAX);
    if s.is_empty() {
        return "Untitled".to_string();
    }
    if key::is_reserved(&s) { format!("{s}_") } else { s }
}

/// What is in `dir` under `name`, spelled as it is there: `name` itself, else a name that is the
/// same on macOS and Windows (another case, an accent written another way).
pub(crate) fn spelled(dir: &Path, name: &str) -> Option<String> {
    let path = dir.join(name);
    match std::fs::symlink_metadata(&path) {
        Ok(m) if m.is_symlink() => Some(name.to_string()),
        // Those two find it under any spelling: the real path has the folder's own.
        Ok(_) => Some(path.canonicalize().ok().and_then(|p| Some(p.file_name()?.to_string_lossy().into_owned())).unwrap_or_else(|| name.to_string())),
        Err(_) => {
            let want = folded(name);
            std::fs::read_dir(dir).ok()?.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).find(|n| folded(n) == want)
        }
    }
}

/// A collection, by the folders from the reference directory down to it; none: the top. It is the
/// list of their names: one that `starts_with` another is that one or is in it.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Collection(Vec<String>);

impl Collection {
    /// As a person gives it (`a/b`), checked: relative, no `..`, nothing hidden.
    pub fn parse(path: &str) -> Result<Collection> {
        let p = path.trim_matches('/');
        if p.is_empty() {
            return Ok(Collection::default());
        }
        if !is_safe_relative(p) || p.split('/').any(|x| x.starts_with('.')) {
            return Err(Error::new(ErrorKind::InvalidArgument, format!("{path:?} isn't a collection path (folders under the reference directory, `/`-separated)")));
        }
        Ok(p.split('/').map(str::to_string).collect())
    }

    /// The one called `name` in it.
    pub fn child(&self, name: impl Into<String>) -> Collection {
        self.iter().cloned().chain([name.into()]).collect()
    }

    /// The one it is in; none: it is the top.
    pub fn parent(&self) -> Option<Collection> {
        self.split_last().map(|(_, above)| above.iter().cloned().collect())
    }

    /// The same for every way to write it that macOS and Windows take for one folder ([`folded`]).
    pub(crate) fn folded(&self) -> String {
        folded(&self.to_string())
    }

    /// Where it is once `from`, itself or one it is in, is `to`.
    pub fn moved(&self, from: &Collection, to: &Collection) -> Option<Collection> {
        Some(to.iter().chain(self.strip_prefix(from.0.as_slice())?).cloned().collect())
    }
}

impl std::ops::Deref for Collection {
    type Target = [String];

    fn deref(&self) -> &[String] {
        &self.0
    }
}

impl FromIterator<String> for Collection {
    fn from_iter<I: IntoIterator<Item = String>>(names: I) -> Collection {
        Collection(names.into_iter().collect())
    }
}

impl std::fmt::Display for Collection {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.join("/"))
    }
}

/// Where a collection is, or would be made ([`target`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    /// Its folder, perhaps not there yet.
    pub dir: PathBuf,
    /// The reference directory it is in, as the project file names it.
    pub refs: String,
    /// The collection, spelled as its folders are on disk.
    pub collection: Collection,
}

impl Place {
    /// The reference directory's folder.
    pub(crate) fn root(&self) -> &Path {
        self.dir.ancestors().nth(self.collection.len()).unwrap_or(&self.dir)
    }

    /// The collection called `name` in it.
    pub(crate) fn child(&self, name: &OsStr) -> Place {
        Place { dir: self.dir.join(name), refs: self.refs.clone(), collection: self.collection.child(name.to_string_lossy()) }
    }
}

/// What is at `dir` is an item, or a link to one, where a collection was meant.
pub(crate) fn not_one(dir: &Path) -> Error {
    Error::new(ErrorKind::InvalidArgument, format!("{} is an item, not a collection", dir.display())).at(dir)
}

/// Whether there is a collection's folder at `dir` to put things in. Refused
/// (`InvalidArgument`) when a symbolic link, a file, an item or a link to one is there.
pub(crate) fn enterable(dir: &Path) -> Result<bool> {
    let no = |why: &str| Err(Error::new(ErrorKind::InvalidArgument, format!("{} {why}", dir.display())).at(dir));
    match std::fs::symlink_metadata(dir) {
        Err(_) => Ok(false),
        Ok(m) if m.is_symlink() => no("is a symlink: nothing is written through one"),
        Ok(m) if !m.is_dir() => no("isn't a folder"),
        Ok(_) if link::is_leaf(dir) => Err(not_one(dir)),
        Ok(_) => Ok(true),
    }
}

/// Where what goes into the collection `c` (empty: the top) is put, whoever puts it there:
/// in the first reference directory that has the collection, else in the first one. A name that
/// is there in another case, or with its accents written another way, is that collection: the
/// two would be one folder on macOS and Windows. One not there yet must be a name every system
/// takes ([`check_name`]). Refused (`InvalidArgument`) through a symbolic link, an item, a link
/// to one or a file, or while the reference directories may not all be known ([`Project::refs_known`]).
/// Nothing is made.
pub fn target(project: &Project, c: &Collection) -> Result<Place> {
    project.refs_known()?;
    // Each reference directory, with as many of the folders as it has, spelled as they are.
    let has = |root: &Path| {
        let mut dir = root.to_path_buf();
        c.iter().map_while(|p| spelled(&dir, p).filter(|_| !p.starts_with('.')).inspect(|n| dir.push(n))).collect::<Vec<String>>()
    };
    let found: Vec<((String, PathBuf), Vec<String>)> = project.refs_dirs().into_iter().map(|d| (has(&d.1), d)).map(|(h, d)| (d, h)).collect();
    let whole = found.iter().position(|(_, h)| **h == **c).or_else(|| found.iter().position(|(_, h)| h.len() == c.len()));
    let ((refs, mut dir), mut has) = found.into_iter().nth(whole.unwrap_or(0)).ok_or_else(|| Error::new(ErrorKind::InvalidProject, "the project has no reference directory"))?;
    for name in &has {
        dir.push(name);
        enterable(&dir)?;
    }
    for name in c.iter().skip(has.len()) {
        check_name(name).map_err(|p| p.error(name))?;
        dir.push(name);
    }
    has.extend(c.iter().skip(has.len()).cloned());
    Ok(Place { dir, refs, collection: has.into_iter().collect() })
}

/// Check `name` for a new collection in the collection `parent` (empty: the top): its problem.
pub fn check_new(project: &Project, parent: &Collection, name: &str) -> std::result::Result<(), NameProblem> {
    check_name(name)?;
    match target(project, parent) {
        Ok(t) if spelled(&t.dir, name).is_some() => Err(NameProblem::Taken),
        _ => Ok(()),
    }
}

/// Make the collection `name` in the collection `parent`: its folder.
pub fn create(project: &Project, parent: &Collection, name: &str) -> Result<PathBuf> {
    check_name(name).map_err(|p| p.error(name))?;
    let _held = guard::projects([project.root.as_path()])?;
    let dir = target(project, parent)?.dir;
    if spelled(&dir, name).is_some() {
        return Err(NameProblem::Taken.error(name));
    }
    std::fs::create_dir_all(&dir).map_err(|e| Error::io(&dir, e))?;
    let new = dir.join(name);
    #[expect(clippy::create_dir, reason = "one folder, made fresh: one already there must be an error")]
    std::fs::create_dir(&new).map_err(|e| Error::io(&new, e))?;
    Ok(new)
}

/// Whether the project has the collection `c`, by the same rules as [`target`]: in any reference
/// directory, its name in another case being it, an item's folder or a symbolic link being none.
/// The top is always there.
pub fn exists(project: &Project, c: &Collection) -> bool {
    let below = |refs: PathBuf| {
        c.iter().try_fold(refs, |mut dir, p| {
            dir.push(spelled(&dir, p).filter(|_| !p.starts_with('.'))?);
            enterable(&dir).is_ok_and(|there| there).then_some(dir)
        })
    };
    c.is_empty() || project.refs_dirs().into_iter().any(|(_, refs)| below(refs).is_some())
}

/// There is no collection `c` (`NoSuchCollection`).
pub fn missing(project: &Project, c: &Collection) -> Error {
    Error::new(ErrorKind::NoSuchCollection, format!("no collection {c} in the project at {}", project.root.display()))
}

/// What is at `c` below the reference directory `refs`, spelled just so. macOS and Windows
/// find a folder under another case too, and a path that isn't the one a scan gives has nothing in
/// it: the items there would be taken for no one's.
pub(crate) fn at(refs: &Path, c: &Collection) -> Option<PathBuf> {
    c.iter().try_fold(refs.to_path_buf(), |dir, p| Some(dir.join(p)).filter(|d| listed(d)))
}

/// The folders of the collection `c`, one per reference directory that has it.
pub(crate) fn folders(project: &Project, c: &Collection) -> Vec<PathBuf> {
    project.refs_dirs().into_iter().filter_map(|(_, r)| at(&r, c)).filter(|d| std::fs::symlink_metadata(d).is_ok_and(|m| m.is_dir()) && !link::is_leaf(d)).collect()
}

/// Whether something other than the folder `dir` itself is beside it under `name`.
fn taken_beside(dir: &Path, name: &str) -> bool {
    let want = folded(name);
    let beside = dir.parent().and_then(|p| std::fs::read_dir(p).ok()).into_iter().flatten().flatten().map(|e| e.file_name());
    beside.filter(|n| Some(n.as_os_str()) != dir.file_name()).any(|n| folded(&n.to_string_lossy()) == want)
}

/// Check `name` as the new name of the collection `c`: its problem. The same name in
/// another case is a rename (macOS and Windows show the change), unless another folder has it.
pub fn check_rename(project: &Project, c: &Collection, name: &str) -> std::result::Result<(), NameProblem> {
    check_name(name)?;
    if folders(project, c).iter().any(|d| taken_beside(d, name)) { Err(NameProblem::Taken) } else { Ok(()) }
}

/// The folders of the collection `c`, which can be renamed to `name`; or why it can't. All that
/// [`rename`] looks at first, for a dry run too.
pub fn renamable(project: &Project, c: &Collection, name: &str) -> Result<Vec<PathBuf>> {
    if c.last().is_some_and(|p| p == name) {
        return Err(Error::new(ErrorKind::InvalidArgument, format!("the collection is called {name} already")));
    }
    check_rename(project, c, name).map_err(|p| p.error(name))?;
    Some(folders(project, c)).filter(|f| !f.is_empty()).ok_or_else(|| missing(project, c))
}

/// What [`rename`] did.
#[derive(Debug, Default)]
pub struct Renamed {
    /// The collection's folders (from, to).
    pub folders: Vec<(PathBuf, PathBuf)>,
    /// The links that couldn't be made right, with why.
    pub unlinked: Vec<link::Unlinked>,
}

/// Rename the collection `c` to `name` (its folder in every reference directory that has
/// it). Items keep their keys; their folders move with it, and the project's links into it and
/// out of it are made right.
pub fn rename(project: &Project, c: &Collection, name: &str) -> Result<Renamed> {
    let held = guard::projects([project.root.as_path()])?;
    // As they are now, not as the caller last read the project.
    let links = scan::folders(project).links;
    let found = renamable(project, c, name)?;
    let mut done: Vec<(PathBuf, PathBuf)> = Vec::new();
    for from in found {
        let to = from.with_file_name(name);
        if let Err(e) = rename_fresh(&from, &to) {
            // The folders renamed before this one go back.
            let left: Vec<String> = done.iter().rev().filter_map(|(a, b)| rename_fresh(b, a).err().map(|e| format!("{} couldn't be renamed back ({})", b.display(), e.message))).collect();
            return Err(if left.is_empty() { e } else { e.also(left.join("; ")) });
        }
        done.push((from, to));
    }
    let unlinked = link::relink(&held, &links, &done);
    Ok(Renamed { folders: done, unlinked })
}
