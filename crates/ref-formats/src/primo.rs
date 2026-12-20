//! Primo Normalized XML (PNX, `<record xmlns="http://www.exlibrisgroup.com/xsd/primo/primo_nm_bib">`):
//! what Ex Libris's Primo and Primo VE library discovery systems show as a record's source and
//! export.
//!
//! A port of Zotero's "Primo Normalized XML" import translator (`Primo Normalized XML.js`),
//! Copyright © 2018 Philipp Zumstein, and of `ZU.cleanISSN` (`utilities.js`, Copyright © 2009
//! Center for History and New Media, George Mason University). Licensed under the GNU Affero
//! General Public License, version 3 or later. One change: each PNX `record` of a file is an
//! item of its own (the translator reads a whole file as one record, so the fields of several
//! would be joined).

use crate::item::{Attachment, Item, clean_author, clean_isbn, trim_internal, unescape_html};
use crate::pattern::re;
use crate::xml::{self, N};
use crate::{Format, Reader, Source};
use regex::Regex;
use std::collections::HashMap;
use std::sync::OnceLock;

pub const FORMAT: Format = Format { id: "primo-pnx", name: "Primo Normalized XML", extensions: &["xml", "pnx"], detect, reader: Reader::Text(read) };

const NS: &str = "http://www.exlibrisgroup.com/xsd/primo/primo_nm_bib";

/// `detectImport`: PNX's namespace in the first 1,000 characters; a root element in it is the
/// signature.
fn detect(src: &Source) -> u8 {
    let Some(text) = src.text else { return 0 };
    if xml::root(text).is_some_and(|r| r.namespace == Some(NS)) {
        return 95;
    }
    let head = text.get(..text.floor_char_boundary(1000)).unwrap_or_default();
    if head.contains(NS) { 90 } else { 0 }
}

fn is_p(n: &N, name: &str) -> bool {
    n.is_element() && n.tag_name().namespace() == Some(NS) && n.tag_name().name() == name
}

/// `//p:a/p:b` within one record, in document order.
fn all<'a, 'i>(scope: N<'a, 'i>, a: &str, b: &str) -> Vec<N<'a, 'i>> {
    scope.descendants().filter(|n| is_p(n, b) && n.parent().is_some_and(|p| is_p(&p, a))).collect()
}

/// `ZU.xpathText(doc, '//p:a/p:b')`.
fn text(scope: N, a: &str, b: &str) -> Option<String> {
    let nodes = all(scope, a, b);
    (!nodes.is_empty()).then(|| nodes.into_iter().map(xml::text).collect::<Vec<_>>().join(", "))
}

/// The same, `None` for an empty string too (where the translator tests the value).
fn some(scope: N, a: &str, b: &str) -> Option<String> {
    text(scope, a, b).filter(|s| !s.is_empty())
}

/// The item type for PNX's `type` or `rsrctype`.
fn item_type(t: &str) -> Option<&'static str> {
    Some(match t {
        "book" | "buch" | "ebook" | "pbook" | "pbooks" | "print_book" | "books" | "score" | "journal" => "book",
        "book_chapter" => "bookSection",
        "audio" | "audios" | "sound_recording" => "audioRecording",
        "video" | "videos" | "dvd" => "videoRecording",
        "computer_file" => "computerProgram",
        "report" => "report",
        "webpage" => "webpage",
        "article" | "review" => "journalArticle",
        "thesis" | "dissertation" | "dissertations" => "thesis",
        "archive_manuscript" | "archival_materials" | "manuscripts" | "archival_material_manuscript" | "object" => "manuscript",
        "map" | "maps" => "map",
        "reference_entry" => "encyclopediaArticle",
        "image" | "images" => "artwork",
        "newspaper_article" => "newspaperArticle",
        "conference_proceeding" | "conference_proceedings" => "conferencePaper",
        _ => return None,
    })
}

