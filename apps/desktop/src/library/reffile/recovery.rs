//! What the open files have unsaved outlives a crash, as a PDF's changes do (`crate::recovery`):
//! written a second after the last change, by the same thread into the same folder, deleted once
//! it is saved or let go of, and offered back in the same question at the next start.
//!
//! A record is the file as it was when it was read, and the text its changes made of it. So the
//! tab comes back as it was, and what became of the file since is seen as in any open tab: another
//! app's change is asked about, and a file that is gone can be saved again.

use crate::library::backend::jobs::guarded;
use crate::library::{errors, name_of};
use super::doc::{Content, Form, Unreadable, of_bytes};
use super::tabs::in_its_tab;
use super::{ask, change, find, run, News};
use crate::app::App;
use crate::recovery::{MOST, QUIET, alive, local_hhmm_of, offer_the_rest, with_folder};
use reader_i18n::t;
use reader_ops::edit::journal;
use reader_ops::pdf::durable;
use rune::time::Instant;
use rune::{El, Tx, col, row, text};
use rune_kit::{Button, ButtonVariant, Kit};
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

const FORMAT: &str = "lanti.unsaved/1";
/// What a record's name ends with; the PDFs' journals beside it have their own.
const EXT: &str = "unsaved";

/// A record's first line, as JSON. The file as it was read follows it, then the text as changed.
#[derive(Serialize, Deserialize)]
struct Head {
    format: String,
    /// The process that wrote it: while it runs, the tab is open there.
    pid: u32,
    /// When, in seconds since 1970.
    at: u64,
    path: PathBuf,
    /// How many changes, for the question.
    changes: usize,
    /// How many bytes the file was.
    read: usize,
}

/// What a tab knows of its record.
#[derive(Default)]
pub struct Kept {
    /// The record's name, once there is one.
    name: Option<String>,
    /// The version of the tab that is in it.
    version: Option<u64>,
    /// The version to be written, since when, and since when there has been one.
    next: Option<(u64, Instant, Instant)>,
}

impl Kept {
    /// What is in the record isn't so any more.
    pub(super) fn outdated(&mut self) {
        self.version = None;
    }

    /// How long until `version` is to be written; `None` when it is.
    fn due(&mut self, version: u64, now: Instant) -> Option<Duration> {
        if self.version == Some(version) {
            return None;
        }
        let (_, since, first) = match self.next {
            Some(next) if next.0 == version => next,
            next => (version, now, next.map_or(now, |n| n.2)),
        };
        self.next = Some((version, since, first));
        Some((since + QUIET).min(first + MOST).saturating_duration_since(now))
    }
}

// ---- Kept ----

/// Once a frame: changes that have settled are written, and the records of files without any go.
pub fn poll(s: &mut App, tx: &mut Tx) {
    let now = Instant::now();
    let mut settled = Vec::new();
    for d in &mut s.library.files.open {
        if d.dirty() {
            match d.kept.due(d.version, now) {
                Some(Duration::ZERO) => settled.push(d.id),
                Some(wait) => tx.wake_after(wait),
                None => {}
            }
        }
    }
    for id in settled {
        write(s, id);
    }
    clear(s);
}

/// The window closes, or the app quits: with no frame to come.
pub fn catch_up(s: &mut App) {
    let left: Vec<u64> = s.library.files.open.iter().filter(|d| d.dirty() && d.kept.version != Some(d.version)).map(|d| d.id).collect();
    for id in left {
        write(s, id);
    }
    clear(s);
}

/// Files without changes need no record.
fn clear(s: &mut App) {
    let saved: Vec<Kept> = s.library.files.open.iter_mut().filter(|d| !d.dirty() && d.kept.name.is_some()).map(|d| std::mem::take(&mut d.kept)).collect();
    for kept in saved {
        forget(s, kept);
    }
}

/// The record of a tab that is saved, or is gone.
pub(super) fn forget(s: &mut App, kept: Kept) {
    if let Some(name) = kept.name {
        with_folder(s, move |dir| delete(&dir.join(name)));
    }
}

