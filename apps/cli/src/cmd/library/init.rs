//! `lib init`: a new project.

use super::common::{fail, path_str, registry_path, warn};
use super::{ProjectArgs, schema};
use crate::out::{Fail, line, print_json};
use crate::{Global, brand};
use clap::Args;
use lanti_library::project::{InitOptions, plan_init};
use lanti_library::registry::{Adoption, AsGlobal, Damaged};
use schemars::JsonSchema;
use serde::Serialize;
use std::path::PathBuf;

#[derive(Args, Debug)]
pub struct InitArgs {
    /// The project's folder (made if it isn't there); the current folder by default.
    #[arg(value_name = "DIR")]
    pub path: Option<PathBuf>,
    /// The project's display name.
    #[arg(long)]
    pub name: Option<String>,
    /// Add rules to .gitignore that ignore the PDFs and EPUBs under the reference directory.
    #[arg(long)]
    pub gitignore: bool,
    /// Make it the global project as well.
    #[arg(long)]
    pub set_global: bool,
    /// Report what would be made, but write nothing.
    #[arg(long)]
    pub dry_run: bool,
}

#[derive(Serialize, JsonSchema)]
pub struct GitignoreDoc {
    path: String,
    rule: String,
    /// Whether the rule was (or would be) added; false when it was there already.
    added: bool,
}

/// `lanti.lib-init/1`
#[derive(Serialize, JsonSchema)]
pub struct LibInitDoc {
    schema: String,
    root: String,
    /// The marker file.
    marker: String,
    /// Its reference directories.
    refs: Vec<String>,
    /// Folders made.
    created: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    gitignore: Option<GitignoreDoc>,
    /// The registry file the project was added to (none when the config folder is unknown).
    registry: Option<String>,
    /// Made the global project.
    global: bool,
    dry_run: bool,
}

pub(super) fn init(a: &InitArgs, at: &ProjectArgs, g: &Global) -> Result<(), Fail> {
    if at.project.is_some() || at.global_project {
        return Err(Fail::usage("lib init takes the new project's folder as its argument, not --project or --global"));
    }
    let root = match &a.path {
        Some(p) => p.clone(),
        None => std::env::current_dir().map_err(|e| Fail::io(e.to_string()))?,
    };
    let plan = plan_init(&root, brand::PROJECT_FILE, &InitOptions { name: a.name.clone(), gitignore: a.gitignore }).map_err(fail)?;
    let reg = registry_path();
    let adoption = reg.as_deref().map(|p| Adoption::begin(p, Damaged::Refuse)).transpose().map_err(fail)?;
    if adoption.is_none() {
        warn("the app's config folder is unknown (HOME isn't set): the project isn't added to the known projects");
    }
    if a.set_global && reg.is_none() {
        return Err(Fail::io("can't set the global project: the app's config folder is unknown (HOME isn't set)"));
    }
    if !a.dry_run {
        plan.apply().map_err(fail)?;
        if let Some(adoption) = adoption {
            let global = if a.set_global { AsGlobal::Always } else { AsGlobal::No };
            let added = adoption.finish(&plan.root, a.name.as_deref(), global);
            added.map_err(|e| fail(e).hint("the project itself is made: only the list of known projects lacks it, and opening it in the app adds it"))?;
        }
    }
    let doc = LibInitDoc {
        schema: schema("lib-init"),
        root: path_str(&plan.root),
        marker: path_str(&plan.marker_path),
        refs: vec![lanti_library::project::DEFAULT_REFS.to_string()],
        created: plan.create_dirs.iter().map(|d| path_str(d)).collect(),
        gitignore: plan.gitignore.as_ref().map(|c| GitignoreDoc { path: path_str(&c.path), rule: c.rule.clone(), added: !c.present }),
        registry: reg.as_deref().map(path_str),
        global: a.set_global,
        dry_run: a.dry_run,
    };
    if g.json {
        return print_json(&doc);
    }
    let verb = if a.dry_run { "would make" } else { "made" };
    line(format!("{verb} a project at {}", doc.root))?;
    line(format!("  {}", doc.marker))?;
    for d in &doc.created {
        line(format!("  {d}/"))?;
    }
    if let Some(gi) = &doc.gitignore {
        line(format!("  {}: {} {}", gi.path, gi.rule.replace('\n', ", "), if gi.added { "added" } else { "(there already)" }))?;
    }
    Ok(())
}