/// `stripAuthor`: years, roles in brackets, catalogues' trailing codes removed.
fn strip_author(s: &str) -> String {
    static Q: OnceLock<Regex> = OnceLock::new();
    static YEAR: OnceLock<Regex> = OnceLock::new();
    static ROLE: OnceLock<Regex> = OnceLock::new();
    static COLON: OnceLock<Regex> = OnceLock::new();
    static NLR: OnceLock<Regex> = OnceLock::new();
    static AUTH: OnceLock<Regex> = OnceLock::new();
    static LANG: OnceLock<Regex> = OnceLock::new();
    let s = re(&Q, r"^(.*)\$\$Q(.*)$").replace(s, "$2");
    let s = re(&YEAR, r"\s*,?\s*\(?\d{4}-?(\d{4}|\.{3})?\)?").replace_all(&s, "");
    let s = re(&ROLE, r"(\s*(?:,\s*)?[\[(](?:[^()\[\]]|\[[^()\[\]]*\])*[\])])+$").replace(&s, "");
    let s = re(&COLON, r"\s*:\s+").replace(&s, " ");
    let s = re(&NLR, r"(?-u:\b)NLR10::.*").replace(&s, "");
    let s = re(&AUTH, r"\$\$0.*").replace(&s, "");
    re(&LANG, r"\$\$8.*").replace(&s, "").into_owned()
}

/// `fetchCreators`: names split at `;`, one language kept when they carry `$$8`, split as the
/// `addata` names (`Last, First`) say when one matches.
fn creators(item: &mut Item, nodes: &[N], kind: &str, guidance: &HashMap<String, String>) {
    let mut language: Option<String> = None;
    static SEMI: OnceLock<Regex> = OnceLock::new();
    static LANG: OnceLock<Regex> = OnceLock::new();
    for n in nodes {
        let names = unescape_html(&xml::text(*n));
        for name in re(&SEMI, r"\s*;\s*").split(&names) {
            if let Some(c) = re(&LANG, r"\$\$8(\w+)").captures(name) {
                match &language {
                    None => language = Some(c[1].to_string()),
                    Some(l) if *l != c[1] => continue,
                    Some(_) => {}
                }
            }
            let c = strip_author(name).replace('.', "");
            let source = guidance.get(&c.to_lowercase()).cloned().unwrap_or(c);
            let mut creator = clean_author(&source, kind, true);
            if creator.first.as_deref().is_none_or(str::is_empty) {
                creator.first = None;
                creator.single = true;
            }
            item.creators.push(creator);
        }
    }
}

/// `extractNumPages` (from Library Catalog (PICA)): `x-109 p.` → `x+109`.
fn num_pages(s: &str) -> String {
    static PAGES: OnceLock<Regex> = OnceLock::new();
    static SEP: OnceLock<Regex> = OnceLock::new();
    re(&PAGES, r"(?i)\[?(?-u:\b)([ivxlcdm\d]+(?:[ \-,]+[ivxlcdm\d]+)*(?:[ \-,]*[-,])?)(?: *\])?\s+[fps](?-u:\b)").captures(s).map_or_default(|m| re(&SEP, r"[ \-,]+").replace_all(m[1].trim(), "+").to_lowercase())
}

/// `ZU.cleanISSN`: the first ISSN with a valid check digit, as `1234-5679`.
pub(crate) fn clean_issn(s: &str) -> Option<String> {
    static DASHES: OnceLock<Regex> = OnceLock::new();
    static ISSN: OnceLock<Regex> = OnceLock::new();
    let s = re(&DASHES, r"[\x2D\xAD\u{2010}-\u{2015}\u{2043}\u{2212}]+").replace_all(&s.to_uppercase(), "").into_owned();
    let pat = re(&ISSN, r"(?-u:\b)(?:\d\s*){7}[\dX](?-u:\b)");
    let mut at = 0;
    while let Some(m) = pat.find_at(&s, at) {
        let issn: Vec<u32> = m.as_str().chars().filter(|c| !c.is_whitespace()).map(|c| c.to_digit(10).unwrap_or(10)).collect();
        let sum: u32 = issn.iter().take(7).zip((2..=8).rev()).map(|(d, w)| d * w).sum::<u32>() + issn.get(7).copied().unwrap_or(0);
        if sum.is_multiple_of(11) {
            let digits: String = m.as_str().chars().filter(|c| !c.is_whitespace()).collect();
            return Some(format!("{}-{}", digits.get(..4)?, digits.get(4..)?));
        }
        at = m.start() + s.get(m.start()..)?.chars().next()?.len_utf8();
    }
    None
}

