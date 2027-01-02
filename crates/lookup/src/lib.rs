//! What a paper is, and its file, from the network (spec 7, 16): the identifiers people type and
//! entries carry ([`ids`]), and three narrow traits: recognise a PDF ([`Recognizer`], Zotero's
//! service), resolve an identifier to BibTeX ([`Resolver`], Zotero's translators in Rust), download
//! a file ([`Downloader`]). The library is written only against these; which implementation stands
//! behind them is chosen once, by [`Net::from_env`]:
//!
//! - `LANTI_NET_FAKE=DIR`: canned replies from a folder (`fake.rs` says how it is laid out), for
//!   tests. Nothing touches the network.
//! - otherwise, with the `net` feature: the real ones;
//! - otherwise every call fails as `unavailable`.

mod fake;
pub mod ids;
mod lookup;
mod pattern;
mod zotero;

#[cfg(feature = "net")]
mod http;
#[cfg(not(feature = "net"))]
mod unavailable;

use crate::ids::Identifier;
use ref_formats::bibtex::Entry;
use ref_formats::latex::{escape, escape_url};
use std::collections::BTreeMap;
use std::path::Path;

/// Selects the fake and names its folder.
const ENV_FAKE: &str = "LANTI_NET_FAKE";

/// Why a call failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NetErrorKind {
    /// Unreachable, timed out, or the server failed (5xx): worth trying again later.
    Network,
    /// The service answered that it doesn't know this (404, or a search with no record).
    NotFound,
    /// The service refused the request or answered something unreadable.
    Rejected,
    /// The file is over the size limit.
    TooLarge,
    /// No implementation can run here (a build without the `net` feature).
    Unavailable,
    /// The person switched it off (the app's settings): nothing was sent.
    SwitchedOff,
    /// What came can't be written to this computer's disk.
    Disk,
}

impl NetErrorKind {
    /// The plain-word code the CLI reports.
    pub fn code(self) -> &'static str {
        match self {
            NetErrorKind::Network => "network",
            NetErrorKind::NotFound => "not_found",
            NetErrorKind::Rejected => "rejected",
            NetErrorKind::TooLarge => "too_large",
            NetErrorKind::Unavailable => "unavailable",
            NetErrorKind::SwitchedOff => "switched_off",
            NetErrorKind::Disk => "io",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NetError {
    pub kind: NetErrorKind,
    pub message: String,
    /// The system's own number for it, for [`NetErrorKind::Disk`].
    pub os_error: Option<i32>,
}

impl NetError {
    pub fn new(kind: NetErrorKind, message: impl Into<String>) -> Self {
        Self { kind, message: message.into(), os_error: None }
    }

    fn disk(e: std::io::Error) -> Self {
        Self { os_error: e.raw_os_error(), ..Self::new(NetErrorKind::Disk, format!("the download can't be written: {e}")) }
    }
}

impl std::error::Error for NetError {}

impl std::fmt::Display for NetError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

/// What the recogniser is sent about a PDF (spec 7, first step): its file name, the document
/// information dictionary, the page count, and the first pages' words, each with its box in
/// page space (points, origin at the top left, y down).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RecognizerInput {
    pub file_name: String,
    /// The information dictionary's text entries by their PDF names (`Title`, `Author`...).
    pub metadata: BTreeMap<String, String>,
    pub total_pages: usize,
    /// The first [`RECOGNIZER_PAGES`] pages at most.
    pub pages: Vec<PageWords>,
}

/// How many pages the recogniser is sent, as Zotero sends.
pub const RECOGNIZER_PAGES: usize = 5;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PageWords {
    pub width: f32,
    pub height: f32,
    /// Lines in reading order, each its words in order.
    pub lines: Vec<Vec<Word>>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Word {
    pub x_min: f32,
    pub y_min: f32,
    pub x_max: f32,
    pub y_max: f32,
    pub font_size: f32,
    /// A space follows it on its line.
    pub space_after: bool,
    pub baseline: f32,
    pub bold: bool,
    pub italic: bool,
    /// Its font among the page's fonts, in order of first use.
    pub font_index: usize,
    pub text: String,
}

/// What the recogniser found: identifiers, or failing those, basic fields.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Recognized {
    pub arxiv: Option<String>,
    pub doi: Option<String>,
    pub isbn: Option<String>,
    pub title: Option<String>,
    pub authors: Vec<RecognizedAuthor>,
    pub abstract_: Option<String>,
    pub year: Option<String>,
    pub pages: Option<String>,
    pub volume: Option<String>,
    pub issue: Option<String>,
    pub issn: Option<String>,
    /// The journal, or the book a chapter is in.
    pub container: Option<String>,
    pub publisher: Option<String>,
    pub url: Option<String>,
    pub language: Option<String>,
    /// The service's type: `journal-article`, `book-chapter`...; `book` for what a book says of itself.
    pub kind: Option<String>,
}

/// An author as the recogniser reads one; either name may be missing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RecognizedAuthor {
    pub given: String,
    pub family: String,
}

impl RecognizedAuthor {
    /// `Family, Given`, or the family name alone.
    fn bibtex(&self) -> Option<String> {
        let (given, family) = (escape(self.given.trim()), escape(self.family.trim()));
        match (given.is_empty(), family.is_empty()) {
            (true, true) => None,
            (true, false) => Some(family),
            (false, _) => Some(format!("{family}, {given}")),
        }
    }
}

