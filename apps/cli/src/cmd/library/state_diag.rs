//! `lib state` (hidden): every part of the app-state store (`lanti-state`) reachable without the
//! app, for tests and for looking at a store. The store is the app's (its state folder, under
//! `RUNE_DIRS_ROOT` when that is set) unless `--db` names another. They work while the app has
//! the store open; `locked` means another process held a write for longer than a statement waits.

use super::common::path_str;
use super::schema;
use crate::Global;
use crate::brand;
use crate::cmd::library::ProjectArgs;
use crate::out::{Fail, line, print_json};
use clap::{Args, Subcommand};
use lanti_state::{AttachmentState, ErrorKind, Fit, ItemState, Position, ReadingStatus, Store, Task, Zoom};
use lanti_library::kept::{Kept, Of};
use serde_json::{Value, json};
use std::path::PathBuf;

#[derive(Args, Debug)]
pub struct StateArgs {
    /// The store's file, instead of the app's.
    #[arg(long, value_name = "PATH")]
    pub db: Option<PathBuf>,
    #[command(subcommand)]
    pub command: StateCommand,
}

#[derive(Subcommand, Debug)]
pub enum StateCommand {
    /// The store's path and schema version.
    Version,
    /// What the store knows of an attachment.
    Get { hash: String },
    /// Set where an attachment was read to: the page (0-based) and the offset down it (0..1).
    Position { hash: String, page: u32, offset: f32 },
    /// Set an attachment's zoom: fit (width, page, none) and factor.
    Zoom { hash: String, fit: String, factor: f32 },
    /// Set an attachment's reading status: unread, reading, read.
    Status { hash: String, status: String },
    /// Record that an attachment was opened now.
    Opened { hash: String },
    /// Attachments by when they were last opened, the latest first.
    Recent {
        #[arg(long, default_value_t = 20)]
        limit: usize,
    },
    /// What the store knows of an item of the project.
    Item { key: String },
    /// Keep an item's last-fetched BibTeX (from FILE, or stdin).
    Fetched { key: String, file: Option<PathBuf> },
    /// Record that an item was checked for updates now.
    Checked { key: String },
    /// Move an item's row to its new key.
    Rename { old: String, new: String },
    /// Drop an item's row.
    Forget { key: String },
    /// Queue a network task.
    Enqueue { kind: String, payload: String },
    /// Every task, in queue order.
    Tasks,
    /// Take the next pending task.
    Take {
        #[arg(long)]
        kind: Option<String>,
    },
    /// A task is done: it leaves the queue.
    Done { id: i64 },
    /// A task failed: back in the queue, or given up on with --give-up.
    Fail {
        id: i64,
        error: String,
        #[arg(long)]
        give_up: bool,
    },
    /// Record a search in the project.
    Search { query: String },
    /// The project's recent searches, the latest first.
    Searches,
    /// When the store first saw the project (Unix seconds), recorded as now if it never had.
    Seen,
    /// Read the whole store, and if any of it is corrupt, move it aside and start a new one with what
    /// still reads.
    Reset,
}

/// The store's errors as the CLI's.
pub(crate) fn fail(e: lanti_state::Error) -> Fail {
    let hint = match e.kind {
        ErrorKind::Corrupt => Some("`lib state reset` moves it aside and starts a new one with what still reads"),
        ErrorKind::Locked => Some("another process (the app, or another command) kept the store busy writing; try again"),
        ErrorKind::NewerSchema => Some("a newer version wrote this store; use that version"),
        _ => None,
    };
    let file = e.path.as_ref().map(|p| p.to_string_lossy().into_owned());
    let mut f = Fail::of(e.kind, e.message);
    if let Some(h) = hint {
        f = f.hint(h);
    }
    if let Some(p) = file {
        f = f.file(&p);
    }
    f
}

