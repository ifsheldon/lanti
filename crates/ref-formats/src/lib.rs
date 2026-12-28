#![doc = include_str!("../README.md")]
//!
//! # How it is laid out
//!
//! [`read`] tells the format ([`FORMATS`]) and gives the [`Item`]s: Zotero's item, with its type,
//! creators, fields by Zotero's names, tags, notes and links to files. BibTeX is read into entries
//! ([`bibtex`]), which keep every field as written, and into items when asked ([`Records::items`]).
//! The item, its schema and the BibTeX export are ports of Zotero's translate framework; the BibTeX
//! parser and canonical writer and the RDF/XML reader are Lanti's own.
//!
//! The modules left out of these pages are for Lanti's own crates, and may change in any version.
//! "spec 4.4" in a comment is a section of Lanti's specs, `docs/specs` in its repository.

#[doc(hidden)]
pub mod arxiv;
pub mod audit;
mod bibliontology;
pub mod bibtex;
pub mod bibtex_edit;
#[doc(hidden)]
pub mod bibtex_item;
pub mod bibtex_text;
mod bookmarks;
mod citavi;
pub mod cite;
mod context_object;
#[doc(hidden)]
pub mod crossref;
#[doc(hidden)]
pub mod csl;
#[doc(hidden)]
pub mod datacite;
#[doc(hidden)]
pub mod date;
mod dspace;
mod endnote_xml;
pub mod export;
mod fieldmap;
#[doc(hidden)]
pub mod html;
pub mod ids;
mod iso2709;
pub mod item;
pub mod latex;
mod mab2;
#[doc(hidden)]
pub mod marc;
#[doc(hidden)]
pub mod marcxml;
mod medline;
mod mets;
mod mods;
pub mod names;
mod openalex;
mod ovid;
mod pattern;
mod primo;
mod pubmed;
mod rdf;
mod rdf_xml;
mod refer;
mod refworks;
mod ris;
#[doc(hidden)]
pub mod schema;
mod tagged;
#[doc(hidden)]
pub mod text;
mod wos;
mod xml;

use bibtex::Comment;
pub use item::{Attachment, Creator, Item};
use serde_json::Value;
use std::borrow::Cow;
use std::cell::OnceCell;

/// What a format's detector and reader are given: the file's bytes, its text when it is text
/// (see [`decode`]), and the extension it came with, lowercase and without the dot.
#[derive(Debug)]
pub(crate) struct Source<'a> {
    pub bytes: &'a [u8],
    pub text: Option<&'a str>,
    pub extension: Option<&'a str>,
    json: OnceCell<Option<Value>>,
}

impl<'a> Source<'a> {
    pub fn new(bytes: &'a [u8], text: Option<&'a str>, extension: Option<&'a str>) -> Self {
        Source { bytes, text, extension, json: OnceCell::new() }
    }

    /// The text as JSON, when it is an array or an object: parsed once for all who ask, the
    /// detectors of the JSON formats and then a reader.
    pub fn json(&self) -> Option<&Value> {
        self.json.get_or_init(|| self.text.filter(|t| t.trim_start().starts_with(['[', '{'])).and_then(|t| serde_json::from_str(t).ok())).as_ref()
    }
}

/// How a format's records are read.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Reader {
    /// From the text ([`decode`]d: no byte-order mark, `\n` line ends): every record, or why
    /// that record can't be read (its place in the list says which it is).
    Text(fn(&str) -> Vec<Result<Item, String>>),
    /// From the text as an XML document ([`xml::parse_file`]); one that doesn't parse is one error.
    /// `record` names the elements that are a record each, for the comments between them
    /// ([`xml::comments`]).
    Xml { record: &'static [&'static str], read: fn(&roxmltree::Document) -> Vec<Result<Item, String>> },
    /// From the text as JSON ([`Source::json`]).
    Json(fn(&Value) -> Vec<Result<Item, String>>),
    /// From the bytes, for a binary format.
    Bytes(fn(&[u8]) -> Vec<Result<Item, String>>),
    /// BibTeX: the text is given back ([`Records::Bibtex`]) for [`bibtex::parse_file`], which
    /// keeps every field as written instead of going through an item.
    Bibtex,
}

/// A file's records, each an item or why it can't be read, and its comments.
type ReadItems = (Vec<Result<Item, String>>, Vec<Comment>);

