//! Adding, changing and removing one of an item's annotations. Each call reads
//! `annotation.jsonc` from disk again, changes it, and writes it back whole in its canonical form
//! (spec 5: a library attachment has no save step, every change is written at once; 12: the
//! write is atomic). Comments and fields this version doesn't know survive, as
//! [`AnnotationFile`] keeps them.
//!
//! The geometry (where a quote sits, its quads) is worked out by the caller from the PDF; this
//! module only knows the file.

use crate::annotation::{Annotation, AnnotationFile, Json};
use crate::item::ANNOTATION_FILE;
use crate::{Error, Result, color};
use std::path::Path;

/// What an annotation made from a quote can be (spec 5.1): the marks on text, and a note, which
/// takes a `rect`.
pub const KINDS: &[&str] = &["highlight", "underline", "squiggly", "strikeout", "note"];

/// The kinds drawn on the page, with no quote: a box, a text box, handwriting and the rest.
pub const DRAWN: &[&str] = &["ink", "square", "circle", "line", "polygon", "polyline", "caret", "freetext"];

/// How many characters of context `before` and `after` keep (spec 5: "a short stretch").
pub const CONTEXT_CHARS: usize = 32;

/// A new annotation on a quoted passage. Quads are PDF user space (points, origin bottom-left),
/// one per line of the passage, each `[x0, y0, x1, y0, x0, y1, x1, y1]` from its bottom-left
/// corner (the order of spec 5.1's example).
#[derive(Clone, Debug, PartialEq)]
pub struct TextAnnotation {
    pub file: String,
    /// 1-based.
    pub page: u64,
    pub kind: String,
    /// `#rrggbb` or a name (`color::parse`); written as the first.
    pub color: String,
    pub quads: Vec<[f64; 8]>,
    pub quote: String,
    pub before: String,
    pub after: String,
    pub comment: Option<String>,
    /// Who made it; `None` leaves the field out (spec 5.1: never filled in for the caller).
    pub by: Option<String>,
    /// UTC, `2026-12-20T10:00:00Z`.
    pub created: String,
}

/// A number as the file writes it: at most two decimals (a hundredth of a point is far finer
/// than any glyph), at least one, so `72` is `72.0` as in the spec's example.
pub fn num(v: f64) -> Json {
    let mut s = format!("{:.2}", if v == 0.0 { 0.0 } else { v });
    while s.ends_with('0') && !s.ends_with(".0") {
        s.pop();
    }
    Json::Num(s)
}

pub fn quads_json(quads: &[[f64; 8]]) -> Json {
    Json::Arr(quads.iter().map(|q| Json::Arr(q.iter().map(|v| num(*v)).collect())).collect())
}

/// The box around quads, `[x0, y0, x1, y1]` (a note's `rect`).
pub fn bounds(quads: &[[f64; 8]]) -> Option<[f64; 4]> {
    let mut b = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
    for q in quads {
        for p in q.chunks(2) {
            b = [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])];
        }
    }
    (b[0] <= b[2]).then_some(b)
}

pub fn rect_json(r: [f64; 4]) -> Json {
    Json::Arr(r.iter().map(|v| num(*v)).collect())
}

/// Set an annotation's place: a note's `rect`, any other kind's `quads`.
pub fn set_place(a: &mut Annotation, quads: &[[f64; 8]]) {
    if a.get("kind").and_then(Json::as_str) == Some("note") {
        if let Some(r) = bounds(quads) {
            a.set("rect", rect_json(r));
        }
    } else {
        a.set("quads", quads_json(quads));
    }
}

/// A colour given for a mark of `kind`, as the file writes it.
pub fn color_of(c: &str, kind: &str) -> Result<String> {
    color::parse(c, kind).map(color::hex).ok_or_else(|| Error::new("invalid_argument", format!("colour {c:?} isn't {}", color::accepted())))
}

impl TextAnnotation {
    pub fn check(&self) -> Result<()> {
        if !KINDS.contains(&self.kind.as_str()) {
            return Err(Error::new("invalid_argument", format!("kind {:?} isn't one of {}", self.kind, KINDS.join(", "))));
        }
        color_of(&self.color, &self.kind)?;
        if self.page == 0 || self.quads.is_empty() {
            return Err(Error::new("invalid_argument", "an annotation needs a page from 1 and a place on it"));
        }
        Ok(())
    }

