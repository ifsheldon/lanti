//! The one file that knows the engine: `turso`, an async API, driven here synchronously.
//! Everything above it sees `Db` (statements in, rows of [`Val`] out) and this crate's `Error`.
//!
//! No async runtime is needed: turso's futures run their I/O themselves when polled (each poll
//! steps the statement, and a step that needs I/O runs it before returning `Pending`), and with
//! the platform's default I/O backend (blocking syscalls) that I/O has completed by the time the
//! poll returns. So `wait` polls again at once; the waker is never needed. Measured on Linux:
//! opening, lookups and single writes never returned `Pending`; 25,000 commits in a row did 8
//! times (WAL checkpoints), each finished by the next poll.

use crate::{Error, Result};
use std::future::Future;
use std::path::Path;
use std::pin::pin;
use std::task::{Context, Poll, Waker};

/// Run `f` to completion on this thread.
fn wait<F: Future>(f: F) -> F::Output {
    let mut cx = Context::from_waker(Waker::noop());
    let mut f = pin!(f);
    loop {
        if let Poll::Ready(v) = f.as_mut().poll(&mut cx) {
            return v;
        }
        // The I/O was run by the poll itself; should a backend complete it on another thread,
        // let that thread have the core rather than spin.
        std::thread::yield_now();
    }
}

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

fn to_turso(v: Val) -> turso::Value {
    match v {
        Val::Null => turso::Value::Null,
        Val::Int(i) => turso::Value::Integer(i),
        Val::Real(f) => turso::Value::Real(f),
        Val::Text(s) => turso::Value::Text(s),
    }
}

fn from_turso(v: turso::Value) -> Val {
    match v {
        turso::Value::Integer(i) => Val::Int(i),
        turso::Value::Real(f) => Val::Real(f),
        turso::Value::Text(s) => Val::Text(s),
        // This store writes no blobs; one in the file isn't ours.
        turso::Value::Null | turso::Value::Blob(_) => Val::Null,
    }
}

/// The engine's errors as this crate's codes. A file that isn't a database or whose pages don't
/// read is `corrupt` wherever it shows (at open, or later on a page first read then);
/// another process holding the file is `locked`.
fn map(e: turso::Error, path: &Path) -> Error {
    use turso::Error as E;
    let (code, msg) = match e {
        E::NotAdb(m) | E::Corrupt(m) => ("corrupt", m),
        E::Busy(m) | E::BusySnapshot(m) => ("locked", m),
        E::IoError(kind, op) => ("io", format!("{op}: {}", std::io::Error::from(kind))),
        E::DatabaseFull(m) => ("io", m),
        E::Readonly(m) => ("io", m),
        // turso_core's LockingError (the file's advisory lock, the same words on every platform)
        // reaches the API as a plain error.
        E::Error(m) if m.starts_with("Locking error") => ("locked", m),
        other => ("engine", other.to_string()),
    };
    Error::new(code, msg).at(path)
}

/// An open database file: one connection, used from one thread at a time.
pub(crate) struct Db {
    // Field order: the connection is dropped before the database it belongs to.
    conn: turso::Connection,
    _db: turso::Database,
    path: std::path::PathBuf,
}

impl Db {
    pub fn open(path: &Path) -> Result<Db> {
        let s = path.to_str().ok_or_else(|| Error::new("invalid_argument", "the store's path isn't valid UTF-8").at(path))?;
        // The engine's default: the file is locked by this process for as long as it is open
        // (a second process gets `locked`); its experimental multi-process WAL is not used.
        let db = wait(turso::Builder::new_local(s).build()).map_err(|e| map(e, path))?;
        let conn = db.connect().map_err(|e| map(e, path))?;
        Ok(Db { conn, _db: db, path: path.to_path_buf() })
    }

    pub fn batch(&self, sql: &str) -> Result<()> {
        wait(self.conn.execute_batch(sql)).map_err(|e| map(e, &self.path))
    }

    /// Run one statement; the number of rows it changed.
    pub fn exec(&self, sql: &str, params: Vec<Val>) -> Result<u64> {
        let p: Vec<turso::Value> = params.into_iter().map(to_turso).collect();
        wait(async {
            let mut st = self.conn.prepare_cached(sql).await?;
            st.execute(p).await
        })
        .map_err(|e| map(e, &self.path))
    }

    /// Every row a query returns.
    pub fn rows(&self, sql: &str, params: Vec<Val>) -> Result<Vec<Vec<Val>>> {
        let p: Vec<turso::Value> = params.into_iter().map(to_turso).collect();
        wait(async {
            let mut st = self.conn.prepare_cached(sql).await?;
            let mut rows = st.query(p).await?;
            let mut out = Vec::new();
            while let Some(r) = rows.next().await? {
                let mut row = Vec::with_capacity(r.column_count());
                for i in 0..r.column_count() {
                    row.push(from_turso(r.get_value(i)?));
                }
                out.push(row);
            }
            Ok(out)
        })
        .map_err(|e| map(e, &self.path))
    }

    pub fn row(&self, sql: &str, params: Vec<Val>) -> Result<Option<Vec<Val>>> {
        Ok(self.rows(sql, params)?.into_iter().next())
    }

    /// `f` in one write transaction: all of it, or (on an error) none of it.
    pub fn tx<T>(&self, f: impl FnOnce(&Db) -> Result<T>) -> Result<T> {
        self.batch("BEGIN IMMEDIATE")?;
        match f(self) {
            Ok(v) => {
                if let Err(e) = self.batch("COMMIT") {
                    let _ = self.batch("ROLLBACK");
                    return Err(e);
                }
                Ok(v)
            }
            Err(e) => {
                let _ = self.batch("ROLLBACK");
                Err(e)
            }
        }
    }
}
