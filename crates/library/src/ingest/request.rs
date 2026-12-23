//! What a person gives to be added, told apart: files, identifiers, addresses, and the records of
//! reference files.

use super::staged::looks_like_pdf;
use crate::bibtex::{self, Entry, Part};
use crate::ids::{self, Identifier};
use crate::{Error, Result};
use lanti_ref_formats::audit::{self, Loss};
use lanti_ref_formats::convert::{self, Target};
use lanti_ref_formats::{ReadError, Records};
use std::path::{Path, PathBuf};

/// One thing to add.
#[derive(Clone, Debug)]
pub enum Input {
    Pdf(PathBuf),
    PdfUrl(String),
    Id(Identifier),
    /// A BibTeX entry: one the person gave, or a record of another reference file (RIS, CSL
    /// JSON…) written as BibTeX by `lanti_ref_formats`. Its key is kept when it is valid and
    /// free; an empty key is always made anew.
    Bib(Entry),
    /// A record of a reference file that can't be read: adding it fails with this error, and
    /// the file's other records go in as they would.
    Unreadable(Error),
    /// Text nothing here recognises, added because the person said so ([`as_is`]): the title of
    /// an item left to be completed.
    Text(String),
    /// Any file, likewise: the attachment of an item left to be completed.
    File(PathBuf),
}

/// An input and how it was given (for reports).
#[derive(Clone, Debug)]
pub struct Request {
    pub label: String,
    pub input: Input,
    /// What of a reference file's record isn't in its entry: fields that aren't read, those
    /// BibTeX has no place for, a comment (`lanti_ref_formats::audit`).
    pub lost: Vec<Loss>,
}

impl Request {
    /// Whether it names a PDF by its address: any site's, or arXiv's, which adding reads as the
    /// paper's id.
    pub fn is_pdf_url(&self) -> bool {
        matches!(self.input, Input::PdfUrl(_)) || matches!(self.input, Input::Id(Identifier::Arxiv(_))) && ids::is_arxiv_pdf_url(&self.label)
    }
}

/// The largest file read to see whether it is a reference file (a reference manager's whole
/// library exported as RIS is a few MB); a larger one is taken for a PDF, as any file that
/// isn't a reference file is.
const MAX_REFERENCE_BYTES: u64 = 64 << 20;

/// What one argument is: an existing file (a reference file: `.bib`, RIS, EndNote tagged, CSL
/// JSON…, by its content; else a PDF), an identifier, or an http(s) URL (arXiv's and doi.org's
/// are identifiers; any other is a PDF's).
pub fn classify(arg: &str) -> Result<Vec<Request>> {
    let path = Path::new(arg);
    if path.is_file() {
        let ext = path.extension().map(|e| e.to_string_lossy().to_ascii_lowercase());
        if ext.as_deref() == Some("bib") {
            let text = crate::fsio::read_opt(path)?.unwrap_or_default();
            return from_bib_text(&text, arg).map_err(|e| e.at(path));
        }
        let pdf = || Ok(vec![Request { label: arg.to_string(), input: Input::Pdf(path.to_path_buf()), lost: Vec::new() }]);
        let size = std::fs::metadata(path).map_err(|e| Error::io(path, e))?.len();
        if ext.as_deref() == Some("pdf") || size > MAX_REFERENCE_BYTES || looks_like_pdf(path) {
            return pdf();
        }
        let bytes = std::fs::read(path).map_err(|e| Error::io(path, e))?;
        return match lanti_ref_formats::read(&bytes, ext.as_deref()) {
            Ok(parsed) => requests_of(parsed, arg).map_err(|e| e.at(path)),
            // Nothing says it was meant as a reference file: a PDF, as before (adding it then
            // says it isn't one).
            Err(ReadError::NotRecognised { expected } | ReadError::NotUtf8 { looks_like: None, expected }) if expected.is_empty() => pdf(),
            Err(e) => Err(Error::new("unparseable", format!("{arg}: {e}")).at(path)),
        };
    }
    if let Some(id) = Identifier::parse(arg) {
        return Ok(vec![Request { label: arg.to_string(), input: Input::Id(id), lost: Vec::new() }]);
    }
    let lower = arg.to_ascii_lowercase();
    if lower.starts_with("https://") || lower.starts_with("http://") {
        return Ok(vec![Request { label: arg.to_string(), input: Input::PdfUrl(arg.to_string()), lost: Vec::new() }]);
    }
    if path.exists() {
        return Err(Error::new("invalid_argument", format!("{arg} isn't a file")).at(path));
    }
    Err(Error::new("invalid_argument", format!("{arg}: not a file, DOI, arXiv id, ISBN or URL")))
}

/// `arg` as an item whatever it is, for what [`classify`] and [`from_text`] make nothing of and
/// the person wants all the same: a file as an attachment, anything else as a title.
pub fn as_is(arg: &str) -> Request {
    let path = Path::new(arg);
    let input = if path.is_file() { Input::File(path.to_path_buf()) } else { Input::Text(arg.to_string()) };
    Request { label: arg.to_string(), input, lost: Vec::new() }
}

/// An item with nothing in it yet, to be filled in by hand: a work of `kind`
/// (`crate::kind::OFFERED`, or any other entry type).
pub fn blank(kind: &str) -> Request {
    Request { label: kind.to_string(), input: Input::Bib(Entry::new(kind, "")), lost: Vec::new() }
}

/// Whether [`blank`] made it.
pub fn is_blank(r: &Request) -> bool {
    matches!(&r.input, Input::Bib(e) if e.key.is_empty() && e.fields.is_empty())
}

