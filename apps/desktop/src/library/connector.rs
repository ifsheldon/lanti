//! Papers saved from the browser: the service the browser's extension talks to
//! (`lanti-connector`), run by the app while it's open and by the small process that stays when
//! it isn't (`resident`). It writes into the project itself, on its own threads; a window
//! showing that project sees the paper as it sees any change on disk (`watch`).
//!
//! Where a paper goes is the project and collection of the window used last (spec 7). The window
//! says so here whenever it's another ([`follow`]), and it's kept in the machine's state, for
//! when no window is open.

use super::{Pick, ingest, network, platform, projects, resident};
use crate::app::App;
use crate::i18n::display_name;
use lanti_connector::{Event, Host, Place, What};
use lanti_library::ingest::Services;
use lanti_library::net::Net;
use lanti_state::Store;
use reader_i18n::t;
use rune::{El, LoginItemStatus, Tx, col, row, text};
use rune_kit::{Button, ButtonVariant, Kit, Switch};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Once, PoisonError};
use std::time::Duration;

/// In `state.json`.
const KEY: &str = "saves-to";
/// In `state.json`: what the browser asked to be shown, until a window has shown it. There, since
/// it may be asked of the process that stays, and shown by the app that then starts.
const SHOW: &str = "browser-shows";
/// Another port, for a second copy of the app beside the person's (`off`: none).
const PORT_VAR: &str = "LANTI_CONNECTOR_PORT";
/// How long until a taken port is tried again: whatever had it (the process that stayed, `lib
/// connector`) may have gone.
const AGAIN: Duration = Duration::from_secs(2);

#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
struct Target {
    project: PathBuf,
    /// Its folders, `/`-separated; empty: the project's top.
    collection: String,
}

/// How the service is.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Status {
    #[default]
    Off,
    Listening,
    /// Another program has the port: the browser can't reach the app.
    Taken(u16),
    Failed(String),
}

struct Now {
    target: Option<Target>,
    status: Status,
}

static NOW: Mutex<Now> = Mutex::new(Now { target: None, status: Status::Off });

fn now() -> std::sync::MutexGuard<'static, Now> {
    NOW.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn status() -> Status {
    now().status.clone()
}

/// Once a frame, by every window: the one used last says where a paper goes.
pub fn follow(s: &App) {
    if !s.released || s.shared.windows.last_used() != Some(s.id) {
        return;
    }
    static STARTED: Once = Once::new();
    STARTED.call_once(|| start(resident::take_over));
    let Some(project) = &s.library.current else { return };
    let collection = match &s.library.pick {
        Pick::Collection(c) => c.as_str(),
        _ => "",
    };
    let mut n = now();
    if n.target.as_ref().is_some_and(|t| t.project == *project && t.collection == collection) {
        return;
    }
    let t = Target { project: project.clone(), collection: collection.to_string() };
    n.target = Some(t.clone());
    drop(n);
    if let Err(e) = crate::config::state().set(KEY, &t) {
        tracing::warn!("couldn't keep where the browser's papers go: {e}");
    }
}

#[derive(Serialize, Deserialize)]
struct Shown {
    project: PathBuf,
    item: PathBuf,
    /// Unix seconds: one from long ago (the browser wasn't let open the app) isn't sprung on
    /// whoever opens it next.
    at: u64,
}

/// There is something in [`SHOW`] to look at: at the start, and whenever the browser asks.
static ASKED: AtomicBool = AtomicBool::new(true);
/// How long what the browser asked for waits for a window.
const WAITS: u64 = 120;

