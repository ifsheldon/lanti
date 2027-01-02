//! Settings' pages besides Keyboard shortcuts: General, Appearance (theme, theme colour, tab
//! position), Reader (page colour, active content, stamps), Text recognition (automatic, and models on Windows and Linux), Troubleshooting (debug logs, the log
//! file) and About.

use super::{Page, section, setting};
use crate::app::App;
use reader_i18n::t;
use rune::{El, Tx, col, text};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit, SegmentedControl, Switch};
use rune_theme_opencode::icons as ic;

#[cfg(feature = "fs")]
pub(super) const SIGNATURES: Page = Page { id: "signatures", title: t::settings_signatures, icon: &ic::SHIELD, shown: |_| true, view: signatures };
pub(super) const GENERAL: Page = Page { id: "general", title: t::general, icon: &ic::SLIDERS, shown: |_| true, view: general };
pub(super) const APPEARANCE: Page = Page { id: "appearance", title: t::mobile_appearance, icon: &ic::APPEARANCE, shown: |_| true, view: appearance };
pub(super) const READER: Page = Page { id: "reader", title: t::settings_reader, icon: &crate::reading::view::READER, shown: |_| true, view: reader };
pub(super) const TEXT_RECOGNITION: Page = Page { id: "text-recognition", title: t::ocr_models, icon: &ic::OUTLINE_TEXT, shown: |_| cfg!(feature = "ocr-native"), view: text_recognition };
pub(super) const TROUBLESHOOTING: Page = Page { id: "troubleshooting", title: t::troubleshooting, icon: &ic::HELP, shown: |_| true, view: troubleshooting };
pub(super) const ABOUT: Page = Page { id: "about", title: t::about_back, icon: &ic::INFO, shown: |_| true, view: about };

/// What showing a file is called here (as the tab's menu says it).
pub(crate) fn reveal_words() -> &'static str {
    match () {
        _ if cfg!(target_os = "macos") => t::reveal_finder(),
        _ if cfg!(target_os = "windows") => t::reveal_explorer(),
        _ => t::reveal_folder(),
    }
}

/// A path as the platform writes it for people: `~/Library/…` on macOS and Linux, `%APPDATA%\…`
/// on Windows (where `~` means nothing), else whole.
fn shown(path: &std::path::Path) -> String {
    let sep = std::path::MAIN_SEPARATOR;
    let (var, name) = if cfg!(windows) { ("APPDATA", "%APPDATA%") } else { ("HOME", "~") };
    let base = std::env::var_os(var).map(std::path::PathBuf::from);
    match base.as_deref().and_then(|b| path.strip_prefix(b).ok()) {
        Some(rest) => format!("{name}{sep}{}", rest.display()),
        None => path.display().to_string(),
    }
}

/// The default PDF reader: whether it's this app, else the button that makes it so (and what
/// came of it). Not shown where this copy can't be chosen.
#[cfg(all(feature = "fs", not(feature = "mas")))]
fn default_app(k: &Kit) -> Option<El> {
    use crate::default_app::{Note, Status, state};
    let (status, busy, note) = state();
    let about = |words: String, color| text(words).font(k.ty.small).color(color).wrap().w_full();
    let (about, button) = match (status?, note) {
        (Status::Unavailable, _) => return None,
        (Status::Default, _) => (about(t::default_app_is(crate::i18n::display_name()), k.c.text_muted), false),
        (Status::Other, Some(Note::Failed(why))) => (about(t::default_app_failed(crate::i18n::display_name(), why), k.c.danger.fg), true),
        (Status::Other, Some(Note::Choose)) => (about(t::default_app_choose(crate::i18n::display_name()), k.c.text_muted), true),
        // Windows: why the button opens its settings rather than setting it.
        (Status::Other, None) => (about(if cfg!(windows) { t::default_app_other_windows() } else { t::default_app_other() }.to_string(), k.c.text_muted), true),
    };
    // A running action keeps its button, with a spinner.
    let control = button.then(|| {
        let b = Button::new(t::default_app_set()).control_size(ControlSize::Regular);
        let b = if busy { b.variant(ButtonVariant::Loading) } else { b.variant(ButtonVariant::Neutral).on_press(crate::default_app::set) };
        b.build(k).key("default-app-set")
    });
    Some(super::setting_with(k, "default-app", t::default_app(), Some(about), control))
}

