//! `check`: every problem in a project ([`ProblemKind`]), so people and agents who edit the files
//! directly can see they broke nothing.
//!
//! An item of another project is checked there, not here.

use crate::item::{ANNOTATION_FILE, BIB_FILE, Item, LOCK_FILE};
use crate::key;
use crate::link::{LINK_FILE, Link, State};
use crate::lock::hash_file;
use lanti_files::parallel::par_map;
use crate::scan::{Library, Passed};
use std::collections::HashSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Error,
    Warning,
}

impl Severity {
    pub fn as_str(self) -> &'static str {
        match self {
            Severity::Error => "error",
            Severity::Warning => "warning",
        }
    }
}

/// What can be wrong in a project. Each has a stable plain word ([`ProblemKind::code`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProblemKind {
    // The project's files contradict each other or don't read.
    /// An item's file or a link's isn't what it has to be.
    Unparseable,
    /// The folder has one name and the BibTeX key is another.
    KeyMismatch,
    /// The folder's name can't be a citation key.
    InvalidKey,
    /// Several folders hold the key.
    DuplicateKey,
    /// A file isn't the one `lock.toml` lists.
    HashMismatch,
    AnnotationInvalid,
    /// An annotation is on a file the item doesn't have.
    AnnotationUnknownFile,
    /// A folder or an item's file can't be read.
    Unreadable,
    /// A move or rename stopped half way left this, hidden, which may be all there is of an item or
    /// a collection.
    LeftHalfWay,
    /// Something in the project file isn't used, or it isn't TOML somewhere.
    InvalidProject,

    // It may well be so, but wants a look.
    /// `lock.toml` lists a file that isn't on disk. Attachments may be left out of version control
    /// and fetched later by their URL and hash (spec 4.6), so a clone without its PDFs is a sound
    /// project.
    FileMissing,
    /// An annotation waits for a person to place it again (spec 5).
    AnnotationUnlocated,
    /// `metadata.toml` tracks an asset `lock.toml` doesn't list yet.
    AssetNotLocked,
    /// A file beside `ref.bib` that `lock.toml` doesn't list.
    AttachmentNotLocked,
    /// A reference directory isn't there.
    RefsMissing,
    /// A reference directory is inside another, so it adds nothing.
    RefsNested,
    /// Windows reserves the key (`aux`, `con`, `com1`...): the folder reads here but can't exist
    /// there.
    ReservedKey,
    /// A link leads to no item: it moved or was renamed by hand, or its project isn't on this
    /// computer. Nothing is lost, and nothing looks for the item.
    LinkBroken,
    /// A link leads into another project: this one shared on its own won't have the item.
    LinkOutside,
    /// A link gives one key and leads to an item with another.
    LinkKeyMismatch,
    /// The style the project file names isn't there, or can't be used.
    StyleUnusable,
    /// It is one of this person's own.
    StyleNotShared,
    /// The project file relates an item the project hasn't got.
    RelatedMissing,
}

impl ProblemKind {
    /// Its word.
    pub fn code(self) -> &'static str {
        match self {
            ProblemKind::Unparseable => "unparseable",
            ProblemKind::KeyMismatch => "key_mismatch",
            ProblemKind::InvalidKey => "invalid_key",
            ProblemKind::DuplicateKey => "duplicate_key",
            ProblemKind::HashMismatch => "hash_mismatch",
            ProblemKind::AnnotationInvalid => "annotation_invalid",
            ProblemKind::AnnotationUnknownFile => "annotation_unknown_file",
            ProblemKind::Unreadable => "unreadable",
            ProblemKind::LeftHalfWay => "left_half_way",
            ProblemKind::InvalidProject => "invalid_project",
            ProblemKind::FileMissing => "file_missing",
            ProblemKind::AnnotationUnlocated => "annotation_unlocated",
            ProblemKind::AssetNotLocked => "asset_not_locked",
            ProblemKind::AttachmentNotLocked => "attachment_not_locked",
            ProblemKind::RefsMissing => "refs_missing",
            ProblemKind::RefsNested => "refs_nested",
            ProblemKind::ReservedKey => "reserved_key",
            ProblemKind::LinkBroken => "link_broken",
            ProblemKind::LinkOutside => "link_outside",
            ProblemKind::LinkKeyMismatch => "link_key_mismatch",
            ProblemKind::StyleUnusable => "style_unusable",
            ProblemKind::StyleNotShared => "style_not_shared",
            ProblemKind::RelatedMissing => "related_missing",
        }
    }

    pub fn severity(self) -> Severity {
        use ProblemKind::*;
        match self {
            Unparseable | KeyMismatch | InvalidKey | DuplicateKey | HashMismatch | AnnotationInvalid | AnnotationUnknownFile | Unreadable | LeftHalfWay | InvalidProject | StyleUnusable => Severity::Error,
            FileMissing | AnnotationUnlocated | AssetNotLocked | AttachmentNotLocked | RefsMissing | RefsNested | ReservedKey | LinkBroken | LinkOutside | LinkKeyMismatch | StyleNotShared | RelatedMissing => Severity::Warning,
        }
    }
}

