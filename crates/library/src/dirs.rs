//! The person's folders and the app's own without Rune, for the CLI: the app's are where
//! `rune::dirs::AppDirs` puts them for the same id, so the CLI and the app share the project
//! registry and the state store. `RUNE_DIRS_ROOT` (tests, scratch runs, the portable app) moves
//! them all.

use std::path::PathBuf;

/// The folder an environment variable names: `None` when it is unset or empty.
pub(crate) fn var(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from)
}

/// The person's home folder.
pub(crate) fn home() -> Option<PathBuf> {
    if cfg!(windows) { var("USERPROFILE").or_else(|| var("HOME")) } else { var("HOME") }
}

/// A folder of the app `app_id`: in `~/Library/Application Support` on macOS; in the one the
/// variable `windows.0` names, else `~/AppData/<windows.1>`, on Windows; in the one `xdg.0`
/// names, else `~/<xdg.1>`, elsewhere; in `<RUNE_DIRS_ROOT>/<kind>` when that is set.
fn app_dir(app_id: &str, kind: &str, windows: (&str, &str), xdg: (&str, &str)) -> Option<PathBuf> {
    let base = if let Some(root) = var("RUNE_DIRS_ROOT") {
        root.join(kind)
    } else if cfg!(any(target_os = "macos", target_os = "ios")) {
        home()?.join("Library").join("Application Support")
    } else if cfg!(windows) {
        var(windows.0).or_else(|| home().map(|h| h.join("AppData").join(windows.1)))?
    } else {
        var(xdg.0).filter(|p| p.is_absolute()).or_else(|| home().map(|h| h.join(xdg.1)))?
    };
    Some(base.join(app_id))
}

/// Where the app keeps its settings and the project registry.
pub fn app_config_dir(app_id: &str) -> Option<PathBuf> {
    app_dir(app_id, "config", ("APPDATA", "Roaming"), ("XDG_CONFIG_HOME", ".config"))
}

/// The settings file's name, in [`app_config_dir`]: the app writes it, and the CLI reads it too.
pub const SETTINGS_FILE: &str = "settings.toml";

/// Where the app keeps its state (local, not roaming: spec 8, it doesn't travel between machines).
pub fn app_state_dir(app_id: &str) -> Option<PathBuf> {
    app_dir(app_id, "state", ("LOCALAPPDATA", "Local"), ("XDG_STATE_HOME", ".local/state"))
}

/// The person's documents folder, where the welcome offers to put the global project
/// (spec 10.1): `~/Documents` on macOS and Windows (a folder Windows moved elsewhere, to OneDrive
/// say, isn't followed: the person can choose it), `XDG_DOCUMENTS_DIR` from
/// `user-dirs.dirs` elsewhere (as `xdg-user-dir` reads it), else `~/Documents`;
/// `<RUNE_DIRS_ROOT>/Documents` when that is set.
pub fn documents_dir() -> Option<PathBuf> {
    if let Some(root) = var("RUNE_DIRS_ROOT") {
        return Some(root.join("Documents"));
    }
    let home = home()?;
    if cfg!(all(unix, not(any(target_os = "macos", target_os = "ios")))) {
        let config = var("XDG_CONFIG_HOME").filter(|p| p.is_absolute()).unwrap_or_else(|| home.join(".config"));
        if let Ok(text) = std::fs::read_to_string(config.join("user-dirs.dirs"))
            && let Some(dir) = xdg_documents(&text, &home)
        {
            return Some(dir);
        }
    }
    Some(home.join("Documents"))
}

/// `XDG_DOCUMENTS_DIR="$HOME/Docs"` in a `user-dirs.dirs` file; `$HOME` alone means no such
/// folder (the spec's way of turning it off), so `None`.
fn xdg_documents(text: &str, home: &std::path::Path) -> Option<PathBuf> {
    let v = text.lines().find_map(|l| l.trim().strip_prefix("XDG_DOCUMENTS_DIR="))?.trim().trim_matches('"');
    let p = match v.strip_prefix("$HOME") {
        Some(rest) => home.join(rest.trim_start_matches('/')),
        None if v.starts_with('/') => PathBuf::from(v),
        None => return None,
    };
    (p != home).then_some(p)
}
