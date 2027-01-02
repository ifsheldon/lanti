//! The app's frequently changing state that lives outside every project (spec 8): per attachment
//! (by content hash) where it was read to, its zoom, when it was last opened and its reading
//! status; per item the BibTeX last fetched from the network (spec 7.3) and when updates were
//! last checked; per project when it was first seen; network tasks still to do; recent searches.
//!
//! Losing this file loses convenience, never data: nothing here can't be rebuilt or done without.
//! So a file that doesn't read is reported as `Corrupt`, and replaced by a new one: when it is
//! opened, by [`Store::open_or_reset`]; by [`Store::reset`] when the damage is further in and shows
//! only once a statement comes upon it.
//!
//! The API is synchronous and the engine (SQLite, compiled in) stays behind it: nothing of it is
//! public. More than one process may have the store open at once (the app, and a CLI command
//! meanwhile): see [`Store::open`].

mod engine;
mod error;
mod schema;

pub use error::{Error, ErrorKind, Result};
pub use lanti_library::reading::ReadingStatus;
pub use schema::VERSION as SCHEMA_VERSION;

use engine::{Db, Val};
use lanti_files::dirs::app_state_dir;
use lanti_library::combine::MainPdf;
use lanti_library::kept::{Kept, Of};
use lanti_library::reading::{RECENT_SEARCHES, StatusChange, read_elsewhere, reading_status};
use lanti_library::time::now;
use std::fs::File;
use std::path::{Path, PathBuf};

/// The hash must be the library's form (`blake3:` and 64 lowercase hex digits): one attachment,
/// one row, however its hash was spelled.
fn check_hash(hash: &str) -> Result<()> {
    lanti_library::lock::is_hash(hash).ok_or_else(|| Error::new(ErrorKind::InvalidArgument, format!("{hash:?} is not a content hash (blake3:<64 hex digits>)")))
}

/// A project's root as the key of its rows: canonical where it exists, so the app (which knows
/// a project by the path in its list) and a CLI command (which finds it from the current folder)
/// key one project's rows alike however a symbolic link spells it. Paths that aren't UTF-8 are
/// keyed by their lossy form (two such projects differing only in the bad bytes would share rows:
/// accepted).
fn project_key(project: &Path) -> String {
    std::fs::canonicalize(project).as_deref().unwrap_or(project).to_string_lossy().into_owned()
}

/// Where the store is for the app `app_id` (the caller's bundle id): in [`app_state_dir`].
pub fn default_path(app_id: &str) -> Option<PathBuf> {
    app_state_dir(app_id).map(|d| d.join("state.db"))
}

/// Where an attachment was read to: the page (0-based) at the top of the view and how far down
/// that page the view starts, as a fraction of the page's height (0 at its top).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Position {
    pub page: u32,
    pub offset: f32,
}

/// Where a book (EPUB) was read to, in its own words: kept with a [`Position`], whose page is that of
/// one layout, and the next may have other pages.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BookPlace {
    /// Which file of the reading order, from 0.
    pub chapter: u32,
    /// Which block (paragraph, heading, picture) of it, from 0, and how many characters into that.
    pub block: u32,
    pub char: u32,
    /// The name the book gives the place, where it has one.
    pub anchor: Option<String>,
    /// How many pages the book had, laid out as it was then: what [`Position::page`] is out of.
    pub pages: u32,
}

/// How the view fits the page, as the reader's view names it (`width`, `page`, `none`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fit {
    Width,
    Page,
    None,
}

impl Fit {
    pub fn as_str(self) -> &'static str {
        match self {
            Fit::Width => "width",
            Fit::Page => "page",
            Fit::None => "none",
        }
    }
    pub fn parse(s: &str) -> Option<Fit> {
        Some(match s {
            "width" => Fit::Width,
            "page" => Fit::Page,
            "none" => Fit::None,
            _ => return None,
        })
    }
}

/// The zoom: the fit, and the scale it came to (or was set to, with `Fit::None`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Zoom {
    pub fit: Fit,
    pub factor: f32,
}

