//! What the welcome (`welcome`) and Settings both set (spec 10.1): where the library goes (the
//! documents folder's `<app name>`) and the person's name for their annotations (empty, never the
//! account's name). A folder that is a project already is used as it is (another computer's,
//! synced), and the button says so.
//!
//! Also here: the not-found screen (the global project's folder gone: a drive not mounted), and
//! the library's settings: the name, which Settings ▸ General shows again under Library, and where
//! a drop on another project leaves the library and whether copies and links are explained before
//! one is made (`links`), which only Settings has.

#[cfg(target_arch = "wasm32")]
pub mod sample;
pub mod tour;
pub mod welcome;

use super::backend::jobs::Job;
use super::sidebar::projects::{self, Refused};
use super::{errors, links};
use crate::app::App;
use crate::tokens;
use lanti_library::Error;
use lanti_library::registry::{AsGlobal, Damaged};
use lanti_library::transfer::Mode;
use reader_i18n::t;
use rune::{Align, El, TextEdit, Tx, col, row, text, text_input};
use rune_kit::{Button, ButtonVariant, Kit, Switch};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// The settings file's keys (spec 10.1: "two entries in the settings file"). The name is what
/// annotations made here are signed with.
pub const NAME_KEY: &str = "annotation-name";
/// After files are dropped on another project in the sidebar: `switch` to it (the default) or
/// `stay` on the open one (`ingest::drop_on_project`). Not part of the welcome.
pub const DROP_KEY: &str = "library.drop-other-project";

/// The most characters of the name: every annotation carries it, so a text pasted there by mistake
/// would be in the file as many times.
pub(super) const NAME_MAX: usize = 100;

/// Settings' name field.
const SETTINGS_NAME: &str = "settings-annotation-name";
/// The column's width: the paragraphs' measure (visual.md 4: 64 Latin or 36 CJK characters).
const W: f32 = 460.0;

/// The name annotations made in the app are signed with (Settings, or the welcome), if
/// the person gave one.
pub fn user_name() -> Option<String> {
    crate::config::string(NAME_KEY).map(|n| n.trim().chars().take(NAME_MAX).collect::<String>()).filter(|n| !n.is_empty())
}

/// Whether dropping files on another project goes to it (anything but `stay`, so a value this
/// version doesn't know keeps the default).
pub fn drop_switches() -> bool {
    crate::config::string(DROP_KEY).as_deref() != Some("stay")
}

fn set_drop_switches(on: bool) {
    crate::config::set(DROP_KEY, Some(if on { "switch" } else { "stay" }));
}

pub(super) fn set_name(name: &str) {
    let name = name.trim();
    crate::config::set(NAME_KEY, (!name.is_empty()).then(|| name.to_string()));
}

pub struct Form {
    /// The welcome's screen, once it's past the first or asked for again (`welcome::up`).
    pub at: Option<welcome::Screen>,
    /// Asked for from the menu, over a library there is.
    pub again: bool,
    /// Skipped: only the folder is still asked.
    pub short: bool,
    /// The library was made here, not found.
    pub fresh: bool,
    /// The folder's field; its default filled in when the screen first shows.
    pub folder: TextEdit,
    /// How many papers the folder picked has, when it's a library already.
    pub papers: Option<usize>,
    /// They are being counted: a big folder on a slow disk takes its time.
    pub counting: Option<Job<usize>>,
    /// The library being made there.
    pub making: Option<Making>,
    pub name: TextEdit,
    /// Make this the app that opens PDFs. Off: the default app is the person's own business, not
    /// something a Return changes on its way.
    pub pdf: bool,
    /// Open reference files with it too (`default_files`). Off, for the same reason.
    pub files: bool,
    /// Install the command line and the agents' skill (`cli_and_skill`).
    pub tools: bool,
    /// Go on in the background for the browser's sake (`resident`). Off: it starts with the system.
    pub stay: bool,
    /// Why the folder couldn't be used, under its field, and whether System Settings can help
    /// (`projects::Refused`).
    pub error: Option<Refused>,
    /// Settings' name field.
    pub settings_name: TextEdit,
}

/// The folder at `dir` on its way to being the library.
pub struct Making {
    dir: PathBuf,
    /// It was a project already.
    had: bool,
    job: Job<Result<(), Error>>,
}

impl Default for Form {
    fn default() -> Form {
        let name = TextEdit::new(user_name().unwrap_or_default());
        let folder = TextEdit::new(default_folder().map_or_default(|p| shown_path(&p)));
        let mut f = Form { at: None, again: false, short: false, fresh: false, folder, papers: None, counting: None, making: None, name: name.clone(), pdf: false, files: false, tools: true, stay: false, error: None, settings_name: name };
        welcome::start(&mut f);
        f
    }
}

/// The documents folder's `<app name>` (spec 10.1).
fn default_folder() -> Option<PathBuf> {
    lanti_files::dirs::documents_dir().map(|d| d.join(crate::brand::NAME))
}