    /// The annotation with this id (fields in any order: the file writes them in its own).
    pub fn to_annotation(&self, id: &str) -> Annotation {
        let mut a = Annotation::default();
        a.set("id", Json::Str(id.to_string()));
        a.set("file", Json::Str(self.file.clone()));
        a.set("page", Json::num(self.page));
        a.set("kind", Json::Str(self.kind.clone()));
        a.set("color", Json::Str(color_of(&self.color, &self.kind).unwrap_or_else(|_| self.color.clone())));
        set_place(&mut a, &self.quads);
        a.set("quote", Json::Str(self.quote.clone()));
        a.set("before", Json::Str(self.before.clone()));
        a.set("after", Json::Str(self.after.clone()));
        if let Some(c) = &self.comment {
            a.set("comment", Json::Str(c.clone()));
        }
        if let Some(b) = &self.by {
            a.set("by", Json::Str(b.clone()));
        }
        a.set("created", Json::Str(self.created.clone()));
        a
    }
}

/// A short id no annotation in `file` has: four letters and digits (not digits alone), more
/// only after many collisions. `seed` varies it between calls (the time); ids need only be unique in one file.
pub fn new_id(file: &AnnotationFile, seed: u64) -> String {
    const ALPHABET: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let mut x = seed ^ 0x9E37_79B9_7F4A_7C15;
    let mut attempt: u32 = 0;
    loop {
        // splitmix64: spreads a clock reading's few changing bits over the whole id.
        x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = x;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        let len = 4 + (attempt / 64) as usize;
        let id: String = (0..len).map(|i| ALPHABET[((z >> (i * 5)) % 36) as usize] as char).collect();
        // Never all digits: the command line takes an id as the file's or, when it reads as an
        // object number (`12`, `"12 0"`), as one of the PDF's own annotations.
        if file.get(&id).is_none() && !id.bytes().all(|b| b.is_ascii_digit()) {
            return id;
        }
        attempt = attempt.saturating_add(1);
    }
}

/// A seed for [`new_id`] from the clock and the process.
pub fn id_seed() -> u64 {
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs().wrapping_mul(1_000_000_000).wrapping_add(u64::from(d.subsec_nanos())));
    t ^ (u64::from(std::process::id()) << 32)
}

/// The item's annotation file as it is on disk now, or an empty one.
pub fn read(item_dir: &Path) -> Result<AnnotationFile> {
    Ok(crate::item::read_annotations(item_dir)?.unwrap_or_default())
}

/// Whether every number in `v` is one JSON can write: [`num`] and [`Json::num`] make `NaN` or
/// `inf` from a non-finite `f64`, and a file holding one wouldn't parse again.
fn numbers_ok(v: &Json) -> bool {
    match v {
        // JSON's number characters, not `is_finite`: a file may hold `1e999` as written, and
        // it must stay writable.
        Json::Num(n) => n.starts_with(|c: char| c == '-' || c.is_ascii_digit()) && n.bytes().all(|b| b.is_ascii_digit() || matches!(b, b'-' | b'+' | b'.' | b'e' | b'E')),
        Json::Arr(a) => a.iter().all(numbers_ok),
        Json::Obj(o) => o.iter().all(|(_, v)| numbers_ok(v)),
        _ => true,
    }
}

/// Refuse an annotation with a number that isn't finite, before anything is written.
pub fn check_numbers(a: &Annotation) -> Result<()> {
    match a.fields.iter().find(|(_, v)| !numbers_ok(v)) {
        Some((k, _)) => Err(Error::new("invalid_argument", format!("{k}: a number isn't finite (NaN or infinity)"))),
        None => Ok(()),
    }
}

/// An exclusive lock on the item folder for as long as the file this gives is held (closing the
/// file is what lets the lock go): two writers (two commands, the app and a command) each read,
/// change and write the whole annotation file, and without it the second write drops the first
/// one's change (eight `annotate` at once kept one record).
///
/// The lock is on the folder itself, opened as a directory: the file is replaced by a rename on
/// every write, so a lock on it would be on a file no longer there, and a lock file would be a
/// new file in the person's item folder. `flock` on a directory works on Linux and macOS. A file
/// system without locks (some network ones) refuses the lock: then the write goes ahead unlocked,
/// as before, rather than making annotating impossible. Advisory: it orders this crate's writers,
/// not an editor saving the file by hand.
#[cfg(not(windows))]
fn lock_dir(dir: &Path) -> Option<std::fs::File> {
    std::fs::File::open(dir).ok().filter(|f| f.lock().is_ok())
}

