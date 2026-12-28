//! Staying in the background (off unless switched on, Settings ▸ General): papers can be saved
//! from the browser while no window is open.
//!
//! What stays isn't the app. Closing the last window ends it, as ever, and a second process of
//! the same program takes over ([`ARG`]): the service the browser talks to and an icon in the menu
//! bar or the tray, with no window, library or PDF in memory. The system starts the same process
//! at login. Opening the app ends it again. Quitting the app (⌘Q, Quit in the menu) starts none.
//!
//! What nobody can see doesn't stay: it leaves when the desktop has nowhere to show the icon, as a Linux one
//! may not (GNOME's has no tray unless an extension brings one).
//!
//! One of the two runs at a time: the app holds [`LOCK`] shared (two copies of it may run on
//! macOS) and the process that stays holds it alone. That one leaves once [`MARK`] doesn't name it
//! any more, which is how the app asks, on every system alike.

use super::{connector, platform};
use crate::i18n::display_name;
use reader_i18n::t;
use rune::{LoginItemOptions, LoginItemStatus, Tray, TrayEvent, TrayIcon, TrayItem, TraySpec, login_item};
use rune::time::Instant;
use std::ffi::OsString;
use std::fs::{File, TryLockError};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, Mutex, Once, PoisonError};
use std::time::Duration;

/// The argument the process that stays is started with. Spelled again in the setup
/// (`apps/setup/src/install.rs`, `STAY`) and in the launch agent (`scripts/bundle-macos.sh`).
pub const ARG: &str = "--stay";
/// The setting.
const KEY: &str = "library.stay-in-background";
/// In `state.json`: whether the system was last asked to start it at login. It's asked again only
/// when the setting changes: what the person then does in the system's own settings stands.
const ASKED: &str = "stays-at-login";
/// And the program it was to start, which may have moved since: an AppImage's name has its version.
const ASKED_FOR: &str = "stays-at-login-program";
/// Files in the app's state folder.
const LOCK: &str = "running.lock";
const MARK: &str = "staying";
/// How long the one waits for the other to have gone.
const PATIENCE: Duration = Duration::from_secs(10);
const LOOK: Duration = Duration::from_millis(100);
/// How long the desktop has to show the icon. At login its bar may come after this process.
const TRAY: Duration = Duration::from_secs(60);

/// Held for as long as the process lives.
static HELD: Mutex<Option<File>> = Mutex::new(None);
/// The last window was closed, rather than the app quit.
static CLOSED: AtomicBool = AtomicBool::new(false);
/// This program, as it was started: an update moves the file it runs from.
static PROGRAM: LazyLock<Option<PathBuf>> = LazyLock::new(program);

/// Where the system says this program is now: on Linux `… (deleted)`, once an update has put another
/// in its place.
fn program() -> Option<PathBuf> {
    // An AppImage runs from a folder that goes when it quits.
    let image = std::env::var_os("APPIMAGE").filter(|v| cfg!(target_os = "linux") && !v.is_empty());
    image.map(PathBuf::from).or_else(|| std::env::current_exe().ok())
}

fn state_file(name: &str) -> Option<PathBuf> {
    crate::app::app_dirs().map(|d| d.state().join(name))
}

/// Holds [`LOCK`], once the other side has let go of it; `asking` is done before each look.
/// False when it didn't in [`PATIENCE`].
fn hold(shared: bool, asking: impl Fn()) -> std::io::Result<bool> {
    let path = state_file(LOCK).ok_or(std::io::ErrorKind::NotFound)?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let file = File::options().create(true).truncate(false).write(true).open(path)?;
    let since = Instant::now();
    loop {
        asking();
        match if shared { file.try_lock_shared() } else { file.try_lock() } {
            Ok(()) => {
                *HELD.lock().unwrap_or_else(PoisonError::into_inner) = Some(file);
                return Ok(true);
            }
            Err(TryLockError::WouldBlock) if since.elapsed() < PATIENCE => std::thread::sleep(LOOK),
            Err(TryLockError::WouldBlock) => return Ok(false),
            Err(TryLockError::Error(e)) => return Err(e),
        }
    }
}

