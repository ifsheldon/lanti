//! `lib check`: every problem in the project.

use super::common::{ProjectDoc, project, project_doc};
use super::{ProjectArgs, schema};
use crate::Global;
use crate::out::{Fail, line, print_json};
use clap::Args;
use lanti_library::check::{CheckOptions, Severity};
use lanti_library::{check, scan};
use schemars::JsonSchema;
use serde::Serialize;

#[derive(Args, Debug)]
pub struct CheckArgs {
    /// Don't read attachments to compare their hashes with lock.toml (fast).
    #[arg(long)]
    pub no_hash: bool,
}

#[derive(Serialize, JsonSchema)]
pub struct ProblemDoc {
    /// Errors: `unparseable`, `key_mismatch`, `invalid_key`, `duplicate_key`, `hash_mismatch`, `annotation_invalid`, `annotation_unknown_file`, `left_half_way`, `unreadable`. Warnings: `file_missing`, `annotation_unlocated`, `asset_not_locked`, `attachment_not_locked`, `refs_missing`, `refs_nested`, `reserved_key`, `link_broken`, `link_outside`, `link_key_mismatch`.
    code: String,
    /// `error` or `warning`.
    severity: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    key: Option<String>,
    /// The file or folder, relative to the project root.
    path: String,
    message: String,
}

/// `lanti.lib-check/1`
#[derive(Serialize, JsonSchema)]
pub struct LibCheckDoc {
    schema: String,
    project: ProjectDoc,
    items: usize,
    errors: usize,
    warnings: usize,
    /// Whether attachments were hashed (not with --no-hash).
    hashes: bool,
    /// By path, then code.
    problems: Vec<ProblemDoc>,
}

pub(super) fn check_cmd(a: &CheckArgs, at: &ProjectArgs, g: &Global) -> Result<(), Fail> {
    let p = project(at)?;
    let lib = scan::scan(&p);
    let problems = check::check(&lib, CheckOptions { hashes: !a.no_hash });
    let errors = problems.iter().filter(|p| p.severity == Severity::Error).count();
    let doc = LibCheckDoc {
        schema: schema("lib-check"),
        project: project_doc(&p),
        items: lib.items.len(),
        errors,
        warnings: problems.len() - errors,
        hashes: !a.no_hash,
        problems: problems.iter().map(|p| ProblemDoc { code: p.code.to_string(), severity: p.severity.as_str().to_string(), key: p.key.clone(), path: p.path.clone(), message: p.message.clone() }).collect(),
    };
    if g.json {
        print_json(&doc)?;
    } else {
        for pr in &doc.problems {
            line(format!("{}[{}] {}: {}", pr.severity, pr.code, pr.path, pr.message))?;
        }
        line(format!("{} items, {} errors, {} warnings", doc.items, doc.errors, doc.warnings))?;
    }
    if errors > 0 {
        // Reported above; only the exit status is left.
        return Err(Fail { reported: true, ..Fail::new("problems_found", 1, "") });
    }
    Ok(())
}
