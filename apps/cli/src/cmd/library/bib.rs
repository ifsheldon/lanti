//! `lib bib`: the project's bibliography, or some of it, as BibTeX or in another format.

use super::exits::Own;
use super::common::{ProjectDoc, fail, project, project_doc, read_all, warn};
use super::file::{LostDoc, TargetArg, WithoutArg, note_lost};
use super::{ProjectArgs, schema};
use crate::Global;
use crate::out::{BIN, Fail, emit, note, print_json};
use clap::Args;
use lanti_library::bibliography::{Exported, LeftOut, Which};
use lanti_library::fsio;
use lanti_library::ErrorKind;
use ref_formats::export::Target;
use schemars::JsonSchema;
use serde::Serialize;
use std::path::Path;

#[derive(Args, Debug)]
pub struct BibArgs {
    /// Only these items, by their citation keys; the whole project without any.
    #[arg(value_name = "KEY", value_parser = super::item_ref::key_arg)]
    pub keys: Vec<String>,
    /// Only what is in this collection and those under it (`transformers/vision`), by a link too.
    #[arg(long, value_name = "PATH", conflicts_with = "keys")]
    pub collection: Option<String>,
    /// The format to write; without it, what the output's extension says (.bib, .ris, .json, .xml), else BibTeX.
    #[arg(long, value_enum, value_name = "FORMAT")]
    pub to: Option<TargetArg>,
    #[command(flatten)]
    pub without: WithoutArg,
    /// Write it to this file (atomically) instead of stdout; `-` is stdout.
    #[arg(short, long, value_name = "PATH")]
    pub output: Option<String>,
    /// Write nothing when something would be lost (exit 1): a field the format has no place for.
    #[arg(long)]
    pub strict: bool,
}

/// `lanti.lib-bib/1`
#[derive(Serialize, JsonSchema)]
pub struct LibBibDoc {
    schema: String,
    project: ProjectDoc,
    /// The format written: `bibtex`, `ris`, `csl-json` or `endnote-xml`.
    format: String,
    entries: usize,
    /// The items in it, in their order there.
    keys: Vec<String>,
    /// Items left out: their ref.bib doesn't read, or they are another project's, linked here, and aren't there.
    skipped: Vec<String>,
    /// What the format has no place for.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    lost: Vec<LostDoc>,
    /// Whether it was written: not with --strict and something lost.
    written: bool,
    /// The file written, with -o.
    output: Option<String>,
    /// The BibTeX, without -o.
    #[serde(skip_serializing_if = "Option::is_none")]
    bib: Option<String>,
    /// The same in another format.
    #[serde(skip_serializing_if = "Option::is_none")]
    text: Option<String>,
}

pub(super) fn bib(a: &BibArgs, at: &ProjectArgs, g: &Global) -> Result<(), Fail> {
    let to_file = a.output.as_deref().filter(|o| *o != "-");
    let named = || Target::from_extension(&Path::new(to_file?).extension()?.to_string_lossy());
    let target = a.to.map(Target::from).or_else(named).unwrap_or(Target::Bibtex);
    let p = project(at)?;
    let lib = read_all(&p);
    let within = a.collection.as_deref().map(|c| lib.collection(c)).transpose().map_err(fail)?;
    let which = match &within {
        Some(c) => Which::In(c),
        None if a.keys.is_empty() => Which::All,
        None => Which::Keys(&a.keys),
    };
    let Exported { text, keys, left, lost } = lib.export(which, target, &a.without.fields()).map_err(|e| {
        let f = fail(e);
        if f.is(ErrorKind::InvalidKey) { f.hint(format!("`{BIN} lib rename OLD NEW` gives an item another key")) } else { f }
    })?;
    for (key, why) in &left {
        warn(match why {
            LeftOut::Unread(why) => format!("left out {key}: {why}"),
            LeftOut::Elsewhere => format!("left out {key}: it is linked from another project, and isn't there"),
        });
    }
    note_lost(&lost, &keys, keys.len());
    let written = !(a.strict && !lost.is_empty());
    if let Some(o) = to_file.filter(|_| written) {
        // The guard first: `-o refs/k/k.pdf` must not turn a library attachment into BibTeX.
        crate::confine::write(o)?;
        fsio::save(Path::new(o), text.as_bytes()).map_err(fail)?;
    }
    let entries = keys.len();
    if g.json {
        let lost = lost.into_iter().map(|l| LostDoc::of(l.record.and_then(|r| keys.get(r).cloned()), l.loss)).collect();
        let (bib, text) = if target == Target::Bibtex { (Some(text), None) } else { (None, Some(text)) };
        let here = |t: Option<String>| t.filter(|_| written && to_file.is_none());
        print_json(&LibBibDoc { schema: schema("lib-bib"), project: project_doc(&p), format: target.id().into(), entries, keys, skipped: left.into_iter().map(|(key, _)| key).collect(), lost, written, output: to_file.filter(|_| written).map(str::to_string), bib: here(bib), text: here(text) })?;
    } else if let Some(o) = to_file.filter(|_| written) {
        note(match target {
            Target::Bibtex => format!("wrote {entries} entries to {o}"),
            _ => format!("wrote {entries} entries to {o} as {}", target.name()),
        });
    } else if written {
        emit(text.as_bytes())?;
    }
    if written {
        return Ok(());
    }
    let f = Fail::of(Own::WouldLose, "nothing was written: something would be lost (--strict)");
    Err(if g.json { Fail { reported: true, ..f } } else { f })
}