impl From<Passed> for ProblemKind {
    fn from(why: Passed) -> Self {
        match why {
            Passed::RefsMissing => ProblemKind::RefsMissing,
            Passed::RefsNested => ProblemKind::RefsNested,
            Passed::Unreadable => ProblemKind::Unreadable,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    pub kind: ProblemKind,
    /// The item, when the problem is in one.
    pub key: Option<String>,
    /// Relative to the project root, `/`-separated: the file or folder it is about.
    pub path: String,
    pub message: String,
}

#[derive(Clone, Debug)]
pub struct CheckOptions {
    /// Hash every locked file on disk (reads every attachment: the slow part).
    pub hashes: bool,
    /// What is wrong with the style the project file names: the caller knows the styles ([`crate::cited`]).
    pub style: Option<StyleFault>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StyleFault {
    /// Nobody can use it, and why.
    Unusable(String),
    /// Only this person has it, among their own.
    NotShared,
}

fn problem(kind: ProblemKind, item: &Item, file: Option<&str>, message: String) -> Problem {
    let path = match file {
        Some(f) => format!("{}/{f}", item.rel_dir()),
        None => item.rel_dir(),
    };
    Problem { kind, key: Some(item.key.clone()), path, message }
}

fn check_item(item: &Item, hashes: bool) -> Vec<Problem> {
    use ProblemKind::*;
    let mut out = Vec::new();
    for e in &item.errors {
        out.push(problem(Unparseable, item, Some(&e.file), e.message.clone()));
    }
    if !key::is_valid(&item.key) {
        out.push(problem(InvalidKey, item, None, format!("{:?} isn't a valid citation key (ASCII letters, digits, _ - and .)", item.key)));
    } else if key::is_reserved(&item.key) {
        out.push(problem(ReservedKey, item, None, format!("{} is a name Windows reserves: the folder can't exist there", item.key)));
    }
    if let Some(e) = &item.bib
        && e.key != item.key
    {
        out.push(problem(KeyMismatch, item, Some(BIB_FILE), format!("the folder is {} but the BibTeX key is {}", item.key, e.key)));
    }
    let entries = &item.lock;
    for e in entries {
        let path = item.dir.join(&e.name);
        if !path.is_file() {
            out.push(problem(FileMissing, item, Some(&e.name), format!("{LOCK_FILE} lists {} but it isn't on disk", e.name)));
        } else if hashes
            && let Some(want) = &e.hash
        {
            match hash_file(&path) {
                Ok(got) if &got == want => {}
                Ok(got) => out.push(problem(HashMismatch, item, Some(&e.name), format!("{LOCK_FILE} says {want}, the file is {got}"))),
                Err(err) => out.push(problem(Unreadable, item, Some(&e.name), err.to_string())),
            }
        }
    }
    let locked: HashSet<&str> = entries.iter().map(|e| e.name.as_str()).collect();
    for f in &item.files {
        if !locked.contains(f.as_str()) {
            out.push(problem(AttachmentNotLocked, item, Some(f), format!("{f} isn't listed in {LOCK_FILE}")));
        }
    }
    if !item.track.is_empty() {
        let tracks = crate::metadata::tracker(&item.track);
        for a in item.assets() {
            let name = format!("{}/{a}", crate::item::ASSETS_DIR);
            if tracks(&a) && !locked.contains(name.as_str()) {
                out.push(problem(AssetNotLocked, item, Some(&name), format!("metadata.toml tracks {name} but {LOCK_FILE} doesn't list it")));
            }
        }
    }
    // Read again here: a scanned item keeps only counts.
    if item.has_annotations
        && let Ok(Some(af)) = item.read_annotations()
    {
        let mut ids = HashSet::new();
        for (n, a) in af.annotations.iter().enumerate() {
            let which = a.id().map_or_else(|| format!("annotation {}", n + 1), |id| format!("annotation {id}"));
            if let Some(why) = a.invalid() {
                out.push(problem(AnnotationInvalid, item, Some(ANNOTATION_FILE), format!("{which}: {why}")));
                continue;
            }
            if let Some(id) = a.id()
                && !ids.insert(id)
            {
                out.push(problem(AnnotationInvalid, item, Some(ANNOTATION_FILE), format!("{which}: the id is used twice")));
            }
            let file = a.file().unwrap_or_default();
            if !item.has_attachment(file) {
                out.push(problem(AnnotationUnknownFile, item, Some(ANNOTATION_FILE), format!("{which} is on {file}, which the item doesn't have")));
            }
            if a.unlocated() {
                let at = a.chapter().map_or_else(|| format!("on page {}", a.page().unwrap_or(0)), |c| format!("in chapter {c}"));
                out.push(problem(AnnotationUnlocated, item, Some(ANNOTATION_FILE), format!("{which} {at} wasn't found in its file again; place it again")));
            }
        }
    }
    out
}

fn check_link(l: &Link, project: &crate::Project) -> Option<Problem> {
    let of = |kind, message| Some(Problem { kind, key: Some(l.item.clone()), path: format!("{}/{LINK_FILE}", l.rel_dir()), message });
    if let Some(e) = &l.error {
        return of(ProblemKind::Unparseable, e.clone());
    }
    let to = l.target.as_ref().and_then(|t| t.file_name()).map_or_default(|n| n.to_string_lossy().into_owned());
    match l.state {
        State::Broken => {
            let away = if l.leads_out(project) { " (another project's, which may not be on this computer)" } else { "" };
            of(ProblemKind::LinkBroken, format!("no item is at {}{away}: put it right, or remove this folder and link {} again", l.path, l.item))
        }
        State::Here | State::Outside if to != l.item => of(ProblemKind::LinkKeyMismatch, format!("it says {} but leads to {to}", l.item)),
        State::Outside => of(ProblemKind::LinkOutside, format!("{} is another project's, at {}: this project shared on its own won't have it", l.item, l.path)),
        State::Here => None,
    }
}

/// Every problem, by path then its word.
pub fn check(lib: &Library, opts: CheckOptions) -> Vec<Problem> {
    let mut out: Vec<Problem> = par_map(&lib.items, |i| if i.outside { Vec::new() } else { check_item(i, opts.hashes) }).into_iter().flatten().collect();
    let rel = |p: &std::path::Path| crate::project::rel(&lib.project.root, p);
    out.extend(lib.links.iter().filter_map(|l| check_link(l, &lib.project)));
    out.extend(lib.left_half_way().iter().map(|p| Problem { kind: ProblemKind::LeftHalfWay, key: None, path: rel(p), message: "a move or a rename stopped half way left this, hidden: look at what is in it, and give it its name back unless the project has it elsewhere".into() }));
    for p in &lib.problems {
        out.push(Problem { kind: p.why.into(), key: None, path: rel(&p.path), message: p.message.clone() });
    }
    out.extend(lib.project.config.faults.iter().map(|f| Problem { kind: ProblemKind::InvalidProject, key: None, path: lib.project.marker.clone(), message: f.to_string() }));
    out.extend(opts.style.map(|f| {
        let name = lib.project.config.cited.style.as_deref().unwrap_or_default();
        let (kind, message) = match f {
            StyleFault::Unusable(why) => (ProblemKind::StyleUnusable, format!("its style can't be used: {why}")),
            StyleFault::NotShared => (ProblemKind::StyleNotShared, format!("the style {name} is one of your own, and nobody else who has the project has it")),
        };
        Problem { kind, key: None, path: lib.project.marker.clone(), message }
    }));
    out.extend(crate::related::missing(lib).into_iter().map(|k| Problem { kind: ProblemKind::RelatedMissing, path: lib.project.marker.clone(), message: format!("{k} is related to others there, but the project has no such item"), key: Some(k) }));
    for group in lib.duplicates() {
        let dirs: Vec<String> = group.iter().map(|i| i.rel_dir()).collect();
        for i in &group[1..] {
            out.push(Problem { kind: ProblemKind::DuplicateKey, key: Some(i.key.clone()), path: i.rel_dir(), message: format!("the key {} is held by {} folders: {}", i.key, dirs.len(), dirs.join(", ")) });
        }
    }
    out.sort_by(|a, b| a.path.cmp(&b.path).then_with(|| a.kind.code().cmp(b.kind.code())).then_with(|| a.message.cmp(&b.message)));
    out
}
