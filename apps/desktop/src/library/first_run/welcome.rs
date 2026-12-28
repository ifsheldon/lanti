//! The welcome (spec 10.1): a greeting, then three short screens of settings (and one that
//! offers to bring in Zotero's library, when there is one here), in the library tab
//! while there is no global project, or asked for again from the menu. Never a dialog, and never
//! in the way of a PDF the app was opened with. Return goes on, every choice has its default and
//! applies as it's made, and what's left undone when the app quits goes on from the same screen.
//! Then the tips (`tour`).
//!
//! What the screens set is Settings' own: the language (`i18n`), light or dark (`appearance`), the
//! theme colour (`theme_color`), the folder and the recognition switch (`first_run`), the default
//! PDF reader (`default_app`), the command line and the skill (`cli_and_skill`), staying in the background
//! (`resident`).

use crate::library::ingest::zotero;
use crate::library::settings::{cli_and_skill, default_files, network};
use crate::library::{Load, first_run};
use super::{about, field, label, tour};
#[cfg(not(target_arch = "wasm32"))]
use crate::library::backend::resident;
use crate::app::App;
use crate::default_app;
use crate::privacy::{self, Pane};
use crate::tokens;
use reader_i18n::t;
use rune::{Color, El, Icon, TextEdit, TextStyle, Tx, col, el, icon, row, text};
use rune_kit::{Button, ButtonVariant, Checkbox, ControlSize, Kit, Spinner};
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

/// The machine's state (`config::state`): where the welcome and the tips are.
const KEY: &str = "welcome";
/// A checkbox and the gap to its words, which the lines under it start at.
const BOX: f32 = 28.0;
/// The column's width: the paragraphs' measure (visual.md 4: 64 Latin or 36 CJK characters).
const W: f32 = 480.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Screen {
    Hello,
    Look,
    Folder,
    /// Only when it has something to offer ([`offers_zotero`]).
    Zotero,
    System,
}

/// Kept as the person goes, so quitting midway loses nothing.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Stored {
    screen: Option<Screen>,
    /// The folder typed or picked.
    folder: Option<String>,
    /// The library was made here, not found: its owner is new, and gets the tips.
    fresh: bool,
    pub tour: u8,
}

pub fn stored() -> Stored {
    crate::config::state().get(KEY).unwrap_or_default()
}

pub fn keep(f: impl FnOnce(&mut Stored)) {
    let mut st = stored();
    f(&mut st);
    if let Err(e) = crate::config::state().set(KEY, &st) {
        tracing::warn!("couldn't keep where the welcome is: {e}");
    }
}

/// As the library's state is made: the first window goes on from where the last run stopped.
pub fn start(f: &mut first_run::Form) {
    static TAKEN: AtomicBool = AtomicBool::new(false);
    if !crate::library::ON_DISK || TAKEN.swap(true, Ordering::Relaxed) {
        return;
    }
    let st = stored();
    f.at = st.screen;
    f.fresh = st.fresh;
    if f.at.is_some() {
        zotero::find();
    }
    if let Some(folder) = st.folder {
        f.folder = TextEdit::new(folder);
    }
    if f.at == Some(Screen::System) {
        default_app::refresh();
        default_files::refresh();
    }
    tour::resume(st.tour);
}

/// The screen that shows, in the library's place.
pub fn up(s: &App) -> Option<Screen> {
    s.library.first.at.or_else(|| matches!(s.library.load, Load::NoProject).then_some(Screen::Hello))
}

/// The menu's: all of it again, over the library there is.
pub fn again(s: &mut App, tx: &mut Tx) {
    if s.settings.open {
        crate::settings::leave(s, tx);
    }
    crate::library::show(s);
    zotero::find();
    let folder = s.library.global.clone();
    let f = &mut s.library.first;
    f.again = !matches!(s.library.load, Load::NoProject);
    f.at = Some(Screen::Hello);
    f.short = false;
    f.pdf = false;
    f.files = false;
    f.tools = cli_and_skill::installed();
    #[cfg(not(target_arch = "wasm32"))]
    {
        f.stay = resident::enabled();
    }
    f.error = None;
    f.papers = None;
    f.name = TextEdit::new(first_run::user_name().unwrap_or_default());
    if let Some(p) = folder {
        f.folder = TextEdit::new(first_run::shown_path(&p));
    }
}

