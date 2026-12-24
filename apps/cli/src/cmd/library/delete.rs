//! `lib delete`: items and collections to the system's trash, where they can be taken back from
//! (`lanti_library::delete` says the rules; the app's Delete is the same without its Undo).

use super::common::{BadLinkDoc, bad_links, note_bad_links, rel};
use super::transfer::classify;
use super::{ProjectArgs, ProjectDoc, fail, project, project_doc, schema};
use crate::Global;
use crate::cmd::library_ingest::ErrorDoc;
use crate::out::{Fail, err_line, line, print_json};
use clap::Args;
use lanti_library::delete::{self, Deleted};
use lanti_library::transfer::{self, What};
use lanti_library::{Error, Project};
use schemars::JsonSchema;
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Args, Debug)]
pub struct DeleteArgs {
    /// Items by citation key, collections by path (`transformers/vision`); a trailing `/` says a collection when an item has the same name.
    #[arg(required = true, num_args = 1.., value_name = "KEY|COLLECTION")]
    pub what: Vec<String>,
    /// Check and report everything, but change nothing.
    #[arg(long)]
    pub dry_run: bool,
}

/// An item, a collection's folder or a link that went, or didn't.
#[derive(Serialize, JsonSchema)]
pub struct DeleteResultDoc {
    /// An item's key; none for a collection's folder.
    #[serde(skip_serializing_if = "Option::is_none")]
    key: Option<String>,
    /// The folder, relative to the project root.
    path: String,
    /// The collection named that it is in or is a folder of.
    #[serde(skip_serializing_if = "Option::is_none")]
    collection: Option<String>,
    /// `deleted` (to the trash), `kept` (in another collection too, and moved there) or `failed`.
    status: String,
    /// Where an item that was kept went.
    #[serde(skip_serializing_if = "Option::is_none")]
    to: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<ErrorDoc>,
}

/// `lanti.lib-delete/1`
#[derive(Serialize, JsonSchema)]
pub struct LibDeleteDoc {
    schema: String,
    project: ProjectDoc,
    dry_run: bool,
    results: Vec<DeleteResultDoc>,
    /// Links that lead nowhere now.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    bad_links: Vec<BadLinkDoc>,
}

pub fn run(a: &DeleteArgs, at: &ProjectArgs, g: &Global) -> Result<(), Fail> {
    let p = project(at)?;
    let lib = super::read_all(&p);
    // Everything named is found before anything goes: a slip in the last name deletes nothing.
    let (mut dirs, mut collections) = (Vec::<PathBuf>::new(), Vec::<Vec<String>>::new());
    for w in &a.what {
        match classify(&lib, w)? {
            What::Item(k) => dirs.push(transfer::find_item(&lib, &k).map_err(fail)?.dir.clone()),
            What::Collection(c) => collections.push(c),
        }
    }
    let plan = delete::plan(&lib, &dirs, &collections).map_err(fail)?;
    let did = if a.dry_run { plan.done() } else { plan.apply(&lanti_trash::Trash).map_err(fail)? };
    if !a.dry_run {
        let remember = crate::library_state::Remember::default();
        for (_, key, _) in did.items.iter().filter(|(_, _, went)| went.is_ok()) {
            remember.forget(&p.root, key);
        }
    }
    let bad = bad_links(&p.root, &did.unlinked);
    let mut out = Report { p: &p, collections, results: Vec::new(), first_exit: None };
    out.take(did);
    let doc = LibDeleteDoc { schema: schema("lib-delete"), project: project_doc(&p), dry_run: a.dry_run, results: out.results, bad_links: bad };
    if g.json {
        print_json(&doc)?;
    } else {
        print_doc(&doc)?;
    }
    note_bad_links(&doc.bad_links);
    out.first_exit.map_or(Ok(()), |exit| Err(Fail { reported: true, ..Fail::new("delete_failed", exit, "") }))
}

struct Report<'a> {
    p: &'a Project,
    /// Those named.
    collections: Vec<Vec<String>>,
    results: Vec<DeleteResultDoc>,
    first_exit: Option<u8>,
}

impl Report<'_> {
    fn add(&mut self, key: Option<String>, dir: &Path, status: &str, to: Option<&Path>, error: Option<ErrorDoc>) {
        let root = &self.p.root;
        let refs = self.p.refs_dirs();
        // The outermost, whose folder takes the others along.
        let collection = self.collections.iter().filter(|c| refs.iter().any(|(_, r)| dir.starts_with(r.join(c.join("/"))))).min_by_key(|c| c.len()).map(|c| c.join("/"));
        self.results.push(DeleteResultDoc { key, path: rel(root, dir), collection, status: status.into(), to: to.map(|t| rel(root, t)), error });
    }

    fn went(&mut self, key: Option<String>, dir: &Path, went: Result<(), Error>) {
        match went {
            Ok(()) => self.add(key, dir, "deleted", None, None),
            Err(e) => {
                let f = fail(e);
                self.first_exit.get_or_insert(f.exit);
                self.add(key, dir, "failed", None, Some(ErrorDoc::new(f.code, f.message.clone(), f.hint)));
            }
        }
    }

    /// What was done, or would be: by folder, a collection's before what is in it.
    fn take(&mut self, did: Deleted) {
        for (dir, went) in did.folders {
            self.went(None, &dir, went);
        }
        for (dir, key, went) in did.items {
            self.went(Some(key), &dir, went);
        }
        for (from, to) in did.rescued {
            let key = to.file_name().map(|n| n.to_string_lossy().into_owned());
            self.add(key, &from, "kept", Some(&to), None);
        }
        self.results.sort_by(|a, b| a.path.cmp(&b.path));
    }
}

fn print_doc(doc: &LibDeleteDoc) -> Result<(), Fail> {
    let (deleted, kept) = if doc.dry_run { ("would delete", "would keep") } else { ("deleted", "kept") };
    for r in &doc.results {
        let name = r.key.as_deref().unwrap_or("collection");
        match (&r.error, r.status.as_str()) {
            (Some(e), _) => err_line(&format!("error[{}]: {name}  {}: {}", e.code, r.path, e.message)),
            (None, "kept") => {
                let now = r.to.as_deref().map_or_default(|t| format!(" -> {t}"));
                line(format!("{kept} {name}, in another collection too  {}{now}", r.path))?;
            }
            _ => line(format!("{deleted} {name}  {}", r.path))?,
        }
    }
    Ok(())
}
