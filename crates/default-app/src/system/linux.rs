//! The desktop's: `xdg-mime`, which each desktop keeps its own way.

use super::{App, Kind, Status};
use std::path::PathBuf;
use std::process::{Command, Stdio};

/// The desktop entry of this name, where desktops look (the XDG data folders).
fn entry(name: &str) -> Option<PathBuf> {
    let home = std::env::var_os("XDG_DATA_HOME").filter(|d| !d.is_empty()).map(PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")));
    let dirs = std::env::var("XDG_DATA_DIRS").ok().filter(|d| !d.is_empty()).unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    home.into_iter().chain(dirs.split(':').map(PathBuf::from)).map(|d| d.join("applications").join(name)).find(|p| p.is_file())
}

fn own(id: &str) -> String {
    if id.ends_with(".desktop") { id.to_string() } else { format!("{id}.desktop") }
}

pub fn installed(app: App) -> bool {
    exists(app.id)
}

pub fn exists(id: &str) -> bool {
    entry(&own(id)).is_some()
}

pub fn handler(kind: &Kind) -> Option<String> {
    let out = Command::new("xdg-mime").args(["query", "default", kind.mimes.first()?]).stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    Some(String::from_utf8_lossy(&out.stdout).trim().to_string()).filter(|h| !h.is_empty())
}

pub fn status(app: App, kind: &Kind) -> Status {
    match handler(kind) {
        None => Status::Nothing,
        Some(h) if h == own(app.id) => Status::Ours,
        Some(h) => {
            let text = entry(&h).and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default();
            let name = text.lines().find_map(|l| l.strip_prefix("Name="));
            Status::Other(name.unwrap_or_else(|| h.trim_end_matches(".desktop")).to_string())
        }
    }
}

pub fn set(kind: &Kind, id: &str) -> Result<(), String> {
    let out = Command::new("xdg-mime").args(["default", &own(id)]).args(kind.mimes).stdin(Stdio::null()).output().map_err(|e| format!("xdg-mime: {e}"))?;
    if out.status.success() {
        return Ok(());
    }
    let why = String::from_utf8_lossy(&out.stderr).trim().to_owned();
    Err(if why.is_empty() { format!("xdg-mime {}", out.status) } else { why })
}

pub fn choose(_app: App) -> Result<(), String> {
    Err("desktops have no page for it that an app can open".into())
}
