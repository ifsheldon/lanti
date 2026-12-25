//! A library attachment's OCR result, kept beside it as `<attachment>.ocr.json` (spec 4.2): the
//! pages recognised, one `reader.ocr/1` record a line, as `ocr --json` prints them (its `file` the
//! attachment's name, so the item folder can move). `ocr @KEY` writes it, and so does the app for
//! the scanned pages it recognises, as the attachment itself is never changed; both take its words
//! for the pages it has, so a scanned paper reads without recognising it again.
//!
//! The words are kept to the hundredth of a point and the confidence to a thousandth.

use lanti_library::item::OCR_SUFFIX;
use lanti_library::{Error, Result, fsio, guard};
use reader_core::{Document, OcrLine, OcrPage, OcrRegion, OcrWord, Point, Quad, Rect};
use schemars::JsonSchema;
use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[derive(Serialize, JsonSchema)]
struct Word {
    text: String,
    quad: [[f32; 2]; 4],
    confidence: f32,
}

#[derive(Serialize, JsonSchema)]
struct Line {
    text: String,
    bbox: [f32; 4],
    block: u32,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    rtl: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    hyphenated: bool,
    words: Vec<Word>,
}

#[derive(Serialize, JsonSchema)]
struct Region {
    rect: [f32; 4],
    whole_page: bool,
}

/// What was recognised on one page (`reader.ocr/1`).
#[derive(Serialize, JsonSchema)]
pub struct PageOcr {
    schema: String,
    file: String,
    page: usize,
    width: f32,
    height: f32,
    engine: String,
    ms: f32,
    regions: Vec<Region>,
    word_count: usize,
    text: String,
    lines: Vec<Line>,
}

/// To 1/100 point, so what is written doesn't churn on float noise (+ 0.0 turns -0.0 into 0.0).
fn r2(v: f32) -> f32 {
    (v * 100.0).round() / 100.0 + 0.0
}

fn rect(r: &Rect) -> [f32; 4] {
    [r.x0, r.y0, r.x1, r.y1].map(r2)
}

impl PageOcr {
    /// The record of `page` (from 0) of `doc`, recognised as `o`; `file` is the document's name.
    pub fn of(doc: &Document, page: usize, o: &OcrPage, file: &str) -> reader_core::Result<PageOcr> {
        let size = doc.page_size(page)?;
        let word = |w: &OcrWord| Word { text: w.text.clone(), quad: w.quad.points.map(|p| [r2(p.x), r2(p.y)]), confidence: (w.confidence * 1000.0).round() / 1000.0 };
        Ok(PageOcr {
            schema: "reader.ocr/1".into(),
            file: file.to_string(),
            page: page + 1,
            width: r2(size.w),
            height: r2(size.h),
            engine: o.engine.clone(),
            ms: r2(o.ms),
            regions: o.regions.iter().map(|g| Region { rect: rect(&g.rect), whole_page: g.whole_page }).collect(),
            word_count: o.word_count(),
            text: plain(o),
            lines: o.lines.iter().map(|l| Line { text: l.text(), bbox: rect(&l.bbox()), block: l.block, rtl: l.rtl, hyphenated: l.hyphenated, words: l.words.iter().map(word).collect() }).collect(),
        })
    }
}

/// A page's recognised text, a line each, a word broken at a line's end joined.
pub fn plain(o: &OcrPage) -> String {
    let mut s = String::new();
    let mut hyphenated = None;
    for l in &o.lines {
        match hyphenated {
            Some(true) if s.ends_with('-') => drop(s.pop()),
            Some(false) => s.push('\n'),
            _ => {}
        }
        s.push_str(&l.text());
        hyphenated = Some(l.hyphenated);
    }
    s
}

/// The OCR file of the attachment `name` of the item in `dir`.
pub fn beside(dir: &Path, name: &str) -> PathBuf {
    dir.join(format!("{name}{OCR_SUFFIX}"))
}

/// The page a line of an OCR file is of (from 1), and its record.
fn record(line: &str) -> Option<(u64, Value)> {
    let v: Value = serde_json::from_str(line).ok()?;
    Some((v["page"].as_u64()?, v))
}

/// Keep `records` in the OCR file of the attachment `name` of the item in `dir`, replacing what it
/// had for those pages; pages where nothing was to be recognised aren't kept.
pub fn save(dir: &Path, name: &str, records: Vec<PageOcr>) -> Result<()> {
    let path = beside(dir, name);
    // Another program may be adding other pages to the file.
    let _held = guard::item(dir)?;
    let old = fsio::read_opt(&path)?.unwrap_or_default();
    // The lines that aren't a record (cut short, a merge's marks) stay, for whoever can put them right.
    let (mut pages, mut unread) = (BTreeMap::new(), Vec::new());
    for l in old.lines().filter(|l| !l.trim().is_empty()) {
        match record(l) {
            Some((page, _)) => drop(pages.insert(page, l.to_string())),
            None => unread.push(l.to_string()),
        }
    }
    for r in records.into_iter().filter(|r| !r.regions.is_empty()) {
        let page = r.page as u64;
        // As text at once: by way of a `Value`, 72.1 becomes 72.0999984741211.
        pages.insert(page, serde_json::to_string(&PageOcr { file: name.to_string(), ..r }).map_err(|e| Error::new("io", e.to_string()).at(&path))?);
    }
    if pages.is_empty() {
        return Ok(());
    }
    let out: String = pages.into_values().chain(unread).flat_map(|l| [l, "\n".into()]).collect();
    fsio::write_atomic(&path, out.as_bytes())
}