/// Windows and Linux: text recognition's models, fetched when a scan first needs them, or here.
#[cfg(all(any(windows, target_os = "linux"), feature = "ocr-native"))]
fn ocr_models(k: &Kit) -> Option<El> {
    use crate::ocr_models::{Status, start, status};
    let button = |label: String| Button::new(label).variant(ButtonVariant::Neutral).control_size(ControlSize::Regular).on_press(|_: &mut App| start()).build(k).key("ocr-models-get");
    let (about, control) = match status() {
        Status::Ready => (t::ocr_models_about().to_string(), text(t::ocr_models_ready()).font(k.ty.ui).color(k.c.text_muted)),
        Status::Missing => (t::ocr_models_about().to_string(), button(t::ocr_models_download().to_string())),
        // A running action keeps its button, with a spinner and how far it is.
        Status::Downloading(n) => (t::ocr_models_about().to_string(), Button::new(t::ocr_models_percent(Status::percent(n))).variant(ButtonVariant::Loading).control_size(ControlSize::Regular).build(k).key("ocr-models-get")),
        Status::Failed(why) => (t::ocr_models_row_failed(why), button(t::ocr_models_try_again().to_string())),
    };
    let color = if matches!(status(), Status::Failed(_)) { k.c.danger.fg } else { k.c.text_muted };
    Some(super::setting_with(k, "ocr-models", t::ocr_models_row_title(), Some(text(about).font(k.ty.small).color(color).wrap().w_full()), Some(control)))
}

#[cfg(not(all(any(windows, target_os = "linux"), feature = "ocr-native")))]
fn ocr_models(_: &Kit) -> Option<El> {
    None
}

