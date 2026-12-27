//! One thing worked out on a thread at a time, for what is wanted now: what a style or an item is
//! laid out as, while the person goes on to the next.

use crate::library::backend::jobs::Job;

type Work<T> = Box<dyn FnOnce() -> T + Send>;

/// The last answer, and what is on its way. What was wanted in between is never worked out.
pub struct Slot<K, T> {
    wanted: Option<K>,
    have: Option<(K, T)>,
    going: Option<(K, Job<T>)>,
    next: Option<Work<T>>,
}

impl<K, T> Default for Slot<K, T> {
    fn default() -> Slot<K, T> {
        Slot { wanted: None, have: None, going: None, next: None }
    }
}

impl<K: Clone + PartialEq, T: Send + 'static> Slot<K, T> {
    /// `key` is what is wanted from now on; `make` the work that gives it, asked for only when it
    /// isn't had or on its way.
    pub fn want<W: FnOnce() -> T + Send + 'static>(&mut self, key: K, make: impl FnOnce() -> W) {
        if self.wants(&key) {
            return;
        }
        self.next = None;
        self.wanted = Some(key.clone());
        if self.have.as_ref().is_some_and(|(k, _)| *k == key) || self.going.as_ref().is_some_and(|(k, _)| *k == key) {
            return;
        }
        if self.going.is_some() {
            self.next = Some(Box::new(make()));
        } else {
            self.going = Some((key, Job::spawn("library-cite", make())));
        }
    }

    /// Whether `key` is what is wanted already.
    pub fn wants(&self, key: &K) -> bool {
        self.wanted.as_ref() == Some(key)
    }

    /// Whether another answer is in.
    pub fn poll(&mut self) -> bool {
        let Some(r) = self.going.as_ref().and_then(|(_, job)| job.poll()) else { return false };
        let key = self.going.take().map(|(k, _)| k);
        if let (Some(work), Some(k)) = (self.next.take(), self.wanted.clone()) {
            self.going = Some((k, Job::spawn("library-cite", work)));
        }
        match (key, r) {
            (Some(k), Ok(v)) if self.wanted.as_ref() == Some(&k) => {
                self.have = Some((k, v));
                true
            }
            (_, Ok(_)) => false,
            // Said in the log by the job; what was there stays.
            (_, Err(_)) => true,
        }
    }

    /// What is wanted, once it is in.
    pub fn now(&self) -> Option<&T> {
        self.have.as_ref().filter(|(k, _)| self.wanted.as_ref() == Some(k)).map(|(_, v)| v)
    }

    /// The same, or what was there before it while it isn't.
    pub fn last(&self) -> Option<&T> {
        self.have.as_ref().map(|(_, v)| v)
    }

    pub fn busy(&self) -> bool {
        self.going.is_some()
    }
}
