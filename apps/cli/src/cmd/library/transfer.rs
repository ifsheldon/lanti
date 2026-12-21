//! `lib copy` and `lib move`: items and collections into another project, or (moving) into
//! another collection of this one (`lanti_library::transfer` does the work and says the rules).
//! The source is the project `--project`/`--global`/the current folder picks, as for every
//! command; the target is `--to-project DIR` or `--to-global`, else the source itself.

use super::{ProjectArgs, ProjectDoc, fail, project, project_doc, registry, schema};
use crate::Global;
use crate::cmd::library_ingest::{ErrorDoc, ExistingDoc};
use crate::out::{BIN, Fail, line, note, print_json};
use clap::Args;
use lanti_library::transfer::{self, Mode, Options, Status, What};
use lanti_library::{Library, Project, key};
use schemars::JsonSchema;
use serde::Serialize;
use std::path::{Path, PathBuf};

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

/// One item's outcome.
#[derive(Serialize, JsonSchema)]
pub struct TransferResultDoc {
    /// Its key in the source project.
    key: String,
    /// `copied`, `moved`, `unchanged` (it is there already), `duplicate` or `failed`.
    status: String,
    /// Its key at the target, when that one was taken there (the key rules' suffix).
    #[serde(skip_serializing_if = "Option::is_none")]
    new_key: Option<String>,
    /// Its folder, relative to the source project's root.
    from: String,
    /// Its folder at the target, relative to the target project's root.
    to: String,
    /// Items at the target that may be the same paper (title, first author, year): done anyway.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    possible_duplicates: Vec<String>,
    /// Links inside the item that weren't copied, relative to its folder.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    skipped: Vec<String>,
    /// For `duplicate`: the item the target project has.
    #[serde(skip_serializing_if = "Option::is_none")]
    existing: Option<ExistingDoc>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<ErrorDoc>,
}

/// `lanti.lib-copy/1` and `lanti.lib-move/1`
#[derive(Serialize, JsonSchema)]
pub struct LibTransferDoc {
    schema: String,
    from: ProjectDoc,
    to: ProjectDoc,
    /// The collection at the target, `/`-separated; empty for the top.
    collection: String,
    dry_run: bool,
    /// Items copied or moved, and those that weren't (a duplicate, a failure).
    done: usize,
    failed: usize,
    results: Vec<TransferResultDoc>,
    /// Collection folders made at the target, relative to its root.
    collections: Vec<String>,
    /// After a move: source collection folders removed, and those left because something stayed in them.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    removed: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    left: Vec<String>,
}

fn rel(root: &Path, p: &Path) -> String {
    p.trim_prefix(root).to_string_lossy().replace('\\', "/")
}

/// An argument as an item or a collection: with a `/` it is a collection; else the item of that
/// key (case ignored), or the top-level collection of that name; both is ambiguous.
fn classify(lib: &Library, arg: &str) -> Result<What, Fail> {
    if arg.contains('/') {
        return transfer::parse_collection(arg).map(What::Collection).map_err(fail);
    }
    let item = lib.items.iter().any(|i| key::same(&i.key, arg));
    let coll = lib.collections.iter().any(|c| c.len() == 1 && c[0] == arg);
    match (item, coll) {
        (true, true) => Err(Fail::usage(format!("{arg} is both an item and a collection")).hint(format!("`{arg}/` names the collection"))),
        (true, false) => Ok(What::Item(arg.to_string())),
        (false, true) => Ok(What::Collection(vec![arg.to_string()])),
        (false, false) => Err(fail(lanti_library::Error::new("no_such_item", format!("no item or collection {arg} in the project at {}", lib.project.root.display())))),
    }
}

pub fn copy(a: &TransferArgs, at: &ProjectArgs, g: &Global) -> Result<(), Fail> {
    run(a, at, g, Mode::Copy)
}

pub fn mv(a: &TransferArgs, at: &ProjectArgs, g: &Global) -> Result<(), Fail> {
    run(a, at, g, Mode::Move)
}