/// Signatures settings: the EU Trusted List check and any saved cloud signing providers.
#[cfg(feature = "fs")]
fn signatures(s: &App, k: &Kit) -> El {
    use crate::signatures::{EutlError, cancel_eutl, eutl_date_text, eutl_status, refresh_eutl, set_eutl_enabled};
    let status = eutl_status(s);
    let on = status.enabled;
    let switch = Switch::new(on)
        .label(t::sig_eutl_toggle())
        .hide_label()
        .on_toggle(move |s: &mut App| set_eutl_enabled(s, !on))
        .build(crate::chrome::switch_kit(k.dark))
        .key("settings-eutl-toggle");
    let mut about = col()
        .w_full()
        .gap(4.0)
        .child(text(t::sig_eutl_about()).font(k.ty.small).color(k.c.text_muted).wrap_anywhere().w_full().min_w(0.0));
    if let Some(error) = status.error {
        let words = match error {
            EutlError::Failed => t::sig_eutl_failed().to_string(),
            EutlError::FailedCached => t::sig_eutl_failed_cached().to_string(),
        };
        about = about.child(crate::chrome::inline_error("settings-eutl-error", words, k).w_full());
        if error == EutlError::Failed {
            about = about.child(
                Button::new(t::sig_eutl_try_again())
                    .variant(ButtonVariant::Outline)
                    .control_size(ControlSize::Regular)
                    .on_press(|s: &mut App| set_eutl_enabled(s, true))
                    .build(k)
                    .key("settings-eutl-try-again"),
            );
        }
    }
    let mut rows = vec![super::setting_with(k, "settings-eutl", t::sig_eutl_toggle(), Some(about), Some(switch))];
    if status.busy {
        rows.push(
            rune::row().py(12.0)
                .key("settings-eutl-busy")
                .w_full()
                .gap(8.0)
                .center_y()
                .child(rune_kit::Spinner::new().size(14.0).color(crate::chrome::progress(k, k.c.text_muted)).build(k))
                .child(text(t::sig_eutl_downloading()).font(k.ty.small).color(k.c.text_muted).grow(1.0).min_w(0.0).wrap())
                .child(
                    Button::new(t::cancel())
                        .variant(ButtonVariant::Outline)
                        .control_size(ControlSize::Regular)
                        .on_press(cancel_eutl)
                        .build(k)
                        .key("settings-eutl-cancel"),
                ),
        );
    } else if status.enabled {
        let mut info = col().gap(4.0).grow(1.0).min_w(0.0).shrink();
        if let Some(meta) = &status.meta {
            info = info.child(
                text(t::sig_eutl_updated(eutl_date_text(meta.updated_at)))
                    .font(k.ty.small)
                    .color(k.c.text_muted)
                    .w_full()
                    .wrap(),
            );
            info = info.child(
                text(t::sig_eutl_partial(meta.territories_ok.to_string(), meta.territories_total.to_string()))
                    .font(k.ty.small)
                    .color(k.c.text_muted)
                    .w_full()
                    .wrap(),
            );
        } else {
            info = info.child(text(t::sig_eutl_not_downloaded()).font(k.ty.small).color(k.c.text_muted).w_full().wrap());
        }
        rows.push(
            rune::row().py(12.0)
                .key("settings-eutl-status")
                .w_full()
                .gap(8.0)
                .center_y()
                .child(info)
                .child(
                    Button::new(t::sig_eutl_update())
                        .variant(ButtonVariant::Outline)
                        .control_size(ControlSize::Regular)
                        .on_press(refresh_eutl)
                        .build(k)
                        .key("settings-eutl-update"),
                ),
        );
    }
    let allow_non_doc = crate::signatures::allow_non_document_certs();
    let non_doc_switch = Switch::new(allow_non_doc)
        .label(t::settings_non_doc_certs())
        .hide_label()
        .on_toggle(move |_: &mut App| crate::signatures::set_allow_non_document_certs(!allow_non_doc))
        .build(crate::chrome::switch_kit(k.dark))
        .key("settings-non-doc-certs-toggle");
    let signing_rows = vec![setting(
        k,
        "settings-non-doc-certs",
        t::settings_non_doc_certs(),
        Some(t::settings_non_doc_certs_about()),
        Some(non_doc_switch),
    )];
    col().w_full().gap(24.0)
        .child(section(k, "signatures", Some(t::settings_verification()), rows))
        .child(section(k, "signatures-signing", Some(t::settings_signing()), signing_rows))
        .child(super::providers::section(s, k))
}

fn general(s: &App, k: &Kit) -> El {
    let language = Button::new(crate::i18n::choice_name())
        .variant(ButtonVariant::Neutral)
        .control_size(ControlSize::Regular)
        .on_press(crate::i18n::menu)
        .build(k)
        .key("language");
    let mut rows = vec![setting(k, "language", t::language(), Some(t::language_about()), Some(language))];
    #[cfg(all(feature = "fs", not(feature = "mas")))]
    rows.extend(default_app(k));
    #[cfg(feature = "fs")]
    rows.extend(crate::library::hooks::default_files_setting(k));
    // The browser reopens no tabs (session::load_web): the switch is where a launch does.
    #[cfg(feature = "fs")]
    rows.push(reopen(k));
    rows.push(recent_files(k));
    rows.push(smooth_scroll(k));
    rows.push(arrow_key_navigation(k));
    rows.push(settings_file(s, k));
    col()
        .w_full()
        .gap(24.0)
        .child(section(k, "general", None, rows))
        .children(crate::library::hooks::ON_DISK.then(|| crate::library::hooks::settings(s, k)))
        .children(crate::library::hooks::ON_DISK.then(|| crate::updater::view::settings(s, k)).flatten())
}

