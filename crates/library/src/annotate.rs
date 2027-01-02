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
use crate::look::Passage;
use crate::mark_kind::{self, MarkKind};
use crate::{Error, ErrorKind, Result, Run, color, look};
use std::path::Path;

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
    /// One that [takes a quote](MarkKind::takes_quote).
    pub kind: MarkKind,
    /// `#rrggbb` or a name (`color::parse`); written as the first.
    pub color: String,
    pub quads: Vec<[f64; 8]>,
    /// Which way each runs, in quarter turns clockwise; none when all are upright.
    pub turns: Vec<u8>,
    pub passage: Passage,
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
    look::around(quads.iter().flat_map(|q| q.as_chunks::<2>().0.iter().copied()))
}

pub fn rect_json(r: [f64; 4]) -> Json {
    Json::Arr(r.iter().map(|v| num(*v)).collect())
}

/// A record's `turn` from the quarter turns of its lines ([`look::turns`]): one number for all of
/// them, or one for each when they differ; none when all are upright.
pub fn turn_json(turns: &[u8]) -> Option<Json> {
    let degrees = |t: &u8| Json::num(u32::from(t % 4) * 90);
    let first = turns.first()?;
    if turns.iter().any(|t| t != first) { Some(Json::Arr(turns.iter().map(degrees).collect())) } else { (first % 4 != 0).then(|| degrees(first)) }
}

/// Set an annotation's place: a note's `rect`, any other kind's `quads`, whose text runs as `turns`
/// say.
pub fn set_place(a: &mut Annotation, quads: &[[f64; 8]], turns: &[u8]) {
    a.unset("turn");
    if a.kind() == Some(MarkKind::Note) {
        if let Some(r) = bounds(quads) {
            a.set("rect", rect_json(r));
        }
    } else {
        a.set("quads", quads_json(quads));
        if let Some(t) = turn_json(turns) {
            a.set("turn", t);
        }
    }
}

/// A colour given for a mark of `kind`, as the file writes it.
pub fn color_of(c: &str, kind: MarkKind) -> Result<String> {
    color::parse(c, kind.shade()).map(color::hex).ok_or_else(|| Error::new(ErrorKind::InvalidArgument, format!("colour {c:?} isn't {}", color::accepted())))
}

/// The kinds an annotation made from a quote can be, for an error.
pub fn accepted_kinds() -> String {
    mark_kind::words(MarkKind::ALL.into_iter().filter(|k| k.takes_quote()))
}

/// The other kinds, drawn on the page with no quote: a box, a text box, handwriting and the rest.
pub fn drawn_kinds() -> String {
    mark_kind::words(MarkKind::ALL.into_iter().filter(|k| !k.takes_quote()))
}

impl TextAnnotation {
    fn check(&self) -> Result<()> {
        if !self.kind.takes_quote() {
            return Err(Error::new(ErrorKind::InvalidArgument, format!("kind {:?} isn't one of {}", self.kind.as_str(), accepted_kinds())));
        }
        color_of(&self.color, self.kind)?;
        if self.page == 0 || self.quads.is_empty() {
            return Err(Error::new(ErrorKind::InvalidArgument, "an annotation needs a page from 1 and a place on it"));
        }
        Ok(())
    }

