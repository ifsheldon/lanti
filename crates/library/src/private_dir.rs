//! A folder of this process's own in the system's temporary one, for what isn't a project's yet and
//! nobody else is to read: what a browser sent, a copy of Zotero's database.

use std::fs::File;
use std::hash::{BuildHasher, Hasher};
use std::io;
use std::path::{Path, PathBuf};

/// In each: locked while the process that made it lives.
const ALIVE: &str = "alive";

/// The folder, only this person's to read, and gone with this. One left by a process that was
/// killed is taken away by the next that makes one of its kind, or asks for it ([`PrivateDir::sweep`]).
#[derive(Debug)]
pub struct PrivateDir {
    dir: PathBuf,
    alive: Option<File>,
}

impl PrivateDir {
    /// A new one, its name starting with `kind`.
    pub fn new(kind: &str) -> io::Result<PrivateDir> {
        Self::sweep(kind);
        // A name no one can guess: the system's folder is everyone's.
        let n = std::hash::RandomState::new().build_hasher().finish();
        let dir = std::env::temp_dir().join(format!("{kind}{}-{n:016x}", std::process::id()));
        #[cfg_attr(not(unix), expect(unused_mut, reason = "only Unix sets the mode"))]
        let mut b = std::fs::DirBuilder::new();
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut b, 0o700);
        b.create(&dir)?;
        let mut made = PrivateDir { dir, alive: None };
        // Locked before it has its name: one that isn't is a dead process's, to be taken away.
        let (new, named) = (made.dir.join("new"), made.dir.join(ALIVE));
        let alive = File::create_new(&new)?;
        alive.lock()?;
        std::fs::rename(new, named)?;
        made.alive = Some(alive);
        Ok(made)
    }

    /// Take away those of `kind` whose process was killed.
    pub fn sweep(kind: &str) {
        for e in std::fs::read_dir(std::env::temp_dir()).into_iter().flatten().flatten() {
            let left = || File::open(e.path().join(ALIVE)).is_ok_and(|f| f.try_lock().is_ok());
            if e.file_name().to_string_lossy().starts_with(kind) && e.file_type().is_ok_and(|t| t.is_dir()) && left() {
                // Another process may be at it too; the system clears the folder as well.
                std::fs::remove_dir_all(e.path()).unwrap_or_default();
            }
        }
    }

    pub fn path(&self) -> &Path {
        &self.dir
    }
}

impl Drop for PrivateDir {
    fn drop(&mut self) {
        // Closed first, or Windows wouldn't let it go.
        self.alive = None;
        // Ours alone, in a folder the system empties in time if this fails.
        std::fs::remove_dir_all(&self.dir).unwrap_or_default();
    }
}