impl Recognized {
    /// The identifiers to resolve, in the order Zotero tries them: arXiv, DOI, ISBN. arXiv's own
    /// DOI (`10.48550/arXiv.…`) is the arXiv id (spec 7.1), as when it is typed.
    pub fn identifiers(&self) -> Vec<Identifier> {
        let mut out = Vec::new();
        if let Some(a) = self.arxiv.as_deref().and_then(crate::ids::parse_arxiv) {
            out.push(Identifier::Arxiv(a));
        }
        if let Some(d) = self.doi.as_deref().and_then(crate::ids::parse_doi) {
            match crate::ids::arxiv_of_doi(&d) {
                Some(a) => {
                    let base = crate::ids::arxiv_unversioned(&a);
                    if !out.iter().any(|i| matches!(i, Identifier::Arxiv(b) if crate::ids::arxiv_unversioned(b).eq_ignore_ascii_case(base))) {
                        out.insert(0, Identifier::Arxiv(a.clone()));
                    }
                }
                None => out.push(Identifier::Doi(d)),
            }
        }
        if let Some(i) = self.isbn.as_deref().and_then(crate::ids::parse_isbn) {
            out.push(Identifier::Isbn(i));
        }
        out
    }

    /// An entry from the fields alone (no identifier resolved), as Zotero makes one: a journal
    /// article, or a book chapter when the service says so; a book of what one says of itself.
    pub fn to_entry(&self) -> Entry {
        let chapter = self.kind.as_deref() == Some("book-chapter");
        let of = match self.kind.as_deref() {
            Some("book-chapter") => "incollection",
            Some("book") => "book",
            _ => "article",
        };
        let mut e = Entry::new(of, "new");
        let mut set = |name: &str, v: &Option<String>| {
            if let Some(v) = v.as_deref().map(str::trim).filter(|v| !v.is_empty()) {
                e.set(name, v);
            }
        };
        let text = |v: &Option<String>| v.as_deref().map(escape);
        let authors: Vec<String> = self.authors.iter().filter_map(RecognizedAuthor::bibtex).collect();
        if !authors.is_empty() {
            set("author", &Some(authors.join(" and ")));
        }
        set("title", &text(&self.title));
        set(if chapter { "booktitle" } else { "journal" }, &text(&self.container));
        set("volume", &text(&self.volume));
        set("number", &text(&self.issue));
        set("pages", &text(&self.pages));
        set("year", &text(&self.year));
        set("publisher", &text(&self.publisher));
        set("issn", &text(&self.issn));
        set("url", &self.url.as_deref().map(escape_url));
        set("language", &text(&self.language));
        set("abstract", &text(&self.abstract_));
        e
    }
}

/// What the resolver gave for an identifier.
#[derive(Clone, Debug, PartialEq)]
pub struct Resolved {
    /// One BibTeX entry, as the resolver wrote it (its key is not used).
    pub bibtex: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DownloadOptions {
    /// Stop and fail past this many bytes.
    pub max_bytes: u64,
    pub from: Address,
}

/// Whose word a download's address is: what of it is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Address {
    /// Ours, arXiv's: `https` only.
    Ours,
    /// The person gave it: plain `http` too, and a server on their own network (a university's).
    /// An address on the open network can't lead there, though.
    Given,
    /// Read from a file of the project, which other people write: `https` only, and nothing on
    /// this computer or its network.
    Listed,
}

impl Address {
    /// Refuse `http://`, and redirects to it.
    fn https_only(self) -> bool {
        self != Address::Given
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Downloaded {
    pub bytes: u64,
    /// Of what was written, hashed as it was written (no second read of the file).
    pub hash: blake3::Hash,
    /// The file name the server suggested (`Content-Disposition`), when it did.
    pub file_name: Option<String>,
}

/// Recognise a PDF from its first pages' words. `Ok(None)`: the service found nothing.
pub trait Recognizer: Send + Sync {
    fn recognize(&self, input: &RecognizerInput) -> Result<Option<Recognized>, NetError>;
}

/// Resolve an identifier to one BibTeX entry.
pub trait Resolver: Send + Sync {
    fn resolve(&self, id: &Identifier) -> Result<Resolved, NetError>;
}

/// Download `url` into the file `to` (created or truncated). On failure `to` may hold part of
/// the body: the caller writes to a temporary file and removes it.
pub trait Downloader: Send + Sync {
    fn download(&self, url: &str, opts: &DownloadOptions, to: &Path) -> Result<Downloaded, NetError>;
}

/// The three, chosen together.
pub struct Net {
    pub recognizer: Box<dyn Recognizer>,
    pub resolver: Box<dyn Resolver>,
    pub downloader: Box<dyn Downloader>,
}

impl Net {
    /// The fake when `LANTI_NET_FAKE` names a folder, else the real network (feature `net`),
    /// else none.
    pub fn from_env() -> Net {
        if let Some(dir) = std::env::var_os(ENV_FAKE).filter(|v| !v.is_empty()) {
            let f = fake::Fake::new(dir.into());
            return Net { recognizer: Box::new(f.clone()), resolver: Box::new(f.clone()), downloader: Box::new(f) };
        }
        Self::real()
    }

    #[cfg(feature = "net")]
    fn real() -> Net {
        Net { recognizer: Box::new(zotero::ZoteroRecognizer), resolver: Box::new(http::HttpFetch), downloader: Box::new(http::HttpDownloader) }
    }

    #[cfg(not(feature = "net"))]
    fn real() -> Net {
        use unavailable::Unavailable;
        Net { recognizer: Box::new(Unavailable), resolver: Box::new(Unavailable), downloader: Box::new(Unavailable) }
    }
}
