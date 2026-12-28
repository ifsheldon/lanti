//! The command line and the skill for AI agents, installed from the welcome and Settings
//! ▸ General (spec 11.4).
//!
//! The macOS app carries the command (`Contents/Helpers`), and installing it makes a link to it in
//! `~/.local/bin`: the app and the command are then always the same version. Linux's and Windows'
//! installers put the command on the PATH themselves, so only the skill is offered there. The skill
//! is `lanti_skill`'s, which `skill install` puts in the same places.
//!
//! Everything here is off the main thread: what a terminal finds is asked of the person's shell,
//! which reads its settings first (0.05 to 1 s).

use crate::library::backend::jobs::guarded;
use crate::library::notice::{self, Action};
use crate::library::{errors, first_run};
use crate::app::App;
use lanti_skill as skill;
use reader_i18n::t;
use rune::{El, Tx, col, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Mutex;

/// The command in this copy of the app, and what a terminal makes of it.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(target_os = "macos"), expect(dead_code, reason = "only macOS's app carries the command"))]
enum Command {
    /// This copy doesn't carry it: nothing is offered.
    Absent,
    /// The app runs from a disk image, or where macOS put it aside (App Translocation): a link to
    /// it would soon point at nothing.
    Move,
    Missing,
    /// Linked, and a terminal runs it (or its PATH couldn't be asked).
    Ready,
    /// Linked, but its folder isn't on the shell's PATH: the line that adds it, and where it goes.
    NotOnPath { line: String, file: &'static str },
    /// Linked, but a terminal finds this one first.
    Other { path: PathBuf, version: String },
}

/// One of the two things that can be installed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tool {
    Command,
    Skill,
}

#[derive(Clone, Debug, Default)]
struct Found {
    command: Option<Command>,
    skill: Vec<skill::Copy>,
}

/// Something to do off the main thread.
struct Job {
    /// The tools it installs or removes; none for a look alone.
    tools: Vec<Tool>,
    /// The welcome's install: the library says so if it needs the person.
    tell: bool,
    run: fn(Tool) -> Result<(), String>,
}

struct Shared {
    found: Option<Found>,
    /// A job is running.
    busy: bool,
    /// The tools being changed, by it or by those waiting.
    changing: Vec<Tool>,
    waiting: VecDeque<Job>,
    failed: Vec<(Tool, String)>,
    /// The welcome's install is done.
    tell: bool,
}

static SHARED: Mutex<Shared> = Mutex::new(Shared { found: None, busy: false, changing: Vec::new(), waiting: VecDeque::new(), failed: Vec::new(), tell: false });
/// A job ended: the rows in Settings say what it left.
static NEWS: crate::windows::News = crate::windows::News::new();

fn shared() -> std::sync::MutexGuard<'static, Shared> {
    SHARED.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Runs `job` on a thread, then looks at what is there and shows it. One at a time: what the person
/// asked for while another runs (the welcome's first look can wait seconds for the shell) is done
/// after it.
fn work(job: Job) {
    {
        let mut sh = shared();
        // Every job ends in a look.
        if sh.busy && job.tools.is_empty() {
            return;
        }
        sh.changing.extend(&job.tools);
        sh.waiting.push_back(job);
        if std::mem::replace(&mut sh.busy, true) {
            return;
        }
    }
    let spawned = crate::background::spawn("library-tools", || {
        while let Some(job) = next() {
            let failed: Vec<(Tool, String)> = job.tools.iter().filter_map(|t| guarded(|| (job.run)(*t)).unwrap_or_else(|e| Err(errors::why(&e))).err().map(|e| (*t, e))).collect();
            for (tool, why) in &failed {
                tracing::warn!("couldn't change the {tool:?}: {why}");
            }
            // Nothing to offer, rather than a look again on every frame.
            let found = guarded(look).unwrap_or_default();
            let mut sh = shared();
            sh.found = Some(found);
            sh.changing.drain(..job.tools.len());
            sh.failed.retain(|(t, _)| !job.tools.contains(t));
            sh.failed.extend(failed);
            sh.tell |= job.tell;
            drop(sh);
            NEWS.tell();
            crate::library::wake();
        }
    });
    if let Err(e) = spawned {
        tracing::warn!("can't look at the command line and skill: {e}");
        let mut sh = shared();
        sh.busy = false;
        sh.changing.clear();
        sh.waiting.clear();
    }
}

/// The next job; without one, the thread ends.
fn next() -> Option<Job> {
    let mut sh = shared();
    let job = sh.waiting.pop_front();
    sh.busy = job.is_some();
    drop(sh);
    job
}

fn only_look() {
    work(Job { tools: Vec::new(), tell: false, run: |_| Ok(()) });
}

fn look() -> Found {
    let skill = skill::status(&skill::folders()).unwrap_or_else(|e| {
        tracing::warn!("can't look for the skill: {e}");
        Vec::new()
    });
    Found { command: Some(system::state()), skill }
}

fn skill_why(e: &skill::Error) -> String {
    match e {
        skill::Error::Theirs(p) => t::library_tools_skill_theirs(first_run::shown_path(p)),
        skill::Error::File(e) => errors::why_at(e),
    }
}

fn install(tool: Tool) -> Result<(), String> {
    match tool {
        Tool::Command => system::link(),
        Tool::Skill => skill::install(&skill::folders(), skill::Theirs::Refuse).map(drop).map_err(|e| skill_why(&e)),
    }
}

fn remove(tool: Tool) -> Result<(), String> {
    match tool {
        Tool::Command => system::unlink(),
        Tool::Skill => skill::remove(&skill::folders()).map(drop).map_err(|e| skill_why(&e)),
    }
}

/// The welcome's switch was on: both, and a notice only when the person has something
/// to do.
pub fn install_all() {
    let run = |tool| if tool == Tool::Command && matches!(system::state(), Command::Absent | Command::Move) { Ok(()) } else { install(tool) };
    work(Job { tools: vec![Tool::Skill, Tool::Command], tell: true, run });
}

/// As a released app starts: what an earlier version installed brought up to this one. A build
/// from source leaves the installed ones alone.
pub fn start() {
    if option_env!("READER_RELEASE_BUILD").is_none() || !crate::library::ON_DISK {
        return;
    }
    let spawned = crate::background::spawn("library-tools", || {
        if let Err(e) = skill::refresh(&skill::folders()) {
            tracing::warn!("couldn't update the skill: {e}");
        }
        system::relink();
    });
    if let Err(e) = spawned {
        tracing::warn!("couldn't update the skill: {e}");
    }
}

/// Whether a job ended; after the welcome's install, with a notice when a step is left to the person.
pub fn poll(s: &mut App) -> bool {
    let news = NEWS.take();
    let words = {
        let mut sh = shared();
        if !std::mem::take(&mut sh.tell) {
            return news;
        }
        match sh.found.as_ref().and_then(|f| f.command.as_ref()) {
            _ if !sh.failed.is_empty() => t::library_tools_notice_failed().to_string(),
            Some(Command::NotOnPath { .. } | Command::Other { .. }) => t::library_tools_notice_path(command_name()),
            _ => return news,
        }
    };
    notice::show(s, words, Some(Action::Settings));
    true
}

/// The command's name: the CLI's is the app's in lower case (AGENTS.md, "Naming").
fn command_name() -> String {
    crate::brand::NAME.to_lowercase()
}

/// The welcome's checkbox.
pub fn first_run_words() -> String {
    if system::carries() { t::library_tools_start(command_name()) } else { t::library_tools_start_skill().to_string() }
}

/// Whether the skill is there, for the welcome asked for again: what was taken away since stays
/// away.
pub fn installed() -> bool {
    skill::status(&skill::folders()).is_ok_and(|all| all.iter().any(|c| c.state != skill::State::Missing))
}

/// The app is still in its disk image, so the command can't be linked. Looked at once, on a
/// thread; no, until it's known.
pub fn must_move() -> bool {
    let found = shared().found.as_ref().map(|f| f.command == Some(Command::Move));
    if found.is_none() {
        only_look();
    }
    found.unwrap_or(false)
}

/// Settings ▸ General ▸ Command line and agents.
pub fn settings(k: &Kit) -> El {
    let (found, changing, failed) = {
        let sh = shared();
        (sh.found.clone(), sh.changing.clone(), sh.failed.clone())
    };
    if found.is_none() {
        only_look();
    }
    // The shell takes a moment to answer: the rows stand meanwhile, and their buttons wait.
    let waiting = found.is_none();
    let found = found.unwrap_or_else(|| Found { command: system::carries().then_some(Command::Missing), skill: Vec::new() });
    let failed = |tool| failed.iter().find(|(t, _)| *t == tool).map(|(_, why)| why.clone());
    let small = |words: String, color| text(words).font(k.ty.small).color(color).wrap().w_full();
    let button = |tool: Tool, label: &str, key: &str, run: fn(Tool) -> Result<(), String>| {
        let b = Button::new(label.to_string()).control_size(ControlSize::Regular);
        let b = if waiting || changing.contains(&tool) { b.variant(ButtonVariant::Loading) } else { b.variant(ButtonVariant::Neutral).on_press(move |_: &mut App| work(Job { tools: vec![tool], tell: false, run })) };
        b.build(k).key(key.to_string())
    };
    let mut rows = Vec::new();
    if let Some(c) = found.command.filter(|c| *c != Command::Absent) {
        let mut about = col().w_full().gap(4.0);
        let mut buttons = row().gap(8.0);
        about = about.child(match &c {
            Command::Move => small(t::library_tools_command_move(crate::i18n::display_name()), k.c.text_muted),
            Command::Ready => small(t::library_tools_command_ready().to_string(), k.c.text_muted),
            Command::NotOnPath { file, .. } => small(t::library_tools_command_path(shown_dir(), *file), k.c.text_muted),
            Command::Other { path, version } => small(t::library_tools_command_other(path.display().to_string(), version), k.c.text_muted),
            Command::Missing | Command::Absent => small(t::library_tools_command_about(shown_dir()), k.c.text_muted),
        });
        if let Command::NotOnPath { line, .. } = &c {
            about = about.child(text(line.clone()).font(k.ty.mono).color(k.c.text_base).wrap_anywhere().w_full().selectable(true).selection_color(k.selection()).dir(rune::Direction::Ltr));
            let line = line.clone();
            let copy = Button::new(t::library_tools_copy_line()).variant(ButtonVariant::Neutral).control_size(ControlSize::Regular).on_press(move |_: &mut App, tx: &mut Tx| tx.copy(line.clone()));
            buttons = buttons.child(copy.build(k).key("tools-copy-line"));
        }
        if let Some(why) = failed(Tool::Command) {
            about = about.child(small(why, k.c.danger.fg));
        }
        buttons = buttons.children(match c {
            Command::Move | Command::Absent => None,
            Command::Missing => Some(button(Tool::Command, t::library_tools_install(), "tools-command", install)),
            _ => Some(button(Tool::Command, t::library_tools_remove(), "tools-command", remove)),
        });
        rows.push(crate::settings::setting_with(k, "tools-command", &t::library_tools_command(command_name()), Some(about), Some(buttons)));
    }
    let installed = !found.skill.is_empty() && found.skill.iter().all(|c| c.state == skill::State::Current);
    let dirs = skill::folders().iter().map(|p| first_run::shown_path(p)).collect::<Vec<_>>();
    let mut about = col().w_full().gap(4.0).child(small(t::library_tools_skill_about(dirs.first().map_or("", |d| d), dirs.last().map_or("", |d| d)), k.c.text_muted));
    if let Some(why) = failed(Tool::Skill) {
        about = about.child(small(why, k.c.danger.fg));
    }
    let control = if installed { button(Tool::Skill, t::library_tools_remove(), "tools-skill", remove) } else { button(Tool::Skill, t::library_tools_install(), "tools-skill", install) };
    rows.push(crate::settings::setting_with(k, "tools-skill", t::library_tools_skill(), Some(about), Some(control)));
    crate::settings::section(k, "tools", Some(t::library_tools()), rows)
}

fn shown_dir() -> String {
    system::bin_dir().map_or_default(|d| first_run::shown_path(&d))
}

#[cfg(not(target_os = "macos"))]
mod system {
    //! The installers put the command on the PATH; the app has nothing to add.
    use super::Command;
    use std::path::PathBuf;

    pub fn carries() -> bool {
        false
    }
    pub fn bin_dir() -> Option<PathBuf> {
        None
    }
    pub fn state() -> Command {
        Command::Absent
    }
    pub fn link() -> Result<(), String> {
        Ok(())
    }
    pub fn unlink() -> Result<(), String> {
        Ok(())
    }
    pub fn relink() {}
}

#[cfg(target_os = "macos")]
mod system {
    use super::Command;
    use reader_i18n::t;
    use std::ffi::OsStr;
    use std::path::{Path, PathBuf};

    /// Where the bundle has it (`scripts/bundle-macos.sh`). Not `Contents/MacOS`: the app's own
    /// executable there differs only in case, and a Mac's disk usually ignores case.
    const IN_BUNDLE: &str = "Contents/Helpers";
    /// The command inside this app.
    fn bundled() -> Option<PathBuf> {
        let exe = std::env::current_exe().ok()?;
        let path = exe.ancestors().nth(3)?.join(IN_BUNDLE).join(super::command_name());
        path.is_file().then_some(path)
    }

    pub fn carries() -> bool {
        bundled().is_some_and(|p| !passing(&p))
    }

    /// Whether the app is where it won't stay: macOS's copy of a downloaded app that wasn't moved,
    /// or a mounted disk image.
    fn passing(p: &Path) -> bool {
        p.components().any(|c| c.as_os_str() == "AppTranslocation") || p.starts_with("/Volumes")
    }

    /// `~/.local/bin`: the person's own, so no administrator is needed (`/usr/local/bin` does).
    pub fn bin_dir() -> Option<PathBuf> {
        lanti_skill::home().map(|h| h.join(".local/bin"))
    }

    fn link_path() -> Option<PathBuf> {
        bin_dir().map(|d| d.join(super::command_name()))
    }

    /// Whether a link's target is the command in some copy of this app.
    fn ours(target: &Path) -> bool {
        target.ends_with(Path::new(IN_BUNDLE).join(super::command_name()))
    }

    pub fn state() -> Command {
        let Some(target) = bundled() else { return Command::Absent };
        if passing(&target) {
            return Command::Move;
        }
        if link_path().and_then(|l| std::fs::read_link(l).ok()).is_none_or(|t| t != target) {
            return Command::Missing;
        }
        terminal(&target)
    }

    /// Links the command. A link to another copy of the app gives way; anything else there is the
    /// person's.
    pub fn link() -> Result<(), String> {
        let (Some(target), Some(link)) = (bundled(), link_path()) else { return Ok(()) };
        if std::fs::symlink_metadata(&link).is_ok() && !std::fs::read_link(&link).is_ok_and(|t| ours(&t)) {
            return Err(t::library_tools_command_taken(crate::library::first_run::shown_path(&link)));
        }
        let why = |e| crate::library::errors::why_io(&link, e);
        if let Some(dir) = link.parent() {
            std::fs::create_dir_all(dir).map_err(why)?;
        }
        // Made beside it and renamed over it, so a command running meanwhile always finds one.
        let new = link.with_file_name(format!(".{}.{}", super::command_name(), std::process::id()));
        std::os::unix::fs::symlink(&target, &new).and_then(|()| std::fs::rename(&new, &link)).map_err(why)
    }

    pub fn unlink() -> Result<(), String> {
        let Some(link) = link_path().filter(|l| std::fs::read_link(l).is_ok_and(|t| ours(&t))) else { return Ok(()) };
        std::fs::remove_file(&link).map_err(|e| crate::library::errors::why_io(&link, e))
    }

    /// The app was moved since the command was linked: the link follows it.
    pub fn relink() {
        let lost = link_path().and_then(|l| std::fs::read_link(l).ok()).is_some_and(|t| ours(&t) && !t.exists());
        if lost
            && carries()
            && let Err(why) = link()
        {
            tracing::warn!("couldn't link the command again: {why}");
        }
    }

    /// What a new terminal runs for the command's name.
    fn terminal(target: &Path) -> Command {
        let shell = std::env::var_os("SHELL").filter(|s| !s.is_empty()).map_or_else(|| PathBuf::from("/bin/zsh"), PathBuf::from);
        let Some(path) = crate::terminal::path(&shell) else { return Command::Ready };
        let name = super::command_name();
        let Some(first) = std::env::split_paths(&path).map(|d| d.join(&name)).find(|p| p.is_file()) else { return not_on_path(&shell) };
        if first.canonicalize().ok() == target.canonicalize().ok() {
            return Command::Ready;
        }
        let version = crate::terminal::output(std::process::Command::new(&first).arg("--version")).map_or_default(|v| v.trim().trim_prefix(&name).trim().to_string());
        Command::Other { path: first, version: if version.is_empty() { "?".into() } else { version } }
    }

    fn not_on_path(shell: &Path) -> Command {
        let export = r#"export PATH="$HOME/.local/bin:$PATH""#;
        let (line, file) = match shell.file_name().and_then(OsStr::to_str) {
            Some("fish") => ("fish_add_path ~/.local/bin", "~/.config/fish/config.fish"),
            Some("zsh") => (export, "~/.zshrc"),
            Some("bash") => (export, "~/.bash_profile"),
            _ => (export, "~/.profile"),
        };
        Command::NotOnPath { line: line.to_string(), file }
    }
}