/// Whether a launch brings back the tabs left open (session.rs).
#[cfg(feature = "fs")]
fn reopen(k: &Kit) -> El {
    let on = crate::session::reopens();
    let switch = Switch::new(on)
        .label(t::settings_reopen())
        .hide_label()
        .on_toggle(move |s: &mut App| crate::session::set_reopens(s, !on))
        .build(crate::chrome::switch_kit(k.dark))
        .key("reopen-documents-switch");
    setting(k, "reopen-documents", t::settings_reopen(), Some(t::settings_reopen_about()), Some(switch))
}

/// Whether notched mouse-wheel steps glide smoothly into place (app.rs).
fn smooth_scroll(k: &Kit) -> El {
    let on = crate::app::smooth_scroll();
    let switch = Switch::new(on)
        .label(t::settings_smooth_scroll())
        .hide_label()
        .on_toggle_tx(move |s: &mut App, tx: &mut Tx| crate::app::set_smooth_scroll(s, !on, tx))
        .build(crate::chrome::switch_kit(k.dark))
        .key("smooth-scroll-switch");
    setting(k, "smooth-scroll", t::settings_smooth_scroll(), Some(t::settings_smooth_scroll_about()), Some(switch))
}

/// Whether Left and Right turn the page rather than scrolling horizontally (app.rs).
fn arrow_key_navigation(k: &Kit) -> El {
    let on = crate::app::arrow_key_navigation();
    let switch = Switch::new(on)
        .label(t::settings_arrow_keys())
        .hide_label()
        .on_toggle(move |_: &mut App| crate::app::set_arrow_key_navigation(!on))
        .build(crate::chrome::switch_kit(k.dark))
        .key("arrow-key-navigation-switch");
    setting(k, "arrow-key-navigation", t::settings_arrow_keys(), Some(t::settings_arrow_keys_about()), Some(switch))
}

/// Whether the files closed last are kept and shown (recents.rs).
fn recent_files(k: &Kit) -> El {
    let on = crate::recents::enabled();
    let switch = Switch::new(on)
        .label(t::settings_recent_files())
        .hide_label()
        .on_toggle(move |s: &mut App| crate::recents::set_enabled(s, !on))
        .build(crate::chrome::switch_kit(k.dark))
        .key("recent-files-switch");
    setting(k, "recent-files", t::settings_recent_files(), Some(t::settings_recent_files_about()), Some(switch))
}

/// Tabs along any side of the window, a choice that applies at once.
fn tab_position(s: &App, k: &Kit) -> El {
    use crate::rail::{Place, place, put};
    let labels = Place::ALL.map(Place::words);
    let now = place(s.tab_layout);
    let control = SegmentedControl::new(&labels, Place::ALL.iter().position(|p| *p == now))
        .fit()
        .label(t::tab_position())
        .on_pick(|s: &mut App, i, tx: &mut Tx| put(s, Place::ALL[i], tx))
        .build(k)
        .key("tab-position");
    setting(k, "tab-position", t::tab_position(), None, Some(control))
}

/// What a paper's tab is called (`library::titles`).
fn tab_name(k: &Kit) -> El {
    use crate::library::hooks::TabNamedBy as By;
    let labels = [t::tab_name_title(), t::library_citation_key(), t::tab_name_file()];
    let now = By::configured();
    let control = SegmentedControl::new(&labels, By::ALL.iter().position(|b| *b == now))
        .fit()
        .label(t::tab_name())
        .on_pick(|_: &mut App, i, _: &mut Tx| By::ALL[i].set())
        .build(k)
        .key("tab-name");
    setting(k, "tab-name", t::tab_name(), Some(t::tab_name_about()), Some(control))
}

/// The document's toolbar over the pages, or under them.
fn toolbar_position(s: &App, k: &Kit) -> El {
    let labels = [t::tabs_at_top(), t::tabs_at_bottom()];
    let control = SegmentedControl::new(&labels, Some(usize::from(s.toolbar_bottom)))
        .fit()
        .label(t::toolbar_position())
        .on_pick(|s: &mut App, i, tx: &mut Tx| crate::tools::set_bottom(s, i == 1, tx))
        .build(k)
        .key("toolbar-position");
    setting(k, "toolbar-position", t::toolbar_position(), None, Some(control))
}