fn home() -> Option<PathBuf> {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from)
}

/// A folder as the field shows it: one in the home folder starts with `~` (as typed back).
pub(super) fn shown_path(p: &Path) -> String {
    match home().as_deref().and_then(|h| p.strip_prefix(h).ok()) {
        Some(rest) if !cfg!(windows) => Path::new("~").join(rest).display().to_string(),
        _ => p.display().to_string(),
    }
}

/// The folder typed, `~` as the home folder.
fn typed_folder(s: &App) -> Option<PathBuf> {
    let text = s.library.first.folder.text.trim();
    if text.is_empty() {
        return None;
    }
    let p = match (text.strip_prefix("~/").or_else(|| text.strip_prefix("~\\")), home()) {
        (Some(rest), Some(h)) => h.join(rest),
        (None, Some(h)) if text == "~" => h,
        _ => PathBuf::from(text),
    };
    Some(std::path::absolute(&p).unwrap_or(p))
}

fn is_project(p: &Path) -> bool {
    p.join(crate::brand::PROJECT_FILE).is_file()
}

/// Whether the folder typed is a library already.
pub(super) fn existing(s: &App) -> bool {
    typed_folder(s).is_some_and(|p| is_project(&p))
}

/// The folder's project made or taken, and made the global one, the library behind the welcome: true
/// when it is that already, else the welcome goes on once it's done (`made`). A folder that can't
/// be used says why under it.
pub(super) fn complete(s: &mut App) -> bool {
    if s.library.first.making.is_some() {
        return false;
    }
    let Some(dir) = typed_folder(s) else {
        s.library.first.error = Some(Refused { words: t::library_choose_a_folder().to_string(), settings: false });
        return false;
    };
    let had = is_project(&dir);
    // Back and on again, or asked for again: nothing to change.
    if had && s.library.global.as_ref() == Some(&dir) {
        return true;
    }
    // The welcome has said that the list of projects doesn't read.
    let damaged = if s.library.backend.known().unread { Damaged::PutAside } else { Damaged::Refuse };
    let to = dir.clone();
    let job = Job::spawn("library-project", move || projects::use_folder(&to, AsGlobal::Always, damaged));
    s.library.first.making = Some(Making { dir, had, job });
    false
}

/// The library is there, or it couldn't be made.
fn made(s: &mut App, dir: PathBuf, had: bool, r: Result<(), Error>, tx: &mut Tx) {
    if let Err(e) = r {
        tracing::warn!("couldn't set up the library at {}: {e}", dir.display());
        s.library.backend.refuse();
        let words = || if !had && cant_be_made(&e, &dir) { t::library_cant_make_folder().to_string() } else { t::library_couldnt_make(errors::why(&e)) };
        s.library.first.error = Some(Refused::new(&e, &dir).unwrap_or_else(|| Refused { words: words(), settings: false }));
        return;
    }
    s.library.first.fresh = !had;
    s.library.first.error = None;
    // What was typed since isn't where it is.
    s.library.first.folder = TextEdit::new(shown_path(&dir));
    projects::added(s, dir);
    welcome::placed(s, tx);
}

/// `dir`, or what is to be in it, couldn't be made for where it is or what it's called. Not found is
/// said of it too: Windows says that of a name with characters no name may have, and of a drive
/// that isn't there.
fn cant_be_made(e: &Error, dir: &Path) -> bool {
    let kind = e.os_error.map(|n| std::io::Error::from_raw_os_error(n).kind());
    matches!(kind, Some(ErrorKind::NotFound | ErrorKind::InvalidFilename | ErrorKind::NotADirectory)) && e.path.as_ref().is_some_and(|p| p.starts_with(dir))
}

pub(super) fn change(_s: &mut App, tx: &mut Tx) {
    let options = rune::FileDialogOptions { title: t::library_choose_folder_title().into(), ..Default::default() };
    crate::files::ask_folder(tx, options, |s, dir, _tx| {
        s.library.first.folder = TextEdit::new(shown_path(&dir));
        s.library.first.error = None;
        // Only a folder picked is looked into: macOS asks about reading one that was typed, and
        // that question waits for Continue.
        s.library.first.papers = None;
        s.library.first.counting = is_project(&dir).then(|| Job::spawn("library-count", move || lanti_library::Project::open(&dir, crate::brand::PROJECT_FILE).map_or(0, |p| lanti_library::scan::count(&p))));
    });
}

/// The folder's papers counted, or the library made there.
pub(super) fn poll(s: &mut App, tx: &mut Tx) -> bool {
    let f = &mut s.library.first;
    let counted = f.counting.as_ref().and_then(Job::poll);
    if let Some(n) = &counted {
        f.counting = None;
        f.papers = Some(n.as_ref().copied().unwrap_or(0));
    }
    let Some(r) = f.making.as_ref().and_then(|m| m.job.poll()) else { return counted.is_some() };
    if let Some(m) = f.making.take() {
        made(s, m.dir, m.had, r.flatten(), tx);
    }
    true
}

