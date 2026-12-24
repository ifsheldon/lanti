//! `lib copy`, `lib move`, `lib link` and `lib unlink`: items and collections into another
//! collection of this project or into another project, and out of a collection
//! (`lanti_library::transfer` and `link` do the work and say the rules).
//! The source is the project `--project`/`--global`/the current folder picks, as for every
//! command; the target is `--to-project DIR` or `--to-global`, else the source itself.

use super::store::tell_once;
use super::common::{BadLinkDoc, bad_links, global_project, note_bad_links, rel};
use super::{ProjectArgs, ProjectDoc, fail, project, project_doc, schema};
use crate::Global;
use crate::cmd::library_ingest::{ErrorDoc, ExistingDoc};
use crate::out::{Fail, err_line, line, note, print_json};
use clap::Args;
use lanti_library::link::{self, Taken};
use lanti_library::transfer::{self, Mode, Options, Status, What};
use lanti_library::{Library, Project, key};
use schemars::JsonSchema;
use serde::Serialize;
use std::path::PathBuf;

#[derive(Args, Debug)]
pub struct TransferArgs {
    /// Items by citation key, collections by path (`transformers/vision`); a trailing `/` says a collection when an item has the same name.
    #[arg(required = true, num_args = 1.., value_name = "KEY|COLLECTION")]
    pub what: Vec<String>,
    /// Into the project whose root is DIR; without it (or --to-global), into this project.
    #[arg(long, value_name = "DIR", conflicts_with = "to_global")]
    pub to_project: Option<PathBuf>,
    /// Into the global project (the registry's).
    #[arg(long)]
    pub to_global: bool,
    /// Into this collection at the target (`transformers/vision`), made if it isn't there; the top by default.
    #[arg(long, value_name = "PATH")]
    pub collection: Option<String>,
    /// Check and report everything, but change nothing.
    #[arg(long)]
    pub dry_run: bool,
}

#[derive(Args, Debug)]
pub struct MoveArgs {
    #[command(flatten)]
    pub to: TransferArgs,
    /// Take the items out of this collection (it and those below): one that is there by a link has the link moved, and stays where it is itself.
    #[arg(long, value_name = "PATH")]
    pub from: Option<String>,
}

#[derive(Args, Debug)]
pub struct LinkArgs {
    /// Items by citation key.
    #[arg(required = true, num_args = 1.., value_name = "KEY", value_parser = super::item_ref::key_arg)]
    pub keys: Vec<String>,
    /// The collection they show in too (`transformers/vision`), made if it isn't there.
    #[arg(long, value_name = "PATH", required_unless_present_any = ["to_project", "to_global"])]
    pub collection: Option<String>,
    /// Into the project whose root is DIR. That project shared on its own won't have the items.
    #[arg(long, value_name = "DIR", conflicts_with = "to_global")]
    pub to_project: Option<PathBuf>,
    /// Into the global project (the registry's).
    #[arg(long)]
    pub to_global: bool,
    /// Check and report everything, but change nothing.
    #[arg(long)]
    pub dry_run: bool,
}

#[derive(Args, Debug)]
pub struct UnlinkArgs {
    /// Items by citation key.
    #[arg(required = true, num_args = 1.., value_name = "KEY", value_parser = super::item_ref::key_arg)]
    pub keys: Vec<String>,
    /// The collection to take them out of.
    #[arg(long, value_name = "PATH")]
    pub collection: String,
    /// Check and report everything, but change nothing.
    #[arg(long)]
    pub dry_run: bool,
}

/// What became of an item. `Unchanged`: it is there already.
#[derive(Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TransferStatus {
    Copied,
    Moved,
    Linked,
    Unchanged,
    Duplicate,
    Failed,
}

