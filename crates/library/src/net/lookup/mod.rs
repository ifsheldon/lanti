//! The resolver: an identifier to one BibTeX entry, natively, by what Zotero's own translators
//! do (spec 7, second step). A DOI goes to doi.org's content negotiation, an arXiv id to arXiv's
//! API (and to doi.org for its published version), an ISBN to the Library of Congress and then
//! K10plus. What comes back becomes a Zotero item, gets the translate framework's clean-up, and
//! is written by the BibTeX export's rules.
//!
//! Two rules of ours on top (spec 7): no access date, so the same identifier always gives the
//! same bytes; and a preprint is dated by its first version, read from its id, not by its latest.
//!
//! Every request goes through one [`Fetch`]: the real one ([`super::http::HttpFetch`]) or the
//! fake's canned replies ([`super::fake`]). A lookup makes one to three requests; each may take
//! 10 s and the whole lookup 20 s. There's no throttling here: the app's queue sends one lookup
//! at a time, and a burst from elsewhere (a script adding a hundred arXiv ids) would send
//! arXiv one request each as fast as the answers come, faster than the one every 3 s arXiv asks
//! for; arXiv then answers 503 for a while, which reads as a network error.

mod arxiv;
mod crossref;
mod csl;
mod datacite;
mod doi;
mod export;
mod isbn;
mod item;
mod marc;
mod schema;
mod xml;

use super::{NetError, NetErrorKind, Resolved};
use crate::ids::Identifier;
use std::time::{Duration, Instant};

/// One request at most this long.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);
/// One lookup, all its requests, at most this long.
const LOOKUP_TIMEOUT: Duration = Duration::from_secs(20);

/// The status and text of a GET.
pub struct Reply {
    pub status: u16,
    pub body: String,
}

/// GET a URL with an `Accept` header within `timeout`: the one way the resolver reaches the
/// network. `Err` only when no HTTP answer came (unreachable, timed out, too large).
pub trait Fetch: Send + Sync {
    fn get(&self, url: &str, accept: &str, timeout: Duration) -> Result<Reply, NetError>;
}

/// The resolver over a [`Fetch`].
pub struct NativeResolver<F> {
    pub fetch: F,
}

impl<F: Fetch> super::Resolver for NativeResolver<F> {
    fn resolve(&self, id: &Identifier) -> Result<Resolved, NetError> {
        resolve(&self.fetch, id)
    }
}

/// One lookup's state: its deadline, and what went wrong on the wire, so that "nothing found"
/// can be told from "couldn't ask" (Zotero's search swallows a translator's failure and only
/// reports that no item came back).
pub struct Lookup<'a> {
    fetch: &'a dyn Fetch,
    started: Instant,
    /// The first transport failure, 429 or 5xx.
    trouble: Option<String>,
    /// The first request [`Fetch`] refused for what it is, not for the network (a redirect to
    /// plain http, a bad URI, too many redirects, a body over the limit): kept with its kind, so
    /// that it isn't retried as network trouble.
    refused: Option<NetError>,
    /// An answer that couldn't be read.
    rejected: Option<String>,
}

impl Lookup<'_> {
    fn remaining(&self) -> Option<Duration> {
        LOOKUP_TIMEOUT.checked_sub(self.started.elapsed()).filter(|d| !d.is_zero())
    }

    /// GET, a 2xx answer's text; anything else is `None` (and noted when it isn't a plain "no
    /// such thing").
    fn get(&mut self, url: &str, accept: &str) -> Option<String> {
        let r = self.request(url, accept)?;
        match r.status {
            200..=299 => Some(r.body),
            429 | 500.. => {
                self.trouble.get_or_insert_with(|| format!("HTTP {} from {}", r.status, host(url)));
                None
            }
            _ => None,
        }
    }

    /// GET, the text whatever the status (Zotero's `doGet`), a server error still noted.
    fn get_any_status(&mut self, url: &str, accept: &str) -> Option<String> {
        let r = self.request(url, accept)?;
        if r.status == 429 || r.status >= 500 {
            self.trouble.get_or_insert_with(|| format!("HTTP {} from {}", r.status, host(url)));
        }
        Some(r.body)
    }

    fn request(&mut self, url: &str, accept: &str) -> Option<Reply> {
        let Some(left) = self.remaining() else {
            self.trouble.get_or_insert_with(|| format!("the lookup didn't finish within {} s", LOOKUP_TIMEOUT.as_secs()));
            return None;
        };
        match self.fetch.get(url, accept, left.min(REQUEST_TIMEOUT)) {
            Ok(r) => Some(r),
            Err(e) if matches!(e.kind, NetErrorKind::Network) => {
                self.trouble.get_or_insert(e.message);
                None
            }
            Err(e) => {
                self.refused.get_or_insert(e);
                None
            }
        }
    }

    fn note_rejected(&mut self, m: String) {
        self.rejected.get_or_insert(m);
    }
}

