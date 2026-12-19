//! The app's config folder without Rune, for the CLI: where `rune::dirs::AppDirs::config` puts
//! it for the same id, so the CLI and the app share the project registry.
//! `~/Library/Application Support/<id>` on macOS, `%APPDATA%\<id>` on Windows,
//! `$XDG_CONFIG_HOME/<id>` (`~/.config`) elsewhere, `<RUNE_DIRS_ROOT>/config/<id>` when that is
//! set (tests and the portable app).

use std::path::PathBuf;

pub fn app_config_dir(app_id: &str) -> Option<PathBuf> {
    let var = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    if let Some(root) = var("RUNE_DIRS_ROOT") {
        return Some(root.join("config").join(app_id));
    }
    let home = if cfg!(windows) { var("USERPROFILE").or_else(|| var("HOME")) } else { var("HOME") };
    Some(if cfg!(any(target_os = "macos", target_os = "ios")) {
        home?.join("Library").join("Application Support").join(app_id)
    } else if cfg!(windows) {
        var("APPDATA").or_else(|| home.map(|h| h.join("AppData").join("Roaming")))?.join(app_id)
    } else {
        var("XDG_CONFIG_HOME").filter(|p| p.is_absolute()).or_else(|| home.map(|h| h.join(".config")))?.join(app_id)
    })
}

/// The person's documents folder, where the first-run screen offers to put the global project
/// (spec 10.1): `~/Documents` on macOS and Windows (a folder Windows moved elsewhere, to OneDrive
/// say, isn't followed: the person can choose it), `XDG_DOCUMENTS_DIR` from
/// `user-dirs.dirs` elsewhere (as `xdg-user-dir` reads it), else `~/Documents`;
/// `<RUNE_DIRS_ROOT>/Documents` when that is set.
pub fn documents_dir() -> Option<PathBuf> {
    let var = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    if let Some(root) = var("RUNE_DIRS_ROOT") {
        return Some(root.join("Documents"));
    }
    let home = if cfg!(windows) { var("USERPROFILE").or_else(|| var("HOME")) } else { var("HOME") }?;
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
