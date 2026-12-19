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
