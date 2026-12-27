//! `lib relate` and `lib unrelate`: which items of the project are related to each other
//! (`related` of the project file).

use super::common::{ProjectDoc, fail, project, project_doc, read_all};
use super::{ProjectArgs, schema};
use crate::Global;
use crate::out::{Fail, line, note, print_json};
use clap::Args;
use lanti_library::related::{self, Change};
use lanti_library::{Library, Result as LibResult, Run};
use schemars::JsonSchema;
use serde::Serialize;

#[derive(Args, Debug)]
pub struct RelateArgs {
    /// The items, by their citation keys: every two of them become related.
    #[arg(required = true, num_args = 2.., value_name = "KEY", value_parser = super::item_ref::key_arg)]
    pub keys: Vec<String>,
    /// Report what would change, but change nothing.
    #[arg(long)]
    pub dry_run: bool,
}

#[derive(Args, Debug)]
pub struct UnrelateArgs {
    /// The items, by their citation keys: no two of them stay related; one alone stays related to nothing.
    #[arg(required = true, num_args = 1.., value_name = "KEY", value_parser = super::item_ref::key_arg)]
    pub keys: Vec<String>,
    /// Report what would change, but change nothing.
    #[arg(long)]
    pub dry_run: bool,
}

/// `lanti.lib-relate/1`
#[derive(Serialize, JsonSchema)]
pub struct LibRelateDoc {
    schema: String,
    project: ProjectDoc,
    dry_run: bool,
    /// Pairs of items that became related.
    related: Vec<(String, String)>,
    /// Pairs that no longer are. Those that were so already are in neither.
    unrelated: Vec<(String, String)>,
}

pub(super) fn relate(a: &RelateArgs, at: &ProjectArgs, g: &Global) -> Result<(), Fail> {
    run(&a.keys, a.dry_run, at, g, related::relate, "they are related to each other already")
}

pub(super) fn unrelate(a: &UnrelateArgs, at: &ProjectArgs, g: &Global) -> Result<(), Fail> {
    run(&a.keys, a.dry_run, at, g, related::unrelate, if a.keys.len() == 1 { "it is related to nothing" } else { "no two of them are related" })
}

fn run(keys: &[String], dry_run: bool, at: &ProjectArgs, g: &Global, f: fn(&mut Library, &[String], Run) -> LibResult<Change>, nothing: &str) -> Result<(), Fail> {
    let p = project(at)?;
    let Change { add, remove } = f(&mut read_all(&p), keys, Run::dry_if(dry_run)).map_err(fail)?;
    let doc = LibRelateDoc { schema: schema("lib-relate"), project: project_doc(&p), dry_run, related: add, unrelated: remove };
    if g.json {
        return print_json(&doc);
    }
    for (sign, pairs) in [('+', &doc.related), ('-', &doc.unrelated)] {
        for (a, b) in pairs {
            line(format!("{sign} {a}  {b}"))?;
        }
    }
    if doc.related.is_empty() && doc.unrelated.is_empty() {
        note(nothing);
    }
    Ok(())
}