/// Whether staying in the background is asked about, which the browser's extension is quicker with: not
/// where nothing can stay.
fn asks_to_stay() -> bool {
    #[cfg(target_arch = "wasm32")]
    return false;
    #[cfg(not(target_arch = "wasm32"))]
    resident::has_tray()
}

fn go(s: &mut App, to: Screen) {
    let f = &mut s.library.first;
    f.at = Some(to);
    f.error = None;
    if matches!(to, Screen::Folder | Screen::System) {
        // Known by the time the last screen asks.
        default_app::refresh();
        default_files::refresh();
        #[cfg(not(target_arch = "wasm32"))]
        resident::look();
    }
    if !f.again {
        keep(|st| st.screen = Some(to));
    }
}

/// Return, and the button that says Continue.
fn on(s: &mut App, tx: &mut Tx) {
    match up(s) {
        Some(Screen::Hello) => {
            first_run::set_name(&s.library.first.name.text);
            s.library.first.settings_name = TextEdit::new(first_run::user_name().unwrap_or_default());
            tx.blur();
            zotero::find();
            go(s, Screen::Look);
        }
        Some(Screen::Look) => go(s, Screen::Folder),
        Some(Screen::Folder) => folder(s, tx),
        Some(Screen::Zotero) => zotero::from_welcome(s),
        Some(Screen::System) => {
            let f = &s.library.first;
            let (tools, pdf, files) = (f.tools, f.pdf, f.files);
            if tools {
                cli_and_skill::install_all();
            }
            #[cfg(not(target_arch = "wasm32"))]
            if asks_to_stay() && f.stay != resident::enabled() {
                resident::set_enabled(f.stay);
            }
            let pdf = pdf && default_app::can_ask();
            default_app::asked(s, pdf);
            if files {
                default_files::asked(pdf);
            }
            finish(s);
        }
        None => {}
    }
}

fn folder(s: &mut App, tx: &mut Tx) {
    if first_run::complete(s) {
        placed(s, tx);
    }
}

/// The library is where the person wants it: the next screen, unless they left this one meanwhile.
pub fn placed(s: &mut App, tx: &mut Tx) {
    if s.library.first.at != Some(Screen::Folder) {
        return;
    }
    tx.blur();
    let (fresh, folder, short) = (s.library.first.fresh, s.library.first.folder.text.clone(), s.library.first.short);
    if !s.library.first.again {
        keep(|st| {
            st.fresh = fresh;
            st.folder = Some(folder);
        });
    }
    if short {
        finish(s);
    } else {
        let next = if offers_zotero(s) { Screen::Zotero } else { Screen::System };
        go(s, next);
    }
}

/// Whether the import from Zotero is offered: Zotero has a library on this computer, and the one
/// here is new. One that was there already has had its import, or didn't want one.
fn offers_zotero(s: &App) -> bool {
    let f = &s.library.first;
    zotero::here() && (f.again || f.fresh || !first_run::existing(s))
}

/// Everything came over from Zotero, and its summary is read.
#[cfg_attr(target_arch = "wasm32", expect(dead_code, reason = "nothing is imported in the browser"))]
pub fn imported(s: &mut App) {
    if up(s) == Some(Screen::Zotero) {
        go(s, Screen::System);
    }
}

fn back(s: &mut App) {
    match up(s) {
        Some(Screen::System) if offers_zotero(s) => go(s, Screen::Zotero),
        Some(Screen::System | Screen::Zotero) => go(s, Screen::Folder),
        Some(Screen::Folder) => go(s, Screen::Look),
        _ => go(s, Screen::Hello),
    }
}