fn host(url: &str) -> &str {
    url.split("://").nth(1).and_then(|r| r.split('/').next()).unwrap_or(url)
}

/// Resolve one identifier through `fetch`.
pub fn resolve(fetch: &dyn Fetch, id: &Identifier) -> Result<Resolved, NetError> {
    let mut l = Lookup { fetch, started: Instant::now(), trouble: None, refused: None, rejected: None };
    let found = match id {
        Identifier::Doi(d) => doi::search(&mut l, d, false),
        Identifier::Arxiv(a) => arxiv::search(&mut l, a),
        Identifier::Isbn(i) => isbn::search(&mut l, i),
    };
    let Some(found) = found else {
        if let Some(t) = l.trouble {
            return Err(NetError::new(NetErrorKind::Network, t));
        }
        if let Some(e) = l.refused {
            return Err(e);
        }
        if let Some(r) = l.rejected {
            return Err(NetError::new(NetErrorKind::Rejected, r));
        }
        return Err(NetError::new(NetErrorKind::NotFound, format!("no metadata source knows {} {}", id.kind(), id.value())));
    };
    // Zotero refuses an item without a title.
    if !found.has("title") {
        return Err(NetError::new(NetErrorKind::Rejected, format!("the record for {} {} has no title", id.kind(), id.value())));
    }
    let mut item = found.to_api();
    if let Identifier::Arxiv(a) = id
        && item.item_type == "preprint"
        && let Some(first) = arxiv_first_version(a)
    {
        item.set("date", Some(first));
    }
    Ok(Resolved { bibtex: export::bibtex(&item) })
}

/// The year and month an arXiv id was first submitted, `YYYY-MM`: new-style ids start with
/// YYMM (since 0704), old-style ones end with YYMMNNN (9107 to 0703). Zotero's translator dates
/// a preprint by its latest version, which would make 1706.03762 a 2023 paper; a preprint is
/// cited by when it appeared. One linked to a published DOI keeps the journal's date.
fn arxiv_first_version(id: &str) -> Option<String> {
    let b = id.as_bytes();
    let digits = |s: &[u8]| s.iter().all(u8::is_ascii_digit);
    let (yy, mm) = if b.len() >= 9 && digits(&b[..4]) && b[4] == b'.' {
        (id.get(..2)?, id.get(2..4)?)
    } else {
        let tail = id.rsplit('/').next()?;
        let t = tail.as_bytes();
        if t.len() < 7 || !digits(&t[..7]) || !id.contains('/') {
            return None;
        }
        (tail.get(..2)?, tail.get(2..4)?)
    };
    let month: u32 = mm.parse().ok()?;
    if !(1..=12).contains(&month) {
        return None;
    }
    let yy: u32 = yy.parse().ok()?;
    // arXiv began in 1991: 91–99 are the 1990s, the rest this century.
    let year = if yy >= 91 { 1900 + yy } else { 2000 + yy };
    Some(format!("{year}-{mm}"))
}

/// JavaScript's `encodeURIComponent`.
fn encode_uri_component(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b) {
            out.push(b as char);
        } else {
            const HEX: &[u8; 16] = b"0123456789ABCDEF";
            out.extend(['%', char::from(HEX[usize::from(b >> 4)]), char::from(HEX[usize::from(b & 15)])]);
        }
    }
    out
}

/// `%XX` escapes decoded; `None` when they aren't valid UTF-8 or are malformed.
fn percent_decode(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            // Digits only: `from_str_radix` alone would take a sign (`%+1`).
            let hex = s.get(i + 1..i + 3).filter(|h| h.bytes().all(|b| b.is_ascii_hexdigit()))?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}