/// Whether [`classify`] took a file for a PDF only because nothing says what it is: adding it
/// would fail.
pub fn unsure(r: &Request) -> bool {
    matches!(&r.input, Input::Pdf(p) if !looks_like_pdf(p))
}

/// Text that is a reference file's (pasted, or on stdin): every record, `label` naming the
/// source in reports. `None` when it is no format `lanti_ref_formats` reads.
pub fn from_text(text: &str, label: &str) -> Option<Result<Vec<Request>>> {
    let parsed = lanti_ref_formats::read(text.as_bytes(), None).ok()?;
    Some(requests_of(parsed, label))
}

/// What free text names (pasted, or on stdin): each word that's a DOI, an arXiv id or a URL. A
/// word that is a file's full path isn't what a paper named in text means: left out.
pub fn named_in(text: &str) -> Vec<Request> {
    text.split_whitespace().filter(|w| !Path::new(w).is_absolute()).filter_map(|w| classify(w).ok()).flatten().collect()
}

/// Why text `label` names isn't anything [`from_text`] reads.
pub fn not_references(label: &str) -> Error {
    Error::new("unparseable", format!("{label}: {}", ReadError::NotRecognised { expected: Vec::new() }))
}

/// A reference file's records as requests: BibTeX's entries as they are, any other format's
/// records written as BibTeX, `SOURCE#N` (counted from 1) in reports. One that can't be read
/// is a request that fails; when none can, the file does.
fn requests_of(parsed: lanti_ref_formats::Parsed, label: &str) -> Result<Vec<Request>> {
    let records = match parsed.records {
        Records::Bibtex(text) => return from_bib_text(&text, label),
        Records::Items(r) => r,
    };
    let name = parsed.format.name;
    if records.is_empty() {
        return Err(Error::new("unparseable", format!("{label}: no {name} record")));
    }
    let mut out = Vec::with_capacity(records.len());
    for (n, r) in records.into_iter().enumerate() {
        let label = format!("{label}#{}", n + 1);
        let mut lost = Vec::new();
        let input = match r.and_then(|item| entry_of(&item).map(|e| (item, e))) {
            Ok((item, e)) => {
                lost = losses(&item);
                Input::Bib(e)
            }
            // The report names the record (`SOURCE#N: why`).
            Err(why) => Input::Unreadable(Error::new("unparseable", why)),
        };
        out.push(Request { label, input, lost });
    }
    if let Some(Request { input: Input::Unreadable(first), .. }) = out.first()
        && out.iter().all(|r| matches!(r.input, Input::Unreadable(_)))
    {
        let first = &first.message;
        return Err(Error::new("unparseable", if out.len() == 1 { format!("{label}: {first}") } else { format!("{label}: none of its {} {name} records can be read (the first: {first})", out.len()) }));
    }
    Ok(out)
}

/// A record as the entry `ref.bib` gets. Its key is the record's own (CSL JSON's
/// `citation-key`), kept as a BibTeX entry's is; without one the key is left empty, to be made
/// (spec 4.1): the export's `author_title_year` is no key the person chose.
pub fn entry_of(item: &lanti_ref_formats::Item) -> std::result::Result<Entry, String> {
    let bib = lanti_ref_formats::to_bibtex(item);
    let mut e = bibtex::parse_file(&bib).ok().and_then(|f| f.entries.into_iter().next()).ok_or_else(|| "it doesn't make a BibTeX entry".to_string())?;
    if item.get("citationKey").is_none_or(|k| k != e.key) {
        e.key = String::new();
    }
    Ok(e)
}

/// What of a record its entry hasn't got ([`Request::lost`]).
pub fn losses(item: &lanti_ref_formats::Item) -> Vec<Loss> {
    let mut lost = audit::read(item);
    lost.extend(convert::loses(item, Target::Bibtex));
    lost
}

/// Write the macros the file defines into the fields that use them.
pub fn expand_macros(e: &mut Entry, strings: &[(String, bibtex::Value)]) {
    for p in e.fields.iter_mut().flat_map(|f| &mut f.value.parts) {
        if let Part::Macro(m) = p
            && let Some((_, v)) = strings.iter().find(|(n, _)| n.eq_ignore_ascii_case(m))
        {
            *p = Part::Braced(v.latex().into_owned());
        }
    }
}

/// Every entry of a `.bib` text (`@string` macros written into the fields that use them; a
/// `ref.bib` can't hold them). `label` names the source in reports.
pub fn from_bib_text(text: &str, label: &str) -> Result<Vec<Request>> {
    let f = bibtex::parse_file(text).map_err(|e| Error::new("unparseable", format!("{label}: {e}")))?;
    if f.entries.is_empty() {
        return Err(Error::new("unparseable", format!("{label}: no BibTeX entry")));
    }
    let mut out = Vec::new();
    // `ref.bib` holds the entry alone.
    let comments = bibtex::parse_loose(text).comments;
    let last = f.entries.len() - 1;
    // Added alone or into a file sorted by key, an entry can't lean on another.
    let entries = bibtex::inherit(&f.entries).unwrap_or(f.entries);
    for (n, mut e) in entries.into_iter().enumerate() {
        expand_macros(&mut e, &f.strings);
        out.push(Request { label: format!("{label}#{}", e.key), input: Input::Bib(e), lost: comments.iter().filter(|c| c.entry.min(last) == n).map(|c| Loss { field: "comment".into(), value: c.text.clone(), became: None }).collect() });
    }
    Ok(out)
}
