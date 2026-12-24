//! The log file, written on its own thread (`log`): a log call hands its line to a bounded queue
//! and returns, never waiting on the disk. When the queue is full (the disk stalled) lines are
//! dropped and counted, not waited for. Past `MAX` bytes the file moves to `<name>.1.log`,
//! replacing the one there, so a program's logs never take more than twice `MAX`. Lines older than
//! `set_keep_days` are taken out of the files (`old.rs`) as logging starts, and once each day after.

use super::old;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, TrySendError, sync_channel};
use std::sync::{Arc, Mutex, Once};
use std::time::Duration;

/// The thread's name.
pub const THREAD: &str = "log";
/// A file's size before it moves aside (Hex trims at the same size).
pub const MAX: u64 = 10 << 20;
/// Lines waiting for the disk before more are dropped.
const QUEUE: usize = 8192;

enum Msg {
    Line(Vec<u8>),
    Flush(SyncSender<()>),
    /// The number of days kept changed.
    Clear,
}

type Start = Box<dyn FnOnce() + Send>;

pub struct Sink {
    tx: SyncSender<Msg>,
    /// The thread, until the first line (or `start`) starts it.
    start: Mutex<Option<Start>>,
    started: Once,
    dropped: Arc<AtomicU64>,
}

impl Sink {
    /// A log file at `path`, its thread not started yet. Once it is, it runs `first`, then
    /// writes `header`, then the lines.
    pub fn new(path: PathBuf, header: String, first: Start) -> Sink {
        let (tx, rx) = sync_channel(QUEUE);
        let dropped = Arc::new(AtomicU64::new(0));
        let lost = dropped.clone();
        let start: Start = Box::new(move || {
            let spawned = std::thread::Builder::new().name(THREAD.into()).spawn(move || run(&path, &header, first, &rx, &lost));
            if let Err(e) = spawned {
                eprintln!("can't start logging: {e}");
            }
        });
        Sink { tx, start: Mutex::new(Some(start)), started: Once::new(), dropped }
    }

    pub fn start(&self) {
        self.started.call_once(|| {
            if let Some(f) = self.start.lock().unwrap_or_else(|e| e.into_inner()).take() {
                f();
            }
        });
    }

    pub fn send(&self, line: &[u8]) {
        self.start();
        if let Err(TrySendError::Full(_)) = self.tx.try_send(Msg::Line(line.to_vec())) {
            self.dropped.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// Takes out the lines too old now, if logging has started (it does so itself as it starts).
    pub fn clear(&self) {
        if self.started.is_completed() {
            let _ = self.tx.try_send(Msg::Clear);
        }
    }

    /// Waits until the lines sent so far are written, at most `timeout`.
    pub fn flush(&self, timeout: Duration) {
        if !self.started.is_completed() {
            return;
        }
        let (done, written) = sync_channel(1);
        if self.tx.try_send(Msg::Flush(done)).is_ok() {
            let _ = written.recv_timeout(timeout);
        }
    }
}

fn run(path: &Path, header: &str, first: Start, rx: &Receiver<Msg>, dropped: &AtomicU64) {
    first();
    let mut out = Out::open(path);
    // Before the first line: another process may be replacing the file.
    out.clear();
    out.write(line("INFO", header).as_bytes());
    while let Ok(msg) = rx.recv() {
        let mut next = Some(msg);
        while let Some(msg) = next {
            match msg {
                Msg::Line(b) => {
                    // Each line starts with its time: the first of another day. Before it's written, as
                    // the CLI may have replaced the file since, and this one is still the old one.
                    if b.get(..old::DAY).is_some_and(|d| d != out.cleared.as_bytes()) {
                        out.clear();
                    }
                    out.write(&b);
                }
                Msg::Clear => out.clear(),
                Msg::Flush(done) => {
                    out.flush();
                    let _ = done.send(());
                }
            }
            let n = dropped.swap(0, Ordering::Relaxed);
            if n > 0 {
                out.write(line("WARN", &format!("{n} log lines dropped: the disk was too slow")).as_bytes());
            }
            next = rx.try_recv().ok();
        }
        out.flush();
    }
}

/// A line of our own in the shape of the fmt layer's.
fn line(level: &str, words: &str) -> String {
    use tracing_subscriber::fmt::time::FormatTime;
    let mut at = String::new();
    let _ = tracing_subscriber::fmt::time::SystemTime.format_time(&mut tracing_subscriber::fmt::format::Writer::new(&mut at));
    format!("{at} {level:>5} {THREAD} reader_log: {words}\n")
}

/// `app.log` → `app.1.log`.
pub fn previous(path: &Path) -> PathBuf {
    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    match path.extension() {
        Some(ext) => path.with_file_name(format!("{stem}.1.{}", ext.to_string_lossy())),
        None => path.with_file_name(format!("{stem}.1")),
    }
}

struct Out {
    path: PathBuf,
    file: Option<BufWriter<File>>,
    len: u64,
    /// The day old lines were last taken out, as a line's time has it.
    cleared: String,
}

impl Out {
    fn open(path: &Path) -> Out {
        let mut out = Out { path: path.to_path_buf(), file: None, len: 0, cleared: String::new() };
        if let Some(dir) = path.parent()
            && let Err(e) = private_dir(dir)
        {
            eprintln!("can't make the log folder {}: {e}", dir.display());
            return out;
        }
        if std::fs::metadata(path).is_ok_and(|m| m.len() > MAX) {
            let _ = std::fs::rename(path, previous(path));
        }
        out.reopen();
        out
    }

    fn reopen(&mut self) {
        let mut o = std::fs::OpenOptions::new();
        o.create(true).append(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
        match o.open(&self.path) {
            Ok(f) => {
                self.len = f.metadata().map_or(0, |m| m.len());
                self.file = Some(BufWriter::with_capacity(64 << 10, f));
            }
            Err(e) => eprintln!("can't write the log file {}: {e}", self.path.display()),
        }
    }

    fn write(&mut self, b: &[u8]) {
        let Some(f) = &mut self.file else { return };
        if f.write_all(b).is_ok() {
            self.len += b.len() as u64;
        }
        if self.len > MAX {
            self.flush();
            self.file = None;
            let _ = std::fs::rename(&self.path, previous(&self.path));
            self.reopen();
        }
    }

    /// Takes out what is too old, in every log in the folder: the CLI's too, which opens its own only
    /// when it has something to say.
    fn clear(&mut self) {
        self.cleared = old::today();
        self.flush();
        // Closed meanwhile: a file with old lines is replaced.
        self.file = None;
        if let Some(dir) = self.path.parent() {
            old::clear(dir, super::keep_days());
        }
        self.reopen();
    }

    fn flush(&mut self) {
        if let Some(f) = &mut self.file {
            let _ = f.flush();
        }
    }
}

/// The folder, readable by this user only: logs name the files read.
fn private_dir(dir: &Path) -> std::io::Result<()> {
    let mut b = std::fs::DirBuilder::new();
    b.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut b, 0o700);
    b.create(dir)
}