/// The app runs: whatever stayed in the background goes. Waits for it, so off the UI thread.
pub fn take_over() {
    LazyLock::force(&PROGRAM);
    let asked = hold(true, || {
        if let Some(mark) = state_file(MARK) {
            match std::fs::remove_file(mark) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => tracing::warn!("couldn't ask the background process to go: {e}"),
                _ => {}
            }
        }
    });
    match asked {
        Ok(true) => {}
        Ok(false) => tracing::warn!("the background process hasn't gone"),
        Err(e) => tracing::warn!("couldn't look for a background process: {e}"),
    }
    register();
}

pub fn enabled() -> bool {
    crate::config::switch(KEY).unwrap_or(false)
}

/// A window closed: the last one, unless the app is quitting anyway.
pub fn window_closed(last: bool) {
    if last && !rune::quitting() {
        CLOSED.store(true, Ordering::Relaxed);
    }
}

/// Whether the process that stays takes over from the app, which is quitting.
pub fn takes_over(relaunching: bool) -> bool {
    !relaunching && !rune::is_headless() && CLOSED.load(Ordering::Relaxed) && enabled()
}

/// The updater starts it, once the update is in place: started now, it would hold the files the
/// setup replaces, and be asked to go.
#[cfg(windows)]
pub fn left_to_updater() {
    CLOSED.store(false, Ordering::Relaxed);
}

/// The app is gone but for this call: the process that stays takes over, if it should.
pub fn on_quit(relaunching: bool) {
    if takes_over(relaunching) {
        launch(&[ARG.into()], None);
    }
}

/// Starts this program again, on its own.
fn launch(args: &[OsString], token: Option<String>) {
    let Some(program) = PROGRAM.as_deref() else { return };
    let mut c = Command::new(program);
    c.args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    if let Some(token) = token {
        c.env("XDG_ACTIVATION_TOKEN", token);
    }
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut c, 0);
    if let Err(e) = c.spawn() {
        tracing::warn!("couldn't start {}: {e}", program.display());
    }
}

/// The app itself, with `files`: it then asks this process to go.
fn open_app(files: &[PathBuf], token: Option<String>) {
    static LAST: Mutex<Option<Instant>> = Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(PoisonError::into_inner);
    // Clicked twice while it starts.
    if files.is_empty() && last.is_some_and(|t| t.elapsed() < Duration::from_secs(3)) {
        return;
    }
    *last = Some(Instant::now());
    drop(last);
    // Through Launch Services, as the Dock would, so it comes to the front; a new copy, or this
    // process is what would be "opened".
    let bundle = PROGRAM.as_deref().and_then(|p| p.ancestors().find(|a| a.extension().is_some_and(|e| e == "app")));
    if let Some(bundle) = bundle.filter(|_| cfg!(target_os = "macos")) {
        let mut c = Command::new("/usr/bin/open");
        c.arg("-n");
        if let Ok(root) = std::env::var(rune::dirs::ROOT_ENV) {
            c.arg("--env").arg(format!("{}={root}", rune::dirs::ROOT_ENV));
        }
        c.arg("-a").arg(bundle).args(files);
        if let Err(e) = c.spawn() {
            tracing::warn!("couldn't open the app: {e}");
        }
        return;
    }
    let mut args: Vec<OsString> = Vec::new();
    if !files.is_empty() {
        args.push("--".into());
        args.extend(files.iter().map(Into::into));
    }
    launch(&args, token);
}