fn delete(record: &Path) {
    if let Err(e) = std::fs::remove_file(record)
        && e.kind() != std::io::ErrorKind::NotFound
    {
        tracing::warn!("can't delete {}: {e}", record.display());
    }
}

fn write(s: &mut App, id: u64) {
    let lane = s.library.files.lane.tx.clone();
    let Some(d) = find(s, id) else { return };
    let Some(c) = &d.content else { return };
    let since_1970 = rune::time::system_now().duration_since(rune::time::UNIX_EPOCH).unwrap_or_default();
    // No other tab's, in this session or one before it: theirs may not be answered yet.
    let name = d.kept.name.get_or_insert_with(|| format!("{:x}-{:x}.{EXT}", since_1970.as_nanos(), d.id)).clone();
    d.kept.version = Some(d.version);
    d.kept.next = None;
    let (file, disk) = (Arc::clone(&c.now.file), Arc::clone(&c.disk));
    let changes = d.saved.map_or(d.undo.len(), |n| d.undo.len().abs_diff(n)).max(1);
    let head = Head { format: FORMAT.into(), pid: std::process::id(), at: since_1970.as_secs(), path: d.path.clone(), changes, read: disk.len() };
    with_folder(s, move |dir| {
        let written = guarded(|| {
            let mut out = serde_json::to_vec(&head)?;
            out.push(b'\n');
            out.extend_from_slice(&disk);
            out.extend_from_slice(file.text().unwrap_or_default().as_bytes());
            journal::ensure_dir(dir)?;
            durable::write(&dir.join(name), &out)
        });
        let failed = match written {
            Ok(Ok(())) => return,
            Ok(Err(e)) => e.to_string(),
            Err(e) => e.to_string(),
        };
        tracing::warn!("can't keep the unsaved changes of {}: {failed}", head.path.display());
        if lane.send(News::Unkept(id)).is_ok() {
            crate::library::wake();
        }
    });
}

// ---- Found ----

/// A record of a session that didn't end.
pub struct Found {
    record: PathBuf,
    head: Head,
    /// The file isn't there any more.
    gone: bool,
}

/// What a session that didn't end left behind is looked for.
pub fn look(s: &mut App) {
    let lane = s.library.files.lane.tx.clone();
    with_folder(s, move |dir| {
        let found = guarded(|| left_in(dir)).unwrap_or_default();
        if !found.is_empty() && lane.send(News::Found(found)).is_ok() {
            crate::library::wake();
        }
    });
}

fn left_in(dir: &Path) -> Vec<Found> {
    let Ok(all) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut found = Vec::new();
    for record in all.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == EXT)) {
        match open(&record) {
            Ok((head, _)) if head.pid != std::process::id() && alive(head.pid) => {}
            Ok((head, _)) => found.push(Found { gone: !head.path.exists(), record, head }),
            Err(e) => tracing::warn!("{}: {e}", record.display()),
        }
    }
    found.sort_by_key(|f| std::cmp::Reverse(f.head.at));
    found
}

/// A record's head, and the rest of it to read.
fn open(record: &Path) -> std::io::Result<(Head, BufReader<File>)> {
    let mut rest = BufReader::new(File::open(record)?);
    let mut line = Vec::new();
    rest.read_until(b'\n', &mut line)?;
    let head: Head = serde_json::from_slice(&line)?;
    if head.format != FORMAT {
        return Err(std::io::Error::other(format!("{} isn't {FORMAT}", head.format)));
    }
    Ok((head, rest))
}

pub fn offer(s: &mut App, found: Vec<Found>) {
    s.library.files.found.extend(found);
    offer_the_rest(s);
}

pub fn found(s: &App) -> bool {
    !s.library.files.found.is_empty()
}