/// One item's outcome.
#[derive(Serialize, JsonSchema)]
pub struct TransferResultDoc {
    /// Its key in the source project.
    key: String,
    status: TransferStatus,
    /// Its key at the target, when that one was taken there (the key rules' suffix).
    #[serde(skip_serializing_if = "Option::is_none")]
    new_key: Option<String>,
    /// What moved is a link to the item, which stays where it is: `from` and `to` are the link's.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    link: bool,
    /// The link leads into another project.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    outside: bool,
    /// Its folder, relative to the source project's root.
    from: String,
    /// Its folder at the target, relative to the target project's root.
    to: String,
    /// Items at the target that may be the same paper (title, first author, year): done anyway.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    possible_duplicates: Vec<String>,
    /// Symbolic links inside the item that weren't copied, relative to its folder.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    skipped: Vec<String>,
    /// For `duplicate`: the item the target project has.
    #[serde(skip_serializing_if = "Option::is_none")]
    existing: Option<ExistingDoc>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<ErrorDoc>,
}

/// A collection named, one for each reference directory it is in.
#[derive(Serialize, JsonSchema)]
pub struct TransferCollectionDoc {
    status: TransferStatus,
    /// Its folder, relative to the source project's root.
    from: String,
    /// Its folder at the target, relative to the target project's root.
    to: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<ErrorDoc>,
}

/// `lanti.lib-copy/1`, `lanti.lib-move/1` and `lanti.lib-link/1`
#[derive(Serialize, JsonSchema)]
pub struct LibTransferDoc {
    schema: String,
    from: ProjectDoc,
    to: ProjectDoc,
    /// The collection at the target, `/`-separated; empty for the top.
    collection: String,
    dry_run: bool,
    /// Items copied, moved or linked, and those that weren't (a duplicate, a failure).
    done: usize,
    failed: usize,
    results: Vec<TransferResultDoc>,
    /// The collections named; one something stayed in is in `left` alone.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    named: Vec<TransferCollectionDoc>,
    /// Collection folders made at the target, relative to its root.
    collections: Vec<String>,
    /// After a move: source collection folders removed, and those left because something stayed in them.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    removed: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    left: Vec<String>,
    /// Links in the source project that lead into the other one now, where their item went.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    now_outside: Vec<String>,
    /// Links that couldn't be copied, moved or made right after a move.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    bad_links: Vec<BadLinkDoc>,
    /// Files of the collections themselves (beside the items) that couldn't be copied or moved.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    bad_files: Vec<BadLinkDoc>,
}

/// An argument as an item or a collection: with a `/` it is a collection; else the item of that
/// key (case ignored; `@KEY` too), or the top-level collection of that name; both is ambiguous.
pub(super) fn classify(lib: &Library, arg: &str) -> Result<What, Fail> {
    if arg.contains('/') {
        let parts = lib.collection(arg).map_err(fail)?;
        if parts.is_empty() {
            return Err(Fail::usage(format!("`{arg}` is the whole project: name the collections and items in it")));
        }
        return Ok(What::Collection(parts));
    }
    let k = arg.trim_prefix('@');
    let item = lib.items.iter().any(|i| key::same(&i.key, k));
    // What can't be a collection's path isn't one.
    let coll = lib.collection(arg).ok().filter(|c| lib.collections.contains(c));
    match (item, coll) {
        (true, Some(_)) => Err(Fail::usage(format!("{arg} is both an item and a collection")).hint(format!("`{arg}/` names the collection"))),
        (true, None) => Ok(What::Item(k.to_string())),
        (false, Some(c)) => Ok(What::Collection(c)),
        (false, None) => Err(fail(lanti_library::Error::new("no_such_item", format!("no item or collection {arg} in the project at {}", lib.project.root.display())))),
    }
}

pub fn copy(a: &TransferArgs, at: &ProjectArgs, g: &Global) -> Result<(), Fail> {
    run(a, None, at, g, Mode::Copy)?;
    tell_once(a.dry_run, "copy", "a copy is a second item, separate from the original: what you change in one doesn't change in the other. To have one item in two collections, use `lib link`.");
    Ok(())
}

pub fn mv(a: &MoveArgs, at: &ProjectArgs, g: &Global) -> Result<(), Fail> {
    run(&a.to, a.from.as_deref(), at, g, Mode::Move)
}