/// Skip: nothing more is asked but the folder, without which there is no library, and nothing is
/// installed.
fn skip(s: &mut App) {
    s.library.first.short = true;
    if up(s) == Some(Screen::System) { finish(s) } else { go(s, Screen::Folder) }
}

/// Asked for again and closed: the library as it was, no tips.
fn close(s: &mut App) {
    s.library.first.at = None;
    s.library.first.again = false;
}

fn finish(s: &mut App) {
    let f = &mut s.library.first;
    let tips = f.again || f.fresh;
    let again = f.again;
    close(s);
    if !again {
        keep(|st| *st = Stored::default());
    }
    if tips {
        tour::start(again);
    }
}

fn title(words: String, dark: bool) -> El {
    text(words).font(TextStyle::new(20.0, 600.0).lh(28.0)).color(tokens::tokens(dark).text_strong).wrap().w_full().role("heading")
}

fn language(k: &Kit) -> El {
    // The key is where the menu opens (`i18n::menu`), as in Settings.
    Button::new(crate::i18n::choice_name()).variant(ButtonVariant::Neutral).control_size(ControlSize::Regular).on_press(crate::i18n::menu).build(k).key("language")
}

/// Which of the screens after the greeting this is.
fn dots(s: &App, at: Screen, k: &Kit) -> El {
    let zotero = at == Screen::Zotero || offers_zotero(s);
    let all: Vec<Screen> = [Screen::Look, Screen::Folder, Screen::Zotero, Screen::System].into_iter().filter(|s| zotero || *s != Screen::Zotero).collect();
    let n = all.iter().position(|s| *s == at).unwrap_or(0);
    let dot = |i: usize| el().size(6.0, 6.0).radius(3.0).fill(if i == n { k.c.text_accent } else { k.c.border_base });
    row().key("welcome-dots").role("img").label(t::welcome_step(n as u64 + 1, all.len() as u64)).gap(8.0).children((0..all.len()).map(dot))
}

fn buttons(s: &App, at: Screen, k: &Kit) -> El {
    let f = &s.library.first;
    let words = match at {
        Screen::Hello => t::welcome_begin(),
        Screen::Folder if first_run::existing(s) && !f.again => t::library_use_this(),
        Screen::Zotero => t::library_import_zotero(),
        _ => t::welcome_continue(),
    };
    // A button clicked goes with its screen, and what it leaves the focus to isn't on the next one, where
    // Return is for Continue.
    let ghost = |words: &str, key: &str, f: fn(&mut App)| {
        let press = move |s: &mut App, tx: &mut Tx| {
            tx.blur();
            f(s);
        };
        Button::new(words.to_string()).variant(ButtonVariant::Ghost).on_press(press).build(k).key(key.to_string())
    };
    let press = |s: &mut App, tx: &mut Tx| {
        tx.blur();
        on(s, tx);
    };
    let mut goes = Button::new(words).variant(ButtonVariant::Submit).shortcut("↩").on_press(press);
    if at == Screen::Folder && f.making.is_some() {
        goes = goes.leading(Spinner::new().size(12.0).color(k.c.submit_fg).build(k));
    }
    // The folder can't be skipped: there'd be no library. Asked for again, any screen closes.
    let away = if f.again { Some(ghost(t::close(), "welcome-close", close)) } else { matches!(at, Screen::Look | Screen::System).then(|| ghost(t::welcome_skip(), "welcome-skip", skip)) };
    row()
        .key("welcome-buttons")
        .w_full()
        .gap(8.0)
        .children((at != Screen::Hello).then(|| ghost(t::back(), "welcome-back", back)))
        .child(el().grow(1.0))
        .children(away)
        // Leaves out this alone: the screen after it is still asked.
        .children((at == Screen::Zotero).then(|| ghost(t::welcome_skip(), "welcome-skip-zotero", |s| go(s, Screen::System))))
        .child(goes.build(k).key("welcome-go").default_button())
}