/// A field as the library's others: 28 high, the base fill, the control outline (the danger
/// colour while it's wrong).
pub(super) fn field(edit: &TextEdit, key: &str, label: &str, wrong: bool, k: &Kit) -> El {
    let c = &k.c;
    text_input(edit, k.ty.ui)
        .key(key)
        .single_line()
        .max_len(4096)
        .label(label.to_string())
        .h(28.0)
        .px(8.0)
        .py(4.0)
        .radius(k.radius.md)
        .fill(c.bg_base)
        .border(1.0, if wrong { c.danger.fg } else { c.border_base })
        .color(c.text_base)
        .caret(c.text_base, k.selection())
}

pub(super) fn label(words: &str, k: &Kit) -> El {
    text(words.to_string()).font(k.ty.ui_medium).color(k.c.text_strong)
}

pub(super) fn about(words: &str, k: &Kit) -> El {
    text(words.to_string()).font(k.ty.small).color(k.c.text_muted).wrap().w_full()
}

/// Try again: the project that couldn't be read, read again.
pub fn retry(k: &Kit) -> El {
    let retry = Button::new(t::library_try_again()).variant(ButtonVariant::Submit).on_press(|s: &mut App, _tx: &mut Tx| {
        if let Some(p) = s.library.current.clone() {
            s.library.open(p);
        }
    });
    retry.build(k).key("library-retry")
}

/// The global project's folder isn't there (spec 10.1): its path, Try again, and another place
/// (the welcome isn't shown again).
pub fn missing(path: &Path, k: &Kit, dark: bool) -> El {
    let tk = tokens::tokens(dark);
    let other = Button::new(t::library_choose_location()).variant(ButtonVariant::Neutral).on_press(|s: &mut App, tx: &mut Tx| {
        let global = s.library.current.is_some() && s.library.current == s.library.global;
        super::choose_folder(s, tx, global);
    });
    let other = other.build(k).key("library-choose-location");
    col()
        .key("library-missing")
        .w_full()
        .grow(1.0)
        .fill(tk.bg_surface)
        .center()
        .gap(8.0)
        .px(24.0)
        .child(text(t::library_not_found().to_string()).font(rune::TextStyle::new(20.0, 600.0).lh(28.0)).color(tk.text_strong).wrap().align(Align::Center).max_w(W))
        .child(text(t::library_not_found_about().to_string()).font(k.ty.ui).color(tk.text_muted).wrap().align(Align::Center).max_w(W))
        .child(text(path.display().to_string()).font(k.ty.mono).color(tk.text_muted).wrap_anywhere().align(Align::Center).max_w(W).selectable(true).selection_color(k.selection()))
        .child(row().gap(8.0).mt(8.0).child(other).child(retry(k)))
}

/// Settings ▸ General ▸ Library: the name, where a drop on another project leaves the library, and
/// whether copies and links are explained.
pub fn settings(s: &App, k: &Kit) -> El {
    let name = field(&s.library.first.settings_name, SETTINGS_NAME, t::library_your_name_short(), false, k)
        .w(220.0)
        .max_len(NAME_MAX)
        .on_edit(|s: &mut App| &mut s.library.first.settings_name)
        .on_submit(|s: &mut App, tx: &mut Tx| {
            set_name(&s.library.first.settings_name.text);
            tx.blur();
        })
        .on_focus_change(|s: &mut App, on: bool, _tx: &mut Tx| {
            if !on {
                set_name(&s.library.first.settings_name.text);
            }
        });
    let follow = drop_switches();
    let follow = Switch::new(follow).label(t::library_follow_drop()).hide_label().on_toggle(move |_: &mut App| set_drop_switches(!follow)).build(crate::chrome::switch_kit(k.dark)).key("library-follow-drop-switch");
    let explain = |mode: Mode, key: &'static str, label: &str| {
        let on = links::explains(mode);
        Switch::new(on).label(label.to_string()).hide_label().on_toggle(move |_: &mut App| links::set_explains(mode, !on)).build(crate::chrome::switch_kit(k.dark)).key(key)
    };
    let rows = [
        crate::settings::setting(k, "annotation-name", t::library_your_name_short(), Some(t::library_your_name_about()), Some(name)),
        crate::settings::setting(k, "drop-other-project", t::library_follow_drop(), Some(t::library_follow_drop_about()), Some(follow)),
        crate::settings::setting(k, "explain-copies", t::library_explain_copies(), Some(t::library_explain_copies_about()), Some(explain(Mode::Copy, "library-explain-copies-switch", t::library_explain_copies()))),
        crate::settings::setting(k, "explain-links", t::library_explain_links(), Some(t::library_explain_links_about()), Some(explain(Mode::Link, "library-explain-links-switch", t::library_explain_links()))),
    ];
    #[cfg(not(target_arch = "wasm32"))]
    let rows = rows.into_iter().chain(super::backend::connector::settings(k));
    crate::settings::section(k, "library", Some(t::library_tab()), rows.into_iter().collect())
}
