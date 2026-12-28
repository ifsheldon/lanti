//! Zotero's recogniser: `POST https://services.zotero.org/recognizer/recognize`, a JSON body
//! describing the PDF, a JSON reply naming what it is. The service is Zotero's own and has no
//! documentation for third parties; the shapes here are what Zotero's client sends and reads
//! (its `recognizeDocument.js` and the document worker's `getRecognizerData`), written from
//! that description, not from its code.
//!
//! Request:
//! ```json
//! {"fileName":"attention.pdf","metadata":{"Title":"…","Author":"…"},"totalPages":15,
//!  "pages":[[612,792,[[[[0,0,0,0,[[[word,word,…]],[[word,…]],…]]]]]],…]}
//! ```
//! Each page is `[width, height, [[[[0, 0, 0, 0, lines]]]]]` (four levels of one-element
//! nesting, the blocks of a layout the client never fills in), each line `[[words]]`, and each
//! word `[xMin, yMin, xMax, yMax, fontSize, spaceAfter, baseline, rotation, underlined, bold,
//! italic, colorIndex, fontIndex, text]`: page space from the top left, numbers rounded to four
//! decimals, flags as 0 or 1, and rotation, underline and colour always 0 (Zotero's client sends
//! them so too). Zotero builds a list of each page's fonts for `fontIndex` but doesn't send it.
//!
//! Reply: an object with any of `arxiv`, `doi`, `isbn`, and failing those `title`, `authors`
//! (`[{firstName, lastName}]`), `abstract`, `year`, `pages`, `volume`, `issue`, `ISSN`,
//! `container`, `publisher`, `url`, `language`, `type`. Empty or `null`: nothing found.

use super::{NetError, NetErrorKind, Recognized, RecognizedAuthor, RecognizerInput};
use serde_json::{Map, Value, json};

#[cfg(feature = "net")]
const URL: &str = "https://services.zotero.org/recognizer/recognize";

/// A number as Zotero's client writes it: rounded to 1/10000, whole numbers without a fraction.
#[expect(clippy::cast_possible_truncation, reason = "only a whole number under 1e15 is cast, which an i64 holds exactly")]
fn num(x: f32) -> Value {
    let r = (f64::from(x) * 10_000.0).round() / 10_000.0;
    if r.fract() == 0.0 && r.abs() < 1e15 { json!(r as i64) } else { json!(r) }
}

fn flag(b: bool) -> Value {
    json!(u8::from(b))
}

/// The request body.
pub fn request_json(input: &RecognizerInput) -> Value {
    let pages: Vec<Value> = input
        .pages
        .iter()
        .map(|p| {
            let lines: Vec<Value> = p
                .lines
                .iter()
                .map(|line| {
                    let words: Vec<Value> = line
                        .iter()
                        .map(|w| json!([num(w.x_min), num(w.y_min), num(w.x_max), num(w.y_max), num(w.font_size), flag(w.space_after), num(w.baseline), 0, 0, flag(w.bold), flag(w.italic), 0, w.font_index, w.text]))
                        .collect();
                    json!([words])
                })
                .collect();
            json!([num(p.width), num(p.height), [[[[0, 0, 0, 0, lines]]]]])
        })
        .collect();
    let metadata: Map<String, Value> = input.metadata.iter().map(|(k, v)| (k.clone(), json!(v))).collect();
    json!({ "metadata": metadata, "totalPages": input.total_pages, "pages": pages, "fileName": input.file_name })
}

fn text(v: &Value, k: &str) -> Option<String> {
    match v.get(k)? {
        Value::String(s) if !s.trim().is_empty() => Some(s.trim().to_string()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

/// Read a reply body. `Ok(None)` when it names nothing.
pub fn parse_reply(body: &str) -> Result<Option<Recognized>, NetError> {
    let v: Value = serde_json::from_str(body.trim()).map_err(|e| NetError::new(NetErrorKind::Rejected, format!("the recogniser's reply isn't JSON: {e}")))?;
    if v.is_null() {
        return Ok(None);
    }
    if !v.is_object() {
        return Err(NetError::new(NetErrorKind::Rejected, "the recogniser's reply isn't a JSON object"));
    }
    let authors = v
        .get("authors")
        .and_then(Value::as_array)
        .map_or_default(|a| a.iter().map(|p| RecognizedAuthor { given: text(p, "firstName").unwrap_or_default(), family: text(p, "lastName").unwrap_or_default() }).filter(|a| *a != RecognizedAuthor::default()).collect());
    let r = Recognized {
        arxiv: text(&v, "arxiv"),
        doi: text(&v, "doi"),
        isbn: text(&v, "isbn"),
        title: text(&v, "title"),
        authors,
        abstract_: text(&v, "abstract"),
        year: text(&v, "year"),
        pages: text(&v, "pages"),
        volume: text(&v, "volume"),
        issue: text(&v, "issue"),
        issn: text(&v, "ISSN").or_else(|| text(&v, "issn")),
        container: text(&v, "container"),
        publisher: text(&v, "publisher"),
        url: text(&v, "url"),
        language: text(&v, "language"),
        kind: text(&v, "type"),
    };
    let found = r.arxiv.is_some() || r.doi.is_some() || r.isbn.is_some() || r.title.is_some();
    Ok(found.then_some(r))
}

/// The real recogniser.
#[cfg(feature = "net")]
pub struct ZoteroRecognizer;

/// When the last request ended. The process's own, not one recogniser's: the app makes one for
/// each thing it does, and the browser's papers go through another.
#[cfg(feature = "net")]
static LAST: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);

/// The least time between two requests to the recogniser. The service is someone else's and
/// undocumented for us, so many PDFs at once go one at a time and no faster than this (spec 7.1);
/// a hundred PDFs take five minutes of waiting at most.
#[cfg(feature = "net")]
const GAP: std::time::Duration = std::time::Duration::from_secs(3);

/// The most of a reply read: a reply is a few kilobytes.
#[cfg(feature = "net")]
const MAX_REPLY: u64 = 1 << 20;

#[cfg(feature = "net")]
impl super::Recognizer for ZoteroRecognizer {
    #[expect(clippy::significant_drop_tightening, reason = "the lock on the last request's time is what spaces requests: it is held across the request on purpose")]
    fn recognize(&self, input: &RecognizerInput) -> Result<Option<Recognized>, NetError> {
        let body = serde_json::to_vec(&request_json(input)).map_err(|e| NetError::new(NetErrorKind::Rejected, e.to_string()))?;
        {
            // Held across the request: calls from several threads still go one at a time.
            let mut last = LAST.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            if let Some(t) = *last {
                let since = t.elapsed();
                if since < GAP {
                    std::thread::sleep(GAP.saturating_sub(since));
                }
            }
            let result = super::http::post_json(URL, &body, MAX_REPLY);
            *last = Some(std::time::Instant::now());
            let super::lookup::Reply { status, body: reply } = result?;
            if status != 200 {
                let kind = if status >= 500 { NetErrorKind::Network } else { NetErrorKind::Rejected };
                let snippet: String = reply.chars().take(300).collect();
                return Err(NetError::new(kind, format!("the recogniser answered HTTP {status}: {snippet}")));
            }
            parse_reply(&reply)
        }
    }
}
