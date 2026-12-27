//! `check`: every problem in a project, each with a stable plain-word code, so people and agents
//! who edit the files directly can see they broke nothing.
//!
//! Errors (the project's files contradict each other or don't read):
//! `unparseable`, `key_mismatch`, `invalid_key`, `duplicate_key`, `hash_mismatch`,
//! `annotation_invalid`, `annotation_unknown_file`; `unreadable`: a folder or an item's file can't be
//! read; `left_half_way`: a hidden folder or file that a move or rename stopped half way left, which
//! may be all there is of an item or a collection; `invalid_project`: something in the project file
//! isn't used, or it isn't TOML somewhere.
//! Warnings (the state is legitimate but wants a look):
//! - `file_missing`: `lock.toml` lists a file that isn't on disk. Attachments may be left out of
//!   version control and fetched later by their URL and hash (spec 4.6), so a clone without its
//!   PDFs is a sound project;
//! - `annotation_unlocated`: waits for a person to place it again (spec 5);
//! - `asset_not_locked`: `metadata.toml` tracks an asset `lock.toml` doesn't list yet;
//! - `attachment_not_locked`: a file beside `ref.bib` that `lock.toml` doesn't list;
//! - `refs_missing`: a reference directory isn't there;
//! - `refs_nested`: a reference directory is inside another, so it adds nothing;
//! - `reserved_key`: the key is a name Windows reserves (`aux`, `con`, `com1`...): the folder
//!   reads here but can't exist on Windows;
//! - `link_broken`: a link leads to no item: it moved or was renamed by hand, or its project isn't
//!   on this computer. Nothing is lost, and nothing looks for the item;
//! - `link_outside`: a link leads into another project: this one shared on its own won't have the
//!   item;
//! - `link_key_mismatch`: a link gives one key and leads to an item with another;
//! - `related_missing`: the project file relates an item the project hasn't got.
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    pub code: &'static str,
    pub severity: Severity,
    /// The item, when the problem is in one.
    pub key: Option<String>,
    /// Relative to the project root, `/`-separated: the file or folder it is about.
    pub path: String,
    pub message: String,
}

#[derive(Clone, Copy, Debug)]
pub struct CheckOptions {
    /// Hash every locked file on disk (reads every attachment: the slow part).
    pub hashes: bool,
}

fn problem(code: &'static str, severity: Severity, item: &Item, file: Option<&str>, message: String) -> Problem {
    let path = match file {
        Some(f) => format!("{}/{f}", item.rel_dir()),
        None => item.rel_dir(),
    };
    Problem { code, severity, key: Some(item.key.clone()), path, message }
}

fn check_item(item: &Item, opts: CheckOptions) -> Vec<Problem> {
    use Severity::*;
    let mut out = Vec::new();
    for e in &item.errors {
        out.push(problem("unparseable", Error, item, Some(&e.file), e.message.clone()));
    }
    if !key::is_valid(&item.key) {
        out.push(problem("invalid_key", Error, item, None, format!("{:?} isn't a valid citation key (ASCII letters, digits, _ - and .)", item.key)));
    } else if key::is_reserved(&item.key) {
        out.push(problem("reserved_key", Warning, item, None, format!("{} is a name Windows reserves: the folder can't exist there; `lib rename` gives it another", item.key)));
    }
    if let Some(e) = &item.bib
        && e.key != item.key
    {
        out.push(problem("key_mismatch", Error, item, Some(BIB_FILE), format!("the folder is {} but the BibTeX key is {}", item.key, e.key)));
    }
    let entries = &item.lock;
    for e in entries {
        let path = item.dir.join(&e.name);
        if !path.is_file() {
            out.push(problem("file_missing", Warning, item, Some(&e.name), format!("{LOCK_FILE} lists {} but it isn't on disk", e.name)));
        } else if opts.hashes
            && let Some(want) = &e.hash
        {
            match hash_file(&path) {
                Ok(got) if &got == want => {}
                Ok(got) => out.push(problem("hash_mismatch", Error, item, Some(&e.name), format!("{LOCK_FILE} says {want}, the file is {got}"))),
                Err(err) => out.push(problem("unreadable", Error, item, Some(&e.name), err.to_string())),
            }
        }
    }
    let locked: HashSet<&str> = entries.iter().map(|e| e.name.as_str()).collect();
    for f in &item.files {
        if !locked.contains(f.as_str()) {
            out.push(problem("attachment_not_locked", Warning, item, Some(f), format!("{f} isn't listed in {LOCK_FILE}")));
        }
    }
    if !item.track.is_empty() {
        let tracks = crate::metadata::tracker(&item.track);
        for a in item.assets() {
            let name = format!("{}/{a}", crate::item::ASSETS_DIR);
            if tracks(&a) && !locked.contains(name.as_str()) {
                out.push(problem("asset_not_locked", Warning, item, Some(&name), format!("metadata.toml tracks {name} but {LOCK_FILE} doesn't list it")));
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
                out.push(problem("annotation_invalid", Error, item, Some(ANNOTATION_FILE), format!("{which}: {why}")));
                continue;
            }
            if let Some(id) = a.id()
                && !ids.insert(id)
            {
                out.push(problem("annotation_invalid", Error, item, Some(ANNOTATION_FILE), format!("{which}: the id is used twice")));
            }
            let file = a.file().unwrap_or_default();
            if !item.has_attachment(file) {
                out.push(problem("annotation_unknown_file", Error, item, Some(ANNOTATION_FILE), format!("{which} is on {file}, which the item doesn't have")));
            }
            if a.unlocated() {
                out.push(problem("annotation_unlocated", Warning, item, Some(ANNOTATION_FILE), format!("{which} on page {} wasn't found in its file again; place it again", a.page().unwrap_or(0))));
            }
        }
    }
    out
}

