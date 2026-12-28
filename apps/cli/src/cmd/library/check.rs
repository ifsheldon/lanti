//! `lib check`: every problem in the project.

use super::common::{ProjectDoc, ended, find_project, project_doc};
use super::{ProjectArgs, schema};
use crate::Global;
use crate::out::{BIN, Fail, line, print_json};
use clap::Args;
use lanti_library::check::{CheckOptions, ProblemKind, Severity};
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
    /// Errors: `unparseable`, `key_mismatch`, `invalid_key`, `duplicate_key`, `hash_mismatch`, `annotation_invalid`, `annotation_unknown_file`, `left_half_way`, `unreadable`, `invalid_project`, `style_unusable`. Warnings: `file_missing`, `annotation_unlocated`, `asset_not_locked`, `attachment_not_locked`, `refs_missing`, `refs_nested`, `reserved_key`, `link_broken`, `link_outside`, `link_key_mismatch`, `style_not_shared`, `related_missing`.
    code: String,
    /// `error` or `warning`.
    severity: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    key: Option<String>,
    /// The file or folder, relative to the project root.
    path: String,
    message: String,
    /// What puts it right, where one command does.
    #[serde(skip_serializing_if = "Option::is_none")]
    hint: Option<String>,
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

/// `style`: the one the project file names.
fn hint(p: &check::Problem, style: Option<&str>) -> Option<String> {
    let key = p.key.as_deref();
    match p.kind {
        ProblemKind::ReservedKey => Some(format!("`{BIN} lib rename {} NEW` gives it another", key?)),
        ProblemKind::RelatedMissing => Some(format!("`{BIN} lib unrelate {}` takes it out", key?)),
        ProblemKind::StyleUnusable => Some(format!("`{BIN} lib style set STYLE` names another")),
        ProblemKind::StyleNotShared => Some(format!("`{BIN} lib style set {}` puts its file in the project", style?)),
        _ => None,
    }
}

pub(super) fn check_cmd(a: &CheckArgs, at: &ProjectArgs, g: &Global) -> Result<(), Fail> {
    let p = find_project(at)?;
    let lib = scan::scan(&p);
    let problems = check::check(&lib, CheckOptions { hashes: !a.no_hash, style: super::style::fault(&p) });
    let errors = problems.iter().filter(|p| p.kind.severity() == Severity::Error).count();
    let doc = LibCheckDoc {
        schema: schema("lib-check"),
        project: project_doc(&p),
        items: lib.items.len(),
        errors,
        warnings: problems.len() - errors,
        hashes: !a.no_hash,
        problems: problems.iter().map(|p| ProblemDoc { code: p.kind.code().to_string(), severity: p.kind.severity().as_str().to_string(), key: p.key.clone(), path: p.path.clone(), message: p.message.clone(), hint: hint(p, lib.project.config.cited.style.as_deref()) }).collect(),
    };
    if g.json {
        print_json(&doc)?;
    } else {
        for pr in &doc.problems {
            let cure = pr.hint.as_ref().map_or_default(|h| format!("; {h}"));
            line(format!("{}[{}] {}: {}{cure}", pr.severity, pr.code, pr.path, pr.message))?;
        }
        line(format!("{} items, {} errors, {} warnings", doc.items, doc.errors, doc.warnings))?;
    }
    ended((errors > 0).then_some(1))
}
