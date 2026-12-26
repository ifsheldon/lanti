//! What a web page gave (spec 7.5): the record a page's translator made in the
//! browser, a plain page's title and address, and a PDF the browser fetched. The browser's own
//! copy of these comes through `lanti-connector`; here they become entries and attachments.
//!
//! All of it is a web page's word: only the fields Zotero's schema knows are taken, a path is
//! never followed, and an address that carries the person's session isn't written down.

use super::land::{BATCH, NewItem, PdfFile, Ready, clean};
use super::version::{Slot, Source, pinned};
use super::{AddError, AddOptions, Added, Ingest, dup, looks_like_pdf};
use crate::bibtex::Entry;
use crate::{Error, Result, ids};
use lanti_ref_formats::item::{Creator, Item};
use lanti_ref_formats::names::clean_author;
use lanti_ref_formats::schema::item_type;
use lanti_ref_formats::text::percent_decode;
use serde_json::Value;
use std::path::{Path, PathBuf};

/// A record's text: a string, or a number (some translators set `volume` as one).
fn text(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

fn creator(c: &Value) -> Option<Creator> {
    let get = |k: &str| c.get(k).and_then(text);
    let kind = get("creatorType").unwrap_or_else(|| "author".to_string());
    if let Some(name) = get("name") {
        return Some(Creator::institution(Some(name), &kind));
    }
    let (first, last) = (get("firstName"), get("lastName"));
    if c.get("fieldMode").and_then(Value::as_u64) == Some(1) {
        return Some(Creator::institution(last, &kind));
    }
    // A bare string, as a few old translators leave one.
    if let Some(s) = c.as_str() {
        return Some(clean_author(s, "author", s.contains(',')));
    }
    (first.is_some() || last.is_some()).then(|| Creator::person(first, last, &kind))
}

/// What a page gave: the entry, its key empty, and which arXiv version the page showed, when its
/// address said one.
#[derive(Clone, Debug)]
pub struct Record {
    pub entry: Entry,
    pub version: Option<u32>,
}

/// The version the arXiv translator writes under `extra` (`version: 7`), taken out of it: the
/// PDF's address in `lock.toml` says it, and `ref.bib` is then the one a lookup gives.
fn take_version(item: &mut Item) -> Option<u32> {
    let extra = item.get("extra").filter(|e| e.starts_with("arXiv:"))?.to_string();
    let (rest, v) = extra.rsplit_once("\nversion: ")?;
    let v = v.trim().parse().ok().filter(|v| *v > 0)?;
    item.set("extra", Some(rest.to_string()));
    Some(v)
}

/// The record a translator made (`Zotero.Item`'s JSON, as `saveItems` carries it) as the entry
/// `ref.bib` gets. The publisher's keywords are the entry's `keywords`. Its key is empty: the
/// library makes it, whatever key the page suggests.
pub fn entry(record: &Value, today: &str) -> Result<Record> {
    let bad = |why: &str| Error::new("invalid_argument", format!("the page's record {why}"));
    let o = record.as_object().ok_or_else(|| bad("isn't an object"))?;
    let kind = o.get("itemType").and_then(Value::as_str).ok_or_else(|| bad("has no item type"))?;
    if matches!(kind, "attachment" | "note" | "annotation") || item_type(kind).is_none() {
        return Err(bad(&format!("is a {kind:?}, not a work")));
    }
    let mut item = Item::new(kind);
    for (k, v) in o {
        match (k.as_str(), v) {
            // The library makes its own key; when it was looked at goes in below, where it says something.
            ("itemType" | "id" | "key" | "citationKey" | "accessDate" | "creators" | "tags" | "notes" | "attachments" | "seeAlso" | "url", _) => {}
            (_, v) => {
                if let Some(s) = text(v) {
                    item.set(k, Some(s));
                }
            }
        }
    }
    if let Some(u) = o.get("url").and_then(Value::as_str).and_then(public_url) {
        item.set("url", Some(u));
    }
    let list = |k: &str| o.get(k).and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
    item.creators = list("creators").iter().filter_map(creator).collect();
    // The extension's schema (2021) has no creator for a video, and the director first; it gives
    // whoever made one so. Zotero 11's has, and the director beside it, whom BibTeX has no field for.
    if kind == "videoRecording" && item.creators.iter().all(|c| c.kind != "creator") {
        for c in item.creators.iter_mut().filter(|c| c.kind == "director") {
            c.kind = "creator".to_string();
        }
    }
    for t in list("tags") {
        let t = t.get("tag").and_then(text).or_else(|| text(t)).map(|t| t.trim().to_string()).filter(|t| !t.is_empty());
        if let Some(t) = t.filter(|t| !item.tags.contains(t)) {
            item.tags.push(t);
        }
    }
    item.notes = list("notes").iter().filter_map(|n| n.get("note").and_then(text).or_else(|| text(n))).collect();
    let version = take_version(&mut item);
    item.search_done();
    if item.get("title").is_none() && item.creators.is_empty() {
        return Err(bad("has neither a title nor an author"));
    }
    let mut e = super::entry_of(&item.to_saved());
    e.key = String::new();
    // An online source is cited with the day it was looked at. A paper isn't: the same paper
    // gives the same `ref.bib`, as one looked up by its identifier does (spec 7).
    if matches!(e.kind.as_str(), "misc" | "online" | "software" | "dataset") && e.get("url").is_some() && ids::of_entry(&e).is_empty() {
        e.set("urldate", today);
    }
    clean(&mut e);
    Ok(Record { entry: e, version })
}

/// A page no translator knows: its title, its address and the day.
pub fn page(title: &str, url: &str, today: &str) -> Result<Record> {
    let url = public_url(url).ok_or_else(|| Error::new("invalid_argument", "the page has no address that can be kept (http or https)"))?;
    let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut item = Item::new("webpage");
    item.set("title", Some(if title.is_empty() { url.clone() } else { title }));
    item.set("url", Some(url));
    let mut e = super::entry_of(&item);
    e.key = String::new();
    e.set("urldate", today);
    clean(&mut e);
    Ok(Record { entry: e, version: None })
}

/// Query parameters that make an address the person's own: a signature, a token, a session.
/// Compared lower-case, `-` as `_`; `x_amz_…` and `x_goog_…` by their start.
const SESSION: &[&str] = &[
    "access_token", "auth", "auth_token", "authkey", "awsaccesskeyid", "expires", "expiry", "hmac", "jsessionid", "jwt", "key", "key_pair_id", "md5", "phpsessid", "policy", "securitytoken", "session", "sessionid", "session_id", "sid", "sig", "signature", "ticket", "token", "tokenaccess", "tokendomain", "ukey", "wt",
];

/// `url` as it can be written in a project someone else may read: http(s), without a user name,
/// a password or a fragment. `None` for any other kind of address, and for one signed for this
/// person or this hour (ScienceDirect's `?md5=…&pid=…`, a cloud store's `X-Amz-Signature`): it
/// would open nothing later, and it is a credential while it works.
pub fn public_url(url: &str) -> Option<String> {
    let url = url.trim();
    let (scheme, rest) = url.split_once("://")?;
    let scheme = scheme.to_ascii_lowercase();
    if !matches!(scheme.as_str(), "http" | "https") || url.contains(|c: char| c.is_whitespace() || c.is_control()) {
        return None;
    }
    let rest = rest.split('#').next().unwrap_or_default();
    let end = rest.find(['/', '?']).unwrap_or(rest.len());
    let (host, path) = rest.split_at_checked(end)?;
    let host = host.rsplit('@').next().unwrap_or_default();
    if host.is_empty() || path.to_ascii_lowercase().contains(";jsessionid=") {
        return None;
    }
    if let Some((_, query)) = path.split_once('?') {
        for pair in query.split('&') {
            let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
            let name = name.to_ascii_lowercase().replace('-', "_");
            if value.is_empty() {
                continue;
            }
            if SESSION.contains(&name.as_str()) || name.starts_with("x_amz_") || name.starts_with("x_goog_") {
                return None;
            }
        }
    }
    Some(format!("{scheme}://{host}{path}"))
}

/// A PDF the browser fetched, whole on disk outside the project. Copied in, never moved.
#[derive(Clone, Debug)]
pub struct Received {
    pub path: PathBuf,
    /// Of its bytes, taken as they came.
    pub hash: String,
    /// Where it came from, as it can be written down ([`public_url`]).
    pub url: Option<String>,
    /// What it is called, for the recogniser and a key's last resort.
    pub file_name: String,
}

/// What the file at an address is called: the last part of its path, its percent escapes read, so
/// that a key made of it is of words.
pub fn file_name(url: &str) -> String {
    let path = url.split(['?', '#']).next().unwrap_or_default().trim_end_matches('/');
    let last = path.rsplit('/').next().unwrap_or_default();
    percent_decode(last).unwrap_or_else(|| last.to_string())
}

impl Received {
    fn file(&self, ing: &Ingest<'_>) -> Result<PdfFile> {
        if !looks_like_pdf(&self.path)? {
            return Err(Error::new("not_a_pdf", format!("{} isn't a PDF: the site answered with something else (a page to sign in?)", self.file_name)));
        }
        let url = self.url.clone().map(|u| pinned(ing.services.pdf, u, &self.path, None));
        Ok(PdfFile::at(self.path.clone(), self.hash.clone(), url))
    }
}

impl Ingest<'_> {
    /// Add what a page gave, as BibTeX is added, but under keys of the library's own: what became
    /// of each, in order.
    pub fn add_records(&mut self, records: &[Record], opts: &AddOptions) -> Vec<std::result::Result<Added, AddError>> {
        let mut out = Vec::with_capacity(records.len());
        for some in records.chunks(BATCH) {
            let ready = some.iter().map(|r| {
                let mut ids = dup::entry_ids(&r.entry);
                if let Some((_, v)) = &mut ids.arxiv {
                    *v = v.or(r.version);
                }
                (Ok(Ready::New(NewItem { ids, ..NewItem::of(r.entry.clone()) })), opts)
            });
            out.extend(self.land(ready.collect()));
        }
        out
    }

    /// Add a PDF the browser showed on its own, as `lib add` adds a file: its stamp or the
    /// recogniser says what it is. That takes its time: `still` is asked after it whether the PDF
    /// is to go there yet.
    pub fn add_received(&mut self, r: &Received, opts: &AddOptions, still: impl FnOnce() -> Result<()>) -> std::result::Result<Added, AddError> {
        self.target(&opts.collection)?;
        let pdf = r.file(self)?;
        let ready = self.ready_pdf(pdf, None, r.file_name.clone(), opts)?;
        still()?;
        self.land_one(Ok(ready), opts)
    }

    /// Put a PDF the browser fetched into the item `key`, whose entry stays as it is.
    pub fn give(&mut self, key: &str, r: &Received, slot: Slot, opts: &AddOptions) -> std::result::Result<Added, AddError> {
        let pos = self.position(key)?;
        let from = Source::File(r.file(self)?);
        self.place(pos, slot, from, opts)
    }
}

/// Whether the item in `dir` has its main attachment on disk.
pub fn has_pdf(item: &crate::Item) -> bool {
    item.main_attachment().is_some_and(|n| on_disk(&item.dir, n))
}

fn on_disk(dir: &Path, name: &str) -> bool {
    dir.join(name).is_file()
}
