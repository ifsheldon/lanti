//! Reference files read into Zotero-shaped items, and items written as BibTeX, RIS, CSL JSON and
//! EndNote XML ([`export`]).
//!
//! The formats are the ones Zotero imports ([`FORMATS`] lists them): BibTeX, RIS, the tagged
//! exports of EndNote, PubMed, RefWorks, Web of Science and OVID, CSL JSON, the XML ones (EndNote,
//! PubMed, MODS, METS, Crossref, Citavi, Primo, DSpace, OpenURL), library catalogue records
//! (MARC, MARCXML, MAB2), RDF, DataCite and OpenAlex JSON, and a browser's bookmarks file.
//! Each is recognised by its content, the file's extension only breaking
//! ties, and read into [`Item`]s: Zotero's item (type, creators, fields by Zotero's names, tags,
//! notes, links to files), which [`to_bibtex`] writes as one BibTeX entry the way Zotero's
//! BibTeX export does. A record that can't be read is an error of its own; the others are kept.
//!
//! The readers are ports of Zotero's import translators, and the item, its schema and the
//! BibTeX writer of Zotero's translate framework and BibTeX export (each file names what it was
//! ported from and carries its copyright line); the BibTeX parser and canonical writer
//! ([`bibtex`]) and the RDF/XML reader are Lanti's own. No network, no files of its own, no UI.
//!
//! ```
//! let ris = b"TY  - JOUR\nAU  - Vaswani, Ashish\nTI  - Attention is all you need\nPY  - 2017\nER  - \n";
//! let read = lanti_ref_formats::read(ris, Some("ris")).unwrap();
//! let lanti_ref_formats::Records::Items(items) = read.records else { unreachable!() };
//! let bib = lanti_ref_formats::to_bibtex(items[0].as_ref().unwrap());
//! assert_eq!((bib.kind.as_str(), bib.title().as_deref()), ("article", Some("Attention is all you need")));
//! ```

pub mod audit;
mod bibliontology;
pub mod bibtex;
pub mod bibtex_edit;
pub mod bibtex_item;
mod bookmarks;
mod citavi;
mod context_object;
pub mod crossref;
pub mod csl;
pub mod datacite;
pub mod date;
mod dspace;
mod endnote_xml;
pub mod export;
mod fieldmap;
pub mod html;
pub mod ids;
mod iso2709;
pub mod item;
pub mod latex;
mod mab2;
pub mod marc;
pub mod marcxml;
mod medline;
mod mets;
mod mods;
pub mod names;
mod openalex;
mod ovid;
#[doc(hidden)]
pub mod pattern;
mod primo;
mod pubmed;
mod rdf;
mod rdf_xml;
mod refer;
mod refworks;
mod ris;
pub mod schema;
mod tagged;
pub mod text;
mod wos;
pub mod xml;

pub use item::{Attachment, Creator, Item};
use serde_json::Value;
use std::borrow::Cow;
use std::cell::OnceCell;

/// What a format's detector and reader are given: the file's bytes, its text when it is text
/// (see [`decode`]), and the extension it came with, lowercase and without the dot.
#[derive(Debug)]
pub struct Source<'a> {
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
pub enum Reader {
    /// From the text ([`decode`]d: no byte-order mark, `\n` line ends): every record, or why
    /// that record can't be read (its place in the list says which it is).
    Text(fn(&str) -> Vec<Result<Item, String>>),
    /// From the text as an XML document ([`xml::parse_file`]); one that doesn't parse is one error.
    /// `record` names the elements that are a record each, for what stands between them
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

impl Reader {
    /// The records of `src`; `None` when it isn't text and has to be, and for BibTeX, whose are
    /// entries.
    fn items(self, src: &Source) -> Option<Vec<Result<Item, String>>> {
        Some(match self {
            Reader::Text(read) => read(src.text?),
            Reader::Xml { read, .. } => xml::parse_file(src.text?).map_or_else(|e| vec![Err(e)], |doc| read(&doc)),
            Reader::Json(read) => read(src.json()?),
            Reader::Bytes(read) => read(src.bytes),
            Reader::Bibtex => return None,
        })
    }
}

/// One format this crate reads.
#[derive(Clone, Copy, Debug)]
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
    pub detect: fn(&Source) -> u8,
    pub reader: Reader,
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
    #[default]
    Utf8,
    /// With a byte-order mark, as the others are.
    Utf8Mark,
    Utf16Le,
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
pub fn detect_source(src: &Source) -> Option<&'static Format> {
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

/// What a file holds.
#[derive(Debug)]
pub enum Records {
    /// Each record as an item, or why that one can't be read (the others are still there), in
    /// the file's order.
    Items(Vec<Result<Item, String>>),
    /// BibTeX's text, for [`bibtex::parse_file`].
    Bibtex(String),
}

/// A file read: its format and its records.
#[derive(Debug)]
pub struct Parsed {
    pub format: &'static Format,
    pub records: Records,
}

/// Why a file can't be read at all.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReadError {
    /// It isn't UTF-8 (nor UTF-16 with a byte-order mark), and no binary format claims it.
    /// `looks_like` is the format its text would be, read as best it can be; `expected` names
    /// the formats its extension usually means.
    NotUtf8 { looks_like: Option<&'static str>, expected: Vec<&'static str> },
    /// No format claims it. `expected` names the formats its extension usually means.
    NotRecognised { expected: Vec<&'static str> },
}

impl std::fmt::Display for ReadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ReadError::NotUtf8 { looks_like: Some(name), .. } => write!(f, "it looks like {name} but isn't UTF-8 text (GB18030 or another older encoding?): save it as UTF-8 and add it again"),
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
    let records = match format.reader {
        Reader::Bibtex => text.map(|t| Records::Bibtex(t.into_owned())),
        reader => reader.items(&src).map(|r| Records::Items(checked(r))),
    };
    // A text format's detector claimed bytes that aren't text: it can't, by its own rule.
    let records = records.ok_or_else(|| ReadError::NotUtf8 { looks_like: Some(format.name), expected: expected() })?;
    Ok(Parsed { format, records })
}

/// A record with no field and no creator (a RIS record that is only its type) can't be cited:
/// it is an error of its own.
fn checked(records: Vec<Result<Item, String>>) -> Vec<Result<Item, String>> {
    records.into_iter().map(|r| r.and_then(|i| if i.fields().next().is_none() && i.creators.is_empty() { Err("the record has nothing in it but its type".to_string()) } else { Ok(i) })).collect()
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
