//! The tables, and the version the file records (`PRAGMA user_version`).
//!
//! A file of a newer version than this code knows is refused (`NewerSchema`), never read or
//! rewritten: an older build must not undo what a newer one wrote. Migrations from older versions
//! go in [`migrate`], one arm per version, once there has been a public release (AGENTS.md:
//! formats change freely before it).

use crate::engine::{Db, Val};
use crate::{Error, ErrorKind, Result};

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

/// Where a book (EPUB) was read to, by the book's own words: its pages are laid out anew for every
/// size of text, so `attachment.page` is the page of one size alone. Added to version 1 as
/// [`PROJECT`] is: an older build that opens the store doesn't look at it, and goes by the page.
const BOOK: &str = "
CREATE TABLE book (
    hash TEXT PRIMARY KEY,
    chapter INTEGER NOT NULL,
    block INTEGER NOT NULL,
    char INTEGER NOT NULL,
    anchor TEXT,
    pages INTEGER NOT NULL
) STRICT;
";

/// A table's name and its rows.
pub(crate) type Rows = (&'static str, Vec<Vec<Val>>);

/// What still reads of a damaged store. Each table from its first row on and from its last back,
/// each as far as it goes, so a damaged page costs the rows on it and not those after.
pub(crate) fn readable(db: &Db) -> Vec<Rows> {
    let mut out = Vec::new();
    for table in ["attachment", "item", "task", "search", "project", "book"] {
        for order in ["rowid", "rowid DESC"] {
            out.push((table, db.rows_readable(&format!("SELECT * FROM {table} ORDER BY {order}"))));
        }
    }
    out
}

/// Put what [`readable`] found into a new store.
pub(crate) fn put(db: &Db, kept: &[Rows]) -> Result<()> {
    db.tx(|db| {
        for (table, rows) in kept {
            for row in rows {
                let places = vec!["?"; row.len()].join(", ");
                // A row that is there already, or one the damage left with a value its column
                // can't hold: passed over.
                db.exec(&format!("INSERT OR IGNORE INTO {table} VALUES ({places})"), row.clone()).unwrap_or_default();
            }
        }
        Ok(())
    })
}

/// The file's version, read before anything is written to it: a newer one is `NewerSchema`, a
/// database that isn't this store's is `Corrupt` (and a file that isn't a database at all is
/// `Corrupt` from the engine, on this first read), and none of them is changed. Reading takes
/// only a shared lock; a file in WAL mode is read through its log, so a newer version recorded
/// only there is caught too.
///
/// The version and whether there are tables are read in one statement, so from one snapshot:
/// read in two, another process making the store could commit between them, and a store it had
/// just made (tables, then the version, in one transaction) looked like a database of no version
/// with tables in it: `Corrupt`, which the app would have moved aside while that process had it
/// open (11 of 480 opens, 16 processes on a fresh file 30 times).
pub(crate) fn check(db: &Db) -> Result<i64> {
    let row = db.row("SELECT (SELECT user_version FROM pragma_user_version), (SELECT count(*) FROM sqlite_schema)", vec![])?.unwrap_or_default();
    let int = |i: usize| row.get(i).and_then(Val::int).unwrap_or(0);
    let (version, tables) = (int(0), int(1));
    if version > VERSION {
        return Err(Error::new(ErrorKind::NewerSchema, format!("the store is version {version}; this build knows version {VERSION} and older")));
    }
    if version == 0 && tables > 0 {
        // A database, but not one of ours (or ours half-made by something else).
        return Err(Error::new(ErrorKind::Corrupt, "the file is a database without this store's version"));
    }
    Ok(version)
}

/// Make the tables in a new file (`version` 0, as [`check`] found it), bring an older one up.
pub(crate) fn prepare(db: &Db, version: i64) -> Result<()> {
    if version == VERSION {
        // Looked for first: a read, where making it unconditionally would be a write every open.
        // Asked again inside the write lock: another process may be making it at the same time.
        for (table, sql) in [("project", PROJECT), ("book", BOOK)] {
            let missing = |db: &Db| db.row("SELECT 1 FROM sqlite_schema WHERE type = 'table' AND name = ?1", vec![table.into()]).map(|r| r.is_none());
            if missing(db)? {
                db.tx(|db| if missing(db)? { db.batch(sql) } else { Ok(()) })?;
            }
        }
        return Ok(());
    }
    if version == 0 {
        return db.tx(|db| {
            // Again inside the write lock: another process may have made the store meanwhile.
            if db.row("SELECT 1 FROM sqlite_schema WHERE type = 'table' AND name = 'attachment'", vec![])?.is_some() {
                return Ok(());
            }
            db.batch(CREATE)?;
            db.batch(PROJECT)?;
            db.batch(BOOK)?;
            db.batch(&format!("PRAGMA user_version = {VERSION}"))
        });
    }
    migrate(db, version)
}

/// Bring a file of an older version up to [`VERSION`]. None yet: there is only version 1.
fn migrate(_db: &Db, from: i64) -> Result<()> {
    Err(Error::new(ErrorKind::Corrupt, format!("the store is version {from}, which no build wrote")))
}
