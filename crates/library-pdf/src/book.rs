//! What a book (EPUB) says of itself, for adding it to a library (spec 7): its package names the
//! title, the authors, the publisher and the day, and nearly always an ISBN. One without an ISBN
//! there may have it on its copyright page, as print has.

use lanti_library::ids;
use lanti_library::names::clean_author;
use lanti_library::net::{Recognized, RecognizedAuthor};
use reader_core::{Document, FormatId};
use reader_format_epub::{EpubBook, FontFace, FontProvider, GenericFamily, Limits, Metadata};
use regex::Regex;
use std::path::Path;
use std::sync::{Arc, LazyLock};

/// How many pages are looked through for an ISBN at the front: a cover, a half title, a title page
/// and the copyright page, each with its back, at the size a book opens in.
const FRONT_PAGES: usize = 16;

/// Nothing is drawn here.
pub(crate) struct NoFonts;

impl FontProvider for NoFonts {
    fn family(&self, _: &str, _: bool, _: bool) -> Option<FontFace> {
        None
    }

    fn generic(&self, _: GenericFamily, _: bool, _: bool) -> Option<FontFace> {
        None
    }

    fn covering(&self, _: char, _: [u8; 4], _: Option<&str>) -> Option<FontFace> {
        None
    }
}

/// Whether the file at `path` is a book.
pub fn is_book(path: &Path) -> bool {
    lanti_library::FileKind::of_file(path).is_ok_and(|k| k == Some(lanti_library::FileKind::Epub))
}

/// What the book at `path` says it is.
pub fn of_itself(path: &Path) -> Result<Recognized, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let book = EpubBook::open(Arc::new(bytes), Limits::for_target(), Arc::new(NoFonts), None).map_err(|e| e.to_string())?;
    let mut known = of_package(book.metadata());
    drop(book);
    if known.isbn.is_none() && known.doi.is_none() {
        known.isbn = Document::open(path).ok().filter(|d| d.format() == FormatId::Epub).and_then(|d| on_copyright_page(&d));
    }
    Ok(known)
}

fn of_package(m: &Metadata) -> Recognized {
    let own = |s: &Option<String>| s.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
    let authors = m.creators.iter().map(|c| clean_author(c, "author")).map(|c| RecognizedAuthor { given: c.first.unwrap_or_default(), family: c.last.unwrap_or_default() });
    Recognized {
        kind: Some("book".to_string()),
        title: own(&m.title),
        authors: authors.collect(),
        publisher: own(&m.publisher),
        // A day, or a year alone. Some have a time of zeros where nobody filled it in.
        year: own(&m.date).and_then(|d| d.get(..4).map(str::to_string)).filter(|y| y.bytes().all(|b| b.is_ascii_digit()) && y.as_str() > "1000"),
        language: m.primary_language().map(str::to_string).filter(|l| !l.eq_ignore_ascii_case("und")),
        abstract_: own(&m.description).map(|d| ref_formats::html::unescape_html(&d)),
        isbn: m.identifiers.iter().find_map(|i| isbn(i)),
        doi: m.identifiers.iter().find_map(|i| ids::parse_doi(i)),
        ..Recognized::default()
    }
}

/// The ISBN an identifier is: one that says so (`urn:isbn:9780262046305`), or all of it is 13 digits
/// with the right check digit. Ten digits alone may be a shop's own number.
fn isbn(id: &str) -> Option<String> {
    let lower = id.trim().to_ascii_lowercase();
    let bare = lower.strip_prefix("urn:").unwrap_or(&lower);
    ids::parse_isbn(bare).filter(|i| i.len() == 13 || bare.starts_with("isbn"))
}

/// An ISBN as a copyright page has it: `ISBN 978-3-030-12346-3 (eBook)`, `ISBN-13: …`,
/// `ISBN (ebook): …`.
#[expect(clippy::unwrap_used, reason = "the pattern is a constant")]
static PRINTED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)ISBN(?:-1[03]\b)?[^0-9]{0,30}((?:97[89][\s\u{2010}-\u{2015}-]?)?(?:[0-9][\s\u{2010}-\u{2015}-]?){9}[0-9X])").unwrap());

/// The ISBN on one of the first pages: the book's own, where print's and another form's stand
/// beside it, else the first.
fn on_copyright_page(doc: &Document) -> Option<String> {
    let mut first = None;
    for page in 0..doc.page_count().min(FRONT_PAGES) {
        let Ok(tp) = doc.text_page(page) else { continue };
        let text = tp.text();
        let found: Vec<_> = PRINTED.captures_iter(&text).filter_map(|c| Some((c.get(0)?, c.get(1)?))).collect();
        for (i, (whole, number)) in found.iter().enumerate() {
            let digits: String = number.as_str().chars().filter(char::is_ascii_alphanumeric).collect();
            let Some(isbn) = ids::parse_isbn(&digits) else { continue };
            // What is said of it stands between `ISBN` and the number, or after it on the line.
            let end = found.get(i + 1).map_or(text.len(), |(next, _)| next.start());
            let after = text.get(number.end()..end).unwrap_or_default().lines().next().unwrap_or_default();
            let before = text.get(whole.start()..number.start()).unwrap_or_default();
            let said = format!("{before} {after}").to_lowercase();
            if ["ebook", "e-book", "epub", "electronic", "online", "digital", "电子"].iter().any(|w| said.contains(w)) {
                return Some(isbn);
            }
            first.get_or_insert(isbn);
        }
        if first.is_some() {
            break;
        }
    }
    first
}