fn appearance(s: &App, k: &Kit) -> El {
    section(k, "appearance", None, vec![crate::appearance::setting(k), crate::theme_color::setting(k), tab_position(s, k), tab_name(k), toolbar_position(s, k)])
}

/// What acts on the PDFs themselves rather than on the app around them.
fn reader(s: &App, k: &Kit) -> El {
    let mut rows = crate::page_color::settings(s, k);
    #[cfg(feature = "printing")]
    {
        use crate::print::Orientation;
        let auto = Orientation::configured() == Orientation::Auto;
        let switch = Switch::new(auto)
            .label(t::print_auto_orientation())
            .hide_label()
            .on_toggle(move |_: &mut App| Orientation::set_auto(!auto))
            .build(crate::chrome::switch_kit(k.dark))
            .key("print-auto-orientation-switch");
        rows.push(setting(k, "print-auto-orientation", t::print_auto_orientation(), None, Some(switch)));
    }
    // Off unless switched on: it writes the person's files without their asking each time.
    let auto_save = Switch::new(crate::edit::autosave::enabled())
        .label(t::auto_save())
        .hide_label()
        .on_toggle(|_: &mut App| crate::config::set(crate::edit::autosave::SETTING, (!crate::edit::autosave::enabled()).then_some(true)))
        .build(crate::chrome::switch_kit(k.dark))
        .key("auto-save-switch");
    rows.push(setting(k, "auto-save", t::auto_save(), Some(t::auto_save_about()), Some(auto_save)));
    // Active content: document scripts, embedded audio/video, and interactive 3D (all on by default).
    let mut active = vec![crate::media::setting(s, k), crate::scene3d::setting(s, k)];
    if cfg!(feature = "scripts") {
        active.insert(0, crate::js::setting(s, k));
    }
    if crate::scene3d::enabled() {
        let auto_3d = Switch::new(crate::scene3d::opens_automatically())
            .label(t::settings_3d_open())
            .hide_label()
            .on_toggle(|_: &mut App| crate::scene3d::set_opens_automatically(!crate::scene3d::opens_automatically()))
            .build(crate::chrome::switch_kit(k.dark))
            .key("open-3d-switch");
        active.push(setting(k, "open-3d", t::settings_3d_open(), Some(t::settings_3d_open_about()), Some(auto_3d)));
    }
    col()
        .w_full()
        .gap(24.0)
        .child(section(k, "reader", None, rows))
        .child(section(k, "active-content", Some(t::settings_active_content()), active))
        .children(crate::synctex::settings(s, k))
        .child(crate::edit::stamping::settings(s, k))
}

/// The settings file: where it is, Show, Import… and Export…, and under it what in the file is
/// ignored (an entry kept as it is, or the whole file while it doesn't read).
fn settings_file(s: &App, k: &Kit) -> El {
    let button = |label: &str, key: &str, f: fn(&mut App, &mut Tx)| Button::new(label.to_string()).variant(ButtonVariant::Neutral).control_size(ControlSize::Regular).on_press(f).build(k).key(key);
    let mut buttons = rune::row().gap(8.0);
    // Show in folder where there's a folder (the browser gives the app none).
    if crate::config::path().is_some() {
        buttons = buttons.child(button(reveal_words(), "settings-file-show", |_, tx| {
            if let Some(f) = crate::config::ensure()
                && let Err(e) = tx.reveal_path(&f)
            {
                tracing::warn!("can't show {}: {e:?}", f.display());
            }
        }));
    }
    let buttons = buttons
        .child(button(t::settings_file_import(), "settings-file-import", import))
        .child(button(t::settings_file_export(), "settings-file-export", export));
    let mut about = rune::col().w_full().gap(4.0).child(text(t::settings_file_about()).font(k.ty.small).color(k.c.text_muted).wrap().w_full());
    if let Some(p) = crate::config::path() {
        // A path reads left to right in every language (right to left its "~/" landed at the end),
        // on one line cut in the middle (DESIGN.md): wrapped, it broke mid-name over two or three
        // lines. Copying and its tooltip keep it whole.
        let path = shown(&p);
        about = about.child(text(path.clone()).font(k.ty.small).color(k.c.text_muted).truncate_middle().help(path).selectable(true).selection_color(k.selection()).selection_copy_html(|_| None).w_full().dir(rune::Direction::Ltr));
    }
    let storage_note = crate::store::unavailable().then(|| t::settings_storage_unavailable_about().to_string());
    for p in storage_note.into_iter().chain(s.settings.file_note.iter().cloned()).chain(crate::config::problems()).chain(crate::keymap::problems()) {
        about = about.child(text(p).font(k.ty.small).color(k.c.danger.fg).wrap_anywhere().w_full().min_w(0.0));
    }
    super::setting_with(k, "settings-file", t::settings_file(), Some(about), Some(buttons))
}

