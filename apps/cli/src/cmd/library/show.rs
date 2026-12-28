//! `lib show`: everything about one item.

use super::common::{PersonDoc, ProjectDoc, linked_in, outside, path_str, people, project, project_doc};
use super::{ProjectArgs, schema};
use crate::Global;
use crate::out::{Fail, line, print_json};
use clap::Args;
use lanti_library::{Entry, Person, bibtex_item, contents};
use lanti_library::item::{ANNOTATION_FILE, ASSETS_DIR, BIB_FILE, LOCK_FILE, METADATA_FILE};
use schemars::JsonSchema;
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Args, Debug)]
pub struct ShowArgs {
    /// The item's citation key.
    #[arg(value_parser = super::item_ref::key_arg)]
    pub key: String,
}

#[derive(Serialize, JsonSchema)]
pub struct AttachmentDoc {
    name: String,
    /// The main attachment, what `@KEY` names: `<key>.pdf`, else the item's first PDF by name.
    primary: bool,
    on_disk: bool,
    /// Listed in lock.toml.
    locked: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    hash: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    url: Option<String>,
    path: String,
}

#[derive(Serialize, JsonSchema)]
pub struct AssetDoc {
    /// Inside assets/, `/`-separated.
    name: String,
    /// A Markdown note's: its first line with words.
    #[serde(skip_serializing_if = "Option::is_none")]
    title: Option<String>,
    /// metadata.toml's `track` matches it.
    tracked: bool,
    /// Listed in lock.toml.
    locked: bool,
}

#[derive(Serialize, JsonSchema)]
pub struct AnnotationCount {
    count: usize,
    unlocated: usize,
}

/// The item's files (absolute paths; none when the file isn't there).
#[derive(Serialize, JsonSchema)]
pub struct FilesDoc {
    dir: String,
    bib: String,
    metadata: Option<String>,
    lock: Option<String>,
    annotations: Option<String>,
    assets: Option<String>,
}

#[derive(Serialize, JsonSchema)]
pub struct FileErrorDoc {
    file: String,
    message: String,
}

/// `lanti.lib-show/1`
#[derive(Serialize, JsonSchema)]
pub struct LibShowDoc {
    schema: String,
    project: ProjectDoc,
    key: String,
    /// The folder, relative to the project root.
    path: String,
    refs: String,
    collection: String,
    /// The other collections it is in, by links.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    linked_in: Vec<String>,
    /// Another project's item, here by a link: its own folder.
    #[serde(skip_serializing_if = "Option::is_none")]
    outside: Option<String>,
    #[serde(rename = "type")]
    kind: Option<String>,
    /// What it is by Zotero's item types, which tell apart what BibTeX calls `misc`: `preprint`, `webpage`...
    item_type: Option<&'static str>,
    title: Option<String>,
    authors: Vec<PersonDoc>,
    editors: Vec<PersonDoc>,
    year: Option<String>,
    venue: Option<String>,
    /// Its page on the web: the entry's `url`, else its DOI's or arXiv's.
    #[serde(skip_serializing_if = "Option::is_none")]
    web_page: Option<String>,
    /// Every BibTeX field as plain text (LaTeX resolved), by name.
    fields: BTreeMap<String, String>,
    tags: Vec<String>,
    /// The items it is related to, by key (`related` of the project file).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    related: Vec<String>,
    /// metadata.toml's tracked asset patterns.
    track: Vec<String>,
    added: Option<String>,
    /// Ingest left it to be completed (metadata.toml's `incomplete`).
    incomplete: bool,
    attachments: Vec<AttachmentDoc>,
    assets: Vec<AssetDoc>,
    annotations: AnnotationCount,
    files: FilesDoc,
    /// Files that don't read.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    unreadable: Vec<FileErrorDoc>,
}