/// The process that stays: what `main` runs under [`ARG`].
pub fn run() {
    LazyLock::force(&PROGRAM);
    rune::set_app_id(crate::brand::BUNDLE_ID);
    // The app may be closing (this process was started by it) or, at login, opening again by
    // itself: then it stays, and this goes.
    if !hold(false, || {}).unwrap_or(false) {
        return;
    }
    crate::i18n::start();
    crate::logs::init();
    crate::i18n::init();
    let Some(mark) = state_file(MARK) else { return };
    let me = std::process::id().to_string();
    if let Err(e) = std::fs::write(&mark, &me) {
        tracing::warn!("can't stay in the background: {}: {e}", mark.display());
        return;
    }
    // No menu bar or Dock icon, and no window: the hooks are for macOS, to which this process is
    // the app, opened again from the Dock or Finder.
    let app = rune::App::new(rune::AppSpec::new(display_name(), (1.0, 1.0), || (), |(), _| rune::el()))
        .args([])
        .windowless()
        .accessory()
        .on_reopen(|(), _, _| {
            open_app(&[], None);
            true
        })
        .on_open_files(|(), files, _| open_app(files, None))
        .on_open_url(|(), _, _| open_app(&[], None));
    let handle = app.handle();
    let leaving = app.handle();
    let watched = mark.parent().map(Path::to_path_buf).into_iter().collect::<Vec<_>>();
    let named = move || std::fs::read_to_string(&mark).is_ok_and(|m| m == me);
    let watcher = platform::watch(&watched, None, move |_| {
        if !named() {
            leaving.quit();
        }
    });
    let watcher = match watcher {
        Ok(w) => w,
        Err(e) => {
            // It couldn't be asked to go.
            tracing::warn!("can't stay in the background: {e}");
            return;
        }
    };
    let Some(tray) = tray(handle) else { return };
    connector::start(|| {});
    off_ui("login-item", register);
    app.run();
    drop((tray, watcher));
    reader_log::flush();
}

/// The icon: always there while the process is, with the way out in its menu. The process ends when the
/// desktop hasn't shown it once in [`TRAY`]. One that went later comes back: GNOME puts its extensions
/// away behind the locked screen.
fn tray(app: rune::AppHandle<()>) -> Option<Tray> {
    static SHOWN: AtomicBool = AtomicBool::new(false);
    let leaving = app.clone();
    // The mark alone, 22 points at twice the size: macOS and Windows colour it
    // after their bar. Linux's bars don't: the app's own icon there, and not by its name in the
    // icon theme. An AppImage puts none there, and GNOME's bar then draws "…" for it.
    let icon = if cfg!(target_os = "linux") {
        TrayIcon::from_png(include_bytes!("../../../assets/icon/png/icon-48.png"))
    } else {
        TrayIcon::from_png(include_bytes!("../../../assets/icon/png/tray-44.png")).map(|i| i.template(true))
    };
    let spec = icon.map(|icon| {
        TraySpec::new(crate::brand::BUNDLE_ID, display_name(), icon)
            .tooltip(display_name())
            .menu(vec![TrayItem::action("open", t::library_stay_open(display_name())), TrayItem::Separator, TrayItem::action("quit", t::quit_app(display_name()))])
    });
    let made = spec.and_then(|spec| {
        Tray::new(spec, move |event| match event {
            TrayEvent::Activate { token } => open_app(&[], token),
            TrayEvent::Menu(id) if id == "open" => open_app(&[], None),
            TrayEvent::Menu(id) if id == "quit" => app.quit(),
            TrayEvent::HostChanged(true) => SHOWN.store(true, Ordering::Relaxed),
            _ => {}
        })
    });
    let tray = made.inspect_err(|e| tracing::warn!("no tray icon: {e}")).ok()?;
    // Linux answers later; the others have it by now, and say nothing.
    if tray.host_shown() != Some(true) {
        off_ui("tray", move || {
            std::thread::sleep(TRAY);
            if !SHOWN.load(Ordering::Relaxed) {
                tracing::warn!("nothing shows the tray icon: not staying in the background");
                leaving.quit();
            }
        });
    }
    Some(tray)
}

/// The desktop has no tray, as last looked at.
static NO_TRAY: AtomicBool = AtomicBool::new(false);

/// Whether the desktop would show the icon, and so whether anything can stay ([`look`]).
pub fn has_tray() -> bool {
    !NO_TRAY.load(Ordering::Relaxed)
}

