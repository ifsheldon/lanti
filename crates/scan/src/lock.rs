//! One scan session per scanner, across processes: the app's scan row and the CLI's sessions
//! claim a scanner before using it, and a second claim gets `Busy` naming the first.
//!
//! A claim is two files per scanner in a folder of this user's own (the caller makes it 0700):
//! `<id>.lock`, locked for as long as the claiming process holds the claim, and `<id>.claim`,
//! naming the holder and its session. A session the CLI continues in later processes
//! (`--session`) keeps its scanner between them through the record alone, for
//! [`SESSION_IDLE`] after its last claim; then it counts as abandoned.

use crate::{DeviceId, Error, ErrorKind, Result};
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// This user's folder for scanning state (claims, the CLI's sessions) under app `app_id`: in its
/// cache folder, where the OCR cache is (`RUNE_DIRS_ROOT` overrides, as for the app's other
/// folders). Made with [`private_dir`].
pub fn state_dir(app_id: &str) -> Option<PathBuf> {
    let var = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    if let Some(root) = var("RUNE_DIRS_ROOT") {
        return Some(root.join("cache").join(app_id).join("scan"));
    }
    let home = var("HOME").or_else(|| var("USERPROFILE"));
    let base = if cfg!(target_vendor = "apple") {
        home?.join("Library/Caches").join(app_id)
    } else if cfg!(windows) {
        var("LOCALAPPDATA").or_else(|| home.map(|h| h.join("AppData").join("Local")))?.join(app_id).join("Cache")
    } else {
        var("XDG_CACHE_HOME").filter(|p| p.is_absolute()).or_else(|| home.map(|h| h.join(".cache")))?.join(app_id)
    };
    Some(base.join("scan"))
}

/// Make `dir` (and missing parents) this user's only: 0700, owned by this user and not a symlink,
/// or refused, so nothing another user made or planted there is used. (The pattern of
/// `reader_core::private` on the security branch; this crate doesn't depend on reader-core.) On
/// Windows the per-user folders this goes in are already this user's.
pub fn private_dir(dir: &Path) -> std::io::Result<()> {
    let mut b = std::fs::DirBuilder::new();
    b.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut b, 0o700);
    b.create(dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::{MetadataExt, PermissionsExt};
        let m = std::fs::symlink_metadata(dir)?;
        // SAFETY: geteuid can't fail.
        let me = unsafe { libc::geteuid() };
        if !m.is_dir() || m.uid() != me {
            return Err(std::io::Error::new(std::io::ErrorKind::PermissionDenied, format!("{} isn't a folder of this user's own", dir.display())));
        }
        if m.mode() & 0o077 != 0 {
            std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
        }
    }
    Ok(())
}

/// How long a session's claim outlives the process that made it.
pub const SESSION_IDLE: Duration = Duration::from_secs(30 * 60);

/// Who claims a scanner.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Holder {
    /// Shown to whoever finds the scanner busy ("Lantai", "lantai scan").
    pub owner: String,
    /// A session that goes on after this process ends (the CLI's `--session`); `None` holds
    /// the scanner only while this process does.
    pub session: Option<String>,
}

/// A scanner claimed. Dropping it lets go of the process's hold (a session's record stays, for
/// its next step); [`Claim::release`] ends the session's hold too.
pub struct Claim {
    _lock: File,
    record: PathBuf,
}

impl Claim {
    /// The session is over: the scanner is free for anyone.
    pub fn release(self) {
        let _ = std::fs::remove_file(&self.record);
    }
}

/// Claim `device` for `me`, or say who has it.
pub fn claim(dir: &Path, device: &DeviceId, me: &Holder) -> Result<Claim> {
    let base = dir.join(file_key(device));
    let lock = OpenOptions::new().read(true).write(true).create(true).truncate(false).open(base.with_extension("lock"))?;
    let record = base.with_extension("claim");
    let held = read(&record);
    match lock.try_lock() {
        Ok(()) => {}
        Err(std::fs::TryLockError::WouldBlock) => return Err(busy(device, held.as_ref())),
        Err(std::fs::TryLockError::Error(e)) => return Err(e.into()),
    }
    // Free of live processes; a session's record may still hold it.
    if let Some(h) = &held
        && h.session.is_some()
        && h.session != me.session
        && now().saturating_sub(h.at) < SESSION_IDLE.as_secs()
    {
        return Err(busy(device, held.as_ref()));
    }
    let mut f = File::create(&record)?;
    let line = |k: &str, v: &str| format!("{k}={}\n", v.replace(['\n', '\r'], " "));
    f.write_all(format!("{}{}{}", line("owner", &me.owner), line("session", me.session.as_deref().unwrap_or("")), line("at", &now().to_string())).as_bytes())?;
    Ok(Claim { _lock: lock, record })
}

/// Who holds `device` now, if anyone (for a status report).
pub fn holder(dir: &Path, device: &DeviceId) -> Option<Holder> {
    let base = dir.join(file_key(device));
    let held = read(&base.with_extension("claim"))?;
    let live = OpenOptions::new().read(true).write(true).open(base.with_extension("lock")).is_ok_and(|f| f.try_lock().is_err());
    (live || (held.session.is_some() && now().saturating_sub(held.at) < SESSION_IDLE.as_secs())).then_some(Holder { owner: held.owner, session: held.session })
}

struct Held {
    owner: String,
    session: Option<String>,
    at: u64,
}

fn read(record: &Path) -> Option<Held> {
    let text = std::fs::read_to_string(record).ok()?;
    let get = |k: &str| text.lines().find_map(|l| l.strip_prefix(k)?.strip_prefix('=')).map(str::to_string);
    Some(Held { owner: get("owner")?, session: get("session").filter(|s| !s.is_empty()), at: get("at")?.parse().ok()? })
}

fn busy(device: &DeviceId, held: Option<&Held>) -> Error {
    let who = match held {
        Some(Held { owner, session: Some(s), .. }) => format!("{owner} (scan session {s}; finish it, or it lapses {} minutes after its last step)", SESSION_IDLE.as_secs() / 60),
        Some(Held { owner, .. }) => owner.clone(),
        None => "another program".into(),
    };
    Error::new(ErrorKind::Busy, format!("the scanner {device} is in use by {who}"))
}

/// A file name for a device id (FNV-1a: ids hold URLs and slashes).
fn file_key(device: &DeviceId) -> String {
    let h = device.as_str().bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3));
    format!("scanner-{h:016x}")
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}
