//! Work of the library's off the UI thread, and the one answer it comes to.

use crate::library::wake;
use crate::windows::{Id, Windows};
use lanti_library::Error;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

/// `Error::code` of work that panicked (`errors` has its words).
pub const PANICKED: &str = "panicked";

/// One piece of work on a thread of its own. It always answers: `Err` when no thread could be
/// had for it, or when it panicked, which without this would leave whoever waits for it waiting
/// until the app is started again. Dropped, its answer is dropped too; the work goes on.
#[must_use = "the answer comes to this"]
pub struct Job<T>(Receiver<Result<T, Error>>);

impl<T: Send + 'static> Job<T> {
    /// `name` names the thread. The windows are woken when the answer is in ([`Job::poll`]).
    pub fn spawn(name: &str, work: impl FnOnce() -> T + Send + 'static) -> Job<T> {
        let (tx, rx) = channel();
        let none = tx.clone();
        let spawned = crate::background::spawn(name, move || {
            // Not sent: nobody waits for it any more.
            if tx.send(guarded(work)).is_ok() {
                wake();
            }
        });
        if let Err(e) = spawned
            && none.send(Err(Error::new("io", e.to_string()))).is_ok()
        {
            wake();
        }
        Job(rx)
    }

    /// The answer, once.
    pub fn poll(&self) -> Option<Result<T, Error>> {
        self.0.try_recv().ok()
    }

    /// The answer, waited for: on the way out only.
    pub fn wait(&self, at_most: Duration) -> Option<Result<T, Error>> {
        // Zero is a look: a page in the browser has no clock to wait by.
        if at_most.is_zero() { self.poll() } else { self.0.recv_timeout(at_most).ok() }
    }
}

/// Work asked for in windows, each with the title of its error there: a file being written, say.
/// Kept by the back end, so the answer comes to the window that asked, or, when that has closed,
/// to one that is open.
pub struct Asked<T>(Vec<(Id, &'static str, Job<T>)>);

impl<T> Default for Asked<T> {
    fn default() -> Asked<T> {
        Asked(Vec::new())
    }
}

impl<T: Send + 'static> Asked<T> {
    pub fn add(&mut self, me: Id, title: &'static str, job: Job<T>) {
        self.0.push((me, title, job));
    }

    /// Some of it goes on: quitting waits for it.
    pub fn busy(&self) -> bool {
        !self.0.is_empty()
    }

    /// The first answer for window `me`, with its title.
    pub fn poll(&mut self, me: Id, windows: &Windows) -> Option<(&'static str, Result<T, Error>)> {
        let theirs = |id: Id| id == me || !windows.is_open(id);
        let (i, r) = self.0.iter().enumerate().filter(|(_, (id, ..))| theirs(*id)).find_map(|(i, (.., job))| Some((i, job.poll()?)))?;
        let (_, title, _) = self.0.remove(i);
        Some((title, r))
    }
}

/// What `work` gives, or its panic as an error: for a thread that has more to do after it.
/// (The panic itself is in the log already, by the app's hook.)
pub fn guarded<T>(work: impl FnOnce() -> T) -> Result<T, Error> {
    // Nothing of it is used after a panic: what it had is dropped with it.
    catch_unwind(AssertUnwindSafe(work)).map_err(|_panic| Error::new(PANICKED, "something went wrong inside the app"))
}