/// What the store knows of one attachment. Fields never set are `None` (status: `Unread`).
#[derive(Clone, Debug, PartialEq)]
pub struct AttachmentState {
    pub hash: String,
    pub position: Option<Position>,
    /// For a book, the same by its words.
    pub book: Option<BookPlace>,
    pub zoom: Option<Zoom>,
    pub status: ReadingStatus,
    /// Unix seconds.
    pub opened_at: Option<i64>,
}

/// What the store knows of one item.
#[derive(Clone, Debug, PartialEq)]
pub struct ItemState {
    pub project: PathBuf,
    pub key: String,
    /// The BibTeX last fetched from the network, as it came, and when (Unix seconds).
    pub fetched: Option<String>,
    pub fetched_at: Option<i64>,
    /// When it was last checked for updates (Unix seconds).
    pub checked_at: Option<i64>,
}

/// A task's state. A task that is done is removed, not kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskStatus {
    /// Waiting its turn.
    Pending,
    /// Taken by [`Store::take_next`] and not yet finished. Back to pending when the store is
    /// next opened: the process that took it ended without saying. (Any open does it, so a
    /// process opening the store while another still works on a task puts that task back too;
    /// nothing takes tasks yet but the CLI's `lib state take`.)
    Running,
    /// Given up on ([`Store::give_up_task`]); listed until removed.
    Failed,
}

impl TaskStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            TaskStatus::Pending => "pending",
            TaskStatus::Running => "running",
            TaskStatus::Failed => "failed",
        }
    }
    fn parse(s: &str) -> TaskStatus {
        match s {
            "running" => TaskStatus::Running,
            "failed" => TaskStatus::Failed,
            _ => TaskStatus::Pending,
        }
    }
}

/// A pending network task: what kind (the caller's word: `recognize`, `metadata`, `download`)
/// and what it is about (the caller's text: a path, a hash, a key, JSON).
#[derive(Clone, Debug, PartialEq)]
pub struct Task {
    pub id: i64,
    pub kind: String,
    pub payload: String,
    pub status: TaskStatus,
    /// How many times it has been taken.
    pub attempts: u32,
    pub last_error: Option<String>,
    /// Unix seconds.
    pub created_at: i64,
    pub updated_at: i64,
}

/// The open store.
pub struct Store {
    db: Db,
    path: PathBuf,
}

/// A store that is there whatever became of its file ([`Store::open_or_reset`], [`Store::reset`]).
pub struct Opened {
    pub store: Store,
    /// Where the damaged file went that it takes the place of.
    pub set_aside: Option<PathBuf>,
}

impl Store {
    /// Open the store at `path`, making it (and its folder) if it isn't there.
    ///
    /// Other processes may have it open at the same time and read and write meanwhile: a write
    /// waits for another's to finish (they take microseconds), up to about two seconds.
    ///
    /// Errors: `Corrupt` ([`open_or_reset`](Store::open_or_reset) starts a new one);
    /// `NewerSchema`; `Locked` (another process held a write for longer than that). A file refused as
    /// `Corrupt` or `NewerSchema` is left byte for byte as it was. Opening an existing store takes
    /// well under a millisecond (0.3 ms) and making one about 13 ms; the `Store` can be moved to
    /// another thread.
    pub fn open(path: &Path) -> Result<Store> {
        let _lock = lock(path)?;
        Store::open_locked(path)
    }

    fn open_locked(path: &Path) -> Result<Store> {
        if path.is_dir() {
            return Err(Error::new(ErrorKind::Io, "is a folder, not the store").at(path));
        }
        let at = |e: Error| e.at(path);
        let db = Db::open(path)?;
        // The version is read before anything is written (the WAL switch writes the header), so
        // a file refused here is left as it was.
        let version = schema::check(&db).map_err(at)?;
        db.settle()?;
        schema::prepare(&db, version).map_err(at)?;
        // Tasks a previous process took and never finished go back in the queue. Looked for first:
        // opening only to read then never waits for another process's write.
        if db.row("SELECT 1 FROM task WHERE status = 'running' LIMIT 1", vec![]).map_err(at)?.is_some() {
            db.exec("UPDATE task SET status = 'pending' WHERE status = 'running'", vec![]).map_err(at)?;
        }
        Ok(Store { db, path: path.to_path_buf() })
    }

