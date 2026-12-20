//! A library attachment's OCR result, kept beside it as `<attachment>.ocr.json` (spec 4.2): the
//! pages `ocr` recognised, one `reader.ocr/1` record a line, as `ocr --json` prints them (its
//! `file` the attachment's name, so the item folder can move). `ocr @KEY` writes it, as the
//! attachment itself is never changed; every command that reads an item attachment's text
//! (`text`, `search`, `words`, `export`...) takes its words for the pages it has, joined to each
//! page's own text where the page has none (`Document::set_ocr`), so a scanned paper reads
//! without recognising it again.
//!
//! The words are kept to the hundredth of a point and the confidence to a thousandth, as the
//! record has them.

use crate::library_ref;
use crate::out::Fail;
use reader_core::{Document, OcrLine, OcrPage, OcrRegion, OcrWord, Point, Quad, Rect};
use reader_library::item::OCR_SUFFIX;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The OCR file of the library attachment `name` (a path), when it is one.
pub fn sidecar(name: &str) -> Option<(PathBuf, String)> {
    if name == "-" {
        return None;
    }
    let (dir, file) = library_ref::attachment_of(Path::new(name))?;
    Some((dir.join(format!("{file}{OCR_SUFFIX}")), file))
}

fn read_lines(path: &Path) -> BTreeMap<u64, Value> {
    let Ok(text) = std::fs::read_to_string(path) else { return BTreeMap::new() };
    text.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()).filter_map(|v| Some((v["page"].as_u64()?, v))).collect()
}

/// Keep `records` (`reader.ocr/1`, one a page recognised) in the OCR file of the library
/// attachment `name`, replacing what it had for those pages; pages where nothing was recognised
/// aren't kept. The file written, or `None` when `name` isn't an attachment.
pub fn save(name: &str, records: Vec<Value>, dry_run: bool) -> Result<Option<PathBuf>, Fail> {
    let Some((path, file)) = sidecar(name) else { return Ok(None) };
    let mut pages = read_lines(&path);
    for mut r in records {
        let Some(page) = r["page"].as_u64() else { continue };
        if r["regions"].as_array().is_none_or(Vec::is_empty) {
            continue;
        }
        r["file"] = Value::String(file.clone());
        pages.insert(page, r);
    }
    if !dry_run && !pages.is_empty() {
        // A new file beside the attachment (never the attachment: the guard in `confine::write`
        // passes it as an item file), and for an agent's server inside its roots.
        crate::confine::write(&path.to_string_lossy())?;
        let mut out = String::new();
        for v in pages.values() {
            out.push_str(&v.to_string());
            out.push('\n');
        }
        reader_library::fsio::write_atomic(&path, out.as_bytes()).map_err(|e| Fail::io(e.message))?;
    }
    Ok(Some(path))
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
    let lines = v["lines"].as_array()?.iter().map(|l| OcrLine { words: l["words"].as_array().map(|ws| ws.iter().filter_map(word).collect()).unwrap_or_default(), rtl: l["rtl"].as_bool().unwrap_or(false), hyphenated: l["hyphenated"].as_bool().unwrap_or(false), block: l["block"].as_u64().and_then(|b| u32::try_from(b).ok()).unwrap_or(0) }).collect();
    let regions = v["regions"].as_array().map(|rs| rs.iter().map(|r| OcrRegion { rect: Rect { x0: f(&r["rect"][0]), y0: f(&r["rect"][1]), x1: f(&r["rect"][2]), y1: f(&r["rect"][3]) }, whole_page: r["whole_page"].as_bool().unwrap_or(false) }).collect()).unwrap_or_default();
    Some(OcrPage { lines, engine: v["engine"].as_str().unwrap_or("").to_string(), regions, ms: 0.0 })
}

/// The OCR file's words joined to `doc`'s pages, when `name` is a library attachment that has
/// one. Records that don't read, or name a page the document doesn't have, are passed over.
pub fn apply(doc: &Document, name: &str) {
    let Some((path, _)) = sidecar(name) else { return };
    for (page, v) in read_lines(&path) {
        let Some(p) = usize::try_from(page).ok().and_then(|p| p.checked_sub(1)).filter(|p| *p < doc.page_count()) else { continue };
        if let Some(o) = page_of(&v) {
            // The page was checked against the document above: the only failure is a page it
            // doesn't have.
            if let Err(e) = doc.set_ocr(p, o) {
                crate::out::note(format!("warning: {name}: the OCR text of page {page} wasn't used: {}", e.message));
            }
        }
    }
}