pub fn link(a: &LinkArgs, at: &ProjectArgs, g: &Global) -> Result<(), Fail> {
    let to = TransferArgs { what: a.keys.clone(), to_project: a.to_project.clone(), to_global: a.to_global, collection: a.collection.clone(), dry_run: a.dry_run };
    run(&to, None, at, g, Mode::Link)?;
    tell_once(a.dry_run, "link", "a link shows the same item in another collection: change it in one place and it changes in all. `lib unlink` takes it out of a collection and keeps the item. For a separate copy, use `lib copy`.");
    Ok(())
}

fn done_status(mode: Mode) -> TransferStatus {
    match mode {
        Mode::Copy => TransferStatus::Copied,
        Mode::Move => TransferStatus::Moved,
        Mode::Link => TransferStatus::Linked,
    }
}

fn run(a: &TransferArgs, from: Option<&str>, at: &ProjectArgs, g: &Global, mode: Mode) -> Result<(), Fail> {
    let src_p = project(at)?;
    let dst_p = if let Some(d) = &a.to_project {
        Some(Project::open(d, crate::brand::PROJECT_FILE).map_err(fail)?)
    } else if a.to_global {
        Some(global_project()?)
    } else {
        None
    };
    let mut src = super::read_all(&src_p);
    let what = a.what.iter().map(|w| if mode == Mode::Link { Ok(What::Item(w.clone())) } else { classify(&src, w) }).collect::<Result<Vec<_>, _>>()?;
    let from = from.map(|c| src.collection(c)).transpose().map_err(fail)?;
    let collection = transfer::parse_collection(a.collection.as_deref().unwrap_or_default()).map_err(fail)?;
    let mut dst = dst_p.as_ref().map(super::read_to_add);
    let report = transfer::transfer(&mut src, dst.as_mut(), &what, mode, &Options { collection, from, dry_run: a.dry_run }).map_err(fail)?;
    let to_p = if report.same_project { &src_p } else { dst_p.as_ref().unwrap_or(&src_p) };
    let remember = crate::library_state::Remember::default();
    let mut first_exit = None;
    let mut results = Vec::new();
    for r in &report.items {
        let mut d = TransferResultDoc {
            key: r.key.clone(),
            status: TransferStatus::Unchanged,
            new_key: (r.new_key != r.key).then(|| r.new_key.clone()),
            link: r.link,
            outside: r.outside,
            from: rel(&src_p.root, &r.from),
            to: rel(&to_p.root, &r.to),
            possible_duplicates: r.possible_duplicates.clone(),
            skipped: r.skipped.clone(),
            existing: None,
            error: None,
        };
        d.status = match &r.status {
            Status::Done => {
                let mode = if r.copied { Mode::Copy } else { mode };
                if !a.dry_run && !r.link && mode != Mode::Link && (mode == Mode::Copy || !report.same_project) {
                    remember.carried(&src_p.root, &r.key, &to_p.root, &r.new_key, mode == Mode::Move);
                }
                done_status(mode)
            }
            Status::Unchanged => TransferStatus::Unchanged,
            Status::Duplicate { rule, key, dir } => {
                first_exit.get_or_insert(1);
                d.error = Some(ErrorDoc::new("duplicate", format!("the project at {} has it already: {key} ({})", to_p.root.display(), rule.describe()), None));
                d.existing = Some(ExistingDoc::new(key.clone(), rel(&to_p.root, dir), Some(rule.code().into())));
                TransferStatus::Duplicate
            }
            Status::Failed(e) => {
                let f = fail(e.clone());
                first_exit.get_or_insert(f.exit);
                d.error = Some(ErrorDoc::new(f.code, f.message.clone(), f.hint));
                TransferStatus::Failed
            }
        };
        results.push(d);
    }
    let mut named = Vec::new();
    for (from, to, status) in &report.named {
        let (status, error) = match status {
            Status::Done => (done_status(mode), None),
            Status::Failed(e) => {
                let f = fail(e.clone());
                first_exit.get_or_insert(f.exit);
                (TransferStatus::Failed, Some(ErrorDoc::new(f.code, f.message.clone(), f.hint)))
            }
            Status::Unchanged | Status::Duplicate { .. } => (TransferStatus::Unchanged, None),
        };
        named.push(TransferCollectionDoc { status, from: rel(&src_p.root, from), to: rel(&to_p.root, to), error });
    }
    let done = report.done();
    let doc = LibTransferDoc {
        schema: schema(match mode {
            Mode::Copy => "lib-copy",
            Mode::Move => "lib-move",
            Mode::Link => "lib-link",
        }),
        from: project_doc(&src_p),
        to: project_doc(to_p),
        collection: report.into.join("/"),
        dry_run: a.dry_run,
        done,
        failed: results.iter().filter(|r| matches!(r.status, TransferStatus::Duplicate | TransferStatus::Failed)).count(),
        results,
        named,
        collections: report.collections.iter().map(|c| rel(&to_p.root, c)).collect(),
        removed: report.removed.iter().map(|c| rel(&src_p.root, c)).collect(),
        left: report.left.iter().map(|c| rel(&src_p.root, c)).collect(),
        now_outside: report.now_outside.iter().map(|c| rel(&src_p.root, c)).collect(),
        bad_links: bad_links(&src_p.root, &report.bad_links),
        bad_files: bad_links(&src_p.root, &report.bad_files),
    };
    if let Some((_, e)) = report.bad_files.first() {
        first_exit.get_or_insert_with(|| fail(e.clone()).exit);
    }
    if g.json {
        print_json(&doc)?;
    } else {
        print_doc(&doc)?;
    }
    if doc.results.iter().any(|r| r.outside && r.status == TransferStatus::Linked) {
        note(format!("warning: the project at {} links into another one now: shared on its own, it won't have those items", to_p.root.display()));
    }
    if !doc.now_outside.is_empty() {
        note(format!("warning: links here lead into {} now: {}", to_p.root.display(), doc.now_outside.join(", ")));
    }
    note_bad_links(&doc.bad_links);
    match first_exit {
        Some(exit) => Err(Fail { reported: true, ..Fail::new(
            match mode {
                Mode::Copy => "copy_failed",
                Mode::Move => "move_failed",
                Mode::Link => "link_failed",
            },
            exit,
            "",
        ) }),
        None => Ok(()),
    }
}