fn run(a: &TransferArgs, at: &ProjectArgs, g: &Global, mode: Mode) -> Result<(), Fail> {
    let src_p = project(at)?;
    let dst_p = if let Some(d) = &a.to_project {
        Some(Project::open(d, crate::brand::PROJECT_FILE).map_err(fail)?)
    } else if a.to_global {
        let g = registry()?.global().ok_or_else(|| Fail::new("no_global_project", 2, "no global project is set").hint(format!("`{BIN} lib init DIR --set-global` makes one")))?;
        Some(Project::open(&g, crate::brand::PROJECT_FILE).map_err(fail)?)
    } else {
        None
    };
    let src = super::read_all(&src_p);
    let what = a.what.iter().map(|w| classify(&src, w)).collect::<Result<Vec<_>, _>>()?;
    let collection = transfer::parse_collection(a.collection.as_deref().unwrap_or_default()).map_err(fail)?;
    let mut dst = dst_p.as_ref().map(super::read_to_add);
    let report = transfer::transfer(&src, dst.as_mut(), &what, mode, &Options { collection: collection.clone(), dry_run: a.dry_run }).map_err(fail)?;
    let to_p = if report.same_project { &src_p } else { dst_p.as_ref().unwrap_or(&src_p) };
    let remember = crate::library_state::Remember::default();
    let mut first_exit = None;
    let mut results = Vec::new();
    for r in &report.items {
        let mut d = TransferResultDoc {
            key: r.key.clone(),
            status: String::new(),
            new_key: (r.new_key != r.key).then(|| r.new_key.clone()),
            from: rel(&src_p.root, &r.from),
            to: rel(&to_p.root, &r.to),
            possible_duplicates: r.possible_duplicates.clone(),
            skipped: r.skipped.clone(),
            existing: None,
            error: None,
        };
        d.status = match &r.status {
            Status::Done => {
                if !a.dry_run && !report.same_project {
                    remember.carried(&src_p.root, &r.key, &to_p.root, &r.new_key, mode == Mode::Move);
                }
                if mode == Mode::Copy { "copied" } else { "moved" }.into()
            }
            Status::Unchanged => "unchanged".into(),
            Status::Duplicate { rule, key, dir } => {
                first_exit.get_or_insert(1);
                d.error = Some(ErrorDoc::new("duplicate", format!("the project at {} has it already: {key} ({})", to_p.root.display(), rule.describe()), None));
                d.existing = Some(ExistingDoc::new(key.clone(), rel(&to_p.root, dir), Some(rule.code().into())));
                "duplicate".into()
            }
            Status::Failed(e) => {
                let f = fail(e.clone());
                first_exit.get_or_insert(f.exit);
                d.error = Some(ErrorDoc::new(f.code, f.message.clone(), f.hint));
                "failed".into()
            }
        };
        results.push(d);
    }
    let done = report.done();
    let doc = LibTransferDoc {
        schema: schema(if mode == Mode::Copy { "lib-copy" } else { "lib-move" }),
        from: project_doc(&src_p),
        to: project_doc(to_p),
        collection: collection.join("/"),
        dry_run: a.dry_run,
        done,
        failed: results.iter().filter(|r| matches!(r.status.as_str(), "duplicate" | "failed")).count(),
        results,
        collections: report.collections.iter().map(|c| rel(&to_p.root, c)).collect(),
        removed: report.removed.iter().map(|c| rel(&src_p.root, c)).collect(),
        left: report.left.iter().map(|c| rel(&src_p.root, c)).collect(),
    };
    if g.json {
        print_json(&doc)?;
    } else {
        print_doc(&doc, mode)?;
    }
    match first_exit {
        Some(exit) => Err(Fail { reported: true, ..Fail::new(if mode == Mode::Copy { "copy_failed" } else { "move_failed" }, exit, "") }),
        None => Ok(()),
    }
}

fn print_doc(doc: &LibTransferDoc, mode: Mode) -> Result<(), Fail> {
    let verb = match (mode, doc.dry_run) {
        (Mode::Copy, false) => "copied",
        (Mode::Copy, true) => "would copy",
        (Mode::Move, false) => "moved",
        (Mode::Move, true) => "would move",
    };
    for r in &doc.results {
        match r.status.as_str() {
            "copied" | "moved" => {
                let renamed = r.new_key.as_deref().map_or_default(|k| format!(" as {k} (its key is taken there)"));
                line(format!("{verb} {}{renamed}  {} -> {}", r.key, r.from, r.to))?;
                if !r.possible_duplicates.is_empty() {
                    line(format!("  possibly the same paper as {} there (same title, first author and year)", r.possible_duplicates.join(", ")))?;
                }
                if !r.skipped.is_empty() {
                    line(format!("  not copied (links): {}", r.skipped.join(", ")))?;
                }
            }
            "unchanged" => line(format!("{} is there already  {}", r.key, r.from))?,
            _ => {
                if let Some(e) = &r.error {
                    note(format!("error[{}]: {}: {}", e.code, r.key, e.message));
                }
            }
        }
    }
    for c in &doc.left {
        note(format!("{c} stays: something in it wasn't moved"));
    }
    Ok(())
}
