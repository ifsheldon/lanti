//! `skill`: the instructions agents read to use this command line, installed for them
//! (`lanti_skill`). The app's settings do the same.

use super::exits::Own;
use super::{fail, schema};
use crate::Global;
use crate::out::{Fail, line, print_json};
use clap::{Args, Subcommand};
use lanti_skill as skill;
use schemars::JsonSchema;
use serde::Serialize;
use std::path::PathBuf;

#[derive(Args, Debug)]
pub struct SkillArgs {
    #[command(subcommand)]
    pub command: SkillCommand,
}

#[derive(Subcommand, Debug)]
pub enum SkillCommand {
    /// Put the skill where agents look for it: ~/.claude/skills (Claude Code) and ~/.agents/skills (Codex and others). A skill of your own there is an error that changes nothing.
    Install {
        /// A skills folder to put it in, instead of those two (repeat for more): a project's `.claude/skills`, say.
        #[arg(long = "dir", value_name = "DIR")]
        dirs: Vec<PathBuf>,
        /// Replace a skill of your own as well.
        #[arg(long)]
        force: bool,
        /// Report what is there, but write nothing.
        #[arg(long)]
        dry_run: bool,
    },
    /// Where the skill is installed, and whether it is this version's.
    Status {
        /// A skills folder to look in, instead of those two (repeat for more).
        #[arg(long = "dir", value_name = "DIR")]
        dirs: Vec<PathBuf>,
    },
    /// Remove the skill where it was installed. A skill of your own there stays.
    Remove {
        /// A skills folder to remove it from, instead of those two (repeat for more).
        #[arg(long = "dir", value_name = "DIR")]
        dirs: Vec<PathBuf>,
        /// Report what is there, but remove nothing.
        #[arg(long)]
        dry_run: bool,
    },
    /// Print the skill.
    Show,
}

/// `lanti.lib-skill/1`
#[derive(Serialize, JsonSchema)]
pub struct LibSkillDoc {
    schema: String,
    copies: Vec<CopyDoc>,
}

#[derive(Serialize, JsonSchema)]
struct CopyDoc {
    path: String,
    /// `missing`, `current` (this version's), `outdated` (another version's, which the app or
    /// `skill install` replaces) or `yours` (not one this program keeps).
    state: String,
}

pub fn run(a: &SkillArgs, g: &Global) -> Result<(), Fail> {
    let at = |dirs: &[PathBuf]| if dirs.is_empty() { skill::folders() } else { dirs.to_vec() };
    let theirs = |force: bool| if force { skill::Theirs::Replace } else { skill::Theirs::Refuse };
    let copies = match &a.command {
        SkillCommand::Show => return line(skill::TEXT.trim_end()),
        SkillCommand::Install { dirs, force, dry_run: false } => skill::install(&at(dirs), theirs(*force)),
        SkillCommand::Remove { dirs, dry_run: false } => skill::remove(&at(dirs)),
        SkillCommand::Install { dirs, force, dry_run: true } => skill::could_install(&at(dirs), theirs(*force)),
        SkillCommand::Status { dirs } | SkillCommand::Remove { dirs, .. } => skill::status(&at(dirs)),
    }
    .map_err(|e| match e {
        skill::Error::Theirs(p) => Fail::of(Own::SkillExists, "there is a skill of your own here, which was not replaced").file(&p.to_string_lossy()),
        skill::Error::File(e) => fail(e),
    })?;
    if g.json {
        let copies = copies.iter().map(|c| CopyDoc { path: c.path.to_string_lossy().into_owned(), state: c.state.as_str().to_string() }).collect();
        return print_json(&LibSkillDoc { schema: schema("lib-skill"), copies });
    }
    copies.iter().try_for_each(|c| line(format!("{:<8}  {}", c.state.as_str(), c.path.display())))
}