impl Reader {
    /// The records of `src` and the comments among them, each by its place among all the records.
    /// `None` when it isn't text, or JSON, and has to be, and for BibTeX, whose are entries.
    fn items(self, src: &Source) -> Option<ReadItems> {
        let mut comments = Vec::new();
        let items = match self {
            Reader::Text(read) => {
                let text = src.text?;
                // RDF, which is read as triples: where its records are in the file isn't known.
                if text.trim_start().starts_with('<') && text.contains("<!--") {
                    comments = xml::parse_file(text).map_or_default(|doc| xml::comments(&doc, &[], 0));
                }
                read(text)
            }
            Reader::Xml { record, read } => match xml::parse_file(src.text?) {
                Ok(doc) => {
                    let items = read(&doc);
                    comments = xml::comments(&doc, record, items.len());
                    items
                }
                Err(e) => vec![Err(e)],
            },
            Reader::Json(read) => read(src.json()?),
            Reader::Bytes(read) => read(src.bytes),
            Reader::Bibtex => return None,
        };
        Some((items, comments))
    }
}

/// One format this crate reads.
#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub struct Format {
    /// A stable id: `bibtex`, `ris`, `refer`, `csl-json`.
    pub id: &'static str,
    /// Its name as people know it, for messages: "RIS", "CSL JSON".
    pub name: &'static str,
    /// Extensions its files usually have (lowercase, no dot): a tie-break, never a claim. One that
    /// is written gets the first.
    pub extensions: &'static [&'static str],
    /// How sure the content is this format: 0 is "not this format", 1 to 100 a claim (see
    /// [`FORMATS`] for the scale). It must be cheap: it reads only as far as it needs.
    pub(crate) detect: fn(&Source) -> u8,
    pub(crate) reader: Reader,
}

impl Format {
    /// Read a file that is known to be in this format, whatever it looks like. [`read`] tells the
    /// format itself.
    pub fn read(&'static self, bytes: &[u8]) -> Result<Parsed, ReadError> {
        let text = decode(bytes);
        self.parse(&Source::new(bytes, text.as_deref(), None)).ok_or_else(|| {
            let expected = vec![self.name];
            if text.is_none() { ReadError::NotUtf8 { looks_like: None, expected } } else { ReadError::NotRecognised { expected } }
        })
    }

    /// `None` when `src` isn't text, or JSON, and has to be.
    fn parse(&'static self, src: &Source) -> Option<Parsed> {
        if matches!(self.reader, Reader::Bibtex) {
            return Some(Parsed { format: self, records: Records::Bibtex(src.text?.to_string()), comments: Vec::new() });
        }
        let (items, mut comments) = self.reader.items(src)?;
        let records: Vec<_> = items.into_iter().map(|r| r.and_then(not_empty).map_err(|message| RecordError { message, line: None })).collect();
        // How many of those before each record read: the place it has among them.
        let mut read = 0;
        let mut place = Vec::with_capacity(records.len());
        for r in &records {
            place.push(read);
            read += usize::from(r.is_ok());
        }
        for c in &mut comments {
            c.entry = place.get(c.entry).copied().unwrap_or(read);
        }
        Some(Parsed { format: self, records: Records::Items(records), comments })
    }
}

/// A record with no field and no creator (a RIS record that is only its type) can't be cited:
/// it is an error of its own.
fn not_empty(i: Item) -> Result<Item, String> {
    if i.fields().next().is_none() && i.creators.is_empty() { Err("the record has nothing in it but its type".to_string()) } else { Ok(i) }
}

/// Every format, in the order ties are settled.
///
/// Choosing: every format's `detect` sees the content and says how sure it is, and the highest
/// claim wins. On equal claims a format whose `extensions` hold the file's extension wins, then
/// the one earlier here. The extension alone never makes a claim: a detector returns 0 for
/// content that isn't its format, whatever the file is called. The scale:
///
/// - 90 to 100: a signature only this format has (RIS's `TY  - ` as the first tag; JSON whose
///   items all have a CSL type; BibTeX's `@type{` opening the text).
/// - 50 to 89: the shape fits, but other formats share it (Refer's `%A ` lines; JSON where only
///   some items have a CSL type; a BibTeX entry further down).
/// - 1 to 49: a weak hint, for formats that can't say more.
///
/// A new format is one file (`mod` it above) with a `pub const FORMAT: Format`, and one line here.
/// One that can be written too has a `WRITER` beside it, and is an [`export::Target`].
pub const FORMATS: &[Format] = &[
    bibtex_item::FORMAT,
    ris::FORMAT,
    refer::FORMAT,
    csl::FORMAT,
    medline::FORMAT,
    refworks::FORMAT,
    wos::FORMAT,
    ovid::FORMAT,
    mab2::FORMAT,
    marc::FORMAT,
    marcxml::FORMAT,
    crossref::FORMAT,
    endnote_xml::FORMAT,
    pubmed::FORMAT,
    mods::FORMAT,
    mets::FORMAT,
    citavi::FORMAT,
    primo::FORMAT,
    dspace::FORMAT,
    context_object::FORMAT,
    rdf::FORMAT,
    bibliontology::FORMAT,
    datacite::FORMAT,
    openalex::FORMAT,
    bookmarks::FORMAT,
];

