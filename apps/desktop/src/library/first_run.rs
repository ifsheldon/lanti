//! The first-run screen (spec 10.1): one screen in the library tab while there is no global
//! project, in the table's place, never a dialog and never in the way of a PDF the app was opened
//! with. Every field has its default, so Return alone finishes: where the library goes (the
//! documents folder's `<app name>`), the person's name for their annotations (empty, never the
//! account's name), whether dropped PDFs go to the recogniser, and whether the command line and
//! the agents' skill are installed (`tools`). A folder that is a project
//! already is used as it is (another computer's, synced), and the button says so.
//!
//! Also here: the not-found screen (the global project's folder gone: a drive not mounted), and
//! the library's settings: the two above, which Settings ▸ General shows again under Library,
//! and where a drop on another project leaves the library and whether copies and links are
//! explained before one is made (`links`), which only Settings has.

use super::projects::Refused;
use crate::app::App;
use crate::privacy::{self, Pane};
use crate::tokens;
use lanti_library::transfer::Mode;
use reader_i18n::t;
use rune::{Align, El, TextEdit, Tx, col, el, row, text, text_input};
use rune_kit::{Button, ButtonVariant, Kit, Switch};
use std::path::{Path, PathBuf};

/// The settings file's keys (spec 10.1: "two entries in the settings file"). The name is what
/// annotations made here are signed with.
pub const NAME_KEY: &str = "annotation-name";
pub const RECOGNIZE_KEY: &str = "library.recognize-pdfs";
/// After files are dropped on another project in the sidebar: `switch` to it (the default) or
/// `stay` on the open one (`ingest::drop_on_project`). Not part of the first-run screen.
pub const DROP_KEY: &str = "library.drop-other-project";

const FOLDER: &str = "first-run-folder";
const NAME: &str = "first-run-name";
/// Settings' name field.
const SETTINGS_NAME: &str = "settings-annotation-name";
/// The column's width: the paragraphs' measure (visual.md 4: 64 Latin or 36 CJK characters).
const W: f32 = 460.0;

/// The name annotations made in the app are signed with (Settings, or the first-run screen), if
/// the person gave one.
pub fn user_name() -> Option<String> {
    crate::config::string(NAME_KEY).map(|n| n.trim().to_string()).filter(|n| !n.is_empty())
}

/// Whether dropped PDFs go to the recogniser (on unless switched off).
pub fn recognize() -> bool {
    crate::config::switch(RECOGNIZE_KEY).unwrap_or(true)
}

/// Whether dropping files on another project goes to it (anything but `stay`, so a value this
/// version doesn't know keeps the default).
pub fn drop_switches() -> bool {
    crate::config::string(DROP_KEY).as_deref() != Some("stay")
}

fn set_drop_switches(on: bool) {
    // Only what differs from the default is written.
    crate::config::set(DROP_KEY, (!on).then(|| "stay".to_string()));
}

fn set_recognize(on: bool) {
    // Only what differs from the default is written.
    crate::config::set(RECOGNIZE_KEY, (!on).then_some(false));
}

fn set_name(name: &str) {
    let name = name.trim();
    crate::config::set(NAME_KEY, (!name.is_empty()).then(|| name.to_string()));
}

pub struct Form {
    /// The folder's field; its default filled in when the screen first shows.
    pub folder: TextEdit,
    pub name: TextEdit,
    pub recognize: bool,
    /// Install the command line and the agents' skill (`tools`).
    pub tools: bool,
    /// Why the folder couldn't be used, under its field, and whether System Settings can help
    /// (`projects::Refused`).
    pub error: Option<Refused>,
    /// Settings' name field.
    pub settings_name: TextEdit,
}

impl Default for Form {
    fn default() -> Form {
        Form { folder: TextEdit::new(default_folder().map_or_default(|p| shown_path(&p))), name: TextEdit::new(""), recognize: true, tools: true, error: None, settings_name: TextEdit::new(user_name().unwrap_or_default()) }
    }
}