fn check_link(l: &Link, project: &crate::Project) -> Option<Problem> {
    let of = |code, severity, message| Some(Problem { code, severity, key: Some(l.item.clone()), path: format!("{}/{LINK_FILE}", l.rel_dir()), message });
    if let Some(e) = &l.error {
        return of("unparseable", Severity::Error, e.clone());
    }
    let to = l.target.as_ref().and_then(|t| t.file_name()).map_or_default(|n| n.to_string_lossy().into_owned());
    match l.state {
        State::Broken => {
            let away = if l.leads_out(project) { " (another project's, which may not be on this computer)" } else { "" };
            of("link_broken", Severity::Warning, format!("no item is at {}{away}: put it right, or remove this folder and link {} again", l.path, l.item))
        }
        State::Here | State::Outside if to != l.item => of("link_key_mismatch", Severity::Warning, format!("it says {} but leads to {to}", l.item)),
        State::Outside => of("link_outside", Severity::Warning, format!("{} is another project's, at {}: this project shared on its own won't have it", l.item, l.path)),
        State::Here => None,
    }
}

/// Every problem, by path then code.
pub fn check(lib: &Library, opts: CheckOptions) -> Vec<Problem> {
    let mut out: Vec<Problem> = par_map(&lib.items, |i| if i.outside { Vec::new() } else { check_item(i, opts) }).into_iter().flatten().collect();
    let rel = |p: &std::path::Path| crate::project::rel(&lib.project.root, p);
    out.extend(lib.links.iter().filter_map(|l| check_link(l, &lib.project)));
    out.extend(lib.left_half_way().iter().map(|p| Problem { code: "left_half_way", severity: Severity::Error, key: None, path: rel(p), message: "a move or a rename stopped half way left this, hidden: look at what is in it, and give it its name back unless the project has it elsewhere".into() }));
    for p in &lib.problems {
        out.push(Problem { code: p.why.code(), severity: if p.why == Passed::Unreadable { Severity::Error } else { Severity::Warning }, key: None, path: rel(&p.path), message: p.message.clone() });
    }
    out.extend(lib.project.config.faults.iter().map(|f| Problem { code: "invalid_project", severity: Severity::Error, key: None, path: lib.project.marker.clone(), message: f.to_string() }));
    out.extend(crate::related::missing(lib).into_iter().map(|k| Problem { code: "related_missing", severity: Severity::Warning, path: lib.project.marker.clone(), message: format!("{k} is related to others there, but the project has no such item: `lib unrelate {k}` takes it out"), key: Some(k) }));
    for group in lib.duplicates() {
        let dirs: Vec<String> = group.iter().map(|i| i.rel_dir()).collect();
        for i in &group[1..] {
            out.push(Problem { code: "duplicate_key", severity: Severity::Error, key: Some(i.key.clone()), path: i.rel_dir(), message: format!("the key {} is held by {} folders: {}", i.key, dirs.len(), dirs.join(", ")) });
        }
    }
    out.sort_by(|a, b| a.path.cmp(&b.path).then(a.code.cmp(b.code)).then_with(|| a.message.cmp(&b.message)));
    out
}
