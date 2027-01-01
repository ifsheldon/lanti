//! Linux: the install the installer receipts updates itself. `install.sh` puts the app and its CLI
//! in a folder of the person's (`~/.local/bin` by default) and writes `install.json` in the app's
//! data folder (`$XDG_DATA_HOME/<id>/install.json`) naming that folder: Hex's receipt, there
//! beside Hex's own versions folder, here beside the folder `install.sh` chose. Only a receipted
//! install running from that folder, which this user owns and no one else can write, replaces
//! itself; a package's, an AppImage, or a copy put there by hand links to the download.
//!
//! Linux has no OS code signature: the release key's (`signed.rs`) is the check. Staged, it waits
//! unpacked beside the download; installing (at a quit, or Restart to update) renames its executables over
//! the installed ones, the app last, then renews what the installer put beside them (`launcher.rs`), and Restart
//! to update starts it once this process has gone. The CLI beside it is left as it is when it's
//! newer than the update (`update` took it ahead of the app), changed since the update was staged,
//! or isn't ours: a link, or another program of the same name.

use std::fs;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use reader_release::cli;

use super::{Applied, Method, Why};

#[cfg(target_arch = "x86_64")]
pub const TARGET: &str = "linux-x64";
#[cfg(not(target_arch = "x86_64"))]
pub const TARGET: &str = "linux-arm64";

/// How this platform's update file ends, after the app's name.
pub fn file_end(version: &str) -> String {
    format!("-{version}-{TARGET}.tar.gz")
}

/// None: Download update opens the release's page, which has the packages (`.deb`, `.rpm`,
/// AppImage) this install may have come from.
pub fn download_target() -> Option<&'static str> {
    None
}

/// An unpacked, verified release: its folder, the install's folder and the app's name there, and
/// the CLI beside it as it was when the update was staged, unless it's to stay as it is.
#[derive(Clone, Debug)]
pub struct Staged {
    unpacked: PathBuf,
    root: PathBuf,
    app: std::ffi::OsString,
    cli: Option<Option<cli::Identity>>,
}

#[cfg(test)]
impl Staged {
    pub fn dummy() -> Self {
        Self { unpacked: PathBuf::new(), root: PathBuf::new(), app: Default::default(), cli: None }
    }
}

/// The folder the installer's receipt names, when this executable runs from it and this user may
/// replace it there (`cli::replaceable`).
fn install_root() -> Option<PathBuf> {
    #[derive(serde::Deserialize)]
    struct Receipt {
        app: String,
        artifact: String,
        channel: String,
        method: String,
        root: PathBuf,
    }
    #[allow(unsafe_code)]
    // SAFETY: geteuid has no preconditions.
    if unsafe { libc::geteuid() } == 0 {
        return None;
    }
    let exe = std::env::current_exe().ok()?.canonicalize().ok()?;
    let data = crate::app::app_dirs()?.data().to_path_buf();
    let receipt: Receipt = serde_json::from_slice(&fs::read(data.join("install.json")).ok()?).ok()?;
    let root = receipt.root.canonicalize().ok()?;
    (receipt.app == super::app()
        && receipt.artifact == super::ARTIFACT
        && receipt.method == "direct"
        && super::CHANNELS.contains(&receipt.channel.as_str())
        && exe.parent() == Some(root.as_path())
        && cli::replaceable(&exe, &root).is_ok())
    .then_some(root)
}

pub fn method() -> Method {
    if install_root().is_some() { Method::Direct } else { Method::DownloadOnly(Why::NotInstalled) }
}

pub fn updates_disabled_by_policy() -> bool {
    false
}

pub fn finish_on_launch() {}

/// Whether `file` is this app's CLI, by what is in it, as install.sh's `ours` tells: a program that
/// holds the app's id. Before it's asked for its version, which runs whatever has the name.
fn is_ours(file: &Path) -> bool {
    let id = crate::brand::BUNDLE_ID.as_bytes();
    fs::read(file).is_ok_and(|b| b.starts_with(b"\x7fELF") && b.windows(id.len()).any(|w| w == id))
}