/// The screen, in the table's place.
pub fn screen(s: &App, at: Screen, k: &Kit, dark: bool) -> El {
    let body = match at {
        Screen::Hello => hello(s, k, dark),
        Screen::Look => look(s, k, dark),
        Screen::Folder => place(s, k, dark),
        Screen::Zotero => zotero(k, dark),
        Screen::System => system(s, k, dark),
    };
    let head = (at != Screen::Hello).then(|| dots(s, at, k));
    // On every screen until the folder is chosen, which starts a new list.
    let unread = s.library.backend.known().unread.then(|| crate::chrome::inline_error("welcome-list-unread", t::library_list_unread().to_string(), k));
    let foot = (at != Screen::Hello).then(|| about(if at == Screen::Zotero { t::welcome_zotero_later() } else { t::welcome_later() }, k));
    let column = col().key(format!("welcome-{at:?}")).w_full().max_w(W).gap(24.0).children(head).children(unread).children(body).children(foot).child(buttons(s, at, k));
    // The language where someone who can't read these words finds it.
    let corner = (at == Screen::Hello).then(|| row().key("welcome-corner").w_full().px(16.0).pt(16.0).child(el().grow(1.0)).child(language(k)));
    let pad = if corner.is_some() { 8.0 } else { 48.0 };
    col()
        .key("library-first-run")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .fill(tokens::tokens(dark).bg_surface)
        .scroll(rune::ScrollSpec::default())
        .children(corner)
        .child(col().key("welcome-page").w_full().px(24.0).pt(pad).pb(48.0).items_center().child(column))
}

fn hello(s: &App, k: &Kit, dark: bool) -> Vec<El> {
    let tk = tokens::tokens(dark);
    let line = |words: &str, color| text(words.to_string()).font(TextStyle::new(15.0, 400.0).lh(24.0)).color(color).wrap().w_full();
    // The pavilion: the app's name in Chinese, where the name is from; written in Latin letters it
    // is one letter off.
    let app = crate::i18n::display_name();
    let place = match reader_i18n::Language::current().tag() {
        "ja" => crate::brand::NAME_ZH_HANT,
        "ko" => "난정",
        _ if app != crate::brand::NAME => app,
        _ => "Lanting",
    };
    let story = col().w_full().gap(8.0).child(line(&t::welcome_story(place), tk.text)).child(line(t::welcome_wish(), tk.text)).child(signature(tk.text_muted).mt(6.0));
    let name = field(&s.library.first.name, "welcome-name", t::welcome_name(), false, k).w_full().max_len(first_run::NAME_MAX).on_edit(|s: &mut App| &mut s.library.first.name).on_submit(on);
    vec![
        crate::about::mark(96.0),
        col().w_full().gap(12.0).child(title(t::welcome_hello(crate::i18n::display_name()), dark)).child(story),
        col().w_full().gap(8.0).child(label(t::welcome_name(), k)).child(name).child(about(t::welcome_name_about(), k)),
    ]
}

/// The signature under the greeting: outlines from Crimson, as the website's foot has it, so no
/// font is carried for one word.
fn signature(color: Color) -> El {
    static ICON: OnceLock<Icon> = OnceLock::new();
    /// Its view (`assets/signature.svg`; Rune draws none over 4096), and how wide it's drawn: letters of 22 px.
    const VIEW: (f32, f32) = (2065.0, 463.0);
    const WIDE: f32 = 91.0;
    let art = ICON.get_or_init(|| {
        // From its path on: a comment is an element never closed to Rune's icons, and hides the rest.
        let file = include_str!("../../../assets/signature.svg");
        let body = file.find("<path").zip(file.rfind("</svg>")).and_then(|(from, to)| file.get(from..to)).unwrap_or("");
        Icon { name: "signature", view: VIEW.0, body }
    });
    el().key("signature").size(WIDE, (WIDE * VIEW.1 / VIEW.0).ceil()).role("img").label(crate::brand::MAKER).child(icon(art, WIDE).color(color).absolute(0.0, 0.0).a11y_hidden())
}

