//! Linux: what `install.sh` puts beside the programs, renewed from an update's tarball as the script
//! would: the licence texts About opens, and in the desktop's folders the launcher entry, the one
//! for the app's own links, the icons and the reference files' types. A release that opens a new
//! kind of file says so in its entry, so an update that changed only the programs would never
//! bring it. The desktop's are renewed only while the entry there carries the script's line; without
//! it the entry is the person's own.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::brand::BUNDLE_ID;

/// `install.sh` ends the entry it writes with this line.
const MARKER: &str = "X-Reader-Installer=install.sh";
/// As `scripts/brand.sh` (`LICENCES`) and install.sh (`texts`) have them.
const TEXTS: [&str; 5] = ["LICENSE", "LICENSE-MIT", "LICENSE-APACHE", "NOTICE", "THIRD-PARTY-NOTICES.txt"];

/// Renews them all from `unpacked`, for the programs in `root`; `data` is the person's data folder
/// (`~/.local/share`). The programs are in place already: one that can't be written is said in the
/// log, and the rest go on.
pub fn renew(unpacked: &Path, root: &Path, data: &Path) {
    let warn = |e: io::Error| tracing::warn!("couldn't renew what the installer put beside the app: {e}");
    if let Some(prefix) = root.parent() {
        for text in TEXTS {
            let _ = place(&unpacked.join(text), &prefix.join("share").join(BUNDLE_ID).join(text)).map_err(warn);
        }
    }
    let entry = data.join("applications").join(format!("{BUNDLE_ID}.desktop"));
    let Some(program) = fs::read_to_string(&entry).ok().as_deref().and_then(program).map(str::to_owned) else { return };
    let link = format!("{BUNDLE_ID}.link.desktop");
    let mut changed = [
        renew_entry(&unpacked.join(format!("{BUNDLE_ID}.desktop")), &entry, &program, true),
        renew_entry(&unpacked.join(&link), &entry.with_file_name(&link), &program, false),
        place(&unpacked.join(format!("{BUNDLE_ID}.mime.xml")), &data.join("mime/packages").join(format!("{BUNDLE_ID}.xml"))),
    ]
    .map(|r| r.map_err(warn).unwrap_or(false))
    .contains(&true);
    for icon in files_in(&unpacked.join("icons")) {
        if let Ok(name) = icon.strip_prefix(unpacked) {
            changed |= place(&icon, &data.join(name)).map_err(warn).unwrap_or(false);
        }
    }
    if changed {
        refresh(data);
    }
}

/// The program an entry of the script's starts, as its `Exec` line has it: quoted only where the
/// path asks for it (`install.sh`, by `exec_path`), always by the first alphas' script. `None` when
/// the entry isn't the script's.
fn program(entry: &str) -> Option<&str> {
    if !entry.lines().any(|l| l == MARKER) {
        return None;
    }
    let exec = entry.lines().find_map(|l| l.strip_prefix("Exec="))?;
    match exec.strip_prefix('"') {
        Some(quoted) => exec.get(..quoted.find('"')? + 2),
        None => exec.split(' ').next().filter(|p| !p.is_empty()),
    }
}

/// The tarball's entry at `to`, starting `program` with the arguments it says.
fn renew_entry(from: &Path, to: &Path, program: &str, marked: bool) -> io::Result<bool> {
    let mut text = String::new();
    for line in fs::read_to_string(from)?.lines() {
        match line.strip_prefix("Exec=") {
            Some(exec) => text.extend(["Exec=", program, exec.find(' ').map_or("", |i| &exec[i..])]),
            None => text.push_str(line),
        }
        text.push('\n');
    }
    if marked {
        text.extend([MARKER, "\n"]);
    }
    write(text.as_bytes(), to)
}

fn place(from: &Path, to: &Path) -> io::Result<bool> {
    write(&fs::read(from)?, to)
}

/// `bytes` at `to`, renamed into place; false when it holds them already.
fn write(bytes: &[u8], to: &Path) -> io::Result<bool> {
    if fs::read(to).is_ok_and(|old| old == bytes) {
        return Ok(false);
    }
    let at = |e: io::Error| io::Error::new(e.kind(), format!("{}: {e}", to.display()));
    let partial = to.with_file_name(format!(".{}.partial", to.file_name().unwrap_or_default().to_string_lossy()));
    to.parent().map_or(Ok(()), fs::create_dir_all).and_then(|()| fs::write(&partial, bytes)).and_then(|()| fs::rename(&partial, to)).map_err(at)?;
    Ok(true)
}

fn files_in(dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        match entry.file_type() {
            Ok(t) if t.is_dir() => found.extend(files_in(&entry.path())),
            Ok(t) if t.is_file() => found.push(entry.path()),
            _ => {}
        }
    }
    found
}

/// Has the desktop look again, as the script does. Not waited for: the app is quitting, and the
/// file types take a second.
fn refresh(data: &Path) {
    for (tool, dir) in [("update-desktop-database", "applications"), ("update-mime-database", "mime")] {
        // Not installed everywhere; the desktop then finds them by itself, later.
        let _ = Command::new(tool).arg(data.join(dir)).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
    }
    // Touched, not cached: a cache in the person's theme would hide icons other apps add later.
    let _ = fs::File::open(data.join("icons/hicolor")).and_then(|d| d.set_modified(std::time::SystemTime::now()));
}
