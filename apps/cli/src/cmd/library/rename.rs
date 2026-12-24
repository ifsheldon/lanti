//! `lib rename`: an item's citation key.

use super::common::{fail, path_str, project, read_all};
use super::{ProjectArgs, schema};
use crate::Global;
use crate::out::{Fail, line, note, print_json};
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
    old: String,
    new: String,
    /// The folder before and after.
    from: String,
    to: String,
    /// Files in the folder renamed.
    moves: Vec<MoveDoc>,
    /// Files in the folder rewritten (ref.bib always).
    writes: Vec<String>,
    dry_run: bool,
}

pub(super) fn rename_cmd(a: &RenameArgs, at: &ProjectArgs, g: &Global) -> Result<(), Fail> {
    let p = project(at)?;
    let lib = read_all(&p);
    let plan = rename::plan(&lib, &a.old, &a.new).map_err(fail)?;
    if !a.dry_run {
        for (dir, e) in plan.apply().map_err(fail)? {
            note(format!("warning: the link {} isn't right: {}", dir.display(), e.message));
        }
        // What the app's state store keeps of the item follows its key (spec 8).
        crate::library_state::Remember::default().renamed(&p.root, &plan.old, &plan.new);
    }
    let doc = LibRenameDoc {
        schema: schema("lib-rename"),
        old: plan.old.clone(),
        new: plan.new.clone(),
        from: path_str(&plan.from),
        to: path_str(&plan.to),
        moves: plan.moves.iter().map(|(f, t)| MoveDoc { from: f.clone(), to: t.clone() }).collect(),
        writes: plan.writes.iter().map(|(f, _)| f.clone()).collect(),
        dry_run: a.dry_run,
    };
    if g.json {
        return print_json(&doc);
    }
    line(format!("{} {} -> {}", if a.dry_run { "would rename" } else { "renamed" }, doc.old, doc.new))?;
    for m in &doc.moves {
        line(format!("  {} -> {}", m.from, m.to))?;
    }
    for w in &doc.writes {
        line(format!("  {w} rewritten"))?;
    }
    Ok(())
}
