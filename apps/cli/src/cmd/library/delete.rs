//! `lib delete`: items and collections to the system's trash, where they can be taken back from
//! (`lanti_library::delete` says the rules; the app's Delete is the same without its Undo).

use super::common::{BadLinkDoc, bad_links, note_bad_links, rel};
use super::transfer::classify;
use super::{ProjectArgs, ProjectDoc, fail, project, project_doc, schema};
use crate::Global;
use crate::cmd::library_ingest::ErrorDoc;
use crate::out::{Fail, line, note, print_json};
use clap::Args;
use lanti_library::delete::{self, Deleted, Plan};
use lanti_library::Error;
use lanti_library::transfer::{self, What};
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
    /// The collection it went with, when it was named by that.
    #[serde(skip_serializing_if = "Option::is_none")]
    collection: Option<String>,
    /// `deleted` (to the trash), `kept` (in another collection too: it stays, there) or `failed`.
    status: String,
    /// Where an item that was kept is now.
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
            What::Item(k) => {
                let i = transfer::find_item(&lib, &k).map_err(fail)?;
                if !dirs.contains(&i.dir) {
                    dirs.push(i.dir.clone());
                }
            }
            What::Collection(c) => collections.push(c),
        }
    }
    // One inside another that is named goes with it.
    let inside = |c: &[String]| collections.iter().any(|o| o.len() < c.len() && c.starts_with(o));
    let mut named: Vec<Vec<String>> = collections.iter().filter(|c| !inside(c)).cloned().collect();
    named.sort();
    named.dedup();
    let mut plans: Vec<(Option<String>, Plan)> = Vec::new();
    if !dirs.is_empty() {
        plans.push((None, delete::items(&lib, &dirs).map_err(fail)?));
    }
    for c in &named {
        plans.push((Some(c.join("/")), delete::collection(&lib, c).map_err(fail)?));
    }

    let mut out = Report { root: &p.root, results: Vec::new(), first_exit: None };
    let mut bad = Vec::new();
    let remember = crate::library_state::Remember::default();
    for (collection, plan) in &plans {
        if a.dry_run {
            out.planned(collection.as_deref(), plan);
            continue;
        }
        match plan.apply(&lanti_trash::Trash) {
            Ok(did) => {
                for (_, key, _) in did.items.iter().filter(|(_, _, went)| went.is_ok()) {
                    remember.forget(&p.root, key);
                }
                bad.extend(bad_links(&p.root, &did.unlinked));
                out.done(collection.as_deref(), did);
            }
            Err(e) => out.refused(collection.as_deref(), plan, &e),
        }
    }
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
    root: &'a Path,
    results: Vec<DeleteResultDoc>,
    first_exit: Option<u8>,
}

impl Report<'_> {
    fn add(&mut self, collection: Option<&str>, key: Option<&str>, dir: &Path, status: &str, to: Option<&Path>) {
        self.results.push(DeleteResultDoc { key: key.map(Into::into), path: rel(self.root, dir), collection: collection.map(Into::into), status: status.into(), to: to.map(|t| rel(self.root, t)), error: None });
    }

    fn went(&mut self, collection: Option<&str>, key: Option<&str>, dir: &Path, went: Result<(), Error>) {
        match went {
            Ok(()) => self.add(collection, key, dir, "deleted", None),
            Err(e) => {
                self.add(collection, key, dir, "failed", None);
                let f = fail(e);
                self.first_exit.get_or_insert(f.exit);
                if let Some(r) = self.results.last_mut() {
                    r.error = Some(ErrorDoc::new(f.code, f.message.clone(), f.hint));
                }
            }
        }
    }

    /// What a dry run would do.
    fn planned(&mut self, collection: Option<&str>, plan: &Plan) {
        for f in &plan.folders {
            self.add(collection, None, f, "deleted", None);
        }
        for (dir, key) in &plan.items {
            self.add(collection, Some(key), dir, "deleted", None);
        }
        for (dir, key) in &plan.staying {
            self.add(collection, Some(key), dir, "kept", None);
        }
    }

    fn done(&mut self, collection: Option<&str>, did: Deleted) {
        for (dir, went) in did.folders {
            self.went(collection, None, &dir, went);
        }
        for (dir, key, went) in did.items {
            self.went(collection, Some(&key), &dir, went);
        }
        for (from, to) in did.rescued {
            let key = to.file_name().map_or_default(|n| n.to_string_lossy().into_owned());
            self.add(collection, Some(&key), &from, "kept", Some(&to));
        }
    }

    fn refused(&mut self, collection: Option<&str>, plan: &Plan, e: &Error) {
        for f in &plan.folders {
            self.went(collection, None, f, Err(e.clone()));
        }
        for (dir, key) in &plan.items {
            self.went(collection, Some(key), dir, Err(e.clone()));
        }
    }
}

fn print_doc(doc: &LibDeleteDoc) -> Result<(), Fail> {
    let (deleted, kept) = if doc.dry_run { ("would delete", "would keep") } else { ("deleted", "kept") };
    for r in &doc.results {
        let name = r.key.as_deref().unwrap_or("collection");
        match (&r.error, r.status.as_str()) {
            (Some(e), _) => note(format!("error[{}]: {name}: {}", e.code, e.message)),
            (None, "kept") => {
                let now = r.to.as_deref().map_or_default(|t| format!(" -> {t}"));
                line(format!("{kept} {name}, in another collection too  {}{now}", r.path))?;
            }
            _ => line(format!("{deleted} {name}  {}", r.path))?,
        }
    }
    Ok(())
}