fn import(_: &mut App, tx: &mut Tx) {
    let options = rune::FileDialogOptions { title: t::settings_file_import_title().into(), ..Default::default() }.filter("TOML", &["toml"]);
    crate::files::ask_open(tx, options, |s: &mut App, paths, _tx| {
        let Some(from) = paths.first() else { return };
        let before = crate::app::agents_prefs();
        let text = crate::files::read_text(from);
        crate::files::release(from);
        s.settings.file_note = match text.map_err(|e| e.to_string()).and_then(|text| crate::config::import(&text)) {
            Ok(()) => {
                crate::app::apply_config(s, before);
                None
            }
            Err(why) => Some(t::settings_file_import_failed(from.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), why)),
        };
    });
}

fn export(_: &mut App, tx: &mut Tx) {
    let options = rune::FileDialogOptions { title: t::settings_file_export_title().into(), file_name: Some(crate::config::FILE.into()), ..Default::default() }.filter("TOML", &["toml"]);
    crate::files::ask_save(tx, options, |s: &mut App, to, _tx| {
        s.settings.file_note = crate::files::write(&to, crate::config::export().as_bytes()).err().map(t::settings_file_export_failed);
    });
}

fn troubleshooting(_: &App, k: &Kit) -> El {
    let switch = Switch::new(reader_log::debug())
        .label(t::debug_logs())
        .hide_label()
        .on_toggle(|_: &mut App| crate::logs::set_debug(!reader_log::debug()))
        .build(crate::chrome::switch_kit(k.dark))
        .key("debug-logs-switch");
    let file = reader_log::file();
    let show = Button::new(reveal_words())
        .variant(ButtonVariant::Neutral)
        .control_size(ControlSize::Regular)
        .on_press(|_: &mut App, tx: &mut Tx| {
            if let Some(f) = reader_log::file() {
                tracing::debug!("showing {} in the file manager", f.display());
                if let Err(e) = tx.reveal_path(f) {
                    tracing::warn!("can't show {}: {e:?}", f.display());
                }
            }
        })
        .build(k)
        .key("show-logs");
    let where_ = file.map_or_else(|| t::log_not_written().to_string(), shown);
    // Show in folder once there's a file to show (DESIGN.md: no greyed-out buttons).
    let log = super::setting_with(k, "logs", t::log_file(), Some(text(where_).font(k.ty.small).color(k.c.text_muted).wrap_anywhere().selectable(true).selection_color(k.selection()).w_full()), file.is_some().then_some(show));
    let mut rows = vec![setting(k, "debug-logs", t::debug_logs(), Some(t::debug_logs_about()), Some(switch))];
    // The browser has no log file: its log is the console (logs.rs).
    if cfg!(feature = "fs") {
        let keep = Button::new(t::log_days(reader_log::keep_days().into())).variant(ButtonVariant::Neutral).control_size(ControlSize::Regular).on_press(keep_menu).build(k).key("log-keep");
        rows.push(setting(k, "log-keep", t::log_keep(), Some(t::log_keep_about()), Some(keep)));
        rows.push(log);
    }
    section(k, "troubleshooting", None, rows)
}

