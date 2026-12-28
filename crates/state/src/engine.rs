//! The one file that knows the engine: SQLite, compiled in, through `rusqlite` (a native library,
//! so it stays behind this boundary, AGENTS.md). Everything above it sees `Db` (statements in,
//! rows of [`Val`] out) and the library's `Error`; nothing of rusqlite is public.
//!
//! Why SQLite: the app keeps the store open for its whole run while a CLI command reads and writes
//! the same file, which SQLite's WAL mode allows (readers never wait; writers take turns, and a
//! write here is microseconds); it checkpoints its own log and starts it again from the top, so
//! the log stays a few megabytes however long the app runs; it refuses a file that isn't a
//! database without writing to it; and it is the file format's own implementation. Bundled (see
//! Cargo.toml): one known SQLite version on every platform.

use crate::{Error, ErrorKind, Result};
use rusqlite::types::{Assign, ValueRef};
use rusqlite::{Connection, OpenFlags, ToSql, params_from_iter};
use std::mem::DropGuard;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// How long a statement waits for another process's write to finish before giving up as `Locked`.
/// A write here takes microseconds (a reading place: 7 µs median) and the CLI's are as short, so
/// any wait is short; one that runs this long means something holds a transaction open, which is
/// better reported than waited on without end. Long enough to ride out a checkpoint or a slow
/// disk; short enough that a CLI command doesn't seem to hang.
const BUSY_TIMEOUT: Duration = Duration::from_secs(2);

/// A column's value.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Val {
    Null,
    Int(i64),
    Real(f64),
    Text(String),
}

impl Val {
    pub fn int(&self) -> Option<i64> {
        match self {
            Val::Int(i) => Some(*i),
            _ => None,
        }
    }
    pub fn real(&self) -> Option<f64> {
        match self {
            Val::Real(f) => Some(*f),
            // A number SQLite stored as an integer, read as a real: the nearest one.
            #[expect(clippy::cast_precision_loss, reason = "past 2^53 the nearest f64 is the value wanted")]
            Val::Int(i) => Some(*i as f64),
            _ => None,
        }
    }
    pub fn text(&self) -> Option<&str> {
        match self {
            Val::Text(s) => Some(s),
            _ => None,
        }
    }
}

impl From<&str> for Val {
    fn from(s: &str) -> Self {
        Val::Text(s.to_string())
    }
}
impl From<String> for Val {
    fn from(s: String) -> Self {
        Val::Text(s)
    }
}
impl From<i64> for Val {
    fn from(i: i64) -> Self {
        Val::Int(i)
    }
}
impl From<f64> for Val {
    fn from(f: f64) -> Self {
        Val::Real(f)
    }
}
impl<T: Into<Val>> From<Option<T>> for Val {
    fn from(v: Option<T>) -> Self {
        v.map_or(Val::Null, Into::into)
    }
}

impl ToSql for Val {
    fn to_sql(&self, a: Assign) -> rusqlite::Result<()> {
        match self {
            Val::Null => ValueRef::Null,
            Val::Int(i) => ValueRef::Integer(*i),
            Val::Real(f) => ValueRef::Real(*f),
            Val::Text(s) => ValueRef::Text(s.as_bytes()),
        }
        .to_sql(a)
    }
}

fn from_sql(v: ValueRef<'_>) -> Val {
    match v {
        ValueRef::Integer(i) => Val::Int(i),
        ValueRef::Real(f) => Val::Real(f),
        ValueRef::Text(s) => Val::Text(String::from_utf8_lossy(s).into_owned()),
        // This store writes no blobs; one in the file isn't ours.
        ValueRef::Null | ValueRef::Blob(_) => Val::Null,
    }
}

/// The engine's errors as this crate's. A file that isn't a database or whose pages don't
/// read is `Corrupt` wherever it shows (at open, or later on a page first read then); another
/// process's write lasting longer than [`BUSY_TIMEOUT`] is `Locked`.
fn map(e: rusqlite::Error, path: &Path) -> Error {
    use rusqlite::ffi::ErrorCode as C;
    let (kind, msg) = match &e {
        rusqlite::Error::SqliteFailure(f, m) => {
            let msg = m.clone().unwrap_or_else(|| e.to_string());
            let kind = match f.code {
                C::NotADatabase | C::DatabaseCorrupt => ErrorKind::Corrupt,
                C::DatabaseBusy | C::DatabaseLocked => ErrorKind::Locked,
                C::CannotOpen | C::PermissionDenied | C::SystemIoFailure | C::DiskFull | C::ReadOnly | C::NoLargeFileSupport => ErrorKind::Io,
                _ => ErrorKind::Engine,
            };
            (kind, msg)
        }
        _ => (ErrorKind::Engine, e.to_string()),
    };
    let msg = if kind == ErrorKind::Locked { format!("another process kept the store busy for over {} s ({msg})", BUSY_TIMEOUT.as_secs()) } else { msg };
    Error::new(kind, msg).at(path)
}

/// An open database file: one connection, used from one thread at a time (rusqlite's
/// `Connection` is `Send` and not `Sync`, so `Store` can move to the app's store thread).
pub(crate) struct Db {
    conn: Connection,
    path: PathBuf,
}

