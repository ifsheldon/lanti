//! Where the store lives: the app's state folder, where `rune::dirs::AppDirs::state` puts it for
//! the same id, so the app and the CLI find the same file without Rune.
//! `~/Library/Application Support/<id>` on macOS, `%LOCALAPPDATA%\<id>` on Windows (local, not
//! roaming: spec 8, app state doesn't travel between machines), `$XDG_STATE_HOME/<id>`
//! (`~/.local/state`) elsewhere, `<RUNE_DIRS_ROOT>/state/<id>` when that is set (tests and the
//! portable app).

use std::path::PathBuf;

/// The store's file name in the state folder.
pub const FILE_NAME: &str = "state.db";

/// The app's state folder for `app_id` (the caller's bundle id).
pub fn app_state_dir(app_id: &str) -> Option<PathBuf> {
    let var = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    if let Some(root) = var("RUNE_DIRS_ROOT") {
        return Some(root.join("state").join(app_id));
    }
    let home = if cfg!(windows) { var("USERPROFILE").or_else(|| var("HOME")) } else { var("HOME") };
    Some(if cfg!(any(target_os = "macos", target_os = "ios")) {
        home?.join("Library").join("Application Support").join(app_id)
    } else if cfg!(windows) {
        var("LOCALAPPDATA").or_else(|| home.map(|h| h.join("AppData").join("Local")))?.join(app_id)
    } else {
        var("XDG_STATE_HOME").filter(|p| p.is_absolute()).or_else(|| home.map(|h| h.join(".local").join("state")))?.join(app_id)
    })
}

/// The store's conventional path for `app_id`: [`FILE_NAME`] in [`app_state_dir`].
pub fn default_path(app_id: &str) -> Option<PathBuf> {
    app_state_dir(app_id).map(|d| d.join(FILE_NAME))
}
