//! `lib tag`: a tag on several items at once, or renamed or removed in the whole project. One item's
//! tags are in its `metadata.toml`, to be edited there; what is here changes many of those.

use super::common::{ErrorDoc, ProjectDoc, ended, fail, project, project_doc, read_all, warn};
use super::{ProjectArgs, schema};
use crate::Global;
use crate::out::{Fail, line, print_json};
use clap::{Args, Subcommand};
use lanti_library::Item;
use lanti_library::tags::{self, Change, Changed, Tagged};
use schemars::JsonSchema;
use serde::Serialize;
use std::path::Path;

#[derive(Args, Debug)]
pub struct TagArgs {
    #[command(subcommand)]
    pub command: TagCommand,
}

#[derive(Subcommand, Debug)]
pub enum TagCommand {
    /// Give items a tag. Those that have it already stay as they are.
    Add(TagAddArgs),
    /// Take a tag off items, or off every one of the project's (--all).
    Remove(TagRemoveArgs),
    /// Give a tag another name on every one of the project's items that has it. The name of a tag that is there already makes the two one.
    Rename(TagRenameArgs),
}

#[derive(Args, Debug)]
pub struct TagAddArgs {
    #[arg(value_name = "TAG")]
    pub tag: String,
    /// The items, by their citation keys.
    #[arg(required = true, num_args = 1.., value_name = "KEY", value_parser = super::item_ref::key_arg)]
    pub keys: Vec<String>,
    /// Report what would change, but change nothing.
    #[arg(long)]
    pub dry_run: bool,
}

#[derive(Args, Debug)]
pub struct TagRemoveArgs {
    #[arg(value_name = "TAG")]
    pub tag: String,
    /// The items, by their citation keys.
    #[arg(required_unless_present = "all", num_args = 1.., value_name = "KEY", value_parser = super::item_ref::key_arg)]
    pub keys: Vec<String>,
    /// Every item of the project that has it.
    #[arg(long, conflicts_with = "keys")]
    pub all: bool,
    /// Report what would change, but change nothing.
    #[arg(long)]
    pub dry_run: bool,
}

#[derive(Args, Debug)]
pub struct TagRenameArgs {
    #[arg(value_name = "TAG")]
    pub tag: String,
    #[arg(value_name = "NAME")]
    pub name: String,
    /// Report what would change, but change nothing.
    #[arg(long)]
    pub dry_run: bool,
}

/// An item whose tags changed, or couldn't be.
#[derive(Serialize, JsonSchema)]
pub struct TaggedDoc {
    key: String,
    /// The tags it has now and hadn't, and those it had and hasn't now.
    added: Vec<String>,
    removed: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<ErrorDoc>,
}

/// `lanti.lib-tag/1`
#[derive(Serialize, JsonSchema)]
pub struct LibTagDoc {
    schema: String,
    project: ProjectDoc,
    dry_run: bool,
    /// The items changed, and those that couldn't be; one that was so already isn't here.
    items: Vec<TaggedDoc>,
    /// With a tag renamed or removed everywhere: the items that have it still, for they are another project's, linked here.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    outside: Vec<String>,
}

pub fn run(a: &TagArgs, at: &ProjectArgs, g: &Global) -> Result<(), Fail> {
    let p = project(at)?;
    let lib = read_all(&p);
    let named = |keys: &[String]| keys.iter().map(|k| lib.find(k)).collect::<lanti_library::Result<Vec<&Item>>>().map_err(fail);
    let these = |keys: &[String]| -> Result<Tagged<'_>, Fail> { Ok(Tagged { own: named(keys)?, outside: Vec::new() }) };
    let everywhere = |tag: &str| match lib.tagged(tag) {
        t if t.own.is_empty() && t.outside.is_empty() => Err(Fail::new("no_such_tag", 2, format!("no item is tagged {tag:?}"))),
        found => Ok(found),
    };
    let (change, Tagged { own: items, outside }, dry_run) = match &a.command {
        TagCommand::Add(x) => (Change::add(&x.tag).map_err(fail)?, these(&x.keys)?, x.dry_run),
        TagCommand::Remove(x) if x.all => (Change::remove(&x.tag), everywhere(&x.tag)?, x.dry_run),
        TagCommand::Remove(x) => (Change::remove(&x.tag), these(&x.keys)?, x.dry_run),
        TagCommand::Rename(x) => (Change::rename(&x.tag, &x.name).map_err(fail)?, everywhere(&x.tag)?, x.dry_run),
    };
    let planned = tags::planned(&items, &change);
    let Changed { done, failed } = if dry_run { Changed { done: planned, failed: Vec::new() } } else { tags::change(&planned) };
    let mut exit = None;
    let key = |dir: &Path| dir.file_name().map_or_default(|n| n.to_string_lossy().into_owned());
    let mut items: Vec<TaggedDoc> = done.into_iter().map(|(dir, c)| TaggedDoc { key: key(&dir), added: c.add, removed: c.remove, error: None }).collect();
    items.extend(failed.into_iter().map(|(dir, e)| TaggedDoc { key: key(&dir), added: Vec::new(), removed: Vec::new(), error: Some(ErrorDoc::of(fail(e), &mut exit)) }));
    let doc = LibTagDoc { schema: schema("lib-tag"), project: project_doc(&p), dry_run, items, outside: outside.iter().map(|i| i.key.clone()).collect() };
    if g.json {
        print_json(&doc)?;
    } else {
        for i in &doc.items {
            match &i.error {
                Some(e) => e.say(&i.key),
                None => line(format!("{}  {}", i.key, i.added.iter().map(|t| format!("+{t}")).chain(i.removed.iter().map(|t| format!("-{t}"))).collect::<Vec<_>>().join("  ")))?,
            }
        }
    }
    if !doc.outside.is_empty() {
        warn(format!("not changed, for they are another project's, linked here: {}", doc.outside.join(", ")));
    }
    ended(exit)
}
