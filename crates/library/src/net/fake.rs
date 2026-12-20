//! Canned replies from a folder, for tests (spec 16): selected by `READER_NET_FAKE=DIR`; then
//! nothing touches the network or starts a process. The folder:
//!
//! ```text
//! DIR/
//!   offline                       present: every call fails as a network error
//!   recognize/<fileName>.json     the recogniser's reply (its own JSON) for a PDF of that name;
//!                                 missing: it found nothing
//!   resolve/doi/<doi>.bib         the BibTeX for a DOI, lowercase, its `/` as folders
//!                                 (resolve/doi/10.1038/nature14539.bib)
//!   resolve/arxiv/<id>.bib        for an arXiv id: the exact id (with its version) first, then
//!                                 without the version (resolve/arxiv/1706.03762.bib)
//!   resolve/isbn/<digits>.bib     for an ISBN as given (hyphens and spaces dropped)
//!                                 missing: the resolver itself runs on the `http/` replies
//!   http/<host>/<path>[%3F<query>]  the body of a GET https://<host>/<path>?<query>, as the
//!                                 resolver sends it: the path's `/` are folders, its `%`-escapes
//!                                 kept (http/doi.org/10.1038%2Fnature14539), the `?` written
//!                                 `%3F` (http/export.arxiv.org/api/query%3Fid_list=1706.03762
//!                                 &max_results=1 on one line); missing: HTTP 404
//!   download/<host>/<path>        the bytes served at https://<host>/<path> (the query
//!                                 dropped); missing: HTTP 404
//!   download/<host>/<path>.filename   optional: the file name the server suggests
//!   log.jsonl                     written by the fake: one line per call, what was asked
//! ```
//! A log line is `{"call":"recognize","request":<the request body as the real one sends it>}`,
//! `{"call":"resolve","kind":"doi","id":"…"}`, `{"call":"http","url":"…"}` (a
//! request of the resolver's) or `{"call":"download","url":"…"}`.
//!
//! The `http/` level answers the resolver's own requests, so the code that reads Crossref's,
//! DataCite's, arXiv's and the catalogues' replies runs as with the network. A reply's file is
//! named by its URL alone: each service is always asked with the same `Accept` header (doi.org
//! with Zotero's list of three forms, whichever one the agency then sends), so the header adds
//! nothing to the key, and the canned body's own form decides how it is read, as with the real
//! answer.

use super::{DownloadOptions, Downloaded, NetError, NetErrorKind, Recognized, RecognizerInput, Resolved};
use crate::ids::{Identifier, arxiv_split};
use std::io::Write;
use std::path::{Path, PathBuf};

pub struct Fake {
    root: PathBuf,
}

/// A file name or path from a request, made safe to join to the folder: no `..`, no root.
fn safe(rel: &str) -> Option<PathBuf> {
    let mut p = PathBuf::new();
    for part in rel.split('/') {
        if part.is_empty() || part == "." || part == ".." || part.contains('\\') || part.contains(':') {
            return None;
        }
        p.push(part);
    }
    (!p.as_os_str().is_empty()).then_some(p)
}

impl Fake {
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    fn log(&self, line: serde_json::Value) {
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(self.root.join("log.jsonl")) {
            // The fake's record of what it was asked, for a test to read: a line that can't be
            // written fails that test's check, which says more than an error here would.
            writeln!(f, "{line}").unwrap_or_default();
        }
    }

    fn offline(&self) -> Result<(), NetError> {
        if self.root.join("offline").exists() { Err(NetError::new(NetErrorKind::Network, "offline (the fake's `offline` file)")) } else { Ok(()) }
    }

    fn read(&self, rel: &Path) -> Option<Vec<u8>> {
        std::fs::read(self.root.join(rel)).ok()
    }
}