pub(super) fn show(a: &ShowArgs, at: &ProjectArgs, g: &Global) -> Result<(), Fail> {
    let p = project(at)?;
    let i = &super::item_ref::load(&p, &a.key)?;
    let e = i.bib.as_ref();
    let exists = |name: &str| {
        let path = i.dir.join(name);
        path.exists().then(|| path_str(&path))
    };
    let locked: Vec<&str> = i.lock.iter().map(|e| e.name.as_str()).collect();
    let tracks = lanti_library::metadata::tracker(&i.track);
    let doc = LibShowDoc {
        schema: schema("lib-show"),
        project: project_doc(&p),
        key: i.key.clone(),
        path: i.rel_dir(),
        refs: i.refs.clone(),
        collection: i.collection.to_string(),
        linked_in: linked_in(i),
        outside: outside(i),
        kind: e.map(|e| e.kind.clone()),
        item_type: e.map(bibtex_item::type_of),
        title: e.and_then(Entry::title),
        authors: e.map_or_default(|e| people(&e.authors())),
        editors: e.map_or_default(|e| people(&e.editors())),
        year: e.and_then(Entry::year),
        venue: e.and_then(Entry::venue),
        web_page: e.and_then(lanti_library::ids::web_page),
        fields: e.map_or_default(|e| e.fields.iter().map(|f| (f.name.clone(), f.clean())).collect()),
        tags: i.tags.clone(),
        related: if i.outside { Vec::new() } else { p.config.related.of(&i.key) },
        track: i.track.clone(),
        added: i.added.clone(),
        incomplete: i.incomplete,
        attachments: i.attachments().into_iter().map(|a| AttachmentDoc { path: path_str(&i.dir.join(&a.name)), name: a.name, primary: a.primary, on_disk: a.on_disk, locked: a.locked, hash: a.hash, url: a.url }).collect(),
        assets: i
            .assets()
            .into_iter()
            .map(|n| AssetDoc {
                title: contents::is_note(&n).then(|| contents::title(&i.dir.join(ASSETS_DIR).join(&n))).flatten(),
                tracked: tracks(&n),
                locked: locked.contains(&format!("{ASSETS_DIR}/{n}").as_str()),
                name: n,
            })
            .collect(),
        annotations: AnnotationCount { count: i.annotation_count, unlocated: i.unlocated_count },
        files: FilesDoc { dir: path_str(&i.dir), bib: path_str(&i.dir.join(BIB_FILE)), metadata: exists(METADATA_FILE), lock: exists(LOCK_FILE), annotations: exists(ANNOTATION_FILE), assets: exists(ASSETS_DIR) },
        unreadable: i.errors.iter().map(|e| FileErrorDoc { file: e.file.clone(), message: e.message.clone() }).collect(),
    };
    if g.json {
        return print_json(&doc);
    }
    let names = |ps: Vec<Person>| ps.iter().map(Person::family_first).collect::<Vec<_>>().join("; ");
    let mut out = vec![format!("{}  ({})", doc.key, doc.path)];
    let mut field = |k: &str, v: Option<String>| {
        if let Some(v) = v.filter(|v| !v.is_empty()) {
            out.push(format!("{k:<12}{v}"));
        }
    };
    // Zotero's name too, where BibTeX's leaves it open.
    let more = |kind: &str| doc.item_type.filter(|t| bibtex_item::zotero_type(kind) != Some(t)).map_or_default(|t| format!(" ({t})"));
    field("type", doc.kind.as_ref().map(|k| format!("{k}{}", more(k))));
    field("title", doc.title.clone());
    field("authors", e.map(|e| names(e.authors())));
    field("editors", e.map(|e| names(e.editors())));
    field("year", doc.year.clone());
    field("venue", doc.venue.clone());
    field("web page", doc.web_page.clone());
    field("collection", Some(doc.collection.clone()));
    field("linked in", Some(doc.linked_in.join(", ")));
    field("outside", doc.outside.clone());
    field("tags", Some(doc.tags.join(", ")));
    field("related", Some(doc.related.join(", ")));
    field("added", doc.added.clone());
    field("incomplete", doc.incomplete.then(|| "yes: ingest couldn't fetch its bibliographic data".to_string()));
    for a in &doc.attachments {
        field("attachment", Some(format!("{}{}{}", a.name, if a.on_disk { "" } else { " (not on disk)" }, if a.locked { "" } else { " (not in lock.toml)" })));
    }
    for s in &doc.assets {
        field("asset", Some(format!("{}{}{}", s.name, s.title.as_ref().map_or_default(|t| format!(": {t}")), if s.tracked { " (tracked)" } else { "" })));
    }
    field("annotations", Some(format!("{}{}", doc.annotations.count, if doc.annotations.unlocated > 0 { format!(" ({} unlocated)", doc.annotations.unlocated) } else { String::new() })));
    for u in &doc.unreadable {
        field("unreadable", Some(format!("{}: {}", u.file, u.message)));
    }
    for l in out {
        line(l)?;
    }
    Ok(())
}