    /// The annotation with this id (fields in any order: the file writes them in its own).
    pub(crate) fn to_annotation(&self, id: &str) -> Annotation {
        let mut a = Annotation::default();
        a.set("id", Json::Str(id.to_string()));
        a.set("file", Json::Str(self.file.clone()));
        a.set("page", Json::num(self.page));
        a.set_kind(self.kind);
        a.set("color", Json::Str(color_of(&self.color, self.kind).unwrap_or_else(|_| self.color.clone())));
        set_place(&mut a, &self.quads, &self.turns);
        look::set_quote(&mut a, self.passage.clone());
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

/// A short id no annotation in `file` has ([`free_id`]).
fn new_id(file: &AnnotationFile, seed: u64) -> String {
    free_id(seed, |id| file.get(id).is_some())
}

/// A short id that isn't `taken`: four letters and digits (not digits alone), more only after
/// many collisions. `seed` varies it between calls (the time); ids need only be unique in one file.
pub fn free_id(seed: u64, taken: impl Fn(&str) -> bool) -> String {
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
        if !taken(&id) && !id.bytes().all(|b| b.is_ascii_digit()) {
            return id;
        }
        attempt = attempt.saturating_add(1);
    }
}

/// A seed for [`free_id`] from the clock and the process.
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

/// Refuse annotations with a number that isn't finite, before anything is written.
pub(crate) fn check_numbers(list: &[Annotation]) -> Result<()> {
    match list.iter().flat_map(|a| &a.fields).find(|(_, v)| !numbers_ok(v)) {
        Some((k, _)) => Err(Error::new(ErrorKind::InvalidArgument, format!("{k}: a number isn't finite (NaN or infinity)"))),
        None => Ok(()),
    }
}

/// Read the item's annotation file under the folder's lock ([`crate::guard::item`]), let `f` change it,
/// and write it back when it changed, all before the lock is let go: the one way this crate changes the file, so
/// that concurrent writers each see the others' changes. Waits while another writer holds the
/// lock (a write takes milliseconds), `ProjectBusy` when it doesn't let go. Nothing is written
/// when `f` fails or leaves a number that isn't finite.
pub fn locked<T>(item_dir: &Path, f: impl FnOnce(&mut AnnotationFile) -> Result<T>) -> Result<T> {
    with_file(item_dir, Run::Real, f)
}

/// Whether marks on the attachment `name` came without it, with only the place another program gives
/// them in a book: [`crate::ingest::PaperReader::place_in_book`] finds the words when it is there.
pub(crate) fn wait_for(file: &AnnotationFile, name: &str) -> bool {
    file.annotations.iter().any(|a| a.file() == Some(name) && a.unlocated() && a.get("cfi").is_some())
}

/// [`locked`], or a dry run of it, which reads under the lock too and writes nothing.
pub(crate) fn with_file<T>(item_dir: &Path, run: Run, f: impl FnOnce(&mut AnnotationFile) -> Result<T>) -> Result<T> {
    let _lock = crate::guard::item(item_dir)?;
    let existing = crate::item::read_annotations(item_dir)?;
    let before = existing.as_ref().map(AnnotationFile::to_string);
    let mut file = existing.unwrap_or_default();
    let out = f(&mut file)?;
    check_numbers(&file.annotations)?;
    if run.is_real() {
        let after = file.to_string();
        if before.as_deref() != Some(after.as_str()) {
            crate::fsio::write_atomic(&item_dir.join(ANNOTATION_FILE), after.as_bytes())?;
        }
    }
    Ok(out)
}

/// [`insert`] for a mark made from a quote.
pub fn add(item_dir: &Path, a: &TextAnnotation, run: Run) -> Result<Annotation> {
    a.check()?;
    insert(item_dir, a.to_annotation(""), run)
}

fn no_such(id: &str) -> Error {
    Error::new(ErrorKind::NoSuchAnnotation, format!("no annotation {id} in {ANNOTATION_FILE}"))
}

/// Remove the annotation `id`, with the comment lines above it: as it was.
pub fn remove(item_dir: &Path, id: &str, run: Run) -> Result<Annotation> {
    with_file(item_dir, run, |file| file.remove(id).ok_or_else(|| no_such(id)))
}

/// Remove every annotation in `ids` (one given twice counts once) in one read and one write:
/// when one isn't in the file, an error and nothing written. In the order given.
pub fn remove_many(item_dir: &Path, ids: &[&str], run: Run) -> Result<Vec<Annotation>> {
    with_file(item_dir, run, |file| {
        let mut seen: Vec<&str> = Vec::new();
        for id in ids {
            if file.get(id).is_none() {
                return Err(no_such(id));
            }
            if !seen.contains(id) {
                seen.push(id);
            }
        }
        Ok(seen.into_iter().filter_map(|id| file.remove(id)).collect())
    })
}

/// Add `a` (any kind, its place set by the caller) under a new id, which the result carries.
pub fn insert(item_dir: &Path, mut a: Annotation, run: Run) -> Result<Annotation> {
    check_numbers(std::slice::from_ref(&a))?;
    with_file(item_dir, run, |file| {
        a.set("id", Json::Str(new_id(file, id_seed())));
        file.insert(a.clone());
        Ok(a)
    })
}

/// Change the annotation `id` with `f` under the item's lock, from the file as it is now, setting
/// `modified` to `now`. `f` works out the change from the
/// record as it is (its place, colour, comment...) and touches only what it changes, so another
/// process's change to the record since the caller last read it stays. Gives the record as it now
/// is. When `f` fails nothing
/// is written and its error is the inner one; the outer error is the file's (no such
/// annotation, the file unreadable or not written). What `annotate edit` and `annotate move` on
/// an item do.
pub fn change<E>(item_dir: &Path, id: &str, now: &str, run: Run, f: impl FnOnce(&mut Annotation) -> std::result::Result<(), E>) -> Result<std::result::Result<Annotation, E>> {
    let mut refused = None;
    let r = with_file(item_dir, run, |file| {
        let a = file.get_mut(id).ok_or_else(|| no_such(id))?;
        if let Err(e) = f(a) {
            refused = Some(e);
            // Any error: it only stops the write, and the caller gets `f`'s.
            return Err(Error::new(ErrorKind::Cancelled, "the change was refused"));
        }
        a.set("modified", Json::Str(now.to_string()));
        Ok(a.clone())
    });
    match refused {
        Some(e) => Ok(Err(e)),
        None => r.map(Ok),
    }
}

/// Change the annotation `id` with `f`, setting `modified` to `now` (UTC).
pub fn modify(item_dir: &Path, id: &str, now: &str, f: impl FnOnce(&mut Annotation)) -> Result<Annotation> {
    let Ok(a) = change(item_dir, id, now, Run::Real, |a| {
        f(a);
        Ok::<(), std::convert::Infallible>(())
    })?;
    Ok(a)
}

/// Make the annotation `id` in the file what an edit made of it: `before` is the record the edit
/// started from, `after` what it came to. Only the fields that differ between the two are
/// written, onto the record as the file has it now, so a change another process made to another
/// field since `before` was read stays. Sets `modified` to `now` (UTC).
pub fn carry_over(item_dir: &Path, id: &str, before: &Annotation, after: &Annotation, now: &str) -> Result<Annotation> {
    modify(item_dir, id, now, |a| carry(a, before, after))
}

/// [`carry_over`] for many annotations, each as it was and as it is to be, in one read and one write.
/// One that is no longer in the file is passed over.
pub fn carry_over_many(item_dir: &Path, changes: &[(Annotation, Annotation)], now: &str) -> Result<()> {
    locked(item_dir, |file| {
        for (before, after) in changes {
            if let Some(a) = before.id().and_then(|id| file.get_mut(id)) {
                carry(a, before, after);
                a.set("modified", Json::Str(now.to_string()));
            }
        }
        Ok(())
    })
}

/// What differs between `from` and `to`, put onto `now`.
fn carry(now: &mut Annotation, from: &Annotation, to: &Annotation) {
    for (k, _) in from.fields.iter().chain(&to.fields) {
        if from.get(k) == to.get(k) {
            continue;
        }
        match to.get(k) {
            Some(v) => now.set(k, v.clone()),
            None => now.unset(k),
        }
    }
    if from.comments != to.comments {
        now.comments.clone_from(&to.comments);
    }
}

/// One annotation of an undo or a redo: its id, what the step takes it from and what to (`None`
/// for not there).
pub type Put<'a> = (&'a str, Option<&'a Annotation>, Option<&'a Annotation>);

/// Take each annotation from what the step left back to what it was (an undo, or a redo), in one
/// write, under the item's lock and from the file as it is now, changing only what differs between
/// the two: a field another process changed meanwhile, which the step didn't touch, stays as it is
/// now. When the record is gone (or the step made or removed it) it is put whole, or removed.
/// Nothing is written when all already is as the step says.
pub fn put(item_dir: &Path, step: &[Put]) -> Result<()> {
    locked(item_dir, |file| {
        for (id, from, to) in step {
            let Some(to) = to else {
                file.remove(id);
                continue;
            };
            match (file.get_mut(id), from) {
                (Some(now), Some(from)) => carry(now, from, to),
                _ => {
                    file.remove(id);
                    file.insert((*to).clone());
                }
            }
        }
        Ok(())
    })
}