/// A file's text: a UTF-8 byte-order mark dropped, UTF-16 with a byte-order mark decoded, and
/// `\r\n` and lone `\r` line ends made `\n` (Zotero reads lines split on all three). `None`
/// when it isn't UTF-8: legacy encodings (GB18030, Shift JIS, Latin-1) aren't guessed, since a
/// wrong guess gives readable-looking garbage; the person converts the file instead.
pub fn decode(bytes: &[u8]) -> Option<Cow<'_, str>> {
    let (text, _) = decode_as_is(bytes)?;
    if !text.contains('\r') {
        return Some(text);
    }
    Some(Cow::Owned(text.replace("\r\n", "\n").replace('\r', "\n")))
}

/// How a file's text is written as bytes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Coding {
    /// Without a byte-order mark.
    #[default]
    Utf8,
    /// UTF-8 with a byte-order mark.
    Utf8Mark,
    /// Little-endian, with a byte-order mark.
    Utf16Le,
    /// Big-endian, with a byte-order mark.
    Utf16Be,
}

impl Coding {
    /// `text` as the file it came from has it.
    pub fn encode(self, text: &str) -> Vec<u8> {
        match self {
            Coding::Utf8 => text.as_bytes().to_vec(),
            Coding::Utf8Mark => [b"\xef\xbb\xbf", text.as_bytes()].concat(),
            Coding::Utf16Le => [0xff, 0xfe].into_iter().chain(text.encode_utf16().flat_map(u16::to_le_bytes)).collect(),
            Coding::Utf16Be => [0xfe, 0xff].into_iter().chain(text.encode_utf16().flat_map(u16::to_be_bytes)).collect(),
        }
    }
}

/// [`decode`], the line ends as they are: for a file whose text is written back.
pub fn decode_as_is(bytes: &[u8]) -> Option<(Cow<'_, str>, Coding)> {
    Some(if let Some(b) = bytes.strip_prefix(b"\xef\xbb\xbf") {
        (Cow::Borrowed(std::str::from_utf8(b).ok()?), Coding::Utf8Mark)
    } else if let Some(b) = bytes.strip_prefix(b"\xff\xfe") {
        (Cow::Owned(String::from_utf16le(b).ok()?), Coding::Utf16Le)
    } else if let Some(b) = bytes.strip_prefix(b"\xfe\xff") {
        (Cow::Owned(String::from_utf16be(b).ok()?), Coding::Utf16Be)
    } else {
        (Cow::Borrowed(std::str::from_utf8(bytes).ok()?), Coding::Utf8)
    })
}

/// The format `src` is in, by [`FORMATS`]' rule; `None` when none claims it.
pub(crate) fn detect_source(src: &Source) -> Option<&'static Format> {
    let mut best: Option<(u8, bool, &'static Format)> = None;
    for f in FORMATS {
        let claim = (f.detect)(src);
        if claim == 0 {
            continue;
        }
        let hinted = src.extension.is_some_and(|e| f.extensions.contains(&e));
        // Strictly better only: on a full tie the earlier format stays.
        if best.is_none_or(|(c, h, _)| (claim, hinted) > (c, h)) {
            best = Some((claim, hinted, f));
        }
    }
    best.map(|(_, _, f)| f)
}

/// The format of a file's bytes; `extension` (with or without the dot, any case) breaks ties.
pub fn detect(bytes: &[u8], extension: Option<&str>) -> Option<&'static Format> {
    let ext = extension.map(normal_extension);
    let text = decode(bytes);
    detect_source(&Source::new(bytes, text.as_deref(), ext.as_deref()))
}

fn normal_extension(e: &str) -> String {
    e.trim_start_matches('.').to_ascii_lowercase()
}

/// Why one record of a file can't be read.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct RecordError {
    /// What is wrong, in English.
    pub message: String,
    /// The line it starts on, 1-based, where that is known (in BibTeX).
    pub line: Option<usize>,
}

impl std::fmt::Display for RecordError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.line {
            Some(line) => write!(f, "line {line}: {}", self.message),
            None => f.write_str(&self.message),
        }
    }
}

impl std::error::Error for RecordError {}

/// What a file holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Records {
    /// Each record as an item, or why that one can't be read (the others are still there), in
    /// the file's order.
    Items(Vec<Result<Item, RecordError>>),
    /// BibTeX's text, for [`bibtex::parse_loose`] or [`bibtex::parse_file`], which keep every field
    /// as written.
    Bibtex(String),
}