fn store_path(a: &StateArgs) -> Result<PathBuf, Fail> {
    match &a.db {
        Some(p) => Ok(p.clone()),
        None => lanti_state::default_path(brand::BUNDLE_ID).ok_or_else(|| Fail::io("no home folder to find the app's state folder in").hint("--db PATH names the store")),
    }
}

/// The project the item and search rows belong to, as `lib` finds it: `--project DIR`,
/// `--global`, else the one the current folder is in (walking up); outside any project, the
/// current folder itself (a diagnostic needn't have a project). The store keys rows by the
/// canonical path.
fn project(at: &ProjectArgs) -> Result<PathBuf, Fail> {
    if let Some(p) = &at.project {
        return Ok(p.clone());
    }
    if at.global_project {
        return Ok(crate::cmd::library::project(at)?.root);
    }
    let cwd = std::env::current_dir().map_err(|e| Fail::io(e.to_string()))?;
    Ok(lanti_library::Project::find(&cwd, brand::PROJECT_FILE).map_or(cwd, |p| p.root))
}

fn attachment_json(s: &AttachmentState) -> Value {
    json!({
        "hash": s.hash,
        "position": s.position.map(|p| json!({"page": p.page, "offset": p.offset})),
        "book": s.book.as_ref().map(|b| json!({"chapter": b.chapter, "block": b.block, "char": b.char, "anchor": b.anchor, "pages": b.pages})),
        "zoom": s.zoom.map(|z| json!({"fit": z.fit.as_str(), "factor": z.factor})),
        "status": s.status.as_str(),
        "opened_at": s.opened_at,
    })
}

fn item_json(i: &ItemState) -> Value {
    json!({"project": i.project.to_string_lossy(), "key": i.key, "fetched": i.fetched, "fetched_at": i.fetched_at, "checked_at": i.checked_at})
}

fn task_json(t: &Task) -> Value {
    json!({"id": t.id, "kind": t.kind, "payload": t.payload, "status": t.status.as_str(), "attempts": t.attempts, "last_error": t.last_error, "created_at": t.created_at, "updated_at": t.updated_at})
}

/// One result: with `--json` a document tagged `lanti.lib-state-<name>/1`, else the same object
/// on one line.
fn out(g: &Global, name: &str, mut v: Value) -> Result<(), Fail> {
    if g.json {
        if let Value::Object(m) = &mut v {
            m.insert("schema".into(), schema(&format!("lib-state-{name}")).into());
        }
        return print_json(&v);
    }
    line(v.to_string())
}