fn look(_: &App, k: &Kit, dark: bool) -> Vec<El> {
    let head = match first_run::user_name() {
        // The name ends its sentence and stands in no other: languages decline it, or don't.
        Some(name) => col().w_full().gap(8.0).child(title(t::welcome_meet(name), dark)).child(text(t::welcome_look()).font(k.ty.ui).color(k.c.text_muted).wrap().w_full()),
        None => title(t::welcome_look().to_string(), dark),
    };
    let group = |words: &str, control: El| col().w_full().gap(8.0).items_start().child(label(words, k)).child(control);
    vec![head, group(t::language(), language(k)), group(t::appearance_theme(), themes(k)), group(t::theme_colour(), crate::theme_color::swatches(k))]
}

/// The system's, light or dark, each a small picture of the window.
fn themes(k: &Kit) -> El {
    let now = crate::appearance::chosen();
    let cards = crate::appearance::words().into_iter().enumerate().map(|(i, words)| {
        let on = i == now;
        let picture = match i {
            1 => window(false),
            2 => window(true),
            // Half of each.
            _ => el().size(PIC.0, PIC.1).clip_x().child(el().absolute(0.0, 0.0).child(window(false))).child(el().absolute(PIC.0 / 2.0, 0.0).size(PIC.0 / 2.0, PIC.1).clip_x().child(el().absolute(-PIC.0 / 2.0, 0.0).child(window(true)))),
        };
        col()
            .key(format!("welcome-theme-{i}"))
            .role("radio")
            .checked(on)
            .label(words)
            .focusable(true)
            .press_on_return()
            .focus_selected(on)
            .cursor(rune::Cursor::Pointer)
            .items_center()
            .gap(6.0)
            .child(el().padding(2.0).radius(10.0).border(2.0, if on { k.c.border_focus } else { Color::TRANSPARENT }).child(el().clip_rounded(6.0).radius(6.0).border(1.0, k.c.border_base).child(picture)))
            .child(text(words).font(k.ty.small).color(if on { k.c.text_strong } else { k.c.text_muted }))
            .on_press(move |_: &mut App, tx: &mut Tx| crate::appearance::set(i, tx))
    });
    row().key("welcome-themes").role("radiogroup").label(t::appearance_theme()).gap(12.0).focus_group().children(cards)
}

const PIC: (f32, f32) = (128.0, 80.0);

fn window(dark: bool) -> El {
    let tk = tokens::tokens(dark);
    let accent = crate::theme_color::primary(crate::theme_color::chosen(), dark).map_or(tk.text_strong, |p| p.0);
    let bar = |x: f32, y: f32, w: f32, c: Color| el().absolute(x, y).size(w, 4.0).radius(2.0).fill(c);
    let lines = [(24.0, 44.0), (36.0, 60.0), (48.0, 52.0), (60.0, 36.0)].map(|(y, w)| bar(46.0, y, w, tk.border));
    el().size(PIC.0, PIC.1)
        .fill(tk.bg_window)
        .child(bar(8.0, 14.0, 20.0, accent))
        .child(bar(8.0, 24.0, 16.0, tk.border))
        .child(bar(8.0, 34.0, 18.0, tk.border))
        .child(el().absolute(36.0, 8.0).size(PIC.0 - 36.0, PIC.1 - 8.0).fill(tk.bg_surface))
        .children(lines)
}

