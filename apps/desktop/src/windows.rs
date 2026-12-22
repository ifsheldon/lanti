//! The app's windows. Every window is an `App` of its own, all of them on the one UI thread; what
//! they share is here ([`Shared`]), handed to each as it opens, so there is one of it however
//! many windows there are (docs/plans/windows.md). It never knows an `App`: a window asks, and
//! hears what came of it when it next looks.

pub mod drag;
pub mod open;

use crate::app::App;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

/// A window's number, never used again in this process.
pub type Id = u64;
/// The one the app starts with.
pub const FIRST: Id = 1;

/// There can be more than one: not in the browser, where the page is the window.
pub const BUILT: bool = !cfg!(target_arch = "wasm32");

/// What every window shares.
pub struct Shared {
    pub windows: Rc<Windows>,
    pub library: Rc<crate::library::back::Back>,
    pub docs: Rc<crate::documents::Documents>,
    pub together: crate::together::Together,
    /// The launch's own things are done: they come up in the first window alone.
    pub launched: Cell<bool>,
    /// Restart to update is quitting the app: the quit installs the update and opens it.
    pub restarting: Cell<bool>,
    /// Grows when a quit is called off. A window that has answered a quit's questions says for
    /// which (`Edits::quit_ready`), so it isn't asked twice while the others are.
    pub quits: Cell<u64>,
    /// The windows with nothing unsaved, for an update that restarts by itself.
    pub idle: RefCell<Vec<Id>>,
    pub recovery: crate::recovery::Shared,
    pub exchange: open::Exchange,
}

impl Shared {
    /// For the app's first window.
    pub fn new() -> Rc<Shared> {
        let windows = Rc::new(Windows::default());
        Rc::new(Shared { library: Rc::new(crate::library::back::Back::new(Rc::clone(&windows))), docs: Rc::default(), windows, together: Default::default(), launched: Cell::new(false), restarting: Cell::new(false), quits: Cell::new(0), idle: RefCell::default(), recovery: Default::default(), exchange: Default::default() })
    }
}

/// Which windows are open, the last used first.
#[derive(Default)]
pub struct Windows {
    open: RefCell<Vec<Id>>,
}

impl Windows {
    /// A window opens: its number.
    pub fn open(&self) -> Id {
        static NEXT: AtomicU64 = AtomicU64::new(FIRST);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        self.open.borrow_mut().insert(0, id);
        id
    }

    /// The person went to window `id`.
    pub fn used(&self, id: Id) {
        let mut open = self.open.borrow_mut();
        if let Some(at) = open.iter().position(|&w| w == id) {
            open[..=at].rotate_right(1);
        }
    }

    pub fn closed(&self, id: Id) {
        self.open.borrow_mut().retain(|&w| w != id);
    }

    /// The window last used, of those open.
    pub fn last_used(&self) -> Option<Id> {
        self.open.borrow().first().copied()
    }

    pub fn is_open(&self, id: Id) -> bool {
        self.open.borrow().contains(&id)
    }

    pub fn all(&self) -> Vec<Id> {
        self.open.borrow().clone()
    }

    pub fn count(&self) -> usize {
        self.open.borrow().len()
    }
}

/// The window closed (the app goes on while another is open): what is its own is kept, and what
/// waited for it goes on in the window last used.
pub fn closed(s: &mut App, _: &mut rune::Tx) {
    crate::library::on_close(s);
    #[cfg(not(target_arch = "wasm32"))]
    crate::library::resident::window_closed(s.shared.windows.count() < 2);
    // The app goes on: its tabs are closed (they're among the recent files then), and it's no
    // longer in the session.
    if s.shared.windows.count() > 1 {
        for i in (0..s.tabs.len()).rev() {
            s.remove_tab(i, false);
        }
        crate::together::hand_over(s);
        open::forget(s);
        s.save_session(false);
    }
    // A scan or dropped pictures never saved, let go of with the window that showed them.
    for i in (0..s.tabs.len()).filter(|&i| s.tabs[i].edit.untitled && !crate::documents::in_another_window(s, i)) {
        crate::edit::image_pages::forget(&s.tabs[i].path);
    }
    s.shared.windows.closed(s.id);
    s.shared.library.window_closed(s.id);
    s.shared.docs.window_closed(s.id);
    crate::viewer::window_closed(s.id);
    drop_waker(s.id);
    handles().retain(|(x, _)| *x != s.id);
    // The document it kept for the others is another's to keep now.
    wake();
}

/// The person came to this window. What was being typed in the one before is taken into its
/// document, so the two never change it halfway at once.
pub fn focused(s: &App) {
    let before = s.shared.windows.last_used().filter(|w| *w != s.id);
    s.shared.windows.used(s.id);
    if before.is_some() {
        crate::library::came_forward(s);
    }
    if let Some(h) = before.and_then(handle) {
        h.update(|s: &mut App, _: &mut rune::Tx| {
            crate::edit::commit_typing(s);
        });
    }
}

/// The app quits, one window's `on_quit` after another. True in the last, for what is the whole
/// app's.
pub fn last_to_quit(s: &App) -> bool {
    s.shared.windows.closed(s.id);
    s.shared.windows.count() == 0
}

/// Window `id`'s key, by which Rune tells the windows apart.
pub fn key(id: Id) -> String {
    format!("window-{id}")
}

/// The windows from outside their own code: to bring one forward, or to run something in it
/// (`AppHandle::update`).
static HANDLES: Mutex<Vec<(Id, rune::AppHandle<App>)>> = Mutex::new(Vec::new());