/// `"text"` quotes and a trailing comma before them removed (`/^\s*"|,?"\s*$/g`).
fn unquote(s: &str) -> String {
    static QUOTES: OnceLock<Regex> = OnceLock::new();
    re(&QUOTES, r#"^\s*"|,?"\s*$"#).replace_all(s, "").into_owned()
}

/// One record (`scope`: the `record` element, or the whole document).
fn record(scope: N) -> Result<Item, String> {
    let ty = some(scope, "display", "type").or_else(|| some(scope, "facets", "rsrctype")).or_else(|| some(scope, "search", "rsrctype")).ok_or("the record has no item type")?;
    let ty = item_type(&ty.to_lowercase()).unwrap_or_else(|| if text(scope, "addata", "ristype").is_some_and(|r| r.to_uppercase() == "THES") { "thesis" } else { "document" });
    let mut item = Item::new(ty);
    if let Some(title) = some(scope, "display", "title") {
        static COLON: OnceLock<Regex> = OnceLock::new();
        static SLASH: OnceLock<Regex> = OnceLock::new();
        let title = unescape_html(&title);
        let title = re(&COLON, r"\s*:").replace(&title, ":");
        // What follows ` / ` is usually who wrote it.
        item.set("title", Some(re(&SLASH, r" / [^/]+$").replace(&title, "").into_owned()));
    }
    let mut authors = all(scope, "display", "creator");
    let mut contributors = all(scope, "display", "contributor");
    if authors.is_empty() && !contributors.is_empty() {
        authors = std::mem::take(&mut contributors);
    }
    // `addata`'s `Last, First` names tell where to split the display names.
    let mut guidance = HashMap::new();
    for au in scope.descendants().filter(|n| (is_p(n, "addau") || is_p(n, "au")) && n.parent().is_some_and(|p| is_p(&p, "addata"))) {
        let author = strip_author(&xml::text(au));
        let parts: Vec<&str> = author.split(',').collect();
        if let [last, first] = parts.as_slice() {
            let name = format!("{} {}", first.trim().to_lowercase(), last.trim().to_lowercase()).replace('.', "");
            guidance.insert(name, author.clone());
        }
    }
    creators(&mut item, &authors, "author", &guidance);
    creators(&mut item, &contributors, "contributor", &guidance);
    item.set("place", text(scope, "addata", "cop"));
    if let Some(publisher) = some(scope, "addata", "pub").or_else(|| some(scope, "display", "publisher")) {
        static JUNK: OnceLock<Regex> = OnceLock::new();
        let publisher = re(&JUNK, r",\s*c?\d+|[()\[\]]").replace_all(&publisher, "").into_owned();
        item.set("publisher", Some(unquote(&publisher)));
        let unescaped = unescape_html(&publisher);
        let parts: Vec<&str> = unescaped.split(" : ").collect();
        if let (Some(place), Some(name)) = (parts.first(), parts.get(1)) {
            if !item.has("place") {
                item.set("publisher", Some(unquote(name)));
                item.set("place", Some(*place));
            }
            if item.get("place") == Some(*place) {
                item.set("publisher", Some(unquote(name)));
            }
        }
        // The place may open the publisher too ("Tübingen Mohr Siebeck").
        if let Some(place) = item.get("place").map(str::to_string)
            && let Some(rest) = item.get("publisher").and_then(|p| p.strip_prefix(place.as_str())).map(str::to_string)
        {
            item.set("publisher", Some(rest));
        }
    }
    static EIGHT: OnceLock<Regex> = OnceLock::new();
    static DIGITS: OnceLock<Regex> = OnceLock::new();
    match some(scope, "addata", "date").or_else(|| some(scope, "addata", "risdate")) {
        Some(d) if re(&EIGHT, r"\d{8}").is_match(&d) => {
            item.set("date", Some(format!("{}-{}-{}", d.get(..4).unwrap_or_default(), d.get(4..6).unwrap_or_default(), d.get(6..8).unwrap_or_default())));
        }
        _ => {
            let created = scope.descendants().filter(|n| is_p(n, "creationdate") && n.parent().is_some_and(|p| is_p(&p, "display") || is_p(&p, "search"))).map(xml::text).collect::<Vec<_>>().join(", ");
            if let Some(m) = re(&DIGITS, r"\d+").find(&created) {
                item.set("date", Some(m.as_str()));
            }
        }
    }
    item.set("language", scope.descendants().find(|n| is_p(n, "language") && n.parent().is_some_and(|p| is_p(&p, "display") || is_p(&p, "facets"))).map(xml::text));
    if let Some(format) = text(scope, "display", "format")
        && ty == "book"
        && format.chars().any(|c| c.is_ascii_digit())
    {
        item.set("numPages", Some(num_pages(&format)));
    }
    if let Some(series) = all(scope, "addata", "seriestitle").first().map(|n| xml::text(*n)) {
        static NUMBER: OnceLock<Regex> = OnceLock::new();
        match re(&NUMBER, r"^(.*);\s*(\d+)").captures(&series) {
            Some(c) => {
                item.set("series", Some(c[1].trim()));
                item.set("seriesNumber", Some(&c[2]));
            }
            None => item.set("series", Some(series.as_str())),
        }
    }
    if let Some(isbn) = some(scope, "addata", "isbn") {
        item.set("ISBN", clean_isbn(&isbn, false));
    }
    if let Some(issn) = some(scope, "addata", "issn") {
        item.set("ISSN", clean_issn(&issn));
    }
    if let Some(ids) = some(scope, "display", "identifier")
        && !item.has("ISBN")
        && !item.has("ISSN")
    {
        item.set("ISBN", clean_isbn(&ids, false));
        item.set("ISSN", clean_issn(&ids));
    }
    item.set("edition", text(scope, "display", "edition"));
    let mut subjects = all(scope, "display", "subject");
    if subjects.is_empty() {
        subjects = all(scope, "search", "subject");
    }
    static CHAIN: OnceLock<Regex> = OnceLock::new();
    for s in subjects {
        let chain = trim_internal(&xml::text(s));
        item.tags.extend(re(&CHAIN, r" (?:/|--|;) ").split(&chain).map(str::to_string));
    }
    if let Some(a) = some(scope, "display", "description").or_else(|| some(scope, "addata", "abstract")) {
        item.set("abstractNote", Some(unescape_html(&a)));
    }
    item.set("DOI", text(scope, "addata", "doi"));
    item.set("issue", text(scope, "addata", "issue"));
    item.set("volume", text(scope, "addata", "volume"));
    item.set("publicationTitle", text(scope, "addata", "jtitle"));
    if ty != "book" {
        item.set("bookTitle", text(scope, "addata", "btitle"));
    }
    let (start, end, overall) = (some(scope, "addata", "spage"), some(scope, "addata", "epage"), some(scope, "addata", "pages"));
    match (start, end, overall) {
        (Some(s), Some(e), _) => item.set("pages", Some(format!("{s}–{e}"))),
        (_, _, Some(o)) if matches!(ty, "journalArticle" | "magazineArticle" | "newspaperArticle" | "dictionaryEntry" | "encyclopediaArticle" | "conferencePaper") => item.set("pages", Some(o)),
        (_, _, Some(o)) => item.set("numPages", Some(o)),
        (Some(x), None, None) | (None, Some(x), None) => item.set("pages", Some(x)),
        (None, None, None) => {}
    }
    static LINK: OnceLock<Regex> = OnceLock::new();
    let link = |s: &str| re(&LINK, r"\$\$U(.+?)\$\$").captures(s).map(|c| c[1].to_string());
    if let Some(url) = text(scope, "links", "linktorsrc").as_deref().and_then(link) {
        item.set("url", Some(url));
    }
    if let Some(aid) = text(scope, "links", "linktofa").as_deref().and_then(link) {
        item.attachments.push(Attachment { title: "Finding Aid".into(), path: aid, mime_type: None });
    }
    // The best call number, in the order Harvard's library recommends.
    static CALL: OnceLock<Regex> = OnceLock::new();
    static SUBFIELD: OnceLock<Regex> = OnceLock::new();
    let mut calls: Vec<String> = all(scope, "browse", "callnumber").into_iter().filter_map(|c| re(&CALL, r"\$\$D(.+?)\$").captures(&xml::text(c)).map(|m| m[1].to_string())).collect();
    if calls.is_empty() {
        let nodes = scope.descendants().filter(|n| (is_p(n, "availlibrary") && n.parent().is_some_and(|p| is_p(&p, "display"))) || (is_p(n, "callNumber") && n.parent().is_some_and(|p| is_p(&p, "bestlocation") && p.parent().is_some_and(|d| is_p(&d, "delivery")))));
        calls = nodes.map(|c| {
            let t = xml::text(c);
            re(&SUBFIELD, r"\$\$2\(?(.+?)(?:\s*\))?\$").captures(&t).map_or_else(|| t.clone(), |m| m[1].to_string())
        }).collect();
    }
    let mut unique: Vec<String> = Vec::new();
    for c in calls {
        if !unique.contains(&c) {
            unique.push(c);
        }
    }
    if !unique.is_empty() {
        item.set("callNumber", Some(unique.join(", ")));
    }
    // Harvard's own: the HOLLIS number and permalink.
    let organization = scope.descendants().filter(|n| is_p(n, "organization") && n.parent().is_some_and(|p| is_p(&p, "bestlocation"))).map(xml::text).collect::<Vec<_>>().join(", ");
    let source = Some(organization).filter(|s| !s.is_empty()).or_else(|| some(scope, "control", "sourceid"));
    static LIBRARY: OnceLock<Regex> = OnceLock::new();
    let library = source.and_then(|s| re(&LIBRARY, r"^(?:\$\$V)?(?:\d+)?(.+?)_").captures(&s).map(|c| c[1].to_string()));
    if library.as_deref() == Some("HVD") {
        if let Some(hollis) = some(scope, "display", "lds01") {
            item.set("extra", Some(format!("HOLLIS number: {hollis}")));
        }
        static HREF: OnceLock<Regex> = OnceLock::new();
        for lds in all(scope, "display", "lds03") {
            if let Some(c) = re(&HREF, r#"href="(.+?)""#).captures(&xml::text(lds)) {
                item.attachments.push(Attachment { title: "HOLLIS Permalink".into(), path: c[1].to_string(), mime_type: Some("text/html".into()) });
            }
        }
    }
    Ok(item)
}

/// Every PNX `record` of the file (outermost ones), else the file as one record.
pub fn read(text: &str) -> Vec<Result<Item, String>> {
    let doc = match xml::parse_file(text) {
        Ok(d) => d,
        Err(e) => return vec![Err(e)],
    };
    let records: Vec<N> = doc.root().descendants().filter(|n| is_p(n, "record") && !n.ancestors().skip(1).any(|a| is_p(&a, "record"))).collect();
    if records.is_empty() {
        return vec![record(doc.root())];
    }
    records.into_iter().map(record).collect()
}
