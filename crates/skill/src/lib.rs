//! The skill that tells coding agents how to use the command line (`skills/lanti/SKILL.md`),
//! carried in the program so it always describes the commands beside it, and put where agents look
//! for skills: `~/.claude/skills` (Claude Code) and `~/.agents/skills` (Codex and others).
//!
//! Each is a copy, not a link: Windows makes links for administrators only. A copy ends with a
//! line that says who keeps it ([`KEPT`]). With it, a newer version replaces the copy
//! ([`refresh`], which the app calls when it starts); without it the file is the person's own,
//! and is never written or removed unless they say so.

use lanti_files::dirs::{self, var};
use lanti_library::fsio;
use std::fmt;
use std::path::{Path, PathBuf};

/// The skill, as the repository has it.
pub const TEXT: &str = include_str!("../../../skills/lanti/SKILL.md");
const NAME: &str = "lanti";
const FILE: &str = "SKILL.md";
/// The last line of a copy that is kept up to date.
const KEPT: &str = "<!-- Kept up to date by Lanti. Delete this line to keep your own changes. -->";

/// What is at one of the places.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Missing,
    /// This version's.
    Current,
    /// Another version's copy, which [`refresh`] replaces.
    Outdated,
    /// A file without [`KEPT`]: the person's own.
    Theirs,
}

impl State {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Missing => "missing",
            Self::Current => "current",
            Self::Outdated => "outdated",
            Self::Theirs => "yours",
        }
    }
}

/// Why the skill wasn't put where it goes, or taken from there.
#[derive(Clone, Debug)]
pub enum Error {
    /// There is a file of the person's own at this path ([`State::Theirs`]).
    Theirs(PathBuf),
    File(lanti_library::Error),
}

pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    fn io(path: &Path, e: std::io::Error) -> Self {
        Self::File(lanti_library::Error::io(path, e))
    }
}

impl From<lanti_library::Error> for Error {
    fn from(e: lanti_library::Error) -> Self {
        Self::File(e)
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Theirs(p) => write!(f, "{}: there is a skill of your own here, which was not replaced", p.display()),
            Self::File(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for Error {}

/// What to do about a file of the person's own ([`State::Theirs`]) where the skill is to go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Theirs {
    /// It is an error ([`Error::Theirs`]), and nothing is written anywhere.
    Refuse,
    Replace,
}

/// One copy: its `SKILL.md` and what is there.
#[derive(Debug, Clone)]
pub struct Copy {
    pub path: PathBuf,
    pub state: State,
}

fn copy_text() -> String {
    format!("{}\n\n{KEPT}\n", TEXT.trim_end())
}

fn kept(text: &str) -> bool {
    text.lines().any(|l| l.trim() == KEPT)
}

/// The home folder things are installed in. `RUNE_DIRS_ROOT` (tests, scratch runs, the portable
/// app) stands in for it: such a run leaves the person's own alone.
pub fn home() -> Option<PathBuf> {
    var("RUNE_DIRS_ROOT").or_else(dirs::home)
}

/// The skills folders in the person's home. `CLAUDE_CONFIG_DIR` moves Claude Code's, as it does
/// there.
pub fn folders() -> Vec<PathBuf> {
    let claude = var("CLAUDE_CONFIG_DIR").filter(|p| var("RUNE_DIRS_ROOT").is_none() && p.is_absolute());
    let home = home();
    let claude = claude.or_else(|| home.as_ref().map(|h| h.join(".claude")));
    [claude, home.map(|h| h.join(".agents"))].into_iter().flatten().map(|d| d.join("skills")).collect()
}

fn look(folder: &Path) -> Result<Copy> {
    let path = folder.join(NAME).join(FILE);
    let state = match fsio::read_opt(&path)? {
        None => State::Missing,
        Some(t) if t == copy_text() => State::Current,
        Some(t) if kept(&t) => State::Outdated,
        Some(_) => State::Theirs,
    };
    Ok(Copy { path, state })
}

/// What is in each of `folders` now.
pub fn status(folders: &[PathBuf]) -> Result<Vec<Copy>> {
    folders.iter().map(|f| look(f)).collect()
}

/// What [`install`] finds in `folders`, or its refusal: nothing is written.
pub fn could_install(folders: &[PathBuf], theirs: Theirs) -> Result<Vec<Copy>> {
    let found = status(folders)?;
    match found.iter().find(|c| theirs == Theirs::Refuse && c.state == State::Theirs) {
        Some(theirs) => Err(Error::Theirs(theirs.path.clone())),
        None => Ok(found),
    }
}

/// Puts this version's skill in each of `folders`.
pub fn install(folders: &[PathBuf], theirs: Theirs) -> Result<Vec<Copy>> {
    could_install(folders, theirs)?.into_iter().map(|c| if c.state == State::Current { Ok(c) } else { write(c) }).collect()
}

/// Brings the copies installed before up to this version, and adds none.
pub fn refresh(folders: &[PathBuf]) -> Result<Vec<Copy>> {
    status(folders)?.into_iter().map(|c| if c.state == State::Outdated { write(c) } else { Ok(c) }).collect()
}

fn write(c: Copy) -> Result<Copy> {
    if let Some(dir) = c.path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| Error::io(dir, e))?;
    }
    fsio::write_atomic(&c.path, copy_text().as_bytes())?;
    Ok(Copy { state: State::Current, ..c })
}

/// Removes the copies, and each one's folder when nothing else is in it. The person's own file
/// stays.
pub fn remove(folders: &[PathBuf]) -> Result<Vec<Copy>> {
    status(folders)?
        .into_iter()
        .map(|c| {
            if !matches!(c.state, State::Current | State::Outdated) {
                return Ok(c);
            }
            std::fs::remove_file(&c.path).map_err(|e| Error::io(&c.path, e))?;
            if let Some(dir) = c.path.parent()
                && let Err(e) = std::fs::remove_dir(dir)
                && e.kind() != std::io::ErrorKind::DirectoryNotEmpty
            {
                return Err(Error::io(dir, e));
            }
            Ok(Copy { state: State::Missing, ..c })
        })
        .collect()
}