pub fn run(a: &StateArgs, at: &ProjectArgs, g: &Global) -> Result<(), Fail> {
    let path = store_path(a)?;
    if let StateCommand::Reset = a.command {
        let mut s = Store::open_or_reset(&path).map_err(fail)?;
        match s.store.check() {
            Err(e) if e.kind == ErrorKind::Corrupt => s = s.store.reset().map_err(fail)?,
            r => r.map_err(fail)?,
        }
        return out(g, "reset", json!({"path": s.store.path().to_string_lossy(), "moved_to": s.set_aside.map(|m| m.to_string_lossy().into_owned())}));
    }
    let s = Store::open(&path).map_err(fail)?;
    let attachment = |s: &Store, hash: &str| -> Result<(), Fail> {
        let st = s.attachment(hash).map_err(fail)?;
        out(g, "attachment", json!({"attachment": st.as_ref().map(attachment_json)}))
    };
    match &a.command {
        // Opening it for the others refuses a corrupt store, which this one is for: done above.
        StateCommand::Reset => Ok(()),
        StateCommand::Version => out(g, "version", json!({"path": path_str(s.path()), "version": s.schema_version().map_err(fail)?, "known": lanti_state::SCHEMA_VERSION})),
        StateCommand::Get { hash } => attachment(&s, hash),
        StateCommand::Position { hash, page, offset } => {
            s.set_position(hash, Position { page: *page, offset: *offset }).map_err(fail)?;
            attachment(&s, hash)
        }
        StateCommand::Zoom { hash, fit, factor } => {
            let fit = Fit::parse(fit).ok_or_else(|| Fail::usage(format!("{fit:?} is not a fit: width, page or none")))?;
            s.set_zoom(hash, Zoom { fit, factor: *factor }).map_err(fail)?;
            attachment(&s, hash)
        }
        StateCommand::Status { hash, status } => {
            let st = ReadingStatus::parse(status).ok_or_else(|| Fail::usage(format!("{status:?} is not a status: unread, reading or read")))?;
            s.set_status(hash, st).map_err(fail)?;
            attachment(&s, hash)
        }
        StateCommand::Opened { hash } => {
            s.mark_opened(hash).map_err(fail)?;
            attachment(&s, hash)
        }
        StateCommand::Recent { limit } => {
            let r = s.recent_attachments(*limit).map_err(fail)?;
            out(g, "recent", json!({"attachments": r.iter().map(attachment_json).collect::<Vec<_>>()}))
        }
        StateCommand::Item { key } => {
            let i = s.item(&project(at)?, key).map_err(fail)?;
            out(g, "item", json!({"item": i.as_ref().map(item_json)}))
        }
        StateCommand::Fetched { key, file } => {
            let text = match file {
                Some(f) => std::fs::read_to_string(f).map_err(|e| Fail::io(e.to_string()).file(&f.to_string_lossy()))?,
                None => std::io::read_to_string(std::io::stdin()).map_err(|e| Fail::io(e.to_string()))?,
            };
            let p = project(at)?;
            s.set_fetched(&p, key, &text).map_err(fail)?;
            let i = s.item(&p, key).map_err(fail)?;
            out(g, "item", json!({"item": i.as_ref().map(item_json)}))
        }
        StateCommand::Checked { key } => {
            let p = project(at)?;
            s.mark_checked(&p, key).map_err(fail)?;
            let i = s.item(&p, key).map_err(fail)?;
            out(g, "item", json!({"item": i.as_ref().map(item_json)}))
        }
        StateCommand::Rename { old, new } => {
            let p = project(at)?;
            let moved = s.item(&p, old).map_err(fail)?.is_some();
            s.keep(&[Kept::Moved { from: Of::new(&p, old), to: Of::new(&p, new) }]).map_err(fail)?;
            out(g, "rename", json!({"moved": moved}))
        }
        StateCommand::Forget { key } => {
            let had = s.forget_item(&project(at)?, key).map_err(fail)?;
            out(g, "forget", json!({"forgotten": had}))
        }
        StateCommand::Enqueue { kind, payload } => {
            let id = s.enqueue(kind, payload).map_err(fail)?;
            out(g, "enqueue", json!({"id": id}))
        }
        StateCommand::Tasks => {
            let t = s.tasks().map_err(fail)?;
            out(g, "tasks", json!({"tasks": t.iter().map(task_json).collect::<Vec<_>>()}))
        }
        StateCommand::Take { kind } => {
            let t = s.take_next(kind.as_deref()).map_err(fail)?;
            out(g, "take", json!({"task": t.as_ref().map(task_json)}))
        }
        StateCommand::Done { id } => {
            s.finish_task(*id).map_err(fail)?;
            out(g, "done", json!({"id": id}))
        }
        StateCommand::Fail { id, error, give_up } => {
            if *give_up { s.give_up_task(*id, error) } else { s.retry_task(*id, error) }.map_err(fail)?;
            out(g, "fail", json!({"id": id}))
        }
        StateCommand::Search { query } => {
            let p = project(at)?;
            s.record_search(&p, query).map_err(fail)?;
            out(g, "searches", json!({"searches": s.recent_searches(&p).map_err(fail)?}))
        }
        StateCommand::Searches => out(g, "searches", json!({"searches": s.recent_searches(&project(at)?).map_err(fail)?})),
        StateCommand::Seen => out(g, "seen", json!({"first_seen": s.first_seen(&project(at)?, 0).map_err(fail)?})),
    }
}