fn print_doc(doc: &LibTransferDoc) -> Result<(), Fail> {
    let verb = |s: TransferStatus| match (s, doc.dry_run) {
        (TransferStatus::Copied, false) => "copied",
        (TransferStatus::Copied, true) => "would copy",
        (TransferStatus::Moved, false) => "moved",
        (TransferStatus::Moved, true) => "would move",
        (TransferStatus::Linked, false) => "linked",
        (TransferStatus::Linked, true) => "would link",
        (TransferStatus::Unchanged | TransferStatus::Duplicate | TransferStatus::Failed, _) => "",
    };
    for c in &doc.named {
        match (&c.error, c.status) {
            (Some(e), _) => err_line(&format!("error[{}]: collection  {}: {}", e.code, c.from, e.message)),
            (None, TransferStatus::Unchanged) => line(format!("collection is there already  {}", c.to))?,
            _ => line(format!("{} collection  {} -> {}", verb(c.status), c.from, c.to))?,
        }
    }
    for r in &doc.results {
        match r.status {
            TransferStatus::Copied | TransferStatus::Moved | TransferStatus::Linked => {
                let why = if doc.from.root == doc.to.root { "" } else { " (its key is taken there)" };
                let renamed = r.new_key.as_deref().map_or_default(|k| format!(" as {k}{why}"));
                let what = if r.link { "the link to " } else { "" };
                line(format!("{} {what}{}{renamed}  {} -> {}", verb(r.status), r.key, r.from, r.to))?;
                if !r.possible_duplicates.is_empty() {
                    line(format!("  possibly the same paper as {} there (same title, first author and year)", r.possible_duplicates.join(", ")))?;
                }
                if !r.skipped.is_empty() {
                    line(format!("  not copied (links): {}", r.skipped.join(", ")))?;
                }
            }
            TransferStatus::Unchanged => line(format!("{} is there already  {}", r.key, r.to))?,
            TransferStatus::Duplicate | TransferStatus::Failed => {
                if let Some(e) = &r.error {
                    err_line(&format!("error[{}]: {}: {}", e.code, r.key, e.message));
                }
            }
        }
    }
    for f in &doc.bad_files {
        err_line(&format!("error: the file {} didn't go along: {}", f.path, f.message));
    }
    for c in &doc.left {
        note(format!("{c} stays: something in it wasn't moved"));
    }
    Ok(())
}

