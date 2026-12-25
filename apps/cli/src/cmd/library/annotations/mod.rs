//! The library's annotations on the command line (spec 5, 11.2): `annotate` and `annotations` on
//! an item, whose `annotation.jsonc` they read and write, never its PDF, and `lib relocate`.
//! `lanti-library-pdf` finds the text and its geometry, `lanti-library` writes the file; this
//! wires them to arguments and output.

pub mod draw;
pub mod edit;
pub mod exchange;
pub mod list;
pub mod quote;
pub mod relocate;

use super::item_ref::{self, ItemRef};
use super::schema;
use crate::out::{BIN, Fail};
use lanti_library::item::ANNOTATION_FILE;
use lanti_library::{Annotation, Json};
use quote::MatchDoc;
use schemars::JsonSchema;
use serde::Serialize;
use std::path::PathBuf;

/// `lanti.lib-annotate/1`
#[derive(Serialize, JsonSchema)]
pub struct LibAnnotateDoc {
    schema: String,
    /// `add`, `edit`, `move` or `delete`: what was done to the item's annotation file.
    action: &'static str,
    key: String,
    /// The attachment annotated (its file name in the item folder).
    file: String,
    /// The annotation file.
    annotation_file: String,
    dry_run: bool,
    /// The annotation file was written.
    written: bool,
    /// The annotation as written (as it was, for `delete`); none when a quote didn't match
    /// exactly one place.
    #[serde(skip_serializing_if = "Option::is_none")]
    annotation: Option<serde_json::Value>,
    /// Its line in the file.
    #[serde(skip_serializing_if = "Option::is_none")]
    line: Option<String>,
    /// The ids removed (`delete`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    deleted: Vec<String>,
    /// Every place a quote matched (`--quote`: one when it was added).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    matches: Vec<MatchDoc>,
}

impl LibAnnotateDoc {
    /// What `action` did to the annotations `done` of `r`.
    pub(crate) fn of(r: &ItemRef, action: &'static str, done: &[Annotation], dry_run: bool) -> Self {
        let one = if let [a] = done { Some(a) } else { None };
        LibAnnotateDoc {
            schema: schema("lib-annotate"),
            action,
            key: r.item.key.clone(),
            file: r.file.clone(),
            annotation_file: r.item.dir.join(ANNOTATION_FILE).to_string_lossy().into_owned(),
            dry_run,
            written: !dry_run,
            annotation: one.map(annotation_value),
            line: one.map(Annotation::line),
            deleted: if action == "delete" { done.iter().filter_map(|a| a.id().map(str::to_string)).collect() } else { Vec::new() },
            matches: Vec::new(),
        }
    }
}

/// An annotation file value as JSON.
pub fn json_value(v: &Json) -> serde_json::Value {
    match v {
        Json::Null => serde_json::Value::Null,
        Json::Bool(b) => (*b).into(),
        Json::Num(n) => serde_json::from_str(n).unwrap_or(serde_json::Value::Null),
        Json::Str(s) => s.clone().into(),
        Json::Arr(a) => a.iter().map(json_value).collect(),
        Json::Obj(o) => o.iter().map(|(k, v)| (k.clone(), json_value(v))).collect::<serde_json::Map<_, _>>().into(),
    }
}

pub(crate) fn annotation_value(a: &Annotation) -> serde_json::Value {
    a.fields.iter().map(|(k, v)| (k.clone(), json_value(v))).collect::<serde_json::Map<_, _>>().into()
}

/// The item and attachment `arg` names: `@KEY[/FILE]`, or a path to a library attachment.
pub(crate) fn item_named(arg: &str) -> Result<ItemRef, Fail> {
    item_ref::item_ref(arg).unwrap_or_else(|| {
        Err(Fail::usage(format!("{arg} isn't a library item's attachment: annotate --quote writes to an item's annotation.jsonc")).hint(format!("name the item as @KEY; to mark a PDF outside the library, `{BIN} annotate add FILE --page P --type highlight --quads X,Y,W,H -o OUT.pdf`")))
    })
}

/// The annotation file as a person reads it: relative to the project, or where the item is.
pub(crate) fn rel_file(r: &ItemRef) -> PathBuf {
    let dir = &r.item.dir;
    r.project.as_ref().and_then(|p| dir.strip_prefix(&p.root).ok()).unwrap_or(dir).join(ANNOTATION_FILE)
}
