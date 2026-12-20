//! Adding, changing and removing one of an item's annotations. Each call reads
//! `annotation.jsonc` from disk again, changes it, and writes it back whole in its canonical form
//! (spec 5: a library attachment has no save step, every change is written at once; 12: the
//! write is atomic). Comments and fields this version doesn't know survive, as
//! [`AnnotationFile`] keeps them.
//!
//! The geometry (where a quote sits, its quads) is worked out by the caller from the PDF; this
//! module only knows the file.

use crate::annotation::{Annotation, AnnotationFile, Json};
use crate::item::{ANNOTATION_FILE, write_annotations};
use crate::{Error, Result};
use std::path::Path;

/// What a text annotation can be (spec 1 and 5.1: marks on text, and a note, which takes a
/// `rect`; handwriting has no quote, so isn't made from one).
pub const KINDS: &[&str] = &["highlight", "underline", "strikeout", "note"];

/// The highlight colours by name, the app's six in its order (`edit/markup.rs`'s `COLORS`).
pub const COLORS: &[&str] = &["yellow", "green", "blue", "purple", "red", "black"];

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

impl TextAnnotation {
    pub fn check(&self) -> Result<()> {
        if !KINDS.contains(&self.kind.as_str()) {
            return Err(Error::new("invalid_argument", format!("kind {:?} isn't one of {}", self.kind, KINDS.join(", "))));
        }
        if !COLORS.contains(&self.color.as_str()) {
            return Err(Error::new("invalid_argument", format!("colour {:?} isn't one of {}", self.color, COLORS.join(", "))));
        }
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
        a.set("color", Json::Str(self.color.clone()));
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
    for attempt in 0u32.. {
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
    }
    unreachable!()
}

/// A seed for [`new_id`] from the clock and the process.
pub fn id_seed() -> u64 {
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64);
    t ^ (u64::from(std::process::id()) << 32)
}

/// The item's annotation file as it is on disk now, or an empty one.
pub fn read(item_dir: &Path) -> Result<AnnotationFile> {
    let path = item_dir.join(ANNOTATION_FILE);
    match crate::fsio::read_opt(&path)? {
        Some(s) => AnnotationFile::parse(&s).map_err(|e| Error::new("unparseable", e).at(&path)),
        None => Ok(AnnotationFile::new()),
    }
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
    let mut file = read(item_dir)?;
    let annotation = a.to_annotation(&new_id(&file, id_seed()));
    let line = annotation.line();
    file.insert(annotation.clone());
    if !dry_run {
        write_annotations(item_dir, &file)?;
    }
    Ok(Done { annotation, line })
}

fn no_such(id: &str) -> Error {
    Error::new("no_such_annotation", format!("no annotation {id} in {ANNOTATION_FILE}"))
}

/// Remove the annotation `id`, with the comment lines above it.
pub fn remove(item_dir: &Path, id: &str, dry_run: bool) -> Result<Done> {
    let mut file = read(item_dir)?;
    let annotation = file.remove(id).ok_or_else(|| no_such(id))?;
    if !dry_run {
        write_annotations(item_dir, &file)?;
    }
    Ok(Done { line: annotation.line(), annotation })
}

/// A change to an annotation: each `Some` replaces that field; `comment: Some(None)` removes it.
#[derive(Clone, Debug, Default)]
pub struct Change {
    pub comment: Option<Option<String>>,
    pub color: Option<String>,
}

/// Change the annotation `id`, setting `modified` to `now` (UTC).
pub fn edit(item_dir: &Path, id: &str, change: &Change, now: &str, dry_run: bool) -> Result<Done> {
    if let Some(c) = &change.color
        && !COLORS.contains(&c.as_str())
    {
        return Err(Error::new("invalid_argument", format!("colour {c:?} isn't one of {}", COLORS.join(", "))));
    }
    let mut file = read(item_dir)?;
    let a = file.get_mut(id).ok_or_else(|| no_such(id))?;
    if let Some(c) = &change.color {
        a.set("color", Json::Str(c.clone()));
    }
    match &change.comment {
        Some(Some(c)) => a.set("comment", Json::Str(c.clone())),
        Some(None) => a.fields.retain(|(k, _)| k != "comment"),
        None => {}
    }
    a.set("modified", Json::Str(now.to_string()));
    let annotation = a.clone();
    if !dry_run {
        write_annotations(item_dir, &file)?;
    }
    Ok(Done { line: annotation.line(), annotation })
}

/// Add `a` (any kind, its place set by the caller) under a new id, which the result's
/// annotation carries: the app's annotations, made on the page rather than from a quote.
pub fn insert(item_dir: &Path, a: Annotation) -> Result<Done> {
    insert_record(item_dir, a, false)
}

/// [`insert`], writing nothing with `dry_run` (the command line's `annotate add` on an item).
pub fn insert_record(item_dir: &Path, mut a: Annotation, dry_run: bool) -> Result<Done> {
    let mut file = read(item_dir)?;
    a.set("id", Json::Str(new_id(&file, id_seed())));
    let line = a.line();
    file.insert(a.clone());
    if !dry_run {
        write_annotations(item_dir, &file)?;
    }
    Ok(Done { annotation: a, line })
}

/// The annotation `id` as the file has it now.
pub fn get(item_dir: &Path, id: &str) -> Result<Annotation> {
    read(item_dir)?.get(id).cloned().ok_or_else(|| no_such(id))
}

/// Make the annotation `id` `a` (its place, colour, comment...), setting `modified` to `now`;
/// with `dry_run` nothing is written. What `annotate edit` and `annotate move` on an item do.
pub fn replace(item_dir: &Path, id: &str, a: &Annotation, now: &str, dry_run: bool) -> Result<Done> {
    let mut file = read(item_dir)?;
    let x = file.get_mut(id).ok_or_else(|| no_such(id))?;
    x.fields = a.fields.clone();
    x.set("modified", Json::Str(now.to_string()));
    let annotation = x.clone();
    if !dry_run {
        write_annotations(item_dir, &file)?;
    }
    Ok(Done { line: annotation.line(), annotation })
}

/// Change the annotation `id` with `f`, setting `modified` to `now` (UTC).
pub fn modify(item_dir: &Path, id: &str, now: &str, f: impl FnOnce(&mut Annotation)) -> Result<Done> {
    let mut file = read(item_dir)?;
    let a = file.get_mut(id).ok_or_else(|| no_such(id))?;
    f(a);
    a.set("modified", Json::Str(now.to_string()));
    let annotation = a.clone();
    write_annotations(item_dir, &file)?;
    Ok(Done { line: annotation.line(), annotation })
}

/// Make the annotation `id` exactly `a` (its comments too), or remove it with `None`: an undo
/// putting back what an edit replaced. Nothing is written when it already is.
pub fn put(item_dir: &Path, id: &str, a: Option<&Annotation>) -> Result<()> {
    let mut file = read(item_dir)?;
    if file.get(id) == a {
        return Ok(());
    }
    file.remove(id);
    if let Some(a) = a {
        file.insert(a.clone());
    }
    write_annotations(item_dir, &file)
}