/// Asks the session bus whether something there shows tray icons. Blocks.
#[cfg(target_os = "linux")]
fn tray_host() -> bool {
    const WATCHER: &str = "org.kde.StatusNotifierWatcher";
    let asked: zbus::Result<bool> = zbus::block_on(async {
        let conn = zbus::Connection::session().await?;
        zbus::Proxy::new(&conn, WATCHER, "/StatusNotifierWatcher", WATCHER).await?.get_property("IsStatusNotifierHostRegistered").await
    });
    asked.inspect_err(|e| tracing::debug!("no tray: {e}")).unwrap_or(false)
}

// ---- Starting at login ----

/// How the system has it: `None` until first looked at.
static LOGIN: Mutex<Option<Result<LoginItemStatus, String>>> = Mutex::new(None);

/// How it is, for Settings: looked at the first time it's asked for, and again when the window gets
/// the focus back ([`look`]).
pub fn login() -> Option<Result<LoginItemStatus, String>> {
    static FIRST: Once = Once::new();
    FIRST.call_once(look);
    LOGIN.lock().unwrap_or_else(PoisonError::into_inner).clone()
}

/// The window got the focus: the person may be back from the system's settings.
pub fn focused(settings_open: bool) {
    if settings_open && enabled() {
        look();
    }
}

fn login_item() -> LoginItemOptions {
    // macOS starts a login item without arguments; a launch agent in the bundle has them
    // (`scripts/bundle-macos.sh`).
    LoginItemOptions::new().app_id(crate::brand::BUNDLE_ID).display_name(crate::brand::NAME).arg(ARG).macos_agent_plist(format!("{}.stay.plist", crate::brand::BUNDLE_ID))
}

/// Whether the system starts another file than this one, which has moved since it was `asked_for`. An entry
/// that the person has switched off there stays as it is: writing it again would switch it on. macOS finds
/// the program in the bundle (`scripts/bundle-macos.sh`).
fn moved(asked_for: Option<PathBuf>) -> bool {
    cfg!(not(target_os = "macos")) && asked_for != *PROGRAM && login_item::status_with(&login_item()) == LoginItemStatus::Enabled
}

/// Asks the system to start it at login, or not to any more, when the setting isn't what was last
/// asked for or the program has moved. Blocks. The process that stays looks too: updated while it was
/// open, the app has asked for a program that is gone.
fn register() {
    let on = enabled();
    let mut state = crate::config::state();
    if state.get::<bool>(ASKED).unwrap_or(false) != on || (on && moved(state.get(ASKED_FOR))) {
        let done = login_item::set_enabled_with(on, &login_item()).map_err(|e| e.to_string());
        match &done {
            Ok(_) => {
                // The one Rune wrote, where it is at this moment.
                if let Err(e) = state.set(ASKED_FOR, &program()).and_then(|()| state.set(ASKED, &on)) {
                    tracing::warn!("couldn't keep what was asked of the system: {e}");
                }
            }
            Err(e) => tracing::warn!("couldn't change what starts at login: {e}"),
        }
        *LOGIN.lock().unwrap_or_else(PoisonError::into_inner) = Some(done);
        crate::library::wake();
    }
}

/// Looks at how the system has it now, and whether there is a tray, on a thread.
pub fn look() {
    off_ui("login-item", || {
        #[cfg(target_os = "linux")]
        NO_TRAY.store(!tray_host(), Ordering::Relaxed);
        let now = login_item::status_with(&login_item());
        *LOGIN.lock().unwrap_or_else(PoisonError::into_inner) = Some(Ok(now));
        crate::library::wake();
    });
}

pub fn set_enabled(on: bool) {
    crate::config::set(KEY, Some(on));
    off_ui("login-item", register);
}

/// The system's own list of what starts at login.
pub fn open_login_settings() {
    off_ui("login-item", || {
        if let Err(e) = login_item::open_settings() {
            tracing::warn!("couldn't open the system's settings: {e}");
        }
    });
}

fn off_ui(name: &str, f: impl FnOnce() + Send + 'static) {
    if let Err(e) = crate::background::spawn(name, f) {
        tracing::warn!("couldn't start a thread: {e}");
    }
}