    /// [`open`](Store::open), and when the file is `Corrupt`, move it aside and start a new one,
    /// with what still reads of the old. A `NewerSchema` file is never replaced.
    pub fn open_or_reset(path: &Path) -> Result<Opened> {
        match Store::open(path) {
            Err(e) if e.kind == ErrorKind::Corrupt => replace(path),
            r => r.map(|store| Opened { store, set_aside: None }),
        }
    }

    /// A statement came upon damage (`Corrupt`): move the file aside and start a new one, with
    /// what still reads of the old. Another process may have replaced it already: then its new one
    /// is opened, and nothing set aside.
    pub fn reset(self) -> Result<Opened> {
        let path = self.path.clone();
        drop(self);
        replace(&path)
    }

    /// Read the whole file for damage: `Corrupt` when there is any. Opening looks only at the first
    /// pages, and what a statement doesn't touch it says nothing of.
    pub fn check(&self) -> Result<()> {
        let said = self.db.row("PRAGMA quick_check(1)", vec![])?.and_then(|r| r.into_iter().next());
        let said = said.as_ref().and_then(Val::text).unwrap_or_default();
        (said == "ok").ok_or_else(|| Error::new(ErrorKind::Corrupt, said).at(&self.path))
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The schema version the file records.
    pub fn schema_version(&self) -> Result<i64> {
        Ok(self.db.row("PRAGMA user_version", vec![])?.and_then(|r| r.first().and_then(Val::int)).unwrap_or(0))
    }

    // Attachments

    pub fn attachment(&self, hash: &str) -> Result<Option<AttachmentState>> {
        check_hash(hash)?;
        let row = self.db.row(&format!("{ATTACHMENTS} WHERE a.hash = ?1"), vec![hash.into()])?;
        Ok(row.map(|r| attachment_from(&r)))
    }

    /// Every attachment the store knows, in no set order. The app holds them in memory so a table
    /// row or an opening tab reads its state without asking the store: 5000 rows read in 1.8 ms
    /// (median of seven, release build, Linux on NVMe), about 150 bytes each in memory.
    pub fn attachments(&self) -> Result<Vec<AttachmentState>> {
        let rows = self.db.rows(ATTACHMENTS, vec![])?;
        Ok(rows.iter().map(|r| attachment_from(r)).collect())
    }

    /// Attachments by when they were last opened, the latest first; never-opened ones aren't listed.
    pub fn recent_attachments(&self, limit: usize) -> Result<Vec<AttachmentState>> {
        let rows = self.db.rows(&format!("{ATTACHMENTS} WHERE opened_seq IS NOT NULL ORDER BY opened_seq DESC LIMIT ?1"), vec![i64::try_from(limit).unwrap_or(i64::MAX).into()])?;
        Ok(rows.iter().map(|r| attachment_from(r)).collect())
    }

    pub fn set_position(&self, hash: &str, p: Position) -> Result<()> {
        check_hash(hash)?;
        if !p.offset.is_finite() {
            return Err(Error::new(ErrorKind::InvalidArgument, "the offset must be a number"));
        }
        self.db.exec(
            "INSERT INTO attachment (hash, page, offset) VALUES (?1, ?2, ?3) ON CONFLICT (hash) DO UPDATE SET page = excluded.page, offset = excluded.offset",
            vec![hash.into(), i64::from(p.page).into(), f64::from(p.offset).into()],
        )?;
        Ok(())
    }

    /// The attachment is a book, read to `p`, which is at `place` of its words.
    pub fn set_book_position(&self, hash: &str, p: Position, place: &BookPlace) -> Result<()> {
        self.db.tx(|_| self.write_book_position(hash, p, place))
    }

    /// [`Store::set_book_position`], within a transaction.
    fn write_book_position(&self, hash: &str, p: Position, place: &BookPlace) -> Result<()> {
        self.set_position(hash, p)?;
        let BookPlace { chapter, block, char, anchor, pages } = place;
        self.db.exec(
            "INSERT INTO book (hash, chapter, block, char, anchor, pages) VALUES (?1, ?2, ?3, ?4, ?5, ?6) ON CONFLICT (hash) DO UPDATE SET chapter = excluded.chapter, block = excluded.block, char = excluded.char, anchor = excluded.anchor, pages = excluded.pages",
            vec![hash.into(), i64::from(*chapter).into(), i64::from(*block).into(), i64::from(*char).into(), anchor.as_deref().into(), i64::from(*pages).into()],
        )?;
        Ok(())
    }

    pub fn set_zoom(&self, hash: &str, z: Zoom) -> Result<()> {
        check_hash(hash)?;
        if !(z.factor.is_finite() && z.factor > 0.0) {
            return Err(Error::new(ErrorKind::InvalidArgument, "the zoom factor must be a positive number"));
        }
        self.db.exec(
            "INSERT INTO attachment (hash, fit, zoom) VALUES (?1, ?2, ?3) ON CONFLICT (hash) DO UPDATE SET fit = excluded.fit, zoom = excluded.zoom",
            vec![hash.into(), z.fit.as_str().into(), f64::from(z.factor).into()],
        )?;
        Ok(())
    }

    /// The attachment, of an item of `project` added at `added` (Unix seconds), was last read at
    /// `page` in another program, a book at `book`: kept unless there is a place for it already. One the
    /// store has nothing of gets [`read_elsewhere`]'s status too.
    pub fn read_to(&self, project: &Path, hash: &str, page: u32, book: Option<&BookPlace>, added: Option<i64>) -> Result<()> {
        // One step: the paper may be opened in another window or program meanwhile.
        self.db.tx(|_| {
            let kept = self.attachment(hash)?;
            if kept.is_none() {
                self.set_status(hash, read_elsewhere(added, self.seen_at(project)?.unwrap_or(i64::MAX)))?;
            }
            if kept.is_none_or(|a| a.position.is_none()) {
                let at = Position { page, offset: 0.0 };
                match book {
                    Some(place) => self.write_book_position(hash, at, place)?,
                    None => self.set_position(hash, at)?,
                }
            }
            Ok(())
        })
    }

    pub fn set_status(&self, hash: &str, s: ReadingStatus) -> Result<()> {
        check_hash(hash)?;
        self.db.exec(
            "INSERT INTO attachment (hash, status) VALUES (?1, ?2) ON CONFLICT (hash) DO UPDATE SET status = excluded.status",
            vec![hash.into(), s.as_str().into()],
        )?;
        Ok(())
    }

    /// The PDFs `of` are one work's now, whose own is `to`: that has been read as far as any of them
    /// was. [`Store::read_as_before`] takes it back.
    pub fn read_as_far(&self, project: &Path, of: &[MainPdf], to: &str) -> Result<StatusChange> {
        self.db.tx(|_| {
            let seen = self.seen_at(project)?.unwrap_or(i64::MAX);
            let status = |hash: &str, added| Ok(reading_status(self.attachment(hash)?.map(|a| a.status), added, seen));
            let was = status(to, of.iter().find(|p| p.hash == to).and_then(|p| p.added))?;
            let now = of.iter().map(|p| status(&p.hash, p.added)).collect::<Result<Vec<_>>>()?.into_iter().max().unwrap_or(was);
            // Written even when it is the same by the rule for one never opened: that goes by when
            // the item came in, which may be another day now.
            self.set_status(to, now)?;
            Ok(StatusChange { was, now })
        })
    }

    /// The PDF `hash`, which [`Store::read_as_far`] did that to, is no longer of several works: its
    /// status is what it was, unless something has said another since.
    pub fn read_as_before(&self, hash: &str, change: StatusChange) -> Result<()> {
        self.db.exec("UPDATE attachment SET status = ?2 WHERE hash = ?1 AND status = ?3", vec![hash.into(), change.was.as_str().into(), change.now.as_str().into()])?;
        Ok(())
    }

    /// Record that the attachment was opened now: it moves to the front of the recent ones.
    pub fn mark_opened(&self, hash: &str) -> Result<()> {
        check_hash(hash)?;
        self.db.exec(
            "INSERT INTO attachment (hash, opened_at, opened_seq) VALUES (?1, ?2, (SELECT coalesce(max(opened_seq), 0) + 1 FROM attachment))
             ON CONFLICT (hash) DO UPDATE SET opened_at = excluded.opened_at, opened_seq = excluded.opened_seq",
            vec![hash.into(), now().into()],
        )?;
        Ok(())
    }

    // Items

    pub fn item(&self, project: &Path, key: &str) -> Result<Option<ItemState>> {
        let row = self.db.row("SELECT fetched, fetched_at, checked_at FROM item WHERE project = ?1 AND key = ?2", vec![project_key(project).into(), key.into()])?;
        Ok(row.map(|r| ItemState {
            project: project.to_path_buf(),
            key: key.to_string(),
            fetched: r[0].text().map(str::to_string),
            fetched_at: r[1].int(),
            checked_at: r[2].int(),
        }))
    }

    /// Keep `bibtex` as the item's last-fetched copy, fetched now. Fetching is also a check.
    pub fn set_fetched(&self, project: &Path, key: &str, bibtex: &str) -> Result<()> {
        let t = now();
        self.db.exec(
            "INSERT INTO item (project, key, fetched, fetched_at, checked_at) VALUES (?1, ?2, ?3, ?4, ?4)
             ON CONFLICT (project, key) DO UPDATE SET fetched = excluded.fetched, fetched_at = excluded.fetched_at, checked_at = excluded.checked_at",
            vec![project_key(project).into(), key.into(), bibtex.into(), t.into()],
        )?;
        Ok(())
    }

    /// Record that the item was checked for updates now.
    pub fn mark_checked(&self, project: &Path, key: &str) -> Result<()> {
        self.db.exec(
            "INSERT INTO item (project, key, checked_at) VALUES (?1, ?2, ?3) ON CONFLICT (project, key) DO UPDATE SET checked_at = excluded.checked_at",
            vec![project_key(project).into(), key.into(), now().into()],
        )?;
        Ok(())
    }

    /// What an operation on a project's items makes of their rows, all or none. One that comes to
    /// where a row is already (left by an item that no longer exists) replaces it.
    pub fn keep(&self, kept: &[Kept]) -> Result<()> {
        let from_to = |from: &Of, to: &Of| vec![project_key(&from.project).into(), from.key.as_str().into(), project_key(&to.project).into(), to.key.as_str().into()];
        self.db.tx(|db| {
            kept.iter().try_for_each(|k| match k {
                Kept::Fetched(of, bibtex) => self.set_fetched(&of.project, &of.key, bibtex),
                Kept::Moved { from, to } => db.exec("UPDATE OR REPLACE item SET project = ?3, key = ?4 WHERE project = ?1 AND key = ?2", from_to(from, to)).map(drop),
                Kept::Copied { from, to } => {
                    let sql = "INSERT OR REPLACE INTO item (project, key, fetched, fetched_at, checked_at) SELECT ?3, ?4, fetched, fetched_at, checked_at FROM item WHERE project = ?1 AND key = ?2";
                    db.exec(sql, from_to(from, to)).map(drop)
                }
                Kept::Gone(of) => self.forget_item(&of.project, &of.key).map(drop),
            })
        })
    }

    /// Drop the item's row (the item was deleted). Whether there was one.
    pub fn forget_item(&self, project: &Path, key: &str) -> Result<bool> {
        Ok(self.db.exec("DELETE FROM item WHERE project = ?1 AND key = ?2", vec![project_key(project).into(), key.into()])? > 0)
    }

    // Projects

    /// When this store first saw the project, without recording it if it never has (`None`).
    pub fn seen_at(&self, project: &Path) -> Result<Option<i64>> {
        let p = project_key(project);
        Ok(self.db.row("SELECT first_seen FROM project WHERE path = ?1", vec![p.as_str().into()])?.and_then(|r| r.first().and_then(Val::int)))
    }

    /// When this store first saw the project (Unix seconds). When it never had, that is now, or
    /// `latest` if later: the caller's latest time stamped on something already in the project,
    /// which a clock ahead of this one (another machine's) can put in the future, and which was
    /// there all the same. The app counts what was in a project before then as read: only items
    /// added after it are unread. Kept here and not beside the project list (a text file) for
    /// what losing it costs: a lost store sees every project for the first time again, so nothing
    /// is unread, which loses only convenience, as everything here may (spec 8).
    pub fn first_seen(&self, project: &Path, latest: i64) -> Result<i64> {
        let p = project_key(project);
        self.db.tx(|db| {
            if let Some(t) = db.row("SELECT first_seen FROM project WHERE path = ?1", vec![p.as_str().into()])?.and_then(|r| r[0].int()) {
                return Ok(t);
            }
            let t = now().max(latest);
            db.exec("INSERT INTO project (path, first_seen) VALUES (?1, ?2)", vec![p.as_str().into(), t.into()])?;
            Ok(t)
        })
    }

    // Tasks

    /// Queue a task; its id. The same kind and payload already waiting (pending or running) is
    /// not queued twice: its id is given back.
    pub fn enqueue(&self, kind: &str, payload: &str) -> Result<i64> {
        if kind.is_empty() {
            return Err(Error::new(ErrorKind::InvalidArgument, "a task needs a kind"));
        }
        self.db.tx(|db| {
            if let Some(r) = db.row("SELECT id FROM task WHERE kind = ?1 AND payload = ?2 AND status IN ('pending', 'running')", vec![kind.into(), payload.into()])? {
                return Ok(r[0].int().unwrap_or(0));
            }
            let t = now();
            let r = db.row("INSERT INTO task (kind, payload, created_at, updated_at) VALUES (?1, ?2, ?3, ?3) RETURNING id", vec![kind.into(), payload.into(), t.into()])?;
            r.and_then(|r| r[0].int()).ok_or_else(|| Error::new(ErrorKind::Engine, "the new task has no id"))
        })
    }

    /// Every task, in queue order.
    pub fn tasks(&self) -> Result<Vec<Task>> {
        let rows = self.db.rows("SELECT id, kind, payload, status, attempts, last_error, created_at, updated_at FROM task ORDER BY id", vec![])?;
        Ok(rows.iter().map(|r| task_from(r)).collect())
    }

    /// Take the oldest pending task (of `kind`, when given): it becomes running and its attempt
    /// count goes up by one. `None` when nothing is waiting.
    pub fn take_next(&self, kind: Option<&str>) -> Result<Option<Task>> {
        self.db.tx(|db| {
            let row = match kind {
                Some(k) => db.row("SELECT id FROM task WHERE status = 'pending' AND kind = ?1 ORDER BY id LIMIT 1", vec![k.into()])?,
                None => db.row("SELECT id FROM task WHERE status = 'pending' ORDER BY id LIMIT 1", vec![])?,
            };
            let Some(id) = row.and_then(|r| r[0].int()) else { return Ok(None) };
            let r = db.row(
                "UPDATE task SET status = 'running', attempts = attempts + 1, updated_at = ?2 WHERE id = ?1
                 RETURNING id, kind, payload, status, attempts, last_error, created_at, updated_at",
                vec![id.into(), now().into()],
            )?;
            Ok(r.map(|r| task_from(&r)))
        })
    }

    /// The task is done: it leaves the queue.
    pub fn finish_task(&self, id: i64) -> Result<()> {
        let found = self.db.exec("DELETE FROM task WHERE id = ?1", vec![id.into()])? != 0;
        found.ok_or_else(|| Error::new(ErrorKind::NoSuchTask, format!("no task {id}")))
    }

    /// The task failed with `error`, and is to be tried again: back in the queue at its old place
    /// (the queue is in id order), its attempt count as [`take_next`](Store::take_next) left it.
    pub fn retry_task(&self, id: i64, error: &str) -> Result<()> {
        self.fail_task(id, error, TaskStatus::Pending)
    }

    /// The task failed with `error`, and isn't tried again: listed as failed.
    pub fn give_up_task(&self, id: i64, error: &str) -> Result<()> {
        self.fail_task(id, error, TaskStatus::Failed)
    }

    fn fail_task(&self, id: i64, error: &str, now_is: TaskStatus) -> Result<()> {
        let found = self.db.exec("UPDATE task SET status = ?2, last_error = ?3, updated_at = ?4 WHERE id = ?1", vec![id.into(), now_is.as_str().into(), error.into(), now().into()])? != 0;
        found.ok_or_else(|| Error::new(ErrorKind::NoSuchTask, format!("no task {id}")))
    }

    // Searches

    /// Record a search in the project: it goes to the front (once), and the oldest beyond
    /// [`RECENT_SEARCHES`] are dropped. Blank queries aren't kept.
    pub fn record_search(&self, project: &Path, query: &str) -> Result<()> {
        let q = query.trim();
        if q.is_empty() {
            return Ok(());
        }
        let p = project_key(project);
        self.db.tx(|db| {
            db.exec(
                "INSERT INTO search (project, query, seq) VALUES (?1, ?2, (SELECT coalesce(max(seq), 0) + 1 FROM search WHERE project = ?1))
                 ON CONFLICT (project, query) DO UPDATE SET seq = excluded.seq",
                vec![p.as_str().into(), q.into()],
            )?;
            db.exec(
                "DELETE FROM search WHERE project = ?1 AND seq <= (SELECT seq FROM search WHERE project = ?1 ORDER BY seq DESC LIMIT 1 OFFSET ?2)",
                vec![p.as_str().into(), i64::try_from(RECENT_SEARCHES).unwrap_or(i64::MAX).into()],
            )?;
            Ok(())
        })
    }

    /// The project's recent searches, the latest first.
    pub fn recent_searches(&self, project: &Path) -> Result<Vec<String>> {
        let rows = self.db.rows("SELECT query FROM search WHERE project = ?1 ORDER BY seq DESC", vec![project_key(project).into()])?;
        Ok(rows.into_iter().filter_map(|r| r.into_iter().next().and_then(|v| if let Val::Text(s) = v { Some(s) } else { None })).collect())
    }
}

/// A count or a page from the file, held to what a `u32` holds (a file written by hand may say
/// anything).
fn u32_of(n: i64) -> u32 {
    u32::try_from(n.max(0)).unwrap_or(u32::MAX)
}

/// A fraction or a zoom factor, stored as a real (an `f64`) and used as an `f32`.
#[expect(clippy::cast_possible_truncation, reason = "the nearest f32 is the value wanted: the store writes f32s")]
fn f32_of(x: f64) -> f32 {
    x as f32
}

/// Attachments, in the columns [`attachment_from`] reads.
const ATTACHMENTS: &str = "SELECT a.hash, a.page, a.offset, a.fit, a.zoom, a.status, a.opened_at, b.chapter, b.block, b.char, b.anchor, b.pages FROM attachment a LEFT JOIN book b ON b.hash = a.hash";

fn attachment_from(r: &[Val]) -> AttachmentState {
    let position = r[1].int().map(|page| Position { page: u32_of(page), offset: f32_of(r[2].real().unwrap_or(0.0)) });
    let book = r[7].int().map(|chapter| {
        let n = |i: usize| u32_of(r[i].int().unwrap_or(0));
        BookPlace { chapter: u32_of(chapter), block: n(8), char: n(9), anchor: r[10].text().map(str::to_string), pages: n(11) }
    });
    let zoom = match (r[3].text().and_then(Fit::parse), r[4].real()) {
        (Some(fit), Some(f)) => Some(Zoom { fit, factor: f32_of(f) }),
        _ => None,
    };
    AttachmentState {
        hash: r[0].text().unwrap_or_default().to_string(),
        position,
        book,
        zoom,
        status: r[5].text().and_then(ReadingStatus::parse).unwrap_or_default(),
        opened_at: r[6].int(),
    }
}

fn task_from(r: &[Val]) -> Task {
    Task {
        id: r[0].int().unwrap_or(0),
        kind: r[1].text().unwrap_or_default().to_string(),
        payload: r[2].text().unwrap_or_default().to_string(),
        status: TaskStatus::parse(r[3].text().unwrap_or_default()),
        attempts: u32_of(r[4].int().unwrap_or(0)),
        last_error: r[5].text().map(str::to_string),
        created_at: r[6].int().unwrap_or(0),
        updated_at: r[7].int().unwrap_or(0),
    }
}

/// Held while the store at `path` is opened or replaced, by a file beside it (whose folder is made
/// when it isn't there). Opening too, for the file moves aside with the engine's two others one
/// after another: a process opening it in between has the old file and the new one's log (24
/// processes on a damaged store: "disk I/O error" for one of them once in 40 times). Not
/// `lanti_library::guard`, whose lock is the folder's, and the project list's on macOS as well.
fn lock(path: &Path) -> Result<Option<File>> {
    if let Some(dir) = path.parent().filter(|d| !d.is_empty()) {
        std::fs::create_dir_all(dir).map_err(|e| Error::io(dir, &e))?;
    }
    let mut name = path.as_os_str().to_os_string();
    name.push(".lock");
    // Where there are no locks (some network file systems), it goes on without.
    Ok(File::options().write(true).create(true).truncate(false).open(name).ok().filter(|f| f.lock().is_ok()))
}

/// A new store at `path` in the damaged one's place, with what still reads of that one. Under a
/// lock, and the file looked at again: of several processes that find the damage at once, one
/// replaces the file, and the others would have moved its new one aside.
fn replace(path: &Path) -> Result<Opened> {
    let _lock = lock(path)?;
    match Store::open_locked(path).and_then(|s| s.check().map(|()| s)) {
        Ok(store) => return Ok(Opened { store, set_aside: None }),
        Err(e) if e.kind == ErrorKind::Corrupt => {}
        Err(e) => return Err(e),
    }
    // The file closed again before it moves.
    let kept = Db::open(path).map_or_default(|db| schema::readable(&db));
    let moved = move_aside(path)?;
    let store = Store::open_locked(path)?;
    schema::put(&store.db, &kept)?;
    Ok(Opened { store, set_aside: Some(moved) })
}

/// Move the store's file (and the engine's files beside it: `-wal`, `-shm`) out of the
/// way, to `<name>.broken-<unix seconds>` in the same folder, so [`Store::open`] starts a new
/// one. Where the main file went. The store must not be open here.
fn move_aside(path: &Path) -> Result<PathBuf> {
    let name = path.file_name().ok_or_else(|| Error::new(ErrorKind::InvalidArgument, "the store's path has no file name").at(path))?;
    let mut stamp = now();
    let target = |stamp: i64, suffix: &str| {
        let mut n = name.to_os_string();
        n.push(format!(".broken-{stamp}{suffix}"));
        path.with_file_name(n)
    };
    // A second move in the same second gets the next number, not the first one's name.
    while target(stamp, "").exists() {
        stamp += 1;
    }
    for suffix in ["-wal", "-shm"] {
        let mut side = name.to_os_string();
        side.push(suffix);
        let side = path.with_file_name(side);
        if side.exists() {
            std::fs::rename(&side, target(stamp, suffix)).map_err(|e| Error::io(&side, &e))?;
        }
    }
    let to = target(stamp, "");
    std::fs::rename(path, &to).map_err(|e| Error::io(path, &e))?;
    Ok(to)
}

// The app opens the store off the UI thread and may keep it on a worker: it must be movable.
const _: () = {
    const fn send<T: Send>() {}
    send::<Store>();
};
