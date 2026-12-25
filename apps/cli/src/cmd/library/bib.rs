//! `lib bib`: the whole project's BibTeX.

use super::common::{ProjectDoc, fail, project, project_doc, read_all};
use super::{ProjectArgs, schema};
use crate::Global;
use crate::out::{Fail, emit, err_line, note, print_json};
use clap::Args;
use lanti_library::fsio;
use lanti_library::scan::{Exported, LeftOut};
use schemars::JsonSchema;
use serde::Serialize;
use std::path::Path;

#[derive(Args, Debug)]
pub struct BibArgs {
    /// Write it to this file (atomically) instead of stdout; `-` is stdout.
    #[arg(short, long, value_name = "PATH")]
    pub output: Option<String>,
}

/// `lanti.lib-bib/1`
#[derive(Serialize, JsonSchema)]
pub struct LibBibDoc {
    schema: String,
    project: ProjectDoc,
    entries: usize,
    /// Items left out: their ref.bib doesn't read, or they are another project's, linked here, and aren't there.
    skipped: Vec<String>,
    /// The file written, with -o.
    output: Option<String>,
    /// The BibTeX, without -o.
    #[serde(skip_serializing_if = "Option::is_none")]
    bib: Option<String>,
}

pub(super) fn bib(a: &BibArgs, at: &ProjectArgs, g: &Global) -> Result<(), Fail> {
    let p = project(at)?;
    let lib = read_all(&p);
    let Exported { text, entries, left } = lib.export_bib().map_err(fail)?;
    for (key, why) in &left {
        err_line(&match why {
            LeftOut::Unread(why) => format!("left out {key}: {why}"),
            LeftOut::Elsewhere => format!("left out {key}: it is linked from another project, and isn't there"),
        });
    }
    let to_file = a.output.as_deref().filter(|o| *o != "-");
    if let Some(o) = to_file {
        // The guard first: `-o refs/k/k.pdf` must not turn a library attachment into BibTeX.
        crate::confine::write(o)?;
        fsio::save(Path::new(o), text.as_bytes()).map_err(fail)?;
    }
    if g.json {
        return print_json(&LibBibDoc { schema: schema("lib-bib"), project: project_doc(&p), entries, skipped: left.into_iter().map(|(key, _)| key).collect(), output: to_file.map(str::to_string), bib: to_file.is_none().then_some(text) });
    }
    match to_file {
        Some(o) => {
            note(format!("wrote {entries} entries to {o}"));
            Ok(())
        }
        None => emit(text.as_bytes()),
    }
}