fn seconds() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Once a frame, by every window: the one used last selects the item the browser asked for.
/// True when it did, so the window draws it.
pub fn show(s: &mut App, tx: &mut Tx) -> bool {
    if !s.released || s.shared.windows.last_used() != Some(s.id) || !ASKED.swap(false, Ordering::AcqRel) {
        return false;
    }
    let mut state = crate::config::state();
    let Some(asked) = state.get::<Shown>(SHOW) else { return false };
    if let Err(e) = state.set(SHOW, &()) {
        tracing::warn!("couldn't forget what the browser asked for: {e}");
    }
    if seconds().saturating_sub(asked.at) > WAITS || !projects::read_registry().projects.iter().any(|p| p.path == asked.project) {
        return false;
    }
    super::show(s);
    super::switch(s, asked.project.clone());
    ingest::show_item(s, &asked.project, &asked.item, tx);
    true
}

/// Listen from here on, for as long as the process lives, once `first` is done (on the service's
/// own thread).
pub fn start(first: fn()) {
    if rune::is_headless() {
        return;
    }
    let spawned = crate::background::spawn("connector", move || {
        first();
        let port = match std::env::var(PORT_VAR) {
            Ok(v) if v == "off" => return,
            Ok(v) => v.parse().unwrap_or(lanti_connector::PORT),
            Err(_) => lanti_connector::PORT,
        };
        let host: Arc<dyn Host> = Arc::new(Desk { net: platform::net(), store: Mutex::default() });
        loop {
            let status = match lanti_connector::serve(port, Arc::clone(&host)) {
                Ok(running) => {
                    set(Status::Listening);
                    return running.wait();
                }
                Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => Status::Taken(port),
                Err(e) => Status::Failed(e.to_string()),
            };
            set(status);
            std::thread::sleep(AGAIN);
        }
    });
    if let Err(e) = spawned {
        set(Status::Failed(e.to_string()));
    }
}

fn set(status: Status) {
    let mut n = now();
    if n.status == status {
        return;
    }
    match &status {
        Status::Off | Status::Listening => {}
        Status::Taken(port) => tracing::warn!("the browser can't reach the app: another program has port {port}"),
        Status::Failed(why) => tracing::warn!("the browser can't reach the app: {why}"),
    }
    n.status = status;
    drop(n);
    super::wake();
}

/// The app, as the service sees it.
struct Desk {
    net: Net,
    /// Opened when there is something to keep. Not the window's own connection: there may be no
    /// window.
    store: Mutex<Option<Store>>,
}

impl Desk {
    fn keep(&self, f: impl FnOnce(&Store) -> lanti_state::Result<()>) {
        let mut store = self.store.lock().unwrap_or_else(PoisonError::into_inner);
        if store.is_none() {
            let path = lanti_state::default_path(crate::brand::BUNDLE_ID).ok_or_else(|| lanti_state::Error::new("io", "no state folder"));
            match path.and_then(|p| Store::open(&p)) {
                Ok(s) => *store = Some(s),
                Err(e) => tracing::warn!("couldn't open the state store for a paper from the browser: {e}"),
            }
        }
        if let Some(Err(e)) = store.as_ref().map(f) {
            tracing::warn!("couldn't keep what was fetched for a paper from the browser: {e}");
        }
    }
}

impl Host for Desk {
    fn marker(&self) -> &str {
        crate::brand::PROJECT_FILE
    }

    /// The window's used last, or, when none has been, the one's of the last time; else the
    /// global project.
    fn target(&self) -> Option<Place> {
        let known = projects::read_registry();
        let kept = now().target.clone().or_else(|| crate::config::state().get::<Target>(KEY));
        // A project gone from the disk or from the list isn't where a paper should go.
        let there = |p: &Path| p.join(crate::brand::PROJECT_FILE).is_file();
        if let Some(t) = kept.filter(|t| there(&t.project) && known.projects.iter().any(|p| p.path == t.project)) {
            let mut p = Place { root: t.project, collection: t.collection.split('/').filter(|c| !c.is_empty()).map(str::to_string).collect() };
            // A collection gone since: the one it was in, as the sidebar goes up to.
            while self.deleted(&p) || !p.on_disk(self.marker()) {
                if p.collection.pop().is_none() {
                    break;
                }
            }
            return Some(p);
        }
        known.global.or_else(|| known.projects.into_iter().next().map(|p| p.path)).filter(|p| there(p)).map(|root| Place { root, collection: Vec::new() })
    }