/// Unpacks the tarball beside it, to install at a quit or Restart to update.
pub fn stage(archive: &Path, version: &str) -> Result<Staged, String> {
    let root = install_root().ok_or("this install's receipt no longer matches it")?;
    let app = std::env::current_exe().ok().and_then(|p| p.file_name().map(ToOwned::to_owned)).ok_or("the app has no name")?;
    let unpacked = archive.with_file_name("unpacked");
    let _ = fs::remove_dir_all(&unpacked);
    fs::create_dir(&unpacked).map_err(|e| e.to_string())?;
    let status = Command::new("tar").arg("-xzf").arg(archive).arg("-C").arg(&unpacked).stdin(Stdio::null()).status().map_err(|e| format!("can't run tar: {e}"))?;
    if !status.success() || !unpacked.join(&app).is_file() {
        let _ = fs::remove_dir_all(&unpacked);
        return Err(format!("can't unpack the update ({status}), or it has no {}", app.to_string_lossy()));
    }
    let installed = root.join(super::app());
    let current = cli::Identity::of(&installed);
    let ours = match &current {
        Some(_) => is_ours(&installed) && cli::version_of(&installed, &super::app()).is_some_and(|v| !cli::older(version, &v)),
        None => installed.symlink_metadata().is_err(),
    };
    let cli = ours.then_some(current);
    Ok(Staged { unpacked, root, app, cli })
}

/// Renames the release's executables over the installed ones, the app last, so a failure leaves
/// the app that was running. The CLI stays when it isn't the file it was at staging.
fn activate(staged: &Staged) -> Result<(), String> {
    let cli = std::ffi::OsString::from(super::app());
    let mut files: Vec<_> = fs::read_dir(&staged.unpacked)
        .map_err(|e| e.to_string())?
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()) && e.metadata().is_ok_and(|m| m.mode() & 0o111 != 0))
        .map(|e| e.file_name())
        .collect();
    files.sort_by_key(|f| *f == staged.app);
    for name in files {
        if name == cli && staged.cli.as_ref() != Some(&cli::Identity::of(&staged.root.join(&name))) {
            tracing::info!("the CLI is newer than the update, changed since it was staged (updated on its own), or isn't ours: left as it is");
            continue;
        }
        let partial = staged.root.join(format!(".{}.partial", name.to_string_lossy()));
        let _ = fs::remove_file(&partial);
        let copied = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o755)
            .open(&partial)
            .and_then(|mut to| std::io::copy(&mut fs::File::open(staged.unpacked.join(&name))?, &mut to).and_then(|_| to.sync_all()))
            .and_then(|()| fs::rename(&partial, staged.root.join(&name)));
        if let Err(e) = copied {
            let _ = fs::remove_file(&partial);
            return Err(format!("can't install {}: {e}", name.to_string_lossy()));
        }
    }
    fs::File::open(&staged.root).and_then(|d| d.sync_all()).map_err(|e| e.to_string())
}

/// Unpacked beside the download, which the next check prunes.
pub fn remove_superseded(_: &Staged) {}
pub fn discard(_: &Staged) {}

/// At quit: installs the update, and with `relaunch` starts it once this process has gone.
pub fn install(staged: &Staged, relaunch: bool) -> Result<Applied, String> {
    activate(staged)?;
    if let Some(data) = crate::app::app_dirs().and_then(|d| d.data().parent().map(Path::to_path_buf)) {
        super::launcher::renew(&staged.unpacked, &staged.root, &data);
    }
    if !relaunch {
        return Ok(Applied::Installed { relaunched: false });
    }
    use std::os::unix::process::CommandExt;
    Command::new("/bin/sh")
        .args(["-c", "while kill -0 \"$READER_PID\" 2>/dev/null; do sleep 0.2; done; exec \"$READER_APP\""])
        .env("READER_PID", std::process::id().to_string())
        .env("READER_APP", staged.root.join(&staged.app))
        .process_group(0)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| Applied::Installed { relaunched: relaunch })
        .map_err(|e| format!("can't start the updated app: {e}"))
}
