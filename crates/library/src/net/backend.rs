//! The resolver behind [`super::Resolver`]: the backend (`backend/` in the source tree), run once
//! per identifier as a child process (spec 7, second step). It reads one JSON request on stdin,
//! writes one JSON reply line on stdout and exits: 0 when it wrote a reply, 2 for a bad request,
//! 1 when it crashed. Nothing outside this file knows it is a process or what it is written in.
//!
//! Where it is: `READER_BACKEND` names the entry script; without it, the source checkout this
//! binary was built from (`backend/src/main.ts`). The runtime that runs it: `READER_BUN` names
//! it; without it, `bun` on the `PATH`, then `~/.bun/bin/bun` (bun's own installer puts it
//! there). Packaging the backend with the app comes later.

use super::{NetError, NetErrorKind, Resolved};
use crate::ids::Identifier;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Duration;

pub const ENV_BACKEND: &str = "READER_BACKEND";
pub const ENV_BUN: &str = "READER_BUN";

/// The backend gives up after 20 s itself; past this it is killed.
const DEADLINE: Duration = Duration::from_secs(30);

/// The most of its reply read: one BibTeX entry and one item, a few kilobytes.
const MAX_REPLY: u64 = 4 << 20;

pub struct BackendResolver {
    pub bun: Option<PathBuf>,
    pub script: PathBuf,
}

fn on_path(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path).map(|d| d.join(format!("{name}{}", std::env::consts::EXE_SUFFIX))).find(|p| p.is_file())
}

impl BackendResolver {
    pub fn from_env() -> Self {
        let bun = std::env::var_os(ENV_BUN).filter(|v| !v.is_empty()).map(PathBuf::from).or_else(|| on_path("bun")).or_else(|| {
            let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"))?;
            let p = PathBuf::from(home).join(".bun").join("bin").join(format!("bun{}", std::env::consts::EXE_SUFFIX));
            p.is_file().then_some(p)
        });
        let script = std::env::var_os(ENV_BACKEND).filter(|v| !v.is_empty()).map(PathBuf::from).unwrap_or_else(|| PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../backend/src/main.ts")));
        Self { bun, script }
    }
}

fn unavailable(m: impl Into<String>) -> NetError {
    NetError::new(NetErrorKind::Unavailable, m)
}

impl super::Resolver for BackendResolver {
    fn resolve(&self, id: &Identifier) -> Result<Resolved, NetError> {
        let bun = self.bun.as_ref().ok_or_else(|| unavailable(format!("bun isn't installed (or set {ENV_BUN})")))?;
        if !self.script.is_file() {
            return Err(unavailable(format!("the metadata backend isn't at {} (set {ENV_BACKEND})", self.script.display())));
        }
        let request = serde_json::json!({ "v": 1, "lookup": { id.kind(): id.value() } }).to_string();
        let mut child = Command::new(bun)
            .arg(&self.script)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| unavailable(format!("can't start {}: {e}", bun.display())))?;
        if let Some(mut stdin) = child.stdin.take() {
            // A backend that died before reading shows in its exit status below.
            let _ = stdin.write_all(request.as_bytes());
        }
        let mut stdout = child.stdout.take().ok_or_else(|| unavailable("no pipe to the backend"))?;
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut buf = Vec::new();
            let r = stdout.by_ref().take(MAX_REPLY).read_to_end(&mut buf).map(|_| buf);
            let _ = tx.send(r);
        });
        let out = match rx.recv_timeout(DEADLINE) {
            Ok(r) => r,
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(NetError::new(NetErrorKind::Network, format!("the metadata backend didn't answer within {} s", DEADLINE.as_secs())));
            }
        };
        let status = child.wait().map_err(|e| unavailable(e.to_string()))?;
        let out = out.map_err(|e| unavailable(format!("reading the backend's reply: {e}")))?;
        let text = String::from_utf8_lossy(&out);
        let Some(reply) = text.lines().find(|l| !l.trim().is_empty()).and_then(|l| serde_json::from_str::<serde_json::Value>(l).ok()) else {
            return Err(unavailable(format!("the metadata backend failed (exit {}) without a reply", status.code().map_or("signal".into(), |c| c.to_string()))));
        };
        if reply.get("ok").and_then(serde_json::Value::as_bool) == Some(true) {
            let bibtex = reply.get("bibtex").and_then(serde_json::Value::as_str).unwrap_or_default().to_string();
            return Ok(Resolved { bibtex, item: reply.get("item").cloned() });
        }
        let message = reply.get("message").and_then(serde_json::Value::as_str).unwrap_or("no message").to_string();
        let kind = match reply.get("error").and_then(serde_json::Value::as_str) {
            Some("not-found") => NetErrorKind::NotFound,
            Some("network") => NetErrorKind::Network,
            Some("bad-request") => NetErrorKind::Rejected,
            _ => NetErrorKind::Unavailable,
        };
        Err(NetError::new(kind, message))
    }
}