/// How long the log keeps its lines: a few choices, and the settings file's own number if it is
/// another.
fn keep_menu(s: &mut App, _: &mut Tx) {
    use crate::own_menu::{At, Item, Rows};
    let now = reader_log::keep_days();
    let mut days = vec![1, reader_log::KEEP_DAYS, 7, 30, now];
    days.sort_unstable();
    days.dedup();
    let rows = days.iter().fold(Rows::new(), |r, n| r.item(Item::new(n.to_string(), t::log_days(u64::from(*n))).checked(*n == now))).done();
    crate::own_menu::open(s, t::log_keep(), rows, At::Under("log-keep".into()), |_, picked, _| {
        if let Ok(n) = picked.parse() {
            crate::logs::set_keep_days(n);
        }
    });
}

fn text_recognition(_: &App, k: &Kit) -> El {
    let on = crate::ocr::auto_enabled();
    let switch = Switch::new(on)
        .label(t::ocr_auto())
        .hide_label()
        .on_toggle(move |s: &mut App| crate::ocr::set_auto_enabled(s, !on))
        .build(crate::chrome::switch_kit(k.dark))
        .key("auto-ocr-switch");
    let mut rows = vec![setting(k, "auto-ocr", t::ocr_auto(), Some(t::ocr_auto_about()), Some(switch))];
    rows.extend(ocr_models(k));
    section(k, "text-recognition", None, rows)
}

