//! The app's windows. Every window is an `App` of its own, all of them on the one UI thread; what
//! they share is here ([`Shared`]), handed to each as it opens, so there is one of it however
//! many windows there are (docs/plans/windows.md). It never knows an `App`: a window asks, and
//! hears what came of it when it next looks.

use crate::app::App;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

/// A window's number, never used again in this process.
pub type Id = u64;

/// What every window shares.
pub struct Shared {
    pub windows: Rc<Windows>,
    pub library: Rc<crate::library::back::Back>,
    pub docs: Rc<crate::documents::Documents>,
}

impl Shared {
    /// For the app's first window.
    pub fn new() -> Rc<Shared> {
        let windows = Rc::new(Windows::default());
        Rc::new(Shared { library: Rc::new(crate::library::back::Back::new(Rc::clone(&windows))), docs: Rc::default(), windows })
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
        static NEXT: AtomicU64 = AtomicU64::new(1);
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
    s.shared.windows.closed(s.id);
    s.shared.library.window_closed(s.id);
    s.shared.docs.window_closed(s.id);
    drop_waker(s.id);
    // The document it kept for the others is another's to keep now.
    wake();
}

/// How each window is woken from another thread.
static WAKERS: Mutex<Vec<(Id, rune::Waker)>> = Mutex::new(Vec::new());

pub fn set_waker(id: Id, w: rune::Waker) {
    let mut all = WAKERS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    all.retain(|(x, _)| *x != id);
    all.push((id, w));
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
