//! `lib merge`: items that are one work made into one (`lanti_library::combine` says the rules; the
//! app's window for it lets a person choose field by field, here the usual choice is made).

use super::common::{BadLinkDoc, ErrorDoc, bad_links, ended, fail, project, project_doc, read_all, rel, warn, warn_of_links};
use super::{ProjectArgs, ProjectDoc, schema};
use crate::Global;
use crate::out::{Fail, line, print_json};
use clap::Args;
use lanti_library::combine::{self, Original};
use lanti_library::{Collection, key};
use schemars::JsonSchema;
use serde::Serialize;
use std::path::PathBuf;

#[derive(Args, Debug)]
pub struct MergeArgs {
    /// The items, by their citation keys: two to five, of this project's own.
    #[arg(required = true, num_args = 2.., value_name = "KEY", value_parser = super::item_ref::key_arg)]
    pub keys: Vec<String>,
    /// Which of the keys the one item keeps; the others go into its `ids`, by which Biber still finds it. Without this, the key of the item whose data is the most complete.
    #[arg(long, value_name = "KEY", value_parser = super::item_ref::key_arg)]
    pub key: Option<String>,
    /// Report what would come of it, but change nothing.
    #[arg(long)]
    pub dry_run: bool,
}

/// One of the items merged.
#[derive(Serialize, JsonSchema)]
pub struct MergedDoc {
    key: String,
    /// Its folder, relative to the project root.
    path: String,
    /// `merged` (its folder is in the system's trash) or `failed`: it couldn't go there and is still in the project, beside the one.
    status: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<ErrorDoc>,
}

/// What an item said of a field that the one doesn't say.
#[derive(Serialize, JsonSchema)]
pub struct LeftOutDoc {
    field: String,
    key: String,
    value: String,
}

/// A file of one of the items, and what it is called in the one's folder.
#[derive(Serialize, JsonSchema)]
pub struct MergedFileDoc {
    key: String,
    from: String,
    /// The same for two items' copies of one file.
    to: String,
}

/// `lanti.lib-merge/1`
#[derive(Serialize, JsonSchema)]
pub struct LibMergeDoc {
    schema: String,
    project: ProjectDoc,
    dry_run: bool,
    /// The one's citation key, and its folder relative to the project root.
    key: String,
    path: String,
    /// The collections it is in: its own, then those it has a link in.
    collections: Vec<String>,
    /// Its `ref.bib`.
    bibtex: String,
    items: Vec<MergedDoc>,
    /// What the items say of it that isn't in there, as another says it otherwise. Look through these: change `ref.bib` where the other is right.
    left_out: Vec<LeftOutDoc>,
    files: Vec<MergedFileDoc>,
    /// Links and what else isn't a file: they stay in the originals, in the trash.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    not_copied: Vec<String>,
    /// Links that aren't right now.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    bad_links: Vec<BadLinkDoc>,
}

pub fn run(a: &MergeArgs, at: &ProjectArgs, g: &Global) -> Result<(), Fail> {
    let p = project(at)?;
    let lib = read_all(&p);
    let dirs = a.keys.iter().map(|k| lib.find(k).map(|i| i.dir.clone())).collect::<lanti_library::Result<Vec<PathBuf>>>().map_err(fail)?;
    let sources = combine::read(&p, &dirs).map_err(fail)?;
    let mut choice = combine::suggest(&sources);
    if let Some(k) = &a.key {
        choice.key = sources.iter().position(|s| key::same(s.key(), k)).ok_or_else(|| Fail::usage(format!("{k} isn't one of the items to merge")))?;
    }
    let plan = combine::plan(&p, &sources, &choice).map_err(fail)?;
    let left_out = combine::left_out(&sources, &choice).into_iter().map(|l| LeftOutDoc { field: l.field, key: l.key.to_string(), value: l.value }).collect();
    let files = plan.files.iter().filter_map(|f| Some(MergedFileDoc { key: sources.get(f.of)?.key().to_string(), from: f.from.clone(), to: f.to.clone() })).collect();
    let mut first_exit = None;
    let originals: Vec<_> = sources.iter().map(|s| Original { key: s.key().to_string(), dir: s.item.dir.clone(), went: Ok(()) }).collect();
    let (originals, bad) = if a.dry_run {
        (originals, Vec::new())
    } else {
        let merged = plan.apply(&lanti_library_pdf::Engine).map_err(fail)?;
        let bad = bad_links(&p.root, &merged.unlinked);
        let done = merged.finish(&lanti_trash::Trash).map_err(fail)?;
        let kept = super::store::Remember::default();
        kept.keep(&done.kept);
        kept.read_as_far(&p.root, &plan);
        (done.originals, bad)
    };
    let one = |Original { key, dir, went }| {
        let error = went.err().map(|e| ErrorDoc::of(fail(e), &mut first_exit));
        MergedDoc { key, path: rel(&p.root, &dir), status: if error.is_some() { "failed" } else { "merged" }, error }
    };
    let doc = LibMergeDoc {
        schema: schema("lib-merge"),
        project: project_doc(&p),
        dry_run: a.dry_run,
        path: rel(&p.root, &plan.dir),
        collections: plan.collections.iter().map(Collection::to_string).collect(),
        bibtex: plan.entry.to_canonical(),
        items: originals.into_iter().map(one).collect(),
        left_out,
        files,
        not_copied: plan.skipped.iter().map(|s| rel(&p.root, s)).collect(),
        bad_links: bad,
        key: plan.key,
    };
    if g.json {
        print_json(&doc)?;
    } else {
        print_doc(&doc)?;
    }
    warn_of_links(&doc.bad_links, a.dry_run, &mut first_exit);
    ended(first_exit)
}

fn print_doc(doc: &LibMergeDoc) -> Result<(), Fail> {
    for i in &doc.items {
        if let Some(e) = &i.error {
            e.say(&format!("{} is still there", i.key));
        }
    }
    let keys: Vec<&str> = doc.items.iter().map(|i| i.key.as_str()).collect();
    line(format!("{} {} -> {}  {}", if doc.dry_run { "would merge" } else { "merged" }, keys.join(", "), doc.key, doc.path))?;
    for l in &doc.left_out {
        line(format!("  {} isn't {}, which {} has", l.field, l.value, l.key))?;
    }
    for f in &doc.not_copied {
        warn(format!("{f} isn't a file: it stays in the original, in the trash"));
    }
    Ok(())
}