/// The documents folder's `<app name>` (spec 10.1).
fn default_folder() -> Option<PathBuf> {
    lanti_library::dirs::documents_dir().map(|d| d.join(crate::brand::NAME))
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

/// Get started (or Use this library): the project made or taken, made the global one, the two
/// settings kept, and on to the empty library. A folder that can't be used says why under it.
pub fn complete(s: &mut App, _tx: &mut Tx) {
    let Some(dir) = typed_folder(s) else {
        s.library.first.error = Some(Refused { words: t::library_choose_a_folder().to_string(), settings: false });
        return;
    };
    if let Err(e) = super::use_folder(&dir, true) {
        tracing::warn!("couldn't set up the library at {}: {e}", dir.display());
        s.library.first.error = Some(Refused::new(&e, &dir).unwrap_or_else(|| Refused { words: t::library_couldnt_make(super::why::why(&e)), settings: false }));
        return;
    }
    let f = &mut s.library.first;
    set_name(&f.name.text);
    set_recognize(f.recognize);
    if f.tools {
        super::tools::install_all();
    }
    f.settings_name = TextEdit::new(user_name().unwrap_or_default());
    f.error = None;
    s.library.back.read_registry();
    s.library.take_projects();
    super::switch(s, dir);
}

fn change(_s: &mut App, tx: &mut Tx) {
    let options = rune::FileDialogOptions { title: t::library_choose_folder_title().into(), ..Default::default() };
    tx.open_folder(options, |s: &mut App, result, _tx| {
        if let Ok(Some(dir)) = result {
            s.library.first.folder = TextEdit::new(shown_path(&dir));
            s.library.first.error = None;
        }
    });
}

/// A field as the library's others: 28 high, the base fill, the control outline (the danger
/// colour while it's wrong).
fn field(edit: &TextEdit, key: &str, label: &str, wrong: bool, k: &Kit) -> El {
    let c = &k.c;
    text_input(edit, k.ty.ui)
        .key(key)
        .single_line()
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

/// The screen, in the table's place.
pub fn screen(s: &App, k: &Kit, dark: bool) -> El {
    let tk = tokens::tokens(dark);
    let f = &s.library.first;
    let existing = typed_folder(s).is_some_and(|p| is_project(&p));
    let folder = field(&f.folder, FOLDER, t::library_location(), f.error.is_some(), k)
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .on_edit(|s: &mut App| &mut s.library.first.folder)
        .on_input_change(|s: &mut App, _tx: &mut Tx| s.library.first.error = None)
        .on_submit(complete);
    let change = Button::new(t::library_change()).variant(ButtonVariant::Neutral).on_press(change).build(k).key("first-run-change");
    let mut place = col().key("first-run-place").w_full().gap(8.0).child(label(t::library_location(), k)).child(row().w_full().gap(8.0).center_y().child(folder).child(change));
    place = match &f.error {
        Some(e) => place.child(crate::chrome::inline_error("first-run-error", e.words.clone(), k)).children(e.settings.then(|| row().child(privacy::button(Pane::Files, "library-system-settings", k)))),
        None => place.child(about(&t::library_location_about(lanti_library::project::DEFAULT_REFS), k)),
    };
    let name = field(&f.name, NAME, t::library_your_name(), false, k).w_full().on_edit(|s: &mut App| &mut s.library.first.name).on_submit(complete);
    let name = col().key("first-run-name-group").w_full().gap(8.0).child(label(t::library_your_name(), k)).child(name).child(about(t::library_your_name_about(), k));
    let switch = Switch::new(f.recognize)
        .label(t::library_recognize())
        .hide_label()
        .on_toggle(|s: &mut App| s.library.first.recognize.toggle())
        .build(crate::chrome::switch_kit(k.dark))
        .key("first-run-recognize");
    let recog = row().key("first-run-recognize-row").w_full().gap(12.0).items_start().child(switch).child(col().grow(1.0).shrink().min_w(0.0).gap(4.0).child(label(t::library_recognize(), k)).child(about(t::library_recognize_about(), k)));
    let go = Button::new(if existing { t::library_use_this() } else { t::library_start() }).variant(ButtonVariant::Submit).shortcut("↩").on_press(complete).build(k).key("first-run-go").default_button();
    let body = col()
        .key("first-run")
        .w_full()
        .max_w(W)
        .gap(24.0)
        .child(col().w_full().gap(8.0).child(text(t::library_welcome(crate::i18n::display_name())).font(rune::TextStyle::new(20.0, 600.0).lh(28.0)).color(tk.text_strong).wrap()).child(text(t::library_welcome_about().to_string()).font(k.ty.ui).color(tk.text_muted).wrap().w_full()))
        .child(place)
        .child(name)
        .child(recog)
        .child(super::tools::first_run_row(f.tools, k))
        .child(row().w_full().child(el().grow(1.0)).child(go));
    col().key("library-first-run").w_full().grow(1.0).min_h(0.0).fill(tk.bg_surface).scroll(rune::ScrollSpec::default()).child(col().w_full().px(24.0).py(48.0).items_center().child(body))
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
/// (the first-run screen isn't shown again).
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
        .child(text(path.display().to_string()).font(k.ty.mono).color(tk.text_muted).wrap_anywhere().align(Align::Center).max_w(W).selectable(true))
        .child(row().gap(8.0).mt(8.0).child(other).child(retry(k)))
}

/// Settings ▸ General ▸ Library: the name, the recognition switch, where a drop on another
/// project leaves the library, and whether copies and links are explained.
pub fn settings(s: &App, k: &Kit) -> El {
    let name = field(&s.library.first.settings_name, SETTINGS_NAME, t::library_your_name(), false, k)
        .w(220.0)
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
    let on = recognize();
    let switch = Switch::new(on).label(t::library_recognize()).hide_label().on_toggle(move |_: &mut App| set_recognize(!on)).build(crate::chrome::switch_kit(k.dark)).key("library-recognize-switch");
    let follow = drop_switches();
    let follow = Switch::new(follow).label(t::library_follow_drop()).hide_label().on_toggle(move |_: &mut App| set_drop_switches(!follow)).build(crate::chrome::switch_kit(k.dark)).key("library-follow-drop-switch");
    let explain = |mode: Mode, key: &'static str, label: &str| {
        let on = super::links::explains(mode);
        Switch::new(on).label(label.to_string()).hide_label().on_toggle(move |_: &mut App| super::links::set_explains(mode, !on)).build(crate::chrome::switch_kit(k.dark)).key(key)
    };
    crate::settings::section(
        k,
        "library",
        Some(t::library_tab()),
        vec![
            crate::settings::setting(k, "annotation-name", t::library_your_name_short(), Some(t::library_your_name_about()), Some(name)),
            crate::settings::setting(k, "recognize-pdfs", t::library_recognize(), Some(t::library_recognize_about()), Some(switch)),
            crate::settings::setting(k, "drop-other-project", t::library_follow_drop(), Some(t::library_follow_drop_about()), Some(follow)),
            crate::settings::setting(k, "explain-copies", t::library_explain_copies(), Some(t::library_explain_copies_about()), Some(explain(Mode::Copy, "library-explain-copies-switch", t::library_explain_copies()))),
            crate::settings::setting(k, "explain-links", t::library_explain_links(), Some(t::library_explain_links_about()), Some(explain(Mode::Link, "library-explain-links-switch", t::library_explain_links()))),
        ],
    )
}
