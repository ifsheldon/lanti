//! One press of the extension's button. The extension names it with an id of its own and sends
//! everything that follows (the PDF, another collection, tags) under that id; the service keeps
//! where it went and what became of each item. Only in memory, and only for a while: the id is
//! how requests are tied together, not who sent them.

use crate::Place;
use lanti_library::ingest::{Incomplete, web};
use lanti_library::{Collection, Error, FileKind};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::mem::DropGuard;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// How long an untouched session is kept: the popup is long gone, but a person can come back to
/// the page and open it again.
const KEPT: Duration = Duration::from_secs(60 * 60);

/// A file of ours, removed when nothing holds it.
pub type Held = DropGuard<PathBuf, fn(PathBuf)>;

/// What a PDF sent for an item does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Takes {
    /// Goes into the item this session made.
    New,
    /// Nothing yet: the project had it already, and the person hasn't said what to do.
    Undecided,
    /// Replaces the existing item's, or is its first.
    Replace,
    /// Goes beside the existing item's, as that arXiv version.
    Version(u32),
    /// Nothing: the person said no, or the PDF is in.
    Nothing,
}

/// What became of an item.
pub enum Status {
    /// This session made it (a second copy included).
    Created(Option<Incomplete>),
    /// The project had it already.
    Duplicate,
    /// The project had this arXiv paper already, in the version `have`.
    OtherVersion { have: u32, new: u32 },
    Failed(Error),
}

/// One item of a session.
pub struct Saved {
    /// The extension's id for it.
    pub id: String,
    pub title: String,
    /// What it is made of, to make another of it; `None` for a PDF on its own.
    pub record: Option<web::Record>,
    /// The PDF on its own, kept while the person is asked.
    pub file: Option<(Held, web::Received)>,
    pub status: Status,
    pub root: PathBuf,
    pub collection: Collection,
    pub key: String,
    /// The item's `added`: with the key, that it is still the one meant.
    pub added: Option<String>,
    /// What the page has of it to send.
    pub offers: FileKind,
    /// Whether the item has one of that kind, which one that is sent replaces.
    pub has_pdf: bool,
    pub takes: Takes,
    /// A second copy was asked for: the same PDF may be in the project twice.
    pub twice: bool,
    /// Tags this session gives what it makes.
    pub tags: Vec<String>,
    pub possible: Vec<String>,
    /// Attachments sent for it, by the extension's id: the content's hash and the answer.
    pub sent: HashMap<String, (String, Value)>,
    /// Its Zotero type, for the popup's icon.
    pub kind: &'static str,
}

impl Saved {
    pub fn made(&self) -> bool {
        matches!(self.status, Status::Created(_))
    }

    pub fn to_json(&self) -> Value {
        // The word, and why it failed or is incomplete.
        let (status, why) = match &self.status {
            Status::Created(why) => ("created", why.as_ref().map(|i| (i.reason.code(), &i.message))),
            Status::Duplicate => ("duplicate", None),
            Status::OtherVersion { .. } => ("other_version", None),
            Status::Failed(e) => ("failed", Some((e.code(), &e.message))),
        };
        let mut v = json!({ "id": self.id, "status": status, "title": self.title, "key": self.key, "hasPDF": self.has_pdf, "itemType": self.kind });
        if let Status::OtherVersion { have, new } = self.status {
            v["versions"] = json!({ "have": have, "new": new });
        }
        if self.takes == Takes::Undecided {
            let mut c = vec!["replace", "new", "cancel"];
            if matches!(self.status, Status::OtherVersion { .. }) {
                c.insert(1, "version");
            }
            v["choices"] = json!(c);
        }
        if !self.possible.is_empty() {
            v["possibleDuplicates"] = json!(self.possible);
        }
        if let Some((code, message)) = why {
            v["error"] = json!({ "code": code, "message": message });
        }
        v
    }
}

#[derive(Default)]
pub struct Session {
    /// Where the save went: fixed when it began.
    pub place: Option<Place>,
    pub tags: Vec<String>,
    pub items: Vec<Saved>,
    /// What the first request was answered with: the same request again gets it again.
    pub answer: Option<(u16, Value)>,
}

struct Slot {
    /// The first request's content.
    request: String,
    touched: Instant,
    session: Arc<Mutex<Session>>,
}

#[derive(Default)]
pub struct Sessions {
    all: Mutex<HashMap<String, Slot>>,
    /// A thread is there to prune them ([`Sessions::clear_later`]).
    clearing: AtomicBool,
}

pub fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Sessions {
    /// Forget the sessions nobody came back to. Whether any is left.
    fn prune(&self) -> bool {
        let mut all = lock(&self.all);
        all.retain(|_, s| s.touched.elapsed() < KEPT || Arc::strong_count(&s.session) > 1);
        !all.is_empty()
    }

    /// A PDF waits for an answer: forgotten in its time though no other request comes.
    pub fn clear_later(this: &Arc<Self>) {
        if this.clearing.swap(true, Ordering::AcqRel) {
            return;
        }
        let all = Arc::downgrade(this);
        let wait = move || {
            loop {
                std::thread::sleep(KEPT);
                let Some(s) = all.upgrade() else { return };
                if !s.prune() {
                    s.clearing.store(false, Ordering::Release);
                    return;
                }
            }
        };
        // Without a thread it goes with the next save.
        std::thread::Builder::new().name("connector-sessions".into()).spawn(wait).map(drop).unwrap_or_default();
    }

    /// The session `id`, made if it's new. `None` when it is there for another request.
    pub fn begin(&self, id: &str, request: &str) -> Option<Arc<Mutex<Session>>> {
        self.prune();
        let mut all = lock(&self.all);
        let slot = all.entry(id.to_string()).or_insert_with(|| Slot { request: request.to_string(), touched: Instant::now(), session: Arc::default() });
        let found = (slot.request == request).then(|| Arc::clone(&slot.session));
        drop(all);
        found
    }

    pub fn get(&self, id: &str) -> Option<Arc<Mutex<Session>>> {
        let mut all = lock(&self.all);
        let slot = all.get_mut(id)?;
        slot.touched = Instant::now();
        let found = Arc::clone(&slot.session);
        drop(all);
        Some(found)
    }

    /// Nothing came of `session`, which is `id`'s: the same id may try again. One that the same
    /// request, sent again, waits for stays, for what that comes to.
    pub fn forget(&self, id: &str, session: Arc<Mutex<Session>>) {
        let mut all = lock(&self.all);
        drop(session);
        if all.get(id).is_some_and(|slot| Arc::strong_count(&slot.session) == 1) {
            all.remove(id);
        }
    }
}