fn handles() -> std::sync::MutexGuard<'static, Vec<(Id, rune::AppHandle<App>)>> {
    HANDLES.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

pub fn set_handle(id: Id, h: rune::AppHandle<App>) {
    let mut all = handles();
    all.retain(|(x, _)| *x != id);
    all.push((id, h));
}

pub fn handle(id: Id) -> Option<rune::AppHandle<App>> {
    handles().iter().find(|(x, _)| *x == id).map(|(_, h)| h.clone())
}

/// Any window's, for what is the whole app's (its light or dark).
pub fn any_handle() -> Option<rune::AppHandle<App>> {
    handles().first().map(|(_, h)| h.clone())
}

thread_local! {
    static POLLING: Cell<Id> = const { Cell::new(0) };
}

/// Window `id`'s poll begins: whose [`News`] is asked for until the next one's. Only a poll may
/// ask; between polls any window's handlers can run.
pub fn polls(id: Id) {
    POLLING.set(id);
}

/// Something changed that every window shows: each hears of it once, at its next poll.
pub struct News {
    rev: AtomicU64,
    seen: Mutex<Vec<(Id, u64)>>,
}

impl Default for News {
    fn default() -> News {
        News::new()
    }
}

impl News {
    pub const fn new() -> News {
        News { rev: AtomicU64::new(0), seen: Mutex::new(Vec::new()) }
    }

    pub fn tell(&self) {
        self.rev.fetch_add(1, Ordering::AcqRel);
    }

    /// Whether it changed since the window polling last asked.
    pub fn take(&self) -> bool {
        let (id, now) = (POLLING.get(), self.rev.load(Ordering::Acquire));
        let mut seen = self.seen.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        match seen.iter_mut().find(|(w, _)| *w == id) {
            Some((_, was)) => std::mem::replace(was, now) != now,
            None => {
                seen.push((id, now));
                now != 0
            }
        }
    }
}

/// Messages every window hears, each once, at its next poll: which one a message is for, only the
/// windows know. Gone once all of them have it.
pub struct Post<T> {
    kept: Mutex<Kept<T>>,
}

struct Kept<T> {
    /// The number of the first message still here.
    first: u64,
    messages: Vec<T>,
    /// The next message each window hasn't heard.
    next: Vec<(Id, u64)>,
}

impl<T: Clone> Default for Post<T> {
    fn default() -> Post<T> {
        Post::new()
    }
}

impl<T: Clone> Post<T> {
    pub const fn new() -> Post<T> {
        Post { kept: Mutex::new(Kept { first: 0, messages: Vec::new(), next: Vec::new() }) }
    }

    pub fn send(&self, message: T) {
        self.kept.lock().unwrap_or_else(std::sync::PoisonError::into_inner).messages.push(message);
    }

    /// What the window polling hasn't heard yet.
    pub fn take(&self) -> Vec<T> {
        let id = POLLING.get();
        let mut k = self.kept.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let end = k.first + k.messages.len() as u64;
        let from = match k.next.iter_mut().find(|(w, _)| *w == id) {
            Some((_, at)) => std::mem::replace(at, end),
            None => {
                k.next.push((id, end));
                k.first
            }
        };
        if from >= end {
            return Vec::new();
        }
        let new = k.messages[from.saturating_sub(k.first) as usize..].to_vec();
        k.next.retain(|(w, _)| *w == id || woken(*w));
        let heard = k.next.iter().map(|(_, at)| *at).min().unwrap_or(end);
        // A window that hasn't polled yet has heard nothing.
        if all_woken().iter().all(|w| k.next.iter().any(|(x, _)| x == w)) {
            let gone = (heard - k.first) as usize;
            k.messages.drain(..gone);
            k.first = heard;
        }
        new
    }
}

/// State a module of the reader's keeps beside `App`, one for each window.
pub struct Own<T>(RefCell<BTreeMap<Id, T>>);

impl<T: Default> Default for Own<T> {
    fn default() -> Own<T> {
        Own::new()
    }
}

impl<T: Default> Own<T> {
    pub const fn new() -> Own<T> {
        Own(RefCell::new(BTreeMap::new()))
    }

    pub fn with<R>(&self, id: Id, f: impl FnOnce(&mut T) -> R) -> R {
        f(self.0.borrow_mut().entry(id).or_default())
    }
}

/// How each window is woken from another thread.
static WAKERS: Mutex<Vec<(Id, rune::Waker)>> = Mutex::new(Vec::new());

pub fn set_waker(id: Id, w: rune::Waker) {
    let mut all = WAKERS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    all.retain(|(x, _)| *x != id);
    all.push((id, w));
}

fn all_woken() -> Vec<Id> {
    WAKERS.lock().unwrap_or_else(std::sync::PoisonError::into_inner).iter().map(|(id, _)| *id).collect()
}

fn woken(id: Id) -> bool {
    all_woken().contains(&id)
}

pub fn drop_waker(id: Id) {
    WAKERS.lock().unwrap_or_else(std::sync::PoisonError::into_inner).retain(|(x, _)| *x != id);
}

/// Wake every window: what a thread finished may be for any of them, and each looks for itself.
pub fn wake() {
    let all: Vec<rune::Waker> = WAKERS.lock().unwrap_or_else(std::sync::PoisonError::into_inner).iter().map(|(_, w)| w.clone()).collect();
    for w in all {
        w();
    }
}
