//! `lib rename`: an item's citation key.

use super::common::{BadLinkDoc, ProjectDoc, bad_links, ended, fail, project, project_doc, read_all, rel, warn_of_links};
use super::{ProjectArgs, schema};
use crate::Global;
use crate::out::{Fail, line, print_json};
use clap::Args;
use lanti_library::rename;
use schemars::JsonSchema;
use serde::Serialize;

#[derive(Args, Debug)]
pub struct RenameArgs {
    /// The current key.
    #[arg(value_parser = super::item_ref::key_arg)]
    pub old: String,
    /// The new key.
    #[arg(value_parser = super::item_ref::key_arg)]
    pub new: String,
    /// Check and report every change, but make none.
    #[arg(long)]
    pub dry_run: bool,
}

#[derive(Serialize, JsonSchema)]
pub struct MoveDoc {
    from: String,
    to: String,
}

/// `lanti.lib-rename/1`
#[derive(Serialize, JsonSchema)]
pub struct LibRenameDoc {
    schema: String,
    project: ProjectDoc,
    old: String,
    new: String,
    /// The folder before and after, relative to the project root.
    from: String,
    to: String,
    /// Files in the folder renamed.
    moves: Vec<MoveDoc>,
    /// Files in the folder rewritten (ref.bib always).
    writes: Vec<String>,
    dry_run: bool,
    /// Links to the item that couldn't be made right after it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    bad_links: Vec<BadLinkDoc>,
}

pub(super) fn rename_cmd(a: &RenameArgs, at: &ProjectArgs, g: &Global) -> Result<(), Fail> {
    let p = project(at)?;
    let lib = read_all(&p);
    let mut plan = rename::plan(&lib, &a.old, &a.new).map_err(fail)?;
    let mut bad = Vec::new();
    if !a.dry_run {
        bad = bad_links(&p.root, &plan.apply().map_err(fail)?);
        // What the app's state store keeps of the item follows its key (spec 8).
        crate::library_state::Remember::default().renamed(&p.root, &plan.old, &plan.new);
    }
    let doc = LibRenameDoc {
        schema: schema("lib-rename"),
        project: project_doc(&p),
        old: plan.old.clone(),
        new: plan.new.clone(),
        from: rel(&p.root, &plan.from),
        to: rel(&p.root, &plan.to),
        moves: plan.moves.iter().map(|(f, t)| MoveDoc { from: f.clone(), to: t.clone() }).collect(),
        writes: plan.writes.iter().map(|(f, _)| f.clone()).collect(),
        dry_run: a.dry_run,
        bad_links: bad,
    };
    if g.json {
        print_json(&doc)?;
    } else {
        line(format!("{} {} -> {}", if a.dry_run { "would rename" } else { "renamed" }, doc.old, doc.new))?;
        for m in &doc.moves {
            line(format!("  {} -> {}", m.from, m.to))?;
        }
        for w in &doc.writes {
            line(format!("  {w} rewritten"))?;
        }
    }
    let mut exit = None;
    warn_of_links(&doc.bad_links, a.dry_run, &mut exit);
    ended(exit, "bad_links")
}
