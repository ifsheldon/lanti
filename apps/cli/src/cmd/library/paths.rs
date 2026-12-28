//! `paths`: where the app and this command keep what isn't in a project, and which project a library
//! command run here would use.

use lanti_library::ErrorKind;
use super::exits::Own;
use super::common::{global_project, path_str, project, registry_path, warn};
use super::{ProjectArgs, schema};
use crate::out::{Fail, line, print_json};
use crate::{Global, brand};
use clap::{Args, ValueEnum};
use schemars::JsonSchema;
use serde::Serialize;
use std::path::PathBuf;

#[derive(Args, Debug)]
pub struct PathsArgs {
    /// Print only this one's path.
    #[arg(value_name = "NAME", value_enum)]
    name: Option<Name>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum, Serialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
enum Name {
    /// The settings, of the app and of this command.
    Settings,
    /// The projects the app knows, and which is the global one.
    Projects,
    /// The state database: pages left at, what was read. Not for editing.
    State,
    /// The log folder.
    Logs,
    /// The app's log.
    AppLog,
    /// This command's log, written only when something goes wrong.
    CliLog,
    /// The marker file of the project commands here use: the one the current folder is in, or `--project`'s.
    Project,
    /// The global project's marker file.
    GlobalProject,
}

/// `lanti.lib-paths/1`
#[derive(Serialize, JsonSchema)]
pub struct LibPathsDoc {
    schema: String,
    paths: Vec<PathDoc>,
}

#[derive(Serialize, JsonSchema)]
struct PathDoc {
    name: Name,
    /// Absolute.
    path: String,
    /// Whether it is there. The app makes the settings file when it first starts, and a log is made
    /// with its first line.
    exists: bool,
}

/// The settings file.
pub(crate) fn settings() -> Option<PathBuf> {
    lanti_files::dirs::app_config_dir(brand::BUNDLE_ID).map(|d| d.join(lanti_files::dirs::SETTINGS_FILE))
}

fn find(name: Name, at: &ProjectArgs) -> Result<PathBuf, Fail> {
    let logs = || reader_log::logs_dir(brand::BUNDLE_ID);
    let path = match name {
        Name::Settings => settings(),
        Name::Projects => registry_path(),
        Name::State => lanti_state::default_path(brand::BUNDLE_ID),
        Name::Logs => logs(),
        Name::AppLog => logs().map(|d| d.join("app.log")),
        Name::CliLog => logs().map(|d| d.join("cli.log")),
        Name::Project => Some(project(at)?.marker_path()),
        Name::GlobalProject => Some(global_project()?.marker_path()),
    };
    path.ok_or_else(|| Fail::io("can't tell where the home folder is (HOME isn't set)"))
}

pub fn run(a: &PathsArgs, g: &Global) -> Result<(), Fail> {
    let found: Vec<(Name, PathBuf)> = match a.name {
        Some(n) => vec![(n, find(n, &g.project)?)],
        // What isn't there, or a list of projects that doesn't read, is no reason to keep the rest
        // back: this is what is run to find out why.
        None => Name::value_variants().iter().filter_map(|n| match find(*n, &g.project) {
            Ok(p) => Some((*n, p)),
            Err(e) => {
                if !e.is(ErrorKind::NotAProject) && !e.is(Own::NoGlobalProject) {
                    warn(format!("{}{}", e.file.map_or_default(|f| format!("{f}: ")), e.message));
                }
                None
            }
        }).collect(),
    };
    if g.json {
        let paths = found.iter().map(|(name, p)| PathDoc { name: *name, path: path_str(p), exists: p.exists() }).collect();
        return print_json(&LibPathsDoc { schema: schema("lib-paths"), paths });
    }
    for (name, p) in &found {
        if a.name.is_some() {
            line(path_str(p))?;
        } else {
            let name = name.to_possible_value().map_or_default(|v| v.get_name().to_string());
            line(format!("{name:<14}  {}{}", p.display(), if p.exists() { "" } else { "  (not there yet)" }))?;
        }
    }
    Ok(())
}