impl super::Recognizer for Fake {
    fn recognize(&self, input: &RecognizerInput) -> Result<Option<Recognized>, NetError> {
        self.log(serde_json::json!({ "call": "recognize", "request": super::zotero::request_json(input) }));
        self.offline()?;
        let Some(rel) = safe(&format!("{}.json", input.file_name)).filter(|_| !input.file_name.contains('/')) else { return Ok(None) };
        match self.read(&Path::new("recognize").join(rel)) {
            Some(b) => super::zotero::parse_reply(&String::from_utf8_lossy(&b)),
            None => Ok(None),
        }
    }
}

impl super::Resolver for Fake {
    fn resolve(&self, id: &Identifier) -> Result<Resolved, NetError> {
        self.log(serde_json::json!({ "call": "resolve", "kind": id.kind(), "id": id.value() }));
        self.offline()?;
        let mut tries = vec![match id {
            Identifier::Doi(d) => crate::ids::doi_key(d),
            other => other.value().to_string(),
        }];
        if let Identifier::Arxiv(a) = id
            && let (base, Some(_)) = arxiv_split(a)
        {
            tries.push(base.to_string());
        }
        for t in tries {
            if let Some(rel) = safe(&format!("{t}.bib"))
                && let Some(b) = self.read(&Path::new("resolve").join(id.kind()).join(rel))
            {
                return Ok(Resolved { bibtex: String::from_utf8_lossy(&b).into_owned() });
            }
        }
        super::lookup::resolve(self, id)
    }
}

/// The resolver's requests answered from `http/`.
impl super::lookup::Fetch for Fake {
    fn get(&self, url: &str, _accept: &str, _timeout: std::time::Duration) -> Result<super::lookup::Reply, NetError> {
        self.log(serde_json::json!({ "call": "http", "url": url }));
        let not_found = || Ok(super::lookup::Reply { status: 404, body: String::new() });
        let Some(rest) = url.strip_prefix("https://") else { return not_found() };
        let rest = rest.split('#').next().unwrap_or_default().replacen('?', "%3F", 1);
        let Some(rel) = safe(&rest) else { return not_found() };
        let path = self.root.join("http").join(rel);
        match std::fs::read(&path).ok().filter(|_| path.is_file()) {
            Some(b) => Ok(super::lookup::Reply { status: 200, body: String::from_utf8_lossy(&b).into_owned() }),
            None => not_found(),
        }
    }
}

impl super::Downloader for Fake {
    fn download(&self, url: &str, opts: &DownloadOptions, to: &Path) -> Result<Downloaded, NetError> {
        self.log(serde_json::json!({ "call": "download", "url": url }));
        self.offline()?;
        let rest = match (url.strip_prefix("https://"), url.strip_prefix("http://")) {
            (Some(r), _) => r,
            (None, Some(_)) if opts.https_only => return Err(NetError::new(NetErrorKind::Rejected, format!("{url}: only https is allowed"))),
            (None, Some(r)) => r,
            _ => return Err(NetError::new(NetErrorKind::Rejected, format!("{url}: not an http(s) URL"))),
        };
        let rest = rest.split(['?', '#']).next().unwrap_or_default().trim_end_matches('/');
        let Some(rel) = safe(rest) else { return Err(NetError::new(NetErrorKind::NotFound, format!("HTTP 404: nothing at {url}"))) };
        let path = self.root.join("download").join(&rel);
        let Some(bytes) = std::fs::read(&path).ok().filter(|_| path.is_file()) else {
            return Err(NetError::new(NetErrorKind::NotFound, format!("HTTP 404: nothing at {url}")));
        };
        if bytes.len() as u64 > opts.max_bytes {
            return Err(NetError::new(NetErrorKind::TooLarge, format!("{url} is over {} MiB", opts.max_bytes >> 20)));
        }
        std::fs::write(to, &bytes).map_err(|e| NetError::new(NetErrorKind::Network, format!("{}: {e}", to.display())))?;
        let mut name_file = path.into_os_string();
        name_file.push(".filename");
        let file_name = std::fs::read_to_string(PathBuf::from(name_file)).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
        Ok(Downloaded { bytes: bytes.len() as u64, hash: crate::lock::hash_bytes(&bytes), file_name })
    }
}
