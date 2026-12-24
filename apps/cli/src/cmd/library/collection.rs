//! `lib collection`: a collection as a whole. Making one is making a folder, and `lib move` puts
//! one into another; what is here changes files elsewhere too (the links into it and out of it).

use super::common::{BadLinkDoc, bad_links, fail, no_such_collection, note_bad_links, project, project_doc, read_all};
use super::{ProjectArgs, ProjectDoc, schema};
use crate::Global;
use crate::out::{BIN, Fail, line, print_json};
use clap::{Args, Subcommand};
use lanti_library::{collection, transfer};
use schemars::JsonSchema;
use serde::Serialize;

#[derive(Args, Debug)]
pub struct CollectionArgs {
    #[command(subcommand)]
    pub command: CollectionCommand,
}

#[derive(Subcommand, Debug)]
pub enum CollectionCommand {
    /// Give a collection another name, with everything in it. Links to items in it, and those in it, follow. To put it into another collection, use `lib move`.
    Rename(CollectionRenameArgs),
}

#[derive(Args, Debug)]
pub struct CollectionRenameArgs {
    /// The collection, by path (`transformers/vision`).
    #[arg(value_name = "PATH")]
    pub path: String,
    /// Its new name: the last part of the path alone (`images`).
    #[arg(value_name = "NAME")]
    pub name: String,
    /// Check and report everything, but change nothing.
    #[arg(long)]
    pub dry_run: bool,
}

/// `lanti.lib-collection-rename/1`
#[derive(Serialize, JsonSchema)]
pub struct LibCollectionRenameDoc {
    schema: String,
    project: ProjectDoc,
    /// Its path before and after, `/`-separated.
    from: String,
    to: String,
    dry_run: bool,
    /// Links that couldn't be made right after it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    bad_links: Vec<BadLinkDoc>,
}

pub fn run(a: &CollectionArgs, at: &ProjectArgs, g: &Global) -> Result<(), Fail> {
    match &a.command {
        CollectionCommand::Rename(x) => rename(x, at, g),
    }
}

fn rename(a: &CollectionRenameArgs, at: &ProjectArgs, g: &Global) -> Result<(), Fail> {
    let p = project(at)?;
    let parts = transfer::parse_collection(&a.path).map_err(fail)?;
    let Some((_, above)) = parts.split_last() else {
        return Err(Fail::usage(format!("`{}` is the whole project: name a collection in it", a.path)));
    };
    let lib = read_all(&p);
    if !lib.collections.contains(&parts) {
        return Err(no_such_collection(&p, &parts));
    }
    if a.name.contains('/') {
        return Err(Fail::usage(format!("{:?} is a path: give the new name alone", a.name)).hint(format!("`{BIN} lib move {}/ --collection PATH` puts it into another collection", parts.join("/"))));
    }
    collection::check_rename(&p, &parts, &a.name).map_err(|why| fail(why.error(&a.name)))?;
    let bad = if a.dry_run { Vec::new() } else { collection::rename(&p, &lib.links, &parts, &a.name).map_err(fail)?.1 };
    let to = above.iter().map(String::as_str).chain([a.name.as_str()]).collect::<Vec<_>>().join("/");
    let doc = LibCollectionRenameDoc { schema: schema("lib-collection-rename"), project: project_doc(&p), from: parts.join("/"), to, dry_run: a.dry_run, bad_links: bad_links(&p.root, &bad) };
    if g.json {
        print_json(&doc)?;
    } else {
        line(format!("{} {} -> {}", if a.dry_run { "would rename" } else { "renamed" }, doc.from, doc.to))?;
    }
    note_bad_links(&doc.bad_links);
    Ok(())
}