/// One item taken out of a collection.
#[derive(Serialize, JsonSchema)]
pub struct UnlinkResultDoc {
    key: String,
    /// `unlinked` (the item is elsewhere, and stays there), `moved` (the item itself was in the
    /// collection: it is now where one of its links was, or at the top) or `failed`.
    status: String,
    /// The folder removed, or the item's before it moved.
    #[serde(skip_serializing_if = "Option::is_none")]
    from: Option<String>,
    /// Where the item moved.
    #[serde(skip_serializing_if = "Option::is_none")]
    to: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<ErrorDoc>,
}

/// `lanti.lib-unlink/1`
#[derive(Serialize, JsonSchema)]
pub struct LibUnlinkDoc {
    schema: String,
    project: ProjectDoc,
    collection: String,
    dry_run: bool,
    results: Vec<UnlinkResultDoc>,
    /// Links that couldn't be made right after a move.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    bad_links: Vec<BadLinkDoc>,
}

pub fn unlink(a: &UnlinkArgs, at: &ProjectArgs, g: &Global) -> Result<(), Fail> {
    let p = project(at)?;
    let mut lib = super::read_all(&p);
    let parts = lib.collection(&a.collection).map_err(fail)?;
    let out = link::take_out(&mut lib, &a.keys, &parts, a.dry_run).map_err(fail)?;
    let mut doc = LibUnlinkDoc { schema: schema("lib-unlink"), project: project_doc(&p), collection: parts.join("/"), dry_run: a.dry_run, results: Vec::new(), bad_links: bad_links(&p.root, &out.unlinked) };
    let mut first_exit = None;
    for (key, r) in out.results {
        let (status, from, to, error) = match r {
            Ok((_, Taken::Link(dir))) => ("unlinked", Some(rel(&p.root, &dir)), None, None),
            Ok((_, Taken::ToLink { from, to, .. } | Taken::ToTop { from, to })) => ("moved", Some(rel(&p.root, &from)), Some(rel(&p.root, &to)), None),
            Err(e) => {
                let f = fail(e);
                first_exit.get_or_insert(f.exit);
                ("failed", None, None, Some(ErrorDoc::new(f.code, f.message.clone(), f.hint)))
            }
        };
        doc.results.push(UnlinkResultDoc { key, status: status.into(), from, to, error });
    }
    if g.json {
        print_json(&doc)?;
    } else {
        let would = if a.dry_run { "would be " } else { "" };
        for r in &doc.results {
            match (&r.error, &r.from, &r.to) {
                (Some(e), _, _) => err_line(&format!("error[{}]: {}: {}", e.code, r.key, e.message)),
                (None, Some(from), Some(to)) => line(format!("{} {would}moved out of {}  {from} -> {to}", r.key, doc.collection))?,
                _ => line(format!("{} {would}taken out of {}", r.key, doc.collection))?,
            }
        }
    }
    note_bad_links(&doc.bad_links);
    first_exit.map_or(Ok(()), |exit| Err(Fail { reported: true, ..Fail::new("unlink_failed", exit, "") }))
}
