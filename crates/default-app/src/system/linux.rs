//! The desktop's: `xdg-mime`, which each desktop keeps its own way.

use super::{Answer, App, Error, Kind, Status};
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

/// What the desktop keeps an app for: each of the kind's types by itself.
pub fn types(kind: &Kind) -> &[&'static str] {
    kind.mimes
}

pub fn handler(_: &Kind, mime: &str) -> Option<String> {
    let out = Command::new("xdg-mime").args(["query", "default", mime]).stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    Some(String::from_utf8_lossy(&out.stdout).trim().to_string()).filter(|h| !h.is_empty())
}

/// Another app's when it has any of the types.
pub fn status(app: App, kind: &Kind) -> Status {
    let all: Vec<Option<String>> = types(kind).iter().map(|of| handler(kind, of)).collect();
    if all.iter().all(|h| h.as_deref() == Some(&*own(app.id))) {
        return Status::Ours;
    }
    match all.into_iter().flatten().find(|h| *h != own(app.id)) {
        None => Status::Nothing,
        Some(h) => {
            let text = entry(&h).and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default();
            let name = text.lines().find_map(|l| l.strip_prefix("Name="));
            Status::Other(name.unwrap_or_else(|| h.trim_end_matches(".desktop")).to_string())
        }
    }
}

pub fn set(_: &Kind, mime: &str, id: &str) -> Result<Answer, Error> {
    let out = Command::new("xdg-mime").args(["default", &own(id), mime]).stdin(Stdio::null()).output().map_err(|e| Error::System(format!("xdg-mime: {e}")))?;
    if out.status.success() {
        return Ok(Answer::Done);
    }
    let why = String::from_utf8_lossy(&out.stderr).trim().to_owned();
    Err(Error::System(if why.is_empty() { format!("xdg-mime {}", out.status) } else { why }))
}

pub fn choose(_app: App) -> Result<(), Error> {
    Err(Error::System("desktops have no page for it that an app can open".into()))
}