impl Records {
    /// Every record as an item, or why it can't be read, in the file's order. BibTeX's entries are
    /// made whole first ([`bibtex::Loose::resolved`]).
    pub fn items(self) -> Vec<Result<Item, RecordError>> {
        let text = match self {
            Records::Items(items) => return items,
            Records::Bibtex(text) => text,
        };
        let file = bibtex::parse_loose(&text);
        let read = file.entries.iter().zip(file.resolved()).map(|(p, e)| (p.span.0, Ok(from_bibtex(&e))));
        let broken = file.broken.iter().map(|b| (b.span.0, Err(RecordError { message: b.message.clone(), line: Some(b.line) })));
        let mut all: Vec<_> = read.chain(broken).collect();
        all.sort_by_key(|(at, _)| *at);
        all.into_iter().map(|(_, r)| r).collect()
    }
}

/// A file read: its format, its records and its comments.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct Parsed {
    /// Which format it is in.
    pub format: &'static Format,
    /// What it holds.
    pub records: Records,
    /// An XML file's comments, for [`export::write`]. BibTeX's aren't here: they are found with its
    /// entries ([`bibtex::Loose::comments`]).
    pub comments: Vec<Comment>,
}

/// Why a file can't be read at all.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ReadError {
    /// It isn't UTF-8 (nor UTF-16 with a byte-order mark), and no binary format claims it.
    NotUtf8 {
        /// The format its text would be, read as best it can be.
        looks_like: Option<&'static str>,
        /// The formats its extension usually means.
        expected: Vec<&'static str>,
    },
    /// No format claims it.
    NotRecognised {
        /// The formats its extension usually means.
        expected: Vec<&'static str>,
    },
}

impl std::fmt::Display for ReadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ReadError::NotUtf8 { looks_like: Some(name), .. } => write!(f, "it looks like {name} but isn't UTF-8 text (GB18030 or another older encoding?): save it as UTF-8"),
            ReadError::NotUtf8 { looks_like: None, .. } => write!(f, "it isn't UTF-8 text"),
            ReadError::NotRecognised { expected } if !expected.is_empty() => write!(f, "it isn't {}", expected.join(" or ")),
            ReadError::NotRecognised { .. } => write!(f, "it isn't a reference format this reads ({})", FORMATS.iter().map(|f| f.name).collect::<Vec<_>>().join(", ")),
        }
    }
}

impl std::error::Error for ReadError {}

/// Read a reference file: which format it is (by content; `extension` breaks ties) and every
/// record in it.
pub fn read(bytes: &[u8], extension: Option<&str>) -> Result<Parsed, ReadError> {
    let ext = extension.map(normal_extension);
    let text = decode(bytes);
    let src = Source::new(bytes, text.as_deref(), ext.as_deref());
    let expected = || ext.as_deref().map_or_default(|e| FORMATS.iter().filter(|f| f.extensions.contains(&e)).map(|f| f.name).collect());
    let Some(format) = detect_source(&src) else {
        if text.is_none() {
            let lossy = String::from_utf8_lossy(bytes);
            let guess = detect_source(&Source::new(bytes, Some(&lossy), ext.as_deref()));
            return Err(ReadError::NotUtf8 { looks_like: guess.map(|f| f.name), expected: expected() });
        }
        return Err(ReadError::NotRecognised { expected: expected() });
    };
    // A text format's detector claimed bytes that aren't text: it can't, by its own rule.
    format.parse(&src).ok_or_else(|| ReadError::NotUtf8 { looks_like: Some(format.name), expected: expected() })
}

/// The entry as an item, as Zotero's BibTeX import reads it. The macros its file defines and what its
/// `crossref` gives it are written into it before ([`bibtex::Loose::resolved`]).
pub fn from_bibtex(entry: &bibtex::Entry) -> Item {
    bibtex_item::read(entry)
}

/// The item as one BibTeX entry, the way Zotero's BibTeX export writes it after an import:
/// the import's clean-up first (trimmed fields, the title cleaned), then only the fields its
/// type has, then the export (notes as one `annote` field; links to files left out). The key is
/// the item's `citationKey` when it has one, else the export's `author_title_year`.
pub fn to_bibtex(item: &Item) -> bibtex::Entry {
    let mut item = item.clone();
    item.base_done();
    bibtex_item::write(&item.to_saved())
}

/// An item as the string a web page carries it in (COinS: the `title` of a `<span class="Z3988">`),
/// for a browser's extension to find there.
pub fn to_context_object(item: &Item) -> String {
    context_object::write(&item.to_write())
}
