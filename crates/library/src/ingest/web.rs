//! What a web page gave (`docs/plans/connector.md`): the record a page's translator made in the
//! browser, a plain page's title and address, and a PDF the browser fetched. The browser's own
//! copy of these comes through `lanti-connector`; here they become entries and attachments.
//!
//! All of it is a web page's word: only the fields Zotero's schema knows are taken, a path is
//! never followed, and an address that carries the person's session isn't written down.

use super::{AddError, AddOptions, Added, Action, Ingest, NewItem, PDF, PdfFile, looks_like_pdf};
use crate::bibtex::Entry;
use crate::{Error, Result, ids, key, lock};
use lanti_ref_formats::item::{Creator, Item, clean_author, item_type};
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
    let mut e = super::entry_of(&item.to_saved()).map_err(|why| bad(&format!("can't be kept: {why}")))?;
    e.key = String::new();
    // An online source is cited with the day it was looked at. A paper isn't: the same paper
    // gives the same `ref.bib`, as one looked up by its identifier does (spec 7).
    if e.kind.eq_ignore_ascii_case("misc") && e.get("url").is_some() && ids::of_entry(&e).is_empty() {
        e.set("urldate", today);
    }
    Ok(Record { entry: e, version })
}

/// A page no translator knows: its title, its address and the day.
pub fn page(title: &str, url: &str, today: &str) -> Result<Record> {
    let url = public_url(url).ok_or_else(|| Error::new("invalid_argument", "the page has no address that can be kept (http or https)"))?;
    let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut item = Item::new("webpage");
    item.set("title", Some(if title.is_empty() { url.clone() } else { title }));
    item.set("url", Some(url));
    let mut e = super::entry_of(&item).map_err(|why| Error::new("invalid_argument", why))?;
    e.key = String::new();
    e.set("urldate", today);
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
    /// Where it came from, as it can be written down ([`public_url`]).
    pub url: Option<String>,
    /// What it is called, for the recogniser and a key's last resort.
    pub file_name: String,
}

/// Where a received PDF goes in an item that is there already.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// The main attachment of an item that has none; refused when it has one.
    Main,
    /// In place of the main attachment, or as it when there is none.
    Replace,
    /// Beside it, as that arXiv version (`<key>-v<N>.pdf`).
    Version(u32),
}

fn file_of(r: &Received) -> Result<PdfFile> {
    if !looks_like_pdf(&r.path) {
        return Err(Error::new("not_a_pdf", format!("{} isn't a PDF: the site answered with something else (a page to sign in?)", r.file_name)));
    }
    let hash = lock::hash_file(&r.path).map_err(|e| Error::io(&r.path, e))?;
    Ok(PdfFile { path: r.path.clone(), temporary: false, hash, url: r.url.clone(), ext: PDF.to_string() })
}

impl Ingest<'_> {
    /// Add what a page gave, as BibTeX is added, but under a key of the library's own.
    pub fn add_record(&mut self, r: &Record, opts: &AddOptions) -> std::result::Result<Added, AddError> {
        let parent = self.parent(&opts.collection)?;
        let mut ids = ids::of_entry(&r.entry);
        if let Some((_, v)) = &mut ids.arxiv {
            *v = v.or(r.version);
        }
        self.duplicate_by_ids(&ids, opts)?;
        let new = NewItem { entry: r.entry.clone(), pdf: None, download: None, file_name: None, keep_key: false, incomplete: None, fetched: None, resolved: None, recognized: None, possible: Vec::new() };
        self.create(new, &parent, opts)
    }

    /// Add a PDF the browser showed on its own, as `lib add` adds a file: its stamp or the
    /// recogniser says what it is.
    pub fn add_received(&mut self, r: &Received, opts: &AddOptions) -> std::result::Result<Added, AddError> {
        let parent = self.parent(&opts.collection)?;
        let pdf = file_of(r)?;
        self.duplicate_by_hash(&pdf.hash, opts)?;
        self.add_pdf(pdf, r.file_name.clone(), &parent, opts)
    }

    /// Put a PDF the browser fetched into the item `key`, whose entry stays as it is.
    pub fn give(&mut self, key: &str, r: &Received, place: Place, opts: &AddOptions) -> std::result::Result<Added, AddError> {
        let pos = self.lib.items.iter().position(|i| key::same(&i.key, key)).ok_or_else(|| Error::new("no_such_item", format!("no item {key} in the project")))?;
        let item = &self.lib.items[pos];
        let own = format!("{}.pdf", item.key);
        let name = match place {
            Place::Main => own,
            // The one the app opens for this item, whatever it is called.
            Place::Replace => item.main_attachment().map_or(own, str::to_string),
            Place::Version(v) => format!("{}-v{v}.pdf", item.key),
        };
        let had = item.dir.join(&name).is_file();
        let attachment = self.place(pos, name, Some(file_of(r)?), None, place == Place::Replace, opts)?;
        Ok(self.added_to(pos, if place == Place::Replace && had { Action::Replaced } else { Action::Attached }, attachment))
    }
}

/// Whether the item in `dir` has its main attachment on disk.
pub fn has_pdf(item: &crate::Item) -> bool {
    item.main_attachment().is_some_and(|n| on_disk(&item.dir, n))
}

fn on_disk(dir: &Path, name: &str) -> bool {
    dir.join(name).is_file()
}