fn place(s: &App, k: &Kit, dark: bool) -> Vec<El> {
    let f = &s.library.first;
    let folder = field(&f.folder, "first-run-folder", t::library_location(), f.error.is_some(), k)
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .on_edit(|s: &mut App| &mut s.library.first.folder)
        .on_input_change(|s: &mut App, _tx: &mut Tx| {
            s.library.first.error = None;
            s.library.first.papers = None;
            s.library.first.counting = None;
        })
        .on_submit(on);
    let change = Button::new(t::library_change()).variant(ButtonVariant::Neutral).on_press(first_run::change).build(k).key("first-run-change");
    let mut place = col().key("first-run-place").w_full().gap(8.0).child(row().w_full().gap(8.0).center_y().child(folder).child(change));
    place = match (&f.error, f.papers) {
        (Some(e), _) => place.child(crate::chrome::inline_error("first-run-error", e.words.clone(), k)).children(e.settings.then(|| row().child(privacy::button(Pane::Files, "library-system-settings", k)))),
        (None, Some(n)) => place.child(about(&t::welcome_existing(n as u64), k)),
        (None, None) if f.counting.is_some() => place,
        (None, None) => place.child(about(&t::library_location_about(lanti_library::project::DEFAULT_REFS), k)),
    };
    let switch = network::Use::Recognize.switch("first-run-recognize", k);
    let recog = row().key("first-run-recognize-row").w_full().gap(12.0).items_start().child(switch).child(col().grow(1.0).shrink().min_w(0.0).gap(4.0).child(label(t::library_recognize(), k)).child(about(t::library_recognize_about(), k)));
    vec![
        col().w_full().gap(8.0).child(title(t::library_location().to_string(), dark)).child(text(t::library_welcome_about()).font(k.ty.ui).color(k.c.text_muted).wrap().w_full()),
        place,
        recog,
    ]
}

/// The import itself is the menu's own dialog, over this.
fn zotero(k: &Kit, dark: bool) -> Vec<El> {
    let line = |words: String| text(words).font(k.ty.ui).color(k.c.text_muted).wrap().w_full();
    vec![col().w_full().gap(8.0).child(title(t::library_zotero_title().to_string(), dark)).child(line(t::welcome_zotero_here().to_string())).child(line(t::library_zotero_about_app(crate::i18n::display_name())))]
}

/// Checkboxes: what's here waits for Continue.
fn system(s: &App, k: &Kit, dark: bool) -> Vec<El> {
    let f = &s.library.first;
    let app = crate::i18n::display_name();
    let choice = |key: &str, on: bool, words: String, more: &str, toggle: fn(&mut App)| {
        col().w_full().gap(4.0).child(Checkbox::new(on).label(words).on_toggle(toggle).build(k).key(key.to_string())).child(about(more, k).pl(BOX))
    };
    let pdf = default_app::can_ask().then(|| {
        let more = if cfg!(windows) { t::welcome_pdf_about_windows() } else { t::welcome_pdf_about() };
        choice("welcome-pdf", f.pdf, t::welcome_pdf(app), more, |s| s.library.first.pdf = !s.library.first.pdf)
    });
    let files = default_files::can_ask().then(|| {
        let more = if cfg!(windows) { t::welcome_pdf_about_windows() } else { t::library_welcome_files_about() };
        choice("welcome-files", f.files, t::library_welcome_files(app), more, |s| s.library.first.files = !s.library.first.files)
    });
    // In the disk image still: the command would point into it.
    let moved = cli_and_skill::must_move().then(|| about(&t::library_tools_command_move(app), k));
    let tools = choice("welcome-tools", f.tools, cli_and_skill::first_run_words(), t::library_tools_start_about(), |s| s.library.first.tools = !s.library.first.tools);
    let stay = asks_to_stay().then(|| choice("welcome-stay", f.stay, t::library_stay().to_string(), &t::library_stay_about(app), |s| s.library.first.stay = !s.library.first.stay));
    vec![title(t::welcome_system().to_string(), dark)].into_iter().chain(pdf).chain(files).chain([col().w_full().gap(8.0).child(tools).children(moved.map(|m| m.pl(BOX)))]).chain(stay).collect()
}