/// The files' rows in the question, as the documents' are.
pub fn rows(s: &App, k: &Kit) -> Vec<El> {
    let c = &k.c;
    let line = |(i, f): (usize, &Found)| {
        let what = t::recovery_changes_from(f.head.changes as u64, local_hhmm_of(f.head.at));
        let words = col()
            .gap(2.0)
            .grow(1.0)
            .shrink()
            .min_w(0.0)
            .child(text(name_of(&f.head.path)).font(k.ty.ui_medium).color(c.text_strong).truncate_middle())
            .child(text(what).font(k.ty.small).color(c.text_faint))
            .children(f.gone.then(|| text(t::recovery_file_missing()).font(k.ty.small).color(c.danger.fg).wrap().w_full()));
        let button = |label: &'static str, variant| Button::new(label).variant(variant);
        row()
            .key(format!("found-file-{i}"))
            .w_full()
            .min_h(52.0)
            .py(6.0)
            .gap(8.0)
            .center_y()
            .child(words)
            .child(button(t::recovery_discard(), ButtonVariant::Ghost).on_press(move |s: &mut App| discard(s, i)).build(k).key(format!("discard-file-{i}")))
            .child(button(t::recovery_restore(), ButtonVariant::Neutral).on_press(move |s: &mut App| restore(s, i)).build(k).key(format!("restore-file-{i}")))
    };
    s.library.files.found.iter().enumerate().map(line).collect()
}

fn discard(s: &mut App, at: usize) {
    if let Some(f) = s.library.files.found.try_remove(at) {
        with_folder(s, move |_| delete(&f.record));
    }
    offer_the_rest(s);
}

// ---- Brought back ----

/// What a record has of a tab.
pub struct Before {
    content: Content,
    /// The `.bib` its changes went into, of a file of another format.
    bib: Option<Form>,
    text: String,
}

fn restore(s: &mut App, at: usize) {
    if let Some(f) = s.library.files.found.try_remove(at) {
        in_its_tab(s, f.head.path.clone(), move |s, id| {
            let lane = s.library.files.lane.tx.clone();
            run(lane, move || {
                let before = guarded(|| before(&f)).unwrap_or_else(|e| Err(errors::why(&e)));
                News::Recovered(id, f, before.map(Box::new))
                // Without a thread the record stays for the next start.
            }, |_| None);
        });
    }
    offer_the_rest(s);
}

fn before(f: &Found) -> Result<Before, String> {
    let unread = |e: std::io::Error| errors::why_io(&f.record, e);
    let (head, mut rest) = open(&f.record).map_err(unread)?;
    let mut disk = vec![0; head.read];
    rest.read_exact(&mut disk).map_err(unread)?;
    let mut text = String::new();
    rest.read_to_string(&mut text).map_err(unread)?;
    let content = of_bytes(&head.path, disk, None).map_err(|e: Unreadable| e.why)?;
    let bib = (!content.now.file.is_bib()).then(|| Form::bib_of(&content.now.file));
    Ok(Before { content, bib, text })
}

/// A record read for the tab `id`: it is as it was, with its changes as one, and goes on in the
/// same record. A tab closed meanwhile leaves the record for the next start.
pub fn recovered(s: &mut App, id: u64, found: Found, before: Result<Box<Before>, String>) {
    let asked = ask::of_entries(s) == Some(id);
    let Some(d) = find(s, id) else { return };
    let name = d.name();
    let why = match before {
        Ok(_) if d.dirty() || d.held(asked) => t::recovery_own_changes(name),
        Err(why) => t::recovery_cant(name, why),
        Ok(before) => {
            let Before { content, bib, text } = *before;
            d.show(content);
            d.ahead = bib;
            d.kept = Kept { name: found.record.file_name().map(|n| n.to_string_lossy().into_owned()), ..Kept::default() };
            // What became of the file since.
            d.look = true;
            if let Err(e) = change(s, id, move |_| Ok(text)) {
                tracing::warn!("a reference file's changes weren't restored: {e}");
            }
            return;
        }
    };
    s.recovery.result = Some((t::recovery_failed_title().into(), why));
    offer(s, vec![found]);
}
