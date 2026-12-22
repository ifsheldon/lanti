//! What every window keeps a copy of and all of them must agree on: what is taken from the
//! settings, the files closed last, how documents' outlines were left folded, the plugins
//! installed. The code that shows and changes these reads them from `App`, where the reader has
//! them; here each window hands over what it changed and takes up what the others did, once a
//! poll. All of it happens on the UI thread, so the last change wins and nothing races. With one
//! window none of it runs.

use crate::app::App;
use crate::recents::Meta;
use crate::session::Folds;
use crate::windows::News;
#[cfg(feature = "scanner")]
use crate::windows::Id;
use reader_plugins::{Package, Storage};
use rune::Pixels;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

type Installed = Vec<(Package, Storage)>;

/// What was offered once, and a new version's toast closed: kept in the machine's state, which
/// each window reads again.
pub static OFFERS: News = News::new();

#[derive(Default)]
pub struct Together {
    rev: Cell<u64>,
    lists: RefCell<Lists>,
    thumbs: RefCell<HashMap<String, Pixels>>,
    plugins: RefCell<(u64, Rc<Installed>)>,
    /// The window the scanner is being used in: it serves one at a time.
    #[cfg(feature = "scanner")]
    scanner: Cell<Option<Id>>,
}

/// What a window last handed over or took up.
#[derive(Default)]
pub struct Seen {
    config: u64,
    rev: u64,
    lists: Lists,
    plugins: u64,
}

#[derive(Clone, Default)]
struct Lists {
    recent: Vec<PathBuf>,
    meta: HashMap<PathBuf, Meta>,
    folds: Vec<Folds>,
    reading: Vec<PathBuf>,
    /// The tabs' orientation and side; each window's rail has its own width and fold.
    place: [bool; 3],
}

fn place(s: &App) -> [bool; 3] {
    [s.tab_layout.vertical, s.tab_layout.end, s.tab_layout.bottom]
}

impl Lists {
    fn of(s: &App) -> Lists {
        Lists { recent: s.recent.clone(), meta: s.recents.meta.clone(), folds: s.folds.clone(), reading: s.reading_docs.clone(), place: place(s) }
    }

    fn are(&self, s: &App) -> bool {
        self.recent == s.recent && self.meta == s.recents.meta && self.folds == s.folds && self.reading == s.reading_docs && self.place == place(s)
    }

    fn put(&self, s: &mut App) {
        s.recent = self.recent.clone();
        s.recents.meta = self.meta.clone();
        s.folds = self.folds.clone();
        s.reading_docs = self.reading.clone();
        if self.place != place(s) {
            [s.tab_layout.vertical, s.tab_layout.end, s.tab_layout.bottom] = self.place;
            s.relayout();
        }
    }
}

/// `s`, a window just made, starts with what `other` has.
pub fn begin(s: &mut App, other: &App) {
    let lists = Lists::of(other);
    lists.put(s);
    s.recents.shown.clone_from(&other.recents.shown);
    s.together = Seen { config: crate::config::revision(), rev: s.shared.together.rev.get(), lists, plugins: 0 };
}

/// Once a poll: true when the others changed something this window shows.
pub fn poll(s: &mut App) -> bool {
    let config = crate::config::revision();
    let told = OFFERS.take();
    if s.shared.windows.count() < 2 {
        s.together.config = config;
        return false;
    }
    let mut changed = false;
    if std::mem::replace(&mut s.together.config, config) != config {
        crate::app::follow_config(s);
        changed = true;
    }
    if told {
        #[cfg(feature = "fs")]
        {
            s.default_app.forget();
            s.offers.forget();
        }
        s.updates.forget();
        changed = true;
    }
    let shared = Rc::clone(&s.shared);
    let t = &shared.together;
    if !s.together.lists.are(s) {
        let lists = Lists::of(s);
        s.together.lists = lists.clone();
        t.lists.replace(lists);
        t.thumbs.replace(s.recents.shown.clone());
        t.rev.set(t.rev.get() + 1);
        s.together.rev = t.rev.get();
        crate::windows::wake();
    } else if s.together.rev != t.rev.get() {
        s.together.rev = t.rev.get();
        let lists = t.lists.borrow().clone();
        lists.put(s);
        s.together.lists = lists;
        for (name, px) in t.thumbs.borrow().iter() {
            s.recents.shown.entry(name.clone()).or_insert_with(|| px.clone());
        }
        changed = true;
    }
    let (rev, plugins) = t.plugins.borrow().clone();
    if std::mem::replace(&mut s.together.plugins, rev) != rev {
        changed |= s.plugins.follow(&plugins);
    }
    changed
}

/// `s` closes, and what it changed last (its tabs among the recent files) goes to the others,
/// which it won't be polled for any more.
pub fn hand_over(s: &mut App) {
    let shared = Rc::clone(&s.shared);
    if !s.together.lists.are(s) {
        let t = &shared.together;
        t.lists.replace(Lists::of(s));
        t.thumbs.replace(s.recents.shown.clone());
        t.rev.set(t.rev.get() + 1);
        crate::windows::wake();
    }
}

/// A window installed or removed a plugin, or one's data changed.
pub fn plugins_changed(s: &mut App, now: Installed) {
    if s.shared.windows.count() < 2 {
        return;
    }
    let mut p = s.shared.together.plugins.borrow_mut();
    *p = (p.0 + 1, Rc::new(now));
    s.together.plugins = p.0;
    drop(p);
    crate::windows::wake();
}

/// Whether another window has the scanner.
#[cfg(all(feature = "scanner", feature = "agents"))]
pub fn scanner_elsewhere(s: &App) -> bool {
    s.shared.together.scanner.get().is_some_and(|w| w != s.id && s.shared.windows.is_open(w))
}

/// The scanner taken for this window. False when another has it, which comes to the front.
#[cfg(feature = "scanner")]
pub fn take_scanner(s: &App) -> bool {
    let held = &s.shared.together.scanner;
    if let Some(other) = held.get().filter(|w| *w != s.id && s.shared.windows.is_open(*w)) {
        if let Some(h) = crate::windows::handle(other) {
            h.open();
        }
        return false;
    }
    held.set(Some(s.id));
    true
}

#[cfg(feature = "scanner")]
pub fn give_scanner(s: &App) {
    let held = &s.shared.together.scanner;
    if held.get() == Some(s.id) {
        held.set(None);
    }
}