/// Windows locks files alone, not folders, so there it is a file in the person's temporary folder,
/// picked by the item folder's path. 256 of them in all, so they don't pile up: two items that
/// share one wait for each other for a write's milliseconds. No writer holds two.
#[cfg(windows)]
fn lock_dir(dir: &Path) -> Option<std::fs::File> {
    let dir = std::fs::canonicalize(dir).ok()?;
    let locks = std::env::temp_dir().join("lanti-locks");
    std::fs::create_dir_all(&locks).ok()?;
    let name = format!("{:02x}", blake3::hash(dir.as_os_str().as_encoded_bytes()).as_bytes()[0]);
    std::fs::OpenOptions::new().write(true).create(true).truncate(false).open(locks.join(name)).ok().filter(|f| f.lock().is_ok())
}

/// Read the item's annotation file under the folder's lock ([`lock_dir`]), let `f` change it,
/// and write it back when it changed (and `write` is set; a dry run reads under the lock and
/// writes nothing), all before the lock is let go: the one way this crate changes the file, so
/// that concurrent writers each see the others' changes. Blocks while another writer holds the
/// lock (a write takes milliseconds). Nothing is written when `f` fails or leaves a number
/// that isn't finite.
pub fn locked<T>(item_dir: &Path, f: impl FnOnce(&mut AnnotationFile) -> Result<T>) -> Result<T> {
    with_file(item_dir, true, f)
}

pub(crate) fn with_file<T>(item_dir: &Path, write: bool, f: impl FnOnce(&mut AnnotationFile) -> Result<T>) -> Result<T> {
    let _lock = lock_dir(item_dir);
    let existing = crate::item::read_annotations(item_dir)?;
    let before = existing.as_ref().map(AnnotationFile::to_string);
    let mut file = existing.unwrap_or_default();
    let out = f(&mut file)?;
    for a in &file.annotations {
        check_numbers(a)?;
    }
    if write {
        let after = file.to_string();
        if before.as_deref() != Some(after.as_str()) {
            crate::fsio::write_atomic(&item_dir.join(ANNOTATION_FILE), after.as_bytes())?;
        }
    }
    Ok(out)
}

/// What an edit did: the annotation as it now is (or was, when removed) and the line it is
/// written as.
#[derive(Clone, Debug)]
pub struct Done {
    pub annotation: Annotation,
    pub line: String,
}

/// Add `a` to the item's annotation file under a new id; with `dry_run` nothing is written.
pub fn add(item_dir: &Path, a: &TextAnnotation, dry_run: bool) -> Result<Done> {
    a.check()?;
    with_file(item_dir, !dry_run, |file| {
        let annotation = a.to_annotation(&new_id(file, id_seed()));
        let line = annotation.line();
        file.insert(annotation.clone());
        Ok(Done { annotation, line })
    })
}

fn no_such(id: &str) -> Error {
    Error::new("no_such_annotation", format!("no annotation {id} in {ANNOTATION_FILE}"))
}

/// Remove the annotation `id`, with the comment lines above it.
pub fn remove(item_dir: &Path, id: &str, dry_run: bool) -> Result<Done> {
    with_file(item_dir, !dry_run, |file| {
        let annotation = file.remove(id).ok_or_else(|| no_such(id))?;
        Ok(Done { line: annotation.line(), annotation })
    })
}

/// Remove every annotation in `ids` (one given twice counts once) in one read and one write:
/// when one isn't in the file, an error and nothing written. In the order given.
pub fn remove_many(item_dir: &Path, ids: &[&str], dry_run: bool) -> Result<Vec<Done>> {
    with_file(item_dir, !dry_run, |file| {
        let mut seen: Vec<&str> = Vec::new();
        for id in ids {
            if file.get(id).is_none() {
                return Err(no_such(id));
            }
            if !seen.contains(id) {
                seen.push(id);
            }
        }
        Ok(seen.into_iter().filter_map(|id| file.remove(id)).map(|annotation| Done { line: annotation.line(), annotation }).collect())
    })
}

/// A change to an annotation: each `Some` replaces that field; `comment: Some(None)` removes it.
#[derive(Clone, Debug, Default)]
pub struct Change {
    pub comment: Option<Option<String>>,
    pub color: Option<String>,
}