impl Db {
    /// Open the file (made if missing) without touching it: SQLite reads nothing until the first
    /// statement and writes nothing until the first write, so the caller can check the file's
    /// version before [`Db::settle`] switches it to WAL.
    pub fn open(path: &Path) -> Result<Db> {
        // NO_MUTEX: one thread uses the connection at a time, as `Send` without `Sync` makes sure.
        let flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_CREATE | OpenFlags::SQLITE_OPEN_NO_MUTEX;
        let conn = Connection::open_with_flags(path, flags).map_err(|e| map(e, path))?;
        conn.busy_timeout(BUSY_TIMEOUT).map_err(|e| map(e, path))?;
        Ok(Db { conn, path: path.to_path_buf() })
    }

    /// The settings every connection runs with, once the file is known to be one this code may
    /// write. WAL: readers and the writer don't block each other, so the app and a CLI command
    /// share the file; it is recorded in the file (the first open switches it, a write), and it
    /// needs the folder on a local disk, as the state folder is (one where it can't be used is
    /// `io`). NORMAL sync with WAL (per connection): a commit is durable once the OS has it, so a
    /// crash of the app loses nothing committed; a power cut can lose the last commits but leaves
    /// the file whole. FULL would fsync every commit (milliseconds each).
    ///
    /// The switch to WAL is retried here until [`BUSY_TIMEOUT`]: SQLite makes it by taking a read
    /// lock and upgrading it to a write lock, and a lock upgrade that finds another connection
    /// holding the file returns busy at once rather than wait in the busy handler (waiting there
    /// could deadlock two upgraders). So when several processes make a new store at the same time,
    /// some found it busy within milliseconds (8 of 480 opens, 16 processes on a fresh file
    /// 30 times) and said "busy for over 2 s". Once the file is in WAL the statement only reads the
    /// mode and never retries.
    pub fn settle(&self) -> Result<()> {
        let deadline = std::time::Instant::now() + BUSY_TIMEOUT;
        let mut pause = Duration::from_millis(1);
        let mode = loop {
            match self.row("PRAGMA journal_mode = WAL", vec![]) {
                Err(e) if e.kind == ErrorKind::Locked && std::time::Instant::now() + pause < deadline => {
                    std::thread::sleep(pause);
                    pause = (pause * 2).min(Duration::from_millis(20));
                }
                r => break r?,
            }
        };
        let mode = mode.and_then(|r| r.into_iter().next());
        if mode.as_ref().and_then(Val::text).is_none_or(|m| !m.eq_ignore_ascii_case("wal")) {
            return Err(Error::new(ErrorKind::Io, format!("the store couldn't use a write-ahead log (journal mode {mode:?})")).at(&self.path));
        }
        self.batch("PRAGMA synchronous = NORMAL")
    }

    pub fn batch(&self, sql: &str) -> Result<()> {
        self.conn.execute_batch(sql).map_err(|e| map(e, &self.path))
    }

    /// Run one statement; the number of rows it changed.
    pub fn exec(&self, sql: &str, params: Vec<Val>) -> Result<u64> {
        let run = || self.conn.prepare_cached(sql)?.execute(params_from_iter(&params));
        run().map(|n| n as u64).map_err(|e| map(e, &self.path))
    }

    /// Every row a query returns.
    pub fn rows(&self, sql: &str, params: Vec<Val>) -> Result<Vec<Vec<Val>>> {
        let mut out = Vec::new();
        self.each(sql, params, &mut out).map(|()| out).map_err(|e| map(e, &self.path))
    }

    /// The rows a query returns until it comes upon damage.
    pub fn rows_readable(&self, sql: &str) -> Vec<Vec<Val>> {
        let mut out = Vec::new();
        self.each(sql, Vec::new(), &mut out).unwrap_or_default();
        out
    }

    fn each(&self, sql: &str, params: Vec<Val>, out: &mut Vec<Vec<Val>>) -> rusqlite::Result<()> {
        let mut st = self.conn.prepare_cached(sql)?;
        let n = st.column_count();
        let mut rows = st.query(params_from_iter(&params))?;
        while let Some(r) = rows.next()? {
            out.push((0..n).map(|i| r.get_ref(i).map(from_sql)).collect::<rusqlite::Result<Vec<_>>>()?);
        }
        Ok(())
    }

    pub fn row(&self, sql: &str, params: Vec<Val>) -> Result<Option<Vec<Val>>> {
        Ok(self.rows(sql, params)?.into_iter().next())
    }

    /// `f` in one write transaction: all of it, or (on an error) none of it. IMMEDIATE takes the
    /// write lock at the start (waiting for it up to [`BUSY_TIMEOUT`]), so a transaction that
    /// reads then writes never finds another process's commit in between.
    pub fn tx<T>(&self, f: impl FnOnce(&Db) -> Result<T>) -> Result<T> {
        self.batch("BEGIN IMMEDIATE")?;
        // Rolled back on every way out but a commit that held. After `f`'s error or a failed
        // COMMIT SQLite may have rolled back already, and otherwise rolls back when the
        // connection closes: the first error is the one to report, not this statement's.
        let undo = DropGuard::new((), |()| self.batch("ROLLBACK").unwrap_or_default());
        let v = f(self)?;
        self.batch("COMMIT")?;
        DropGuard::dismiss(undo);
        Ok(v)
    }
}