    fn deleted(&self, p: &Place) -> bool {
        !p.collection.is_empty() && super::trash::deleted(&p.root, &p.collection.join("/"))
    }

    fn projects(&self) -> Vec<PathBuf> {
        projects::read_registry().projects.into_iter().map(|p| p.path).collect()
    }

    fn services(&self) -> Services<'_> {
        network::services(&self.net, None)
    }

    fn fetched(&self, root: &Path, key: &str, bibtex: &str) {
        self.keep(|s| s.set_fetched(root, key, bibtex));
    }

    fn carried(&self, from: &Path, old: &str, to: &Path, new: &str) {
        self.keep(|s| {
            if let Some(f) = s.item(from, old)?.and_then(|st| st.fetched) {
                s.set_fetched(to, new, &f)?;
            }
            s.forget_item(from, old).map(drop)
        });
    }

    fn relocate(&self, dir: &Path) -> Result<(), String> {
        platform::relocate(dir)
    }

    fn shows(&self) -> bool {
        true
    }

    fn show(&self, root: &Path, dir: &Path) -> bool {
        let asked = Shown { project: root.to_path_buf(), item: dir.to_path_buf(), at: seconds() };
        if let Err(e) = crate::config::state().set(SHOW, &asked) {
            tracing::warn!("couldn't show what the browser asked for: {e}");
            return false;
        }
        ASKED.store(true, Ordering::Release);
        super::wake();
        true
    }

    /// The browser's own popup says what came of it; the log keeps no titles or addresses.
    fn event(&self, e: &Event) {
        match e.what {
            What::Failed | What::Warning => tracing::warn!("from the browser: {}: {}", e.what.code(), e.message.as_deref().unwrap_or_default()),
            what => tracing::debug!("from the browser: {} {}", what.code(), e.key),
        }
    }
}

/// Settings ▸ General ▸ Library: staying in the background, and what keeps the browser from
/// reaching the app, when something does.
pub fn settings(k: &Kit) -> Vec<El> {
    let app = display_name();
    let on = resident::enabled();
    let switch = Switch::new(on).label(t::library_stay()).hide_label().on_toggle(move |_: &mut App| resident::set_enabled(!on)).build(crate::chrome::switch_kit(k.dark)).key("library-stay-switch");
    // What the system says of it, when that isn't what the switch does. A copy that can't be a
    // login item (run from its build folder) says so too.
    let login = on.then(resident::login).flatten();
    let (note, open) = match login {
        Some(Err(e)) => (Some(t::library_stay_login_failed(app, e)), false),
        Some(Ok(LoginItemStatus::RequiresApproval | LoginItemStatus::Disabled)) => (Some(t::library_stay_login_off(app)), cfg!(target_os = "macos")),
        _ => (None, false),
    };
    let line = |words: String, color| text(words).font(k.ty.small).color(color).wrap().w_full();
    let about = col()
        .w_full()
        .gap(4.0)
        .child(line(t::library_stay_about(app), k.c.text_muted))
        .children(note.map(|n| line(n, k.c.text_strong)))
        .children(open.then(|| {
            row().mt(4.0).child(Button::new(t::library_stay_login_settings()).variant(ButtonVariant::Neutral).on_press(|_: &mut App, _: &mut Tx| resident::open_login_settings()).build(k).key("library-stay-login-settings"))
        }));
    let mut rows = vec![crate::settings::setting_with(k, "stay-in-background", t::library_stay(), Some(about), Some(switch))];
    let wrong = match status() {
        Status::Off | Status::Listening => None,
        Status::Taken(port) => Some(t::library_browser_taken(port.to_string(), app)),
        Status::Failed(e) => Some(t::library_browser_failed(app, e)),
    };
    rows.extend(wrong.map(|w| crate::settings::setting(k, "from-browser", t::library_browser(), Some(&w), None)));
    rows
}