/// The About card's front, laid out for the page (`about::page`).
fn about(s: &App, k: &Kit) -> El {
    crate::about::page(s, k)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Active-content switches (document scripts, audio/video, 3D models) are grouped in Settings
    /// ▸ Reader, default to on, persist through `config.rs`, and gate active features cleanly.
    #[test]
    fn active_content_settings_default_on_and_gate_features() {
        let mut app = crate::app::init();
        crate::config::with_test("version = 1\n", || {
            crate::js::reread(&mut app);
            assert!(crate::js::enabled(&app), "scripts default on");
            assert!(crate::media::enabled(), "media defaults on");
            assert!(crate::scene3d::enabled(), "3D models default on");
            assert!(!crate::scene3d::opens_automatically(), "3D auto-open defaults off");
        });

        // Turning each off through config disables it and suppresses 3D auto-open.
        crate::config::with_test("version = 1\nscripts = false\nmedia = false\nmodels-3d = false\nopen-3d-automatically = true\n", || {
            crate::js::reread(&mut app);
            crate::media::reread(&mut app);
            crate::scene3d::reread(&mut app);
            assert!(!crate::js::enabled(&app));
            assert!(!crate::media::enabled());
            assert!(!crate::scene3d::enabled());
            assert!(!crate::scene3d::opens_automatically(), "3D auto-open must stay off while 3D models are off");
            assert!(!crate::media::click(&mut app, 0, [0.0, 0.0]));
            assert!(!crate::scene3d::click(&mut app, 0, [0.0, 0.0]));

            // Settings ▸ Reader mounts all three active-content switches.
            fn view(s: &App, _: &mut rune::Cx<App>) -> El {
                reader(s, crate::chrome::kit(false))
            }
            let mut rt = rune::Runtime::new(app, view, (900.0, 800.0), rune::Env::new(false, 1.0));
            rt.frame(0.0);
            assert!(rt.find("scripts-switch").is_some());
            assert!(rt.find("media-switch").is_some());
            assert!(rt.find("models-3d-switch").is_some());
            assert!(rt.find("open-3d-switch").is_none(), "auto-open hidden while 3D models are off");
            assert!(rt.find("auto-save-switch").is_some(), "beside them, the switches for a PDF's own work");
        });
    }

    /// Arrow key navigation (`arrow-key-navigation`, default off) defaults cleanly when absent,
    /// round-trips through settings.toml, which keeps every setting, and flags a wrong-typed value.
    #[test]
    fn arrow_key_navigation_config_round_trip() {
        crate::config::with_test("version = 1\n", || {
            assert!(!crate::app::arrow_key_navigation());
            assert!(crate::config::problems().is_empty());
            crate::app::set_arrow_key_navigation(true);
            assert!(crate::app::arrow_key_navigation());
            let saved = crate::config::export();
            crate::config::with_test(&saved, || {
                assert_eq!(crate::config::switch(crate::app::ARROW_KEY_NAVIGATION), Some(true));
                assert!(crate::app::arrow_key_navigation());
                crate::app::set_arrow_key_navigation(false);
                let cleared = crate::config::export();
                crate::config::with_test(&cleared, || {
                    assert_eq!(crate::config::switch(crate::app::ARROW_KEY_NAVIGATION), Some(false));
                    assert!(!crate::app::arrow_key_navigation());
                });
            });
        });
        crate::config::with_test("version = 1\narrow-key-navigation = \"yes\"\n", || {
            assert!(!crate::app::arrow_key_navigation());
            assert_eq!(crate::config::problems().len(), 1);
        });
    }

    /// Allowing non-document signing certificates (`signatures.allow-non-document-certs`, default
    /// off) defaults cleanly when absent, round-trips through settings.toml, which keeps every
    /// setting, and flags a wrong-typed value.
    #[cfg(feature = "fs")]
    #[test]
    fn allow_non_document_certs_config_round_trip() {
        crate::config::with_test("version = 1\n", || {
            assert!(!crate::signatures::allow_non_document_certs());
            assert!(crate::config::problems().is_empty());
            crate::signatures::set_allow_non_document_certs(true);
            assert!(crate::signatures::allow_non_document_certs());
            let saved = crate::config::export();
            assert!(saved.contains("allow-non-document-certs = true"), "{saved}");
            crate::config::with_test(&saved, || {
                assert_eq!(crate::config::switch("signatures.allow-non-document-certs"), Some(true));
                assert!(crate::signatures::allow_non_document_certs());
                crate::signatures::set_allow_non_document_certs(false);
                let cleared = crate::config::export();
                crate::config::with_test(&cleared, || {
                    assert_eq!(crate::config::switch("signatures.allow-non-document-certs"), Some(false));
                    assert!(!crate::signatures::allow_non_document_certs());
                });
            });
        });
        crate::config::with_test("version = 1\n[signatures]\nallow-non-document-certs = \"yes\"\n", || {
            assert!(!crate::signatures::allow_non_document_certs());
            assert_eq!(crate::config::problems().len(), 1);
        });
    }

    /// Settings ▸ Text recognition shows on every `ocr-native` platform (including macOS), mounts
    /// the automatic text recognition switch, and hides model-download controls on macOS where
    /// Vision is built in.
    #[test]
    fn text_recognition_page_shows_auto_switch_and_platform_models() {
        let mut app = crate::app::init_headless();
        assert_eq!((TEXT_RECOGNITION.shown)(&app), cfg!(feature = "ocr-native"));
        crate::config::with_test("version = 1\n", || {
            assert!(crate::ocr::auto_enabled());
            crate::ocr::set_auto_enabled(&mut app, false);
            assert!(!crate::ocr::auto_enabled());
            let saved = crate::config::export();
            assert!(saved.contains("auto-ocr = false"), "{saved}");

            crate::config::with_test(&saved, || {
                assert!(!crate::ocr::auto_enabled(), "round-trips through settings.toml");
                fn view(s: &App, _: &mut rune::Cx<App>) -> El {
                    text_recognition(s, crate::chrome::kit(false))
                }
                let mut rt = rune::Runtime::new(app, view, (900.0, 800.0), rune::Env::new(false, 1.0));
                rt.frame(0.0);
                assert!(rt.find("auto-ocr-switch").is_some());
                let expect_models = cfg!(all(any(windows, target_os = "linux"), feature = "ocr-native"));
                assert_eq!(rt.find("set-ocr-models").is_some(), expect_models);
            });
        });
    }
}