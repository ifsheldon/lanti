//! RefWorks tagged (`RT Journal Article`, `A1 Last, First`, a tag and one space): what RefWorks
//! exports as "RefWorks Tagged Format", and what some databases (ProQuest, EBSCO, CINAHL) offer
//! for RefWorks.
//!
//! A port of Zotero's "RefWorks Tagged" import translator (`RefWorks Tagged.js`), by Simon
//! Kornblith and Sebastian Karcher after Aurimas Vinckevicius' RIS translator, part of Zotero,
//! licensed under the GNU Affero General Public License, version 3 or later. As in Zotero, a value
//! with no Zotero field for the item's type is kept in a note ("The following values have no
//! corresponding Zotero field"), and a second value for a field already set is kept in a note of
//! its own.

use crate::item::{Attachment, Creator, Item, clean_doi, field_valid, unescape_html};
use crate::pattern::re;
use crate::tagged::{self, Context, Field, Grammar};
use crate::utilities::format_date;
use crate::{Format, Reader, Source};
use regex::Regex;
use std::sync::OnceLock;

pub const FORMAT: Format = Format { id: "refworks", name: "RefWorks tagged", extensions: &["txt"], detect, reader: Reader::Text(read) };

/// `RT ` and something: the record type, which begins every record.
fn is_type_line(line: &str) -> bool {
    line.strip_prefix("RT").is_some_and(|rest| rest.starts_with(char::is_whitespace) && rest.trim_start().chars().next().is_some())
}

/// `detectImport`: an `RT` line among the first 150 lines with something on them (an export may
/// start with a legend of the tags). The record type first is surer.
fn detect(src: &Source) -> u8 {
    let Some(text) = src.text else { return 0 };
    let mut lines = text.split('\n').map(str::trim_start).filter(|l| !l.is_empty()).take(152);
    if lines.next().is_some_and(is_type_line) {
        return 95;
    }
    if lines.any(is_type_line) { 70 } else { 0 }
}

/// `^([A-Z][A-Z0-9]) (?:(.*))?$`: a tag, one space, the value (perhaps empty).
fn split(line: &str) -> Option<(&str, &str)> {
    let b = line.as_bytes();
    if b.len() < 3 || !b[0].is_ascii_uppercase() || !(b[1].is_ascii_uppercase() || b[1].is_ascii_digit()) || b[2] != b' ' {
        return None;
    }
    Some((line.get(..2)?, line.get(3..)?))
}

/// `getLine`'s continuation: a line break kept in keywords, and in abstracts and notes when the
/// tag's own line was short (under 60); then a space unless the value ends with one. The
/// translator joins with `\r\n`; `\n` here, as everywhere else in this crate.
fn join(f: &mut Field, line: &str, _: Context) {
    let first = f.raw.split('\n').next().and_then(|l| l.get(3..)).unwrap_or_default().encode_utf16().count();
    let newline = (matches!(f.tag.as_str(), "AB" | "NO") && first < 60) || f.tag == "K1";
    if !f.value.ends_with(' ') {
        f.value.push(' ');
    }
    if newline {
        f.value.push('\n');
    }
    f.value.push_str(line);
}

const GRAMMAR: Grammar = Grammar { split, start: &["RT"], end: &[], blank_ends: false, trim_start: false, join, clean: tagged::unchanged };

/// `importTypeMap`, with the export's names read back (`exportTypeMap`; of two types with one
/// name, the later one).
const TYPES: &[(&str, &str)] = &[
    ("Abstract", "journalArticle"),
    ("Book, Edited", "book"),
    ("Court Decisions", "case"),
    ("DVD", "videoRecording"),
    ("Grant", "report"),
    ("Journal, Electronic", "journalArticle"),
    ("Laws", "statute"),
    ("Monograph", "book"),
    ("Music Score", "audioRecording"),
    ("Resolutions", "bill"),
    ("Thesis, Unpublished", "thesis"),
    ("Thesis", "thesis"),
    ("Artwork", "artwork"),
    ("Sound Recording", "audioRecording"),
    ("Bills", "bill"),
    ("Web Page", "webpage"),
    ("Book, Whole", "book"),
    ("Book, Section", "bookSection"),
    ("Case", "case"),
    ("Computer Program", "computerProgram"),
    ("Conference Proceedings", "conferencePaper"),
    ("Personal Communication", "letter"),
    ("Motion Picture", "film"),
    ("Online Discussion Forum", "forumPost"),
    ("Hearing", "hearing"),
    ("Journal Article", "journalArticle"),
    ("Magazine Article", "magazineArticle"),
    ("Unpublished Material", "manuscript"),
    ("Map", "map"),
    ("Newspaper Article", "newspaperArticle"),
    ("Patent", "patent"),
    ("Report", "report"),
    ("Statutes", "statute"),
    ("Dissertation", "thesis"),
    ("Video", "videoRecording"),
];