/// Change the annotation `id`, setting `modified` to `now` (UTC).
pub fn edit(item_dir: &Path, id: &str, change: &Change, now: &str, dry_run: bool) -> Result<Done> {
    with_file(item_dir, !dry_run, |file| {
        let a = file.get_mut(id).ok_or_else(|| no_such(id))?;
        if let Some(c) = &change.color {
            let c = color_of(c, a.kind())?;
            a.set("color", Json::Str(c));
        }
        match &change.comment {
            Some(Some(c)) => a.set("comment", Json::Str(c.clone())),
            Some(None) => a.fields.retain(|(k, _)| k != "comment"),
            None => {}
        }
        a.set("modified", Json::Str(now.to_string()));
        Ok(Done { line: a.line(), annotation: a.clone() })
    })
}

/// Add `a` (any kind, its place set by the caller) under a new id, which the result's
/// annotation carries: the app's annotations, made on the page rather than from a quote.
pub fn insert(item_dir: &Path, a: Annotation) -> Result<Done> {
    insert_record(item_dir, a, false)
}

/// [`insert`], writing nothing with `dry_run` (the command line's `annotate add` on an item).
pub fn insert_record(item_dir: &Path, mut a: Annotation, dry_run: bool) -> Result<Done> {
    check_numbers(&a)?;
    with_file(item_dir, !dry_run, |file| {
        a.set("id", Json::Str(new_id(file, id_seed())));
        let line = a.line();
        file.insert(a.clone());
        Ok(Done { annotation: a, line })
    })
}

/// The annotation `id` as the file has it now.
pub fn get(item_dir: &Path, id: &str) -> Result<Annotation> {
    read(item_dir)?.get(id).cloned().ok_or_else(|| no_such(id))
}

/// Change the annotation `id` with `f` under the item's lock, from the file as it is now, setting
/// `modified` to `now`; with `dry_run` nothing is written. `f` works out the change from the
/// record as it is (its place, colour, comment...) and touches only what it changes, so another
/// process's change to the record since the caller last read it stays. When `f` fails nothing
/// is written and its error is the inner one; the outer error is the file's (no such
/// annotation, the file unreadable or not written). What `annotate edit` and `annotate move` on
/// an item do.
pub fn change<E>(item_dir: &Path, id: &str, now: &str, dry_run: bool, f: impl FnOnce(&mut Annotation) -> std::result::Result<(), E>) -> Result<std::result::Result<Done, E>> {
    let mut refused = None;
    let r = with_file(item_dir, !dry_run, |file| {
        let a = file.get_mut(id).ok_or_else(|| no_such(id))?;
        if let Err(e) = f(a) {
            refused = Some(e);
            // Any error: it only stops the write, and the caller gets `f`'s.
            return Err(Error::new("cancelled", "the change was refused"));
        }
        a.set("modified", Json::Str(now.to_string()));
        Ok(Done { line: a.line(), annotation: a.clone() })
    });
    match refused {
        Some(e) => Ok(Err(e)),
        None => r.map(Ok),
    }
}

/// Change the annotation `id` with `f`, setting `modified` to `now` (UTC).
pub fn modify(item_dir: &Path, id: &str, now: &str, f: impl FnOnce(&mut Annotation)) -> Result<Done> {
    locked(item_dir, |file| {
        let a = file.get_mut(id).ok_or_else(|| no_such(id))?;
        f(a);
        a.set("modified", Json::Str(now.to_string()));
        Ok(Done { line: a.line(), annotation: a.clone() })
    })
}

/// Take the annotation `id` from `from` back to `to` (an undo, or a redo: `None` for not there),
/// under the item's lock and from the file as it is now, changing only what differs between the
/// two: a field another process changed meanwhile, which the step didn't touch, stays as it is
/// now. When the record is gone (or the step made or removed it) it is put whole, or removed.
/// Nothing is written when it already is as `to` says.
pub fn put(item_dir: &Path, id: &str, from: Option<&Annotation>, to: Option<&Annotation>) -> Result<()> {
    locked(item_dir, |file| {
        let Some(to) = to else {
            file.remove(id);
            return Ok(());
        };
        match (file.get_mut(id), from) {
            (Some(now), Some(from)) => {
                let keys: Vec<&str> = from.fields.iter().chain(&to.fields).map(|(k, _)| k.as_str()).collect();
                for k in keys {
                    if from.get(k) == to.get(k) {
                        continue;
                    }
                    match to.get(k) {
                        Some(v) => now.set(k, v.clone()),
                        None => now.fields.retain(|(x, _)| x != k),
                    }
                }
                if from.comments != to.comments {
                    now.comments.clone_from(&to.comments);
                }
            }
            _ => {
                file.remove(id);
                file.insert(to.clone());
            }
        }
        Ok(())
    })
}