/// The attachment a document being recognised is, as it was when it was opened. Recognising a scan
/// takes minutes: another file in its place meanwhile has other words, and its item can be moved.
#[derive(Clone)]
pub struct Keep {
    /// Its item's folder, and its name there.
    dir: PathBuf,
    file: String,
    was: Option<(u64, SystemTime)>,
}

impl Keep {
    /// The attachment `file` of the item in `dir`, which `doc` is, when what is recognised may be
    /// kept beside it: an encrypted one's text would be there for whoever hasn't got its password.
    pub fn of(dir: &Path, file: &str, doc: &Document) -> Option<Keep> {
        let was = (!doc.is_encrypted()).then(|| size_and_time(&dir.join(file)))?;
        Some(Keep { dir: dir.to_path_buf(), file: file.to_string(), was })
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn file(&self) -> &str {
        &self.file
    }

    /// It is the attachment `file` of the item in `dir` now: that item's key or collection changed.
    pub fn moved(&mut self, dir: &Path, file: &str) {
        (self.dir, self.file) = (dir.to_path_buf(), file.to_string());
    }

    /// Keep `records` beside it ([`save`]), unless it was replaced or moved meanwhile (`changed`).
    pub fn save(&self, records: Vec<PageOcr>) -> Result<()> {
        let at = self.dir.join(&self.file);
        if self.was.is_none() || size_and_time(&at) != self.was {
            return Err(Error::new("changed", "it was replaced or moved meanwhile: what was recognised isn't kept beside it").at(at));
        }
        save(&self.dir, &self.file, records)
    }
}

fn size_and_time(path: &Path) -> Option<(u64, SystemTime)> {
    let m = std::fs::metadata(path).ok()?;
    Some((m.len(), m.modified().ok()?))
}

/// What [`apply`] took from an OCR file, and what it couldn't.
#[derive(Default)]
pub struct Applied {
    /// The pages (from 0) and how many words each got.
    pub pages: Vec<(usize, usize)>,
    /// Lines that can't be read.
    pub unread: usize,
}

/// The words of the OCR file of the attachment `name` joined to `doc`'s pages. Records that name a
/// page the document doesn't have are passed over.
pub fn apply(doc: &Document, dir: &Path, name: &str) -> Result<Applied> {
    let text = fsio::read_opt(&beside(dir, name))?.unwrap_or_default();
    let (mut pages, mut done) = (BTreeMap::new(), Applied::default());
    for l in text.lines().filter(|l| !l.trim().is_empty()) {
        match record(l).and_then(|(page, v)| Some((page, page_of(&v)?))) {
            Some((page, o)) => drop(pages.insert(page, o)),
            None => done.unread += 1,
        }
    }
    for (page, o) in pages {
        let Some(p) = usize::try_from(page).ok().and_then(|p| p.checked_sub(1)).filter(|p| *p < doc.page_count()) else { continue };
        let words = o.word_count();
        if doc.set_ocr(p, o).is_ok() {
            done.pages.push((p, words));
        }
    }
    Ok(done)
}

#[expect(clippy::cast_possible_truncation, reason = "the OCR layer keeps f32 coordinates: the nearest one is what's wanted")]
fn f(v: &Value) -> f32 {
    v.as_f64().unwrap_or(0.0) as f32
}

fn page_of(v: &Value) -> Option<OcrPage> {
    let word = |w: &Value| -> Option<OcrWord> {
        let q = w["quad"].as_array()?;
        let pts: Vec<Point> = q.iter().map(|p| Point::new(f(&p[0]), f(&p[1]))).collect();
        let points: [Point; 4] = pts.try_into().ok()?;
        Some(OcrWord { text: w["text"].as_str()?.to_string(), quad: Quad { points }, confidence: f(&w["confidence"]) })
    };
    let lines = v["lines"].as_array()?.iter().map(|l| OcrLine { words: l["words"].as_array().map_or_default(|ws| ws.iter().filter_map(word).collect()), rtl: l["rtl"].as_bool().unwrap_or(false), hyphenated: l["hyphenated"].as_bool().unwrap_or(false), block: l["block"].as_u64().and_then(|b| u32::try_from(b).ok()).unwrap_or(0) }).collect();
    let regions = v["regions"].as_array().map_or_default(|rs| rs.iter().map(|r| OcrRegion { rect: Rect { x0: f(&r["rect"][0]), y0: f(&r["rect"][1]), x1: f(&r["rect"][2]), y1: f(&r["rect"][3]) }, whole_page: r["whole_page"].as_bool().unwrap_or(false) }).collect());
    Some(OcrPage { lines, engine: v["engine"].as_str().unwrap_or("").to_string(), regions, ms: 0.0 })
}