/// A tag's mapping: one field for every type, or by type (`__default`, `__exclude`, and the
/// types each field is for; when a type is listed twice the later field wins, as in the
/// translator's loop).
enum Map {
    All(&'static str),
    By { default: Option<&'static str>, exclude: &'static [&'static str], types: &'static [(&'static str, &'static [&'static str])] },
}

const fn by(default: Option<&'static str>, types: &'static [(&'static str, &'static [&'static str])]) -> Map {
    Map::By { default, exclude: &[], types }
}

/// `fieldMap`.
const FIELDS: &[(&str, Map)] = &[
    ("AB", Map::All("abstractNote")),
    ("CN", Map::All("callNumber")),
    ("DO", Map::All("DOI")),
    ("SL", Map::All("archive")),
    ("LL", Map::All("archiveLocation")),
    ("IS", Map::All("issue")),
    ("JO", Map::All("journalAbbreviation")),
    ("K1", Map::All("tags")),
    ("LK", Map::All("attachments/other")),
    ("NO", Map::All("notes")),
    ("ST", Map::All("shortTitle")),
    ("RD", Map::All("accessDate")),
    ("UL", Map::All("url")),
    ("T1", by(Some("title"), &[("subject", &["email"]), ("caseName", &["case"]), ("nameOfAct", &["statute"])])),
    (
        "T2",
        by(
            None,
            &[
                ("code", &["bill", "statute"]),
                ("bookTitle", &["bookSection"]),
                ("blogTitle", &["blogPost"]),
                ("conferenceName", &["conferencePaper"]),
                ("dictionaryTitle", &["dictionaryEntry"]),
                ("encyclopediaTitle", &["encyclopediaArticle"]),
                ("committee", &["hearing"]),
                ("forumTitle", &["forumPost"]),
                ("websiteTitle", &["webpage"]),
                ("programTitle", &["radioBroadcast", "tvBroadcast"]),
                ("meetingName", &["presentation"]),
                ("seriesTitle", &["computerProgram", "map", "report"]),
                ("series", &["book"]),
                ("publicationTitle", &["journalArticle", "magazineArticle", "newspaperArticle"]),
            ],
        ),
    ),
    ("T3", by(None, &[("legislativeBody", &["hearing", "bill"]), ("series", &["bookSection", "conferencePaper"]), ("seriesTitle", &["audioRecording"])])),
    (
        "A1",
        by(
            Some("creators/author"),
            &[
                ("creators/artist", &["artwork"]),
                ("creators/cartographer", &["map"]),
                ("creators/composer", &["audioRecording"]),
                ("creators/director", &["film", "radioBroadcast", "tvBroadcast", "videoRecording"]),
                ("creators/interviewee", &["interview"]),
                ("creators/inventor", &["patent"]),
                ("creators/podcaster", &["podcast"]),
                ("creators/programmer", &["computerProgram"]),
            ],
        ),
    ),
    (
        "A2",
        by(
            None,
            &[
                ("creators/sponsor", &["bill"]),
                ("creators/performer", &["audioRecording"]),
                ("creators/presenter", &["presentation"]),
                ("creators/interviewer", &["interview"]),
                ("creators/editor", &["journalArticle", "bookSection", "conferencePaper", "dictionaryEntry", "document", "encyclopediaArticle"]),
                ("creators/seriesEditor", &["book"]),
                ("creators/recipient", &["email", "instantMessage", "letter"]),
                ("reporter", &["case"]),
                ("issuingAuthority", &["patent"]),
            ],
        ),
    ),
    (
        "A3",
        by(
            None,
            &[
                ("creators/cosponsor", &["bill"]),
                ("creators/producer", &["film", "tvBroadcast", "videoRecording", "radioBroadcast"]),
                ("creators/editor", &["book"]),
                ("creators/seriesEditor", &["bookSection", "conferencePaper", "dictionaryEntry", "encyclopediaArticle", "map", "report"]),
            ],
        ),
    ),
    ("A4", by(Some("creators/translator"), &[("creators/counsel", &["case"]), ("creators/contributor", &["conferencePaper", "film"])])),
    ("U1", by(None, &[("filingDate", &["patent"]), ("creators/castMember", &["radioBroadcast", "tvBroadcast", "videoRecording"]), ("scale", &["map"]), ("place", &["conferencePaper"])])),
    ("U2", by(None, &[("issueDate", &["patent"]), ("creators/bookAuthor", &["bookSection"]), ("creators/commenter", &["blogPost"])])),
    ("U3", by(None, &[("artworkSize", &["artwork"]), ("proceedingsTitle", &["conferencePaper"]), ("country", &["patent"])])),
    ("U4", by(None, &[("creators/wordsBy", &["audioRecording"]), ("creators/attorneyAgent", &["patent"]), ("genre", &["film"])])),
    ("U5", by(None, &[("references", &["patent"]), ("audioRecordingFormat", &["audioRecording", "radioBroadcast"]), ("videoRecordingFormat", &["film", "tvBroadcast", "videoRecording"])])),
    ("U6", by(None, &[("legalStatus", &["patent"])])),
    ("PP", Map::By { default: Some("place"), exclude: &["conferencePaper"], types: &[] }),
    ("FD", by(Some("date"), &[("dateEnacted", &["statute"]), ("dateDecided", &["case"]), ("issueDate", &["patent"])])),
    ("ED", by(Some("edition"), &[("session", &["bill", "hearing", "statute"]), ("version", &["computerProgram"])])),
    ("LA", by(Some("language"), &[("programmingLanguage", &["computerProgram"])])),
    (
        "CL",
        by(
            None,
            &[
                ("billNumber", &["bill"]),
                ("system", &["computerProgram"]),
                ("documentNumber", &["hearing"]),
                ("applicationNumber", &["patent"]),
                ("publicLawNumber", &["statute"]),
                ("episodeNumber", &["podcast", "radioBroadcast", "tvBroadcast"]),
                ("manuscriptType", &["manuscript"]),
                ("mapType", &["map"]),
                ("reportType", &["report"]),
                ("thesisType", &["thesis"]),
                ("websiteType", &["blogPost", "webpage"]),
                ("postType", &["forumPost"]),
                ("letterType", &["letter"]),
                ("interviewMedium", &["interview"]),
                ("presentationType", &["presentation"]),
                ("artworkMedium", &["artwork"]),
                ("audioFileType", &["podcast"]),
            ],
        ),
    ),
    (
        "PB",
        by(
            Some("publisher"),
            &[
                ("label", &["audioRecording"]),
                ("court", &["case"]),
                ("distributor", &["film"]),
                ("assignee", &["patent"]),
                ("institution", &["report"]),
                ("university", &["thesis"]),
                ("company", &["computerProgram"]),
                ("studio", &["videoRecording"]),
                ("network", &["radioBroadcast", "tvBroadcast"]),
            ],
        ),
    ),
    ("YR", by(Some("date"), &[("dateEnacted", &["statute"]), ("dateDecided", &["case"]), ("issueDate", &["patent"])])),
    ("SN", by(Some("ISBN"), &[("ISSN", &["journalArticle", "magazineArticle", "newspaperArticle"]), ("patentNumber", &["patent"]), ("reportNumber", &["report"])])),
    ("SP", by(Some("pages"), &[("codePages", &["bill"]), ("numPages", &["book", "thesis", "manuscript"]), ("firstPage", &["case"]), ("runningTime", &["film"])])),
    ("VO", Map::By { default: Some("volume"), exclude: &["patent"], types: &[("codeNumber", &["statute"]), ("codeVolume", &["bill"]), ("reporterVolume", &["case"])] }),
];

/// `degenerateImportFieldMap`: looked at only when `fieldMap` has nothing for the tag and type.
const FALLBACK: &[(&str, Map)] = &[
    ("OP", Map::All("pages")),
    ("JF", Map::All("publicationTitle")),
    ("JO", by(Some("journalAbbreviation"), &[("conferenceName", &["conferencePaper"])])),
    ("T2", Map::All("backupPublicationTitle")),
    ("T3", by(None, &[("series", &["book"])])),
];

/// `TagMapper.getFields(itemType, tag)[0]`.
fn field_for(ty: &str, tag: &str) -> Option<&'static str> {
    let one = |table: &'static [(&'static str, Map)]| -> Option<&'static str> {
        match &table.iter().find(|(t, _)| *t == tag)?.1 {
            Map::All(f) => Some(f),
            Map::By { default, exclude, types } => types.iter().rev().find(|(_, ts)| ts.contains(&ty)).map(|(f, _)| *f).or_else(|| default.filter(|_| !exclude.contains(&ty))),
        }
    };
    one(FIELDS).or_else(|| one(FALLBACK))
}

/// What the translator keeps on the item only until it is finished.
#[derive(Default)]
struct Held {
    publication_title: Option<String>,
    num_pages: Option<String>,
    end_page: Option<String>,
    /// The field `YR` is for, and its date.
    date: Option<(&'static str, String)>,
    unknown: Vec<String>,
}

/// A value for `applyValue`.
enum Value {
    Text(String),
    Creator(Creator),
    Tags(Vec<String>),
    Note(String),
    Link(Attachment),
}

/// `dateRWtoZotero`: `2005/05/15/part` as `part May 15, 2005`; unknown parts given as 0 drop
/// what follows them. A date without a slash is kept as it is.
fn rw_date(rw: &str) -> String {
    static SLASH: OnceLock<Regex> = OnceLock::new();
    // `\s*\/\s*(?:0*(?=\d))?`: after a slash, leading zeros go too (one digit always stays).
    let parts: Vec<&str> = re(&SLASH, r"\s*/\s*").split(rw).enumerate().map(|(i, p)| if i > 0 && p.trim_start_matches('0').starts_with(|c: char| c.is_ascii_digit()) { p.trim_start_matches('0') } else { p }).collect();
    if parts.len() == 1 {
        return rw.to_string();
    }
    let mut known = 0;
    while known < 3 && parts.get(known).is_some_and(|p| js_parse_int(p).is_some_and(|n| n != 0)) {
        known += 1;
    }
    let part = |i: usize| if i < known { parts.get(i).copied() } else { None };
    let month = part(1).and_then(js_parse_int).and_then(|m| usize::try_from(m - 1).ok());
    format_date(part(0), month, part(2), parts.get(3).copied())
}

/// JavaScript's `parseInt(s, 10)`: leading white space, a sign, then digits; `None` for NaN.
fn js_parse_int(s: &str) -> Option<i64> {
    let s = s.trim_start();
    let (neg, digits) = match s.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, s.trim_prefix('+')),
    };
    let end = digits.find(|c: char| !c.is_ascii_digit()).unwrap_or(digits.len());
    let n: i64 = digits.get(..end).filter(|d| !d.is_empty())?.parse().ok()?;
    Some(if neg { -n } else { n })
}

/// `processTag` and `applyValue`.
fn process(item: &mut Item, held: &mut Held, f: &Field) {
    let tag = f.tag.as_str();
    let raw = format!("{tag} {}", f.value);
    let value = f.value.trim();
    let Some(field) = field_for(&item.item_type, tag) else {
        if !value.is_empty() {
            held.unknown.push(raw);
        }
        return;
    };
    if value.is_empty() {
        return;
    }
    let (field, sub): (&'static str, &'static str) = field.split_once('/').unwrap_or((field, ""));
    let mut value = if tag == "NO" || tag == "AB" { value.to_string() } else { unescape_html(value) };
    match tag {
        "NO" => {
            if item.get("title") == Some(value.as_str()) {
                return;
            }
            static TAG: OnceLock<Regex> = OnceLock::new();
            if !re(&TAG, r"<[^>]+>").is_match(&value) {
                value = format!("<p>{}</p>", value.replace("\n\n", "</p><p>").replace('\n', "<br/>").replace('\t', "&nbsp;&nbsp;&nbsp;&nbsp;").replace("  ", "&nbsp;&nbsp;"));
            }
        }
        "OP" => {
            match item.get("pages").map(str::to_string) {
                Some(p) if !p.contains('-') => item.set("pages", Some(format!("{p}-{value}"))),
                Some(_) => held.num_pages = Some(value),
                // Kept for when SP comes after OP.
                None => held.end_page = Some(value),
            }
            return;
        }
        "YR" => {
            held.date = Some((field, rw_date(&value)));
            return;
        }
        _ => {}
    }
    let value = match field {
        "backupPublicationTitle" => {
            held.publication_title = Some(value);
            return;
        }
        "creators" => {
            static COMMA: OnceLock<Regex> = OnceLock::new();
            let mut parts = re(&COMMA, r"\s*,\s*").split(&value);
            let last = parts.next().map(str::to_string);
            let first = parts.next().map(str::to_string);
            Value::Creator(Creator::person(first, last, sub))
        }
        "date" | "accessDate" | "filingDate" | "issueDate" | "dateEnacted" | "dateDecided" => Value::Text(rw_date(&value)),
        "tags" => {
            // New lines or semicolons; commas are left to the end.
            static SEP: OnceLock<Regex> = OnceLock::new();
            let mut tags: Vec<String> = re(&SEP, r"\s*(?:[\r\n]+\s*)+|\s*(?:;\s*)+").split(&value).map(str::to_string).collect();
            if tags.first().is_some_and(String::is_empty) {
                tags.remove(0);
            }
            if tags.last().is_some_and(String::is_empty) {
                tags.pop();
            }
            if tags.is_empty() {
                return;
            }
            Value::Tags(tags)
        }
        "notes" => Value::Note(value),
        "attachments" => {
            static DOMAIN: OnceLock<Regex> = OnceLock::new();
            let domain = re(&DOMAIN, r"(?i)^https?://([^/]+)").captures(&value).and_then(|m| m.get(1)).map_or_default(|d| format!("{} ", d.as_str()));
            Value::Link(Attachment { title: format!("{domain}Link"), path: value, mime_type: Some("text/html".into()) })
        }
        _ => Value::Text(value),
    };
    match value {
        Value::Creator(c) => item.creators.push(c),
        Value::Tags(t) => item.tags.extend(t),
        Value::Note(n) => item.notes.push(n),
        Value::Link(a) => item.attachments.push(a),
        Value::Text(v) => {
            if !field_valid(field, &item.item_type) {
                held.unknown.push(raw);
                return;
            }
            match item.get(field) {
                // A second, different value is kept in a note.
                Some(have) if have != v => item.notes.push(raw),
                Some(_) => {}
                None => item.set(field, Some(v)),
            }
        }
    }
}

/// `completeItem`.
fn complete(item: &mut Item, held: Held) {
    if let Some(t) = held.publication_title
        && !item.has("publicationTitle")
    {
        item.set("publicationTitle", Some(t));
    }
    if let Some(n) = held.num_pages
        && !item.has("numPages")
    {
        item.set("numPages", Some(n));
    }
    if let Some(end) = held.end_page {
        match item.get("pages").map(str::to_string) {
            None => item.set("pages", Some(end)),
            Some(p) if !p.contains('-') => item.set("pages", Some(format!("{p}-{end}"))),
            Some(_) => {
                if !item.has("numPages") {
                    item.set("numPages", Some(end));
                }
            }
        }
    }
    if let Some((field, v)) = held.date {
        match item.get(field).map(str::to_string) {
            None => item.set(field, Some(v)),
            // The free-form date often lacks the year: taken from YR.
            Some(have) if !have.as_bytes().windows(4).any(|w| w.iter().all(u8::is_ascii_digit)) => item.set(field, Some(format!("{have} {v}"))),
            Some(_) => {}
        }
    }
    if let Some(doi) = item.get("DOI") {
        let clean = clean_doi(doi);
        item.set("DOI", clean);
    }
    if !item.has("publicationTitle")
        && let Some(j) = item.get("journalAbbreviation").map(str::to_string)
    {
        item.set("publicationTitle", Some(j));
    }
    if !item.has("title")
        && let Some(s) = item.get("shortTitle").map(str::to_string)
    {
        item.set("title", Some(s));
    }
    // One keyword: perhaps several with commas.
    if let [one] = item.tags.as_slice() {
        static COMMA: OnceLock<Regex> = OnceLock::new();
        let mut tags: Vec<String> = re(&COMMA, r"\s*(?:,\s*)+").split(one).map(str::to_string).collect();
        if tags.first().is_some_and(String::is_empty) {
            tags.remove(0);
        }
        if tags.last().is_some_and(String::is_empty) {
            tags.pop();
        }
        item.tags = tags;
    }
    if !held.unknown.is_empty() {
        let mut note = "The following values have no corresponding Zotero field:<br/>".to_string();
        for raw in &held.unknown {
            note.push_str(raw);
            note.push_str("<br/>");
        }
        item.notes.push(note.trim().to_string());
    }
}

/// Every record, from its `RT` on (what comes before the first is a legend); a journal article
/// when its type isn't one RefWorks names.
pub fn read(text: &str) -> Vec<Result<Item, String>> {
    tagged::read(text, &GRAMMAR)
        .into_iter()
        .filter(|record| record.first().is_some_and(|f| f.tag == "RT"))
        .map(|record| {
            let rt = record.first().map(|f| f.value.trim()).unwrap_or_default();
            let ty = TYPES.iter().find(|(n, _)| *n == rt).map_or("journalArticle", |(_, t)| t);
            let mut item = Item::new(ty);
            item.source = tagged::source(&record);
            let mut held = Held::default();
            for f in record.iter().skip(1) {
                process(&mut item, &mut held, f);
            }
            complete(&mut item, held);
            Ok(item)
        })
        .collect()
}
