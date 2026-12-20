//! The tables, and the version the file records (`PRAGMA user_version`).
//!
//! A file of a newer version than this code knows is refused (`newer_schema`), never read or
//! rewritten: an older build must not undo what a newer one wrote. Migrations from older versions
//! go in [`migrate`], one arm per version, once there has been a public release (AGENTS.md:
//! formats change freely before it).

use crate::engine::{Db, Val};
use crate::{Error, Result};

/// The schema this code reads and writes.
pub const VERSION: i64 = 1;

/// Version 1. Times are Unix seconds. `*_seq` columns order "most recent first" (a counter, so
/// two events in the same second keep their order).
const CREATE: &str = "
CREATE TABLE attachment (
    hash TEXT PRIMARY KEY,
    page INTEGER,
    offset REAL,
    fit TEXT,
    zoom REAL,
    status TEXT NOT NULL DEFAULT 'unread',
    opened_at INTEGER,
    opened_seq INTEGER
) STRICT;
CREATE INDEX attachment_opened ON attachment (opened_seq);
CREATE TABLE item (
    project TEXT NOT NULL,
    key TEXT NOT NULL,
    fetched TEXT,
    fetched_at INTEGER,
    checked_at INTEGER,
    PRIMARY KEY (project, key)
) STRICT;
CREATE TABLE task (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    kind TEXT NOT NULL,
    payload TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'pending',
    attempts INTEGER NOT NULL DEFAULT 0,
    last_error TEXT,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
) STRICT;
CREATE INDEX task_status ON task (status, id);
CREATE TABLE search (
    project TEXT NOT NULL,
    query TEXT NOT NULL,
    seq INTEGER NOT NULL,
    PRIMARY KEY (project, query)
) STRICT;
";

/// When the store first saw each project (`path` as the `item` table keys it). Made by [`CREATE`]
/// and, for a version-1 file written before it existed, by [`prepare`]: it adds a table and
/// changes nothing that was there, so the version stays 1 (formats change freely before the first
/// public release).
const PROJECT: &str = "
CREATE TABLE project (
    path TEXT PRIMARY KEY,
    first_seen INTEGER NOT NULL
) STRICT;
";

/// Check the file's header before the engine opens it, which would rewrite the header (to WAL)
/// before anything could be refused: a file that isn't a SQLite-format database is `corrupt`, one
/// whose header says a newer version is `newer_schema`, and either is left byte for byte as it
/// was. (A newer version recorded only in the WAL is caught by [`prepare`] after opening.)
pub(crate) fn check_header(path: &std::path::Path) -> Result<()> {
    use std::io::Read;
    let mut head = Vec::with_capacity(100);
    match std::fs::File::open(path) {
        Ok(f) => f.take(100).read_to_end(&mut head).map_err(|e| Error::new("io", e.to_string()))?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(Error::new("io", e.to_string())),
    };
    // An empty file is a store not yet written (the engine makes it).
    if head.is_empty() {
        return Ok(());
    }
    if head.len() < 100 || &head[..16] != b"SQLite format 3\0" {
        return Err(Error::new("corrupt", "the file is not a database"));
    }
    let version = i64::from(u32::from_be_bytes([head[60], head[61], head[62], head[63]]));
    if version > VERSION {
        return Err(Error::new("newer_schema", format!("the store is version {version}; this build knows version {VERSION} and older")));
    }
    Ok(())
}

/// Make the tables in a new file, check an existing one's version, bring an older one up.
pub(crate) fn prepare(db: &Db) -> Result<()> {
    let version = db.row("PRAGMA user_version", vec![])?.and_then(|r| r.first().and_then(Val::int)).unwrap_or(0);
    if version > VERSION {
        return Err(Error::new("newer_schema", format!("the store is version {version}; this build knows version {VERSION} and older")));
    }
    if version == VERSION {
        // Looked for first: a read, where making it unconditionally would be a write every open.
        if db.row("SELECT 1 FROM sqlite_schema WHERE type = 'table' AND name = 'project'", vec![])?.is_none() {
            db.batch(PROJECT)?;
        }
        return Ok(());
    }
    if version == 0 {
        let tables = db.row("SELECT count(*) FROM sqlite_schema", vec![])?.and_then(|r| r.first().and_then(Val::int)).unwrap_or(0);
        if tables > 0 {
            // A database, but not one of ours (or ours half-made by something else).
            return Err(Error::new("corrupt", "the file is a database without this store's version"));
        }
        return db.tx(|db| {
            db.batch(CREATE)?;
            db.batch(PROJECT)?;
            db.batch(&format!("PRAGMA user_version = {VERSION}"))
        });
    }
    migrate(db, version)
}

/// Bring a file of an older version up to [`VERSION`]. None yet: there is only version 1.
fn migrate(_db: &Db, from: i64) -> Result<()> {
    Err(Error::new("corrupt", format!("the store is version {from}, which no build wrote")))
}
