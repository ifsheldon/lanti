//! The service a browser extension saves papers through (spec 7.5): Zotero's
//! Connector API v3 on 127.0.0.1, as far as the extension uses it for papers, over the
//! reference library. The CLI (`lib connector`) and the app run the same one, each through its
//! own [`Host`]: where saves go, which projects may be picked, and who is told.
//!
//! - `http`: one request a connection, and what is let in at all;
//! - `session`: one press of the extension's button, and what became of its items;
//! - `places`: where a save goes, as the extension knows it;
//! - `received`: what comes with a request: a PDF, and what its headers say;
//! - `service`: the requests, answered.
//!
//! The extension's own names for things stay (`sessionID`, `saveItems`): Zotero's unmodified
//! extension works against this too. What is ours is added beside them, in `items` and `lanti`.

mod http;
mod places;
mod received;
mod service;
mod session;

use lanti_library::{Collection, Kept, Project};
use lanti_library::ingest::Services;
use service::Service;
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread::JoinHandle;
use std::time::Duration;

/// Where the service listens unless told otherwise: not Zotero's 23119, unassigned by IANA, and
/// below every system's range for outgoing connections. The extension's default is the same.
pub const PORT: u16 = 20353;

/// The protocol's version, as the extension names it in every request.
pub(crate) const API_VERSION: u32 = 3;

/// The Zotero desktop whose answers these follow (`zotero-pins/zotero`).
pub(crate) const ZOTERO_VERSION: &str = "11.0";

/// Connections answered at once; the extension opens a few. Each may be a thread that waits a few
/// seconds for a head that never comes, so there is room for some of those.
const MAX_CONNECTIONS: usize = 64;

/// A project, and a collection in it (empty: the top).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    pub root: PathBuf,
    pub collection: Collection,
}

impl Place {
    /// Whether the project (its marker file named `marker`) has the collection's folder, in any
    /// of its reference directories; the top is always there.
    pub fn on_disk(&self, marker: &str) -> bool {
        let folder: PathBuf = self.collection.iter().collect();
        self.collection.is_empty() || Project::open(&self.root, marker).is_ok_and(|p| p.refs_dirs().iter().any(|(_, refs)| refs.join(&folder).is_dir()))
    }
}

/// What became of something.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    Added,
    /// A PDF was put into an item.
    Attached,
    /// A PDF took the place of an item's.
    Replaced,
    Moved,
    Tagged,
    /// The project has it already; nothing was changed.
    Duplicate,
    Failed,
    /// Something went wrong beside a save that went through.
    Warning,
}

impl What {
    /// The plain word reports use.
    pub fn code(self) -> &'static str {
        match self {
            What::Added => "added",
            What::Attached => "attached",
            What::Replaced => "replaced",
            What::Moved => "moved",
            What::Tagged => "tagged",
            What::Duplicate => "duplicate",
            What::Failed => "failed",
            What::Warning => "warning",
        }
    }
}

/// Something the service did, for whoever runs it to show.
#[derive(Clone, Debug)]
pub struct Event {
    pub what: What,
    /// The project's.
    pub root: PathBuf,
    /// The item it is about; `None` when there is none, as for one that couldn't be made.
    pub item: Option<About>,
    pub message: Option<String>,
}

/// The item an [`Event`] is about.
#[derive(Clone, Debug)]
pub struct About {
    pub key: String,
    /// Its folder, when it is known: an item a dry run would have made has none.
    pub dir: Option<PathBuf>,
}

/// Who runs the service. Called from its threads, one per request.
pub trait Host: Send + Sync {
    /// The project marker's file name.
    fn marker(&self) -> &str;
    /// Where the next save goes; `None` when there is no project yet.
    fn target(&self) -> Option<Place>;
    /// Whether the place's collection was deleted, though its folder is still there for the
    /// person to take that back: what went in would go to the trash with it.
    fn deleted(&self, _place: &Place) -> bool {
        false
    }
    /// The projects a save may be moved to, the target's among them.
    fn projects(&self) -> Vec<PathBuf>;
    /// What ingest works through.
    fn services(&self) -> Services<'_>;
    /// Report what would be written, and write nothing.
    fn dry_run(&self) -> bool {
        false
    }
    /// For the state store, from an operation's result.
    fn keep(&self, kept: &[Kept]);
    fn event(&self, e: &Event);
    /// The library's own window, for whoever runs one.
    fn window(&self) -> Option<&dyn Window> {
        None
    }
}

/// Where a saved item can be shown to the person.
pub trait Window {
    /// Show the item in the folder `dir`, of the project at `root`; the extension brings the window
    /// to the front. False when it couldn't be.
    fn show(&self, root: &Path, dir: &Path) -> bool;
}

/// The service while it runs; dropping it stops it.
pub struct Running {
    port: u16,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Running {
    /// Answer for as long as the process lives.
    pub fn wait(mut self) {
        if let Some(t) = self.thread.take() {
            // It ends only when told to, and nothing is left to tell it.
            t.join().unwrap_or_default();
        }
    }

    pub fn port(&self) -> u16 {
        self.port
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        // The thread waits in `accept`: a connection wakes it to see the flag. One that can't be
        // made means it isn't listening any more.
        drop(TcpStream::connect_timeout(&SocketAddr::from((Ipv4Addr::LOCALHOST, self.port)), Duration::from_millis(200)));
    }
}

/// Listen on 127.0.0.1 (`port` 0: any free one) and answer until the result is dropped. Fails
/// when the port is taken, by another Lanti or another program.
pub fn serve(port: u16, host: Arc<dyn Host>) -> std::io::Result<Running> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))?;
    let port = listener.local_addr()?.port();
    let stop = Arc::new(AtomicBool::new(false));
    let stopping = Arc::clone(&stop);
    let thread = std::thread::Builder::new().name("connector".into()).spawn(move || accept(&listener, &stopping, port, &Arc::new(Service::new(host))))?;
    Ok(Running { port, stop, thread: Some(thread) })
}

fn accept(listener: &TcpListener, stop: &AtomicBool, port: u16, service: &Arc<Service>) {
    let open = Arc::new(AtomicUsize::new(0));
    loop {
        let got = listener.accept();
        if stop.load(Ordering::Acquire) {
            return;
        }
        let Ok((s, _)) = got else {
            // Out of file handles, say: wait for some to close rather than spin.
            std::thread::sleep(Duration::from_millis(100));
            continue;
        };
        if open.load(Ordering::Acquire) >= MAX_CONNECTIONS {
            continue;
        }
        open.fetch_add(1, Ordering::AcqRel);
        let (service, mine) = (Arc::clone(service), Arc::clone(&open));
        let started = std::thread::Builder::new().name("connector-request".into()).spawn(move || {
            let _count = std::mem::DropGuard::new(mine, |n| {
                n.fetch_sub(1, Ordering::AcqRel);
            });
            // A peer that went away, or never spoke HTTP: there is no one to tell.
            one(s, port, &service).unwrap_or_default();
        });
        if started.is_err() {
            open.fetch_sub(1, Ordering::AcqRel);
        }
    }
}

fn one(s: TcpStream, port: u16, service: &Service) -> std::io::Result<()> {
    let (head, mut body) = http::read(s)?;
    let reply = http::refused(&head, port).unwrap_or_else(|| service.handle(&head, &mut body));
    http::answer(body, &reply)
}
