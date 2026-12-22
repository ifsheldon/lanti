//! EndNote XML (`<xml><records><record><ref-type name="Journal Article">17</ref-type>…`):
//! EndNote's own XML export, which Mendeley, Papers and others write too.
//!
//! A port of both halves of Zotero's "Endnote XML" translator (`Endnote XML.js`), by
//! Sebastian Karcher, part of Zotero, licensed under the GNU Affero General Public License,
//! version 3 or later. Left out: the tag `_EndnoteXML import` on the note of values with no
//! field (notes carry no tags here). One fix: ref-type number 45 (Online Database) is a web
//! page; the translator spells the type `wepage`, which isn't one, so every field of such a
//! record went into that note.

use crate::item::{Attachment, Item, clean_author, field_valid, trim_internal};
use crate::pattern::re;
use crate::xml::{self, N};
use crate::{Format, Reader, Source};
use regex::Regex;
use std::sync::OnceLock;

pub const FORMAT: Format = Format { id: "endnote-xml", name: "EndNote XML", extensions: &["xml"], detect, reader: Reader::Text(read) };

/// `detectImport`: any XML with a `record` holding a `ref-type`. Ours looks for the `ref-type`
/// tag in the first 64 KB instead of parsing the file; the root `xml` that EndNote writes with
/// `records` under it is the signature.
fn detect(src: &Source) -> u8 {
    let Some(text) = src.text else { return 0 };
    let Some(root) = xml::root(text) else { return 0 };
    let head = text.get(..text.floor_char_boundary(64 * 1024)).unwrap_or_default();
    if !head.contains("<ref-type") || !head.contains("<record>") {
        return 0;
    }
    if root.name == "xml" && head.contains("<records>") { 95 } else { 70 }
}

/// `processItemType`: the name of the ref-type, as EndNote 7 and Mendeley write it.
const TYPE_NAMES: &[(&str, &str)] = &[
    ("Artwork", "artwork"),
    ("Audiovisual Material", "videoRecording"),
    ("Bill", "bill"),
    ("Book Section", "bookSection"),
    ("Book", "book"),
    ("Case", "case"),
    ("Catalog", "book"),
    ("Computer Program", "computerProgram"),
    ("Conference Proceedings", "conferencePaper"),
    ("Web Page", "webpage"),
    ("Generic", "document"),
    ("Hearing", "hearing"),
    ("Journal Article", "journalArticle"),
    ("Magazine Article", "magazineArticle"),
    ("Map", "map"),
    ("Film or Broadcast", "film"),
    ("Newspaper Article", "newspaperArticle"),
    ("Pamphlet", "manuscript"),
    ("Patent", "patent"),
    ("Personal Communication", "letter"),
    ("Report", "report"),
    ("Edited Book", "book"),
    ("Statute", "statute"),
    ("Thesis", "thesis"),
    ("Unpublished Work", "manuscript"),
    ("Manuscript", "manuscript"),
    ("Figure", "artwork"),
    ("Chart or Table", "artwork"),
    ("Equation", "artwork"),
    ("Electronic Article", "journalArticle"),
    ("Electronic Book", "book"),
    ("Online Database", "webpage"),
    ("Government Document", "bill"),
    ("Conference Paper", "presentation"),
    ("Online Multimedia", "webpage"),
    ("Classical Work", "book"),
    ("Legal Rule or Regulation", "report"),
    ("Ancient Text", "book"),
    ("Dictionary", "dictionaryEntry"),
    ("Encyclopedia", "encyclopediaArticle"),
    ("Grant", "report"),
    ("Aggregated Database", "webpage"),
    ("Blog", "blogPost"),
    ("Serial", "book"),
    ("Standard", "report"),
    ("Dataset", "report"),
    ("Electronic Book Section", "bookSection"),
    ("Music", "audioRecording"),
];

/// `processNumberType`: the ref-type's number, when its name is missing or unknown.
const TYPE_NUMBERS: &[(&str, &str)] = &[
    ("2", "artwork"),
    ("3", "videoRecording"),
    ("4", "bill"),
    ("5", "bookSection"),
    ("6", "book"),
    ("7", "case"),
    ("8", "book"),
    ("9", "computerProgram"),
    ("10", "conferencePaper"),
    ("12", "webpage"),
    ("13", "document"),
    ("14", "hearing"),
    ("17", "journalArticle"),
    ("19", "magazineArticle"),
    ("20", "map"),
    ("21", "film"),
    ("23", "newspaperArticle"),
    ("24", "manuscript"),
    ("25", "patent"),
    ("26", "letter"),
    ("27", "report"),
    ("28", "book"),
    ("31", "statute"),
    ("32", "thesis"),
    ("34", "manuscript"),
    ("36", "manuscript"),
    ("37", "artwork"),
    ("38", "artwork"),
    ("39", "artwork"),
    ("43", "journalArticle"),
    ("44", "book"),
    ("45", "webpage"),
    ("46", "bill"),
    ("47", "conferencePaper"),
    ("48", "webpage"),
    ("49", "book"),
    ("50", "report"),
    ("51", "book"),
    ("52", "dictionaryEntry"),
    ("53", "encyclopediaArticle"),
    ("54", "report"),
    ("55", "webpage"),
    ("56", "blogPost"),
    ("57", "book"),
    ("58", "report"),
    ("59", "report"),
    ("60", "bookSection"),
    ("61", "audioRecording"),
];

/// One entry of `fieldMap`: a field for every type, or a field per type list with an optional
/// default and types the default skips (`__exclude`).
enum Map {
    All(&'static str),
    ByType { default: Option<&'static str>, exclude: &'static [&'static str], by_type: &'static [(&'static str, &'static [&'static str])] },
}

const fn by(by_type: &'static [(&'static str, &'static [&'static str])]) -> Map {
    Map::ByType { default: None, exclude: &[], by_type }
}

const fn by_or(default: &'static str, by_type: &'static [(&'static str, &'static [&'static str])]) -> Map {
    Map::ByType { default: Some(default), exclude: &[], by_type }
}

/// `fieldMap`, in its order (the first type list holding the type wins).
const FIELD_MAP: &[(&str, Map)] = &[
    ("abstract", Map::All("abstractNote")),
    ("call-num", Map::All("callNumber")),
    ("electronic-resource-num", Map::All("DOI")),
    ("remote-database-name", Map::All("libraryCatalog")),
    ("abbr-1", Map::All("journalAbbreviation")),
    ("short-title", Map::All("shortTitle")),
    ("full-title", Map::All("publicationTitle")),
    ("language", Map::All("language")),
    ("access-date", Map::All("accessDate")),
    ("title", by_or("title", &[("subject", &["email"]), ("caseName", &["case"]), ("nameOfAct", &["statute"])])),
    (
        "secondary-title",
        by(&[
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
            ("reporter", &["case"]),
            ("publicationTitle", &["journalArticle", "magazineArticle", "newspaperArticle"]),
        ]),
    ),
    ("tertiary-title", by(&[("legislativeBody", &["hearing", "bill"]), ("series", &["bookSection", "conferencePaper"]), ("seriesTitle", &["audioRecording"])])),
    (
        "authors",
        by_or(
            "author",
            &[
                ("artist", &["artwork"]),
                ("cartographer", &["map"]),
                ("composer", &["audioRecording"]),
                ("director", &["film", "radioBroadcast", "tvBroadcast", "videoRecording"]),
                ("interviewee", &["interview"]),
                ("inventor", &["patent"]),
                ("podcaster", &["podcast"]),
                ("programmer", &["computerProgram"]),
            ],
        ),
    ),
    (
        "secondary-authors",
        by(&[
            ("sponsor", &["bill"]),
            ("performer", &["audioRecording"]),
            ("presenter", &["presentation"]),
            ("interviewer", &["interview"]),
            ("editor", &["journalArticle", "bookSection", "conferencePaper", "dictionaryEntry", "document", "encyclopediaArticle"]),
            ("seriesEditor", &["book", "report"]),
            ("recipient", &["email", "instantMessage", "letter"]),
            ("issuingAuthority", &["patent"]),
        ]),
    ),
    (
        "tertiary-authors",
        by(&[
            ("cosponsor", &["bill"]),
            ("producer", &["film", "tvBroadcast", "videoRecording", "radioBroadcast"]),
            ("editor", &["book"]),
            ("seriesEditor", &["bookSection", "conferencePaper", "dictionaryEntry", "encyclopediaArticle", "map"]),
        ]),
    ),
    ("subsidiary-authors", by_or("translator", &[("counsel", &["case"]), ("castMember", &["radioBroadcast", "tvBroadcast", "videoRecording"]), ("contributor", &["conferencePaper", "film"])])),
    (
        "work-type",
        by(&[
            ("manuscriptType", &["manuscript"]),
            ("websiteType", &["webpage"]),
            ("genre", &["film"]),
            ("postType", &["forumPost"]),
            ("letterType", &["letter"]),
            ("mapType", &["map"]),
            ("presentationType", &["presentation"]),
            ("reportType", &["report"]),
            ("thesisType", &["thesis"]),
        ]),
    ),
    ("custom1", by(&[("filingDate", &["patent"]), ("scale", &["map"]), ("place", &["conferencePaper"])])),
    ("custom2", by(&[("issueDate", &["patent"])])),
    ("custom3", by(&[("artworkSize", &["artwork"]), ("proceedingsTitle", &["conferencePaper"]), ("runningTime", &["videoRecording"]), ("country", &["patent"])])),
    ("custom4", by(&[("creators/attorneyAgent", &["patent"]), ("genre", &["film"])])),
    ("custom5", by(&[("references", &["patent"]), ("audioRecordingFormat", &["audioRecording", "radioBroadcast"]), ("videoRecordingFormat", &["film", "tvBroadcast", "videoRecording"])])),
    ("custom6", by(&[("legalStatus", &["patent"])])),
    ("pub-location", Map::ByType { default: Some("place"), exclude: &["conferencePaper"], by_type: &[] }),
    ("pub-dates", by_or("date", &[("dateEnacted", &["statute"]), ("dateDecided", &["case"]), ("issueDate", &["patent"])])),
    ("edition", by_or("edition", &[("session", &["bill", "hearing", "statute"]), ("version", &["computerProgram"])])),
    ("issue", by_or("issue", &[("numberOfVolumes", &["bookSection"])])),
    (
        "misc1",
        by(&[
            ("seriesNumber", &["book"]),
            ("billNumber", &["bill"]),
            ("system", &["computerProgram"]),
            ("documentNumber", &["hearing"]),
            ("applicationNumber", &["patent"]),
            ("publicLawNumber", &["statute"]),
            ("episodeNumber", &["podcast", "radioBroadcast", "tvBroadcast"]),
        ]),
    ),
    (
        "misc2",
        by(&[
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
        ]),
    ),
    ("num-vols", Map::ByType { default: Some("numberOfVolumes"), exclude: &["bookSection"], by_type: &[] }),
    ("orig-pub", by(&[("history", &["hearing", "statute", "bill", "case"]), ("priorityNumbers", &["patent"])])),
    (
        "publisher",
        by_or(
            "publisher",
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
    ("year", by_or("date", &[("dateEnacted", &["statute"]), ("dateDecided", &["case"]), ("issueDate", &["patent"])])),
    ("section", Map::ByType { default: Some("section"), exclude: &["case"], by_type: &[] }),
    ("isbn", by_or("ISBN", &[("ISSN", &["journalArticle", "magazineArticle", "newspaperArticle"]), ("patentNumber", &["patent"]), ("reportNumber", &["report"])])),
    ("pages", by_or("pages", &[("codePages", &["bill"]), ("numPages", &["book", "thesis", "manuscript"]), ("firstPage", &["case"]), ("runningTime", &["film"])])),
    ("number", by(&[("seriesNumber", &["bookSection", "book"]), ("issue", &["journalArticle", "magazineArticle"]), ("docketNumber", &["case"]), ("artworkSize", &["artwork"])])),
    ("volume", Map::ByType { default: Some("volume"), exclude: &["patent", "webpage"], by_type: &[("codeNumber", &["statute"]), ("codeVolume", &["bill"]), ("reporterVolume", &["case"])] }),
];

/// `getField`: the Zotero field (or `creators/<type>`) an EndNote element goes to for a type.
fn get_field(field: &str, ty: &str) -> Option<&'static str> {
    let (_, map) = FIELD_MAP.iter().find(|(f, _)| *f == field)?;
    match map {
        Map::All(z) => Some(z),
        Map::ByType { default, exclude, by_type } => by_type.iter().find(|(_, types)| types.contains(&ty)).map(|(z, _)| *z).or_else(|| if exclude.contains(&ty) { None } else { *default }),
    }
}

/// `htmlify`: the text of an element, its `<style face="italic">` children as Zotero's rich
/// text (`<i>`, `<b>`, `<sup>`, `<sub>`; `<u>` too in notes). As in the translator, an element
/// with styled children keeps only their text, not text between them.
fn htmlify(node: N, note: bool) -> String {
    let mut kids = node.children();
    if let (Some(only), None) = (kids.next(), kids.next())
        && only.is_text()
    {
        return xml::text(node);
    }
    let tag = |f: &str| -> Option<&'static str> {
        match f {
            "italic" => Some("i"),
            "bold" => Some("b"),
            "superscript" => Some("sup"),
            "subscript" => Some("sub"),
            "underline" if note => Some("u"),
            _ => None,
        }
    };
    let mut out = String::new();
    let mut formatting: Vec<&str> = Vec::new();
    for child in xml::elements(node) {
        let face: Vec<&str> = child.attribute("face").map_or_default(|f| f.split_whitespace().filter(|f| tag(f).is_some()).collect());
        let mut closing = Vec::new();
        formatting.retain(|f| {
            let keep = face.contains(f);
            if !keep {
                closing.extend(tag(f));
            }
            keep
        });
        closing.reverse();
        push_tags(&mut out, &closing, true);
        let mut opening = Vec::new();
        for f in &face {
            if !formatting.contains(f) {
                opening.extend(tag(f));
                formatting.push(f);
            }
        }
        push_tags(&mut out, &opening, false);
        out.push_str(&xml::text(child));
    }
    let closing: Vec<&str> = formatting.iter().rev().filter_map(|f| tag(f)).collect();
    push_tags(&mut out, &closing, true);
    out
}

/// `<a><b>` or `</a></b>`.
fn push_tags(out: &mut String, tags: &[&str], close: bool) {
    for t in tags {
        out.push_str(if close { "</" } else { "<" });
        out.push_str(t);
        out.push('>');
    }
}

/// `processField`.
fn process_field(node: N, keep_newlines: bool, note: bool) -> String {
    if xml::text(node).is_empty() {
        return String::new();
    }
    let content = htmlify(node, note);
    if keep_newlines { content } else { trim_internal(&content) }
}

fn add_extra(item: &mut Item, line: &str) {
    let extra = format!("{}{line}\n", item.get("extra").unwrap_or_default());
    item.set("extra", Some(extra));
}

/// One `record`.
fn record(record: N) -> Item {
    let ref_types: Vec<N> = xml::descendants(record, "ref-type").collect();
    let names = ref_types.iter().filter_map(|n| n.attribute("name")).collect::<Vec<_>>().join(", ");
    let numbers = ref_types.iter().map(|n| xml::text(*n)).collect::<Vec<_>>().join(", ");
    let ty = TYPE_NAMES.iter().find(|(n, _)| *n == names).or_else(|| TYPE_NUMBERS.iter().find(|(n, _)| *n == numbers)).map_or("journalArticle", |(_, t)| *t);
    let mut item = Item::new(ty);
    item.source = xml::leaves(record);
    let mut notecache: Vec<String> = Vec::new();
    for node in xml::elements(record) {
        let qname = xml::qualified_name(node);
        let field = qname.as_str();
        if let Some(zfield) = get_field(field, ty) {
            if let Some(kind) = zfield.strip_prefix("creators/") {
                item.creators.push(clean_author(&xml::text(node), kind, false));
            } else if field_valid(zfield, ty) {
                if zfield == "abstractNote" {
                    item.set(zfield, Some(process_field(node, true, false).replace("\r\n", "\n").replace('\r', "\n")));
                } else {
                    item.set(zfield, Some(process_field(node, false, false)));
                }
            } else {
                notecache.push(format!("{field}: {}", process_field(node, false, false)));
            }
            continue;
        }
        match field {
            "titles" | "periodical" | "alt-periodical" => {
                for sub in xml::elements(node) {
                    let subname = xml::qualified_name(sub);
                    match get_field(&subname, ty) {
                        Some(z) if field_valid(z, ty) => item.set(z, Some(process_field(sub, false, false))),
                        Some(_) => notecache.push(format!("{field}: {}", process_field(sub, false, false))),
                        None => notecache.push(format!("{subname}: {}", process_field(sub, false, false))),
                    }
                }
            }
            "contributors" => {
                for sub in xml::elements(node) {
                    let subname = xml::qualified_name(sub);
                    match get_field(&subname, ty) {
                        Some(kind) => {
                            for a in xml::descendants(sub, "author") {
                                item.creators.push(clean_author(&xml::text(a), kind, true));
                            }
                        }
                        None => notecache.push(format!("{subname}: {}", process_field(sub, false, false))),
                    }
                }
            }
            "dates" => {
                let date = xml::descendants(node, "pub-dates").next();
                let year = xml::descendants(node, "year").next();
                match (date, year) {
                    // The translator throws on a `pub-dates` with no `date` in it; the year
                    // stands alone instead.
                    (Some(d), Some(y)) => {
                        let year = xml::text(y).trim().to_string();
                        match xml::descendants(d, "date").next() {
                            Some(dd) => {
                                let date = xml::text(dd).trim().to_string();
                                static YEAR: OnceLock<Regex> = OnceLock::new();
                                item.set("date", Some(if re(&YEAR, r"\d{4}").is_match(&date) { date } else { format!("{date} {year}") }));
                            }
                            None => item.set("date", Some(year)),
                        }
                    }
                    (Some(d), None) => item.set("date", d.first_child().map(xml::text)),
                    (None, Some(y)) => item.set("date", Some(xml::text(y))),
                    (None, None) => {
                        let t = xml::text(node);
                        if !t.trim().is_empty() {
                            notecache.push(format!("copyright-dates: {t}"));
                        }
                    }
                }
            }
            "notes" | "research-notes" => {
                static PARAS: OnceLock<Regex> = OnceLock::new();
                static LINES: OnceLock<Regex> = OnceLock::new();
                // `(?:\r\n|\r(?!\n)|\n){2,}`: no look-ahead here, and `\r` alone is a line end
                // only where `\r\n` isn't, which `\r\n|\r|\n` already gives by trying `\r\n` first.
                let text = process_field(node, true, true);
                let paras = re(&PARAS, r"(?:\r\n|\r|\n){2,}").split(&text).collect::<Vec<_>>().join("</p><p>");
                item.notes.push(format!("<p>{}</p>", re(&LINES, r"[\r\n]+").replace_all(&paras, "<br/>")));
            }
            "keywords" => item.tags.extend(xml::elements(node).map(|k| xml::text(k).trim().to_string())),
            "urls" => {
                for sub in xml::elements(node) {
                    let mime = match sub.tag_name().name() {
                        "text-urls" | "related-urls" => "text/html",
                        "web-urls" => "url",
                        "pdf-urls" => "application/pdf",
                        _ => "",
                    };
                    for u in xml::elements(sub) {
                        let path = xml::text(u);
                        if path.is_empty() {
                            continue;
                        }
                        static INTERNAL: OnceLock<Regex> = OnceLock::new();
                        static DIR: OnceLock<Regex> = OnceLock::new();
                        static EXT: OnceLock<Regex> = OnceLock::new();
                        let path = re(&INTERNAL, r"(?i)^internal-pdf://").replace(&path, "PDF/").trim().to_string();
                        let name = re(&DIR, r".+/").replace(&path, "");
                        let title = re(&EXT, r"\.[^.]+$").replace(&name, "").into_owned();
                        if mime == "url" {
                            item.set("url", Some(xml::text(sub)));
                        } else {
                            item.attachments.push(Attachment { title, path, mime_type: Some(mime.to_string()).filter(|m| !m.is_empty()) });
                        }
                    }
                }
            }
            f if (f.contains("custom2") || f.contains("custom3") || f.contains("custom7")) && matches!(ty, "book" | "bookSection" | "journalArticle") => {
                static PMC: OnceLock<Regex> = OnceLock::new();
                if let Some(m) = re(&PMC, r"(?i)PMC\d+").find(&xml::text(node)) {
                    add_extra(&mut item, &format!("PMCID: {}", m.as_str()));
                }
            }
            // Zotero keeps it as a line of `extra`, where it kept citation keys before they had a
            // field; one that looks like a key goes to the field now.
            "label" => {
                let label = xml::text(node).trim().to_string();
                if label.contains(|c: char| c.is_alphabetic()) && label.contains(|c: char| c.is_ascii_digit()) && !label.contains(|c: char| c.is_whitespace() || ",{}()\"=#%\\".contains(c)) {
                    item.set("citationKey", Some(label));
                } else {
                    add_extra(&mut item, &format!("Citation Key: {label}"));
                }
            }
            "database" | "source-app" | "rec-number" | "ref-type" | "foreign-keys" => {}
            _ => notecache.push(format!("{field}: {}", process_field(node, false, false))),
        }
    }
    if !notecache.is_empty() {
        item.notes.push(format!("The following values have no corresponding Zotero field:<br/>{}", notecache.join("<br/>")));
    }
    item
}

/// Every `record` in the file.
pub fn read(text: &str) -> Vec<Result<Item, String>> {
    let doc = match xml::parse_file(text) {
        Ok(d) => d,
        Err(e) => return vec![Err(e)],
    };
    xml::descendants(doc.root(), "record").map(|r| Ok(record(r))).collect()
}

/// `exportItemType` and `exportRefNumber`; the types they leave out (a dataset, a standard, an
/// e-mail) as the nearest EndNote has.
const WRITE_TYPES: &[(&str, &str, &str)] = &[
    ("artwork", "Artwork", "2"),
    ("audioRecording", "Music", "61"),
    ("bill", "Bill", "4"),
    ("blogPost", "Blog", "56"),
    ("book", "Book", "6"),
    ("bookSection", "Book Section", "5"),
    ("case", "Case", "7"),
    ("computerProgram", "Computer Program", "9"),
    ("conferencePaper", "Conference Proceedings", "10"),
    ("dataset", "Dataset", "59"),
    ("dictionaryEntry", "Dictionary", "52"),
    ("document", "Generic", "13"),
    ("email", "Personal Communication", "26"),
    ("encyclopediaArticle", "Encyclopedia", "53"),
    ("film", "Film or Broadcast", "21"),
    ("forumPost", "Web Page", "12"),
    ("hearing", "Hearing", "14"),
    ("instantMessage", "Personal Communication", "26"),
    ("interview", "Personal Communication", "26"),
    ("journalArticle", "Journal Article", "17"),
    ("letter", "Personal Communication", "26"),
    ("magazineArticle", "Magazine Article", "19"),
    ("manuscript", "Manuscript", "36"),
    ("map", "Map", "20"),
    ("newspaperArticle", "Newspaper Article", "23"),
    ("patent", "Patent", "25"),
    ("podcast", "Film or Broadcast", "21"),
    ("preprint", "Electronic Article", "43"),
    ("presentation", "Conference Paper", "47"),
    ("radioBroadcast", "Film or Broadcast", "21"),
    ("report", "Report", "27"),
    ("standard", "Standard", "58"),
    ("statute", "Statute", "31"),
    ("thesis", "Thesis", "32"),
    ("tvBroadcast", "Film or Broadcast", "21"),
    ("videoRecording", "Audiovisual Material", "3"),
    ("webpage", "Web Page", "12"),
];

/// Text in XML; a line break as EndNote writes one.
fn escaped(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\r' if chars.peek() == Some(&'\n') => {}
            '\r' | '\n' => out.push_str("&#xD;"),
            '\t' => out.push(' '),
            c if c.is_control() || matches!(c, '\u{fffe}' | '\u{ffff}') => {}
            c => out.push(c),
        }
    }
    out
}

/// `convertZoteroMarkup`: a value with `<i>`, `<b>`, `<sup>`, `<sub>` as runs of text, each with
/// its style; without any, the text alone.
fn styled(s: &str) -> String {
    static TAG: OnceLock<Regex> = OnceLock::new();
    let tag = re(&TAG, r"</?(?:i|b|sup|sub)>");
    if !tag.is_match(s) {
        return escaped(s);
    }
    let mut out = String::new();
    let mut faces: Vec<&str> = Vec::new();
    let run = |out: &mut String, faces: &[&str], text: &str| {
        if !text.is_empty() {
            let face = if faces.is_empty() { "normal".to_string() } else { faces.join(" ") };
            out.push_str("<style face=\"");
            out.push_str(&face);
            out.push_str("\" font=\"default\" size=\"100%\">");
            out.push_str(&escaped(text));
            out.push_str("</style>");
        }
    };
    let mut at = 0;
    for m in tag.find_iter(s) {
        run(&mut out, &faces, s.get(at..m.start()).unwrap_or_default());
        let face = match m.as_str().trim_matches(|c| matches!(c, '<' | '>' | '/')) {
            "i" => "italic",
            "b" => "bold",
            "sup" => "superscript",
            _ => "subscript",
        };
        if m.as_str().starts_with("</") {
            faces.retain(|f| *f != face);
        } else {
            faces.push(face);
        }
        at = m.end();
    }
    run(&mut out, &faces, s.get(at..).unwrap_or_default());
    out
}

/// `<name>value</name>`, the value already XML; nothing for an empty one.
fn element(out: &mut String, name: &str, xml: &str) {
    if !xml.is_empty() {
        for part in ["<", name, ">", xml, "</", name, ">"] {
            out.push_str(part);
        }
    }
}

/// `doExport` for one item ([`Item::to_write`]): its `record`. The key is its `label`, and `extra`
/// is a note, for which the translator writes neither.
pub fn write(item: &Item) -> String {
    let ty = item.item_type.as_str();
    let (name, number) = WRITE_TYPES.iter().find(|(z, _, _)| *z == ty).map_or(("Generic", "13"), |(_, n, k)| (*n, *k));
    // What it will be read as: where its own type gives an element nothing, that one's fields may.
    let read_as = TYPE_NAMES.iter().find(|(n, _)| *n == name).map_or("document", |(_, z)| z);
    let mut done: Vec<&str> = Vec::new();
    let mut value = |element: &str| -> Option<String> {
        for z in [get_field(element, ty), get_field(element, read_as)].into_iter().flatten() {
            if !done.contains(&z)
                && let Some(v) = item.get(z).or_else(|| item.legacy(z))
            {
                done.push(z);
                return Some(v.to_string());
            }
        }
        None
    };
    let mut out = format!("<record><database name=\"Lanti\">Lanti</database><source-app name=\"Lanti\">Lanti</source-app><ref-type name=\"{name}\">{number}</ref-type>");
    let mut contributors = String::new();
    let mut written = vec![false; item.creators.len()];
    for group in ["authors", "secondary-authors", "tertiary-authors", "subsidiary-authors"] {
        let mut people = String::new();
        for kind in [get_field(group, ty), get_field(group, read_as)].into_iter().flatten() {
            for (c, w) in item.creators.iter().zip(&mut written).filter(|(c, w)| c.kind == kind && !**w) {
                let who = [c.last.as_deref(), c.first.as_deref()].into_iter().flatten().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ");
                element(&mut people, "author", &escaped(&who));
                *w = true;
            }
            if !people.is_empty() {
                break;
            }
        }
        element(&mut contributors, group, &people);
    }
    element(&mut out, "contributors", &contributors);
    let mut titles = String::new();
    for t in ["title", "secondary-title", "tertiary-title", "short-title"] {
        element(&mut titles, t, &value(t).map_or_default(|v| styled(&v)));
    }
    element(&mut out, "titles", &titles);
    let mut periodical = String::new();
    for t in ["full-title", "abbr-1"] {
        element(&mut periodical, t, &value(t).map_or_default(|v| styled(&v)));
    }
    element(&mut out, "periodical", &periodical);
    for f in ["pages", "volume", "number", "issue", "num-vols", "edition", "section"] {
        element(&mut out, f, &value(f).map_or_default(|v| styled(&v)));
    }
    element(&mut out, "keywords", &item.tags.iter().fold(String::new(), |mut s, t| {
        element(&mut s, "keyword", &escaped(t));
        s
    }));
    if let Some(d) = value("pub-dates") {
        let mut dates = String::new();
        element(&mut dates, "year", &escaped(&crate::item::str_to_date(&d).year.unwrap_or_default()));
        let d = crate::item::str_to_iso(&d).unwrap_or(d);
        element(&mut dates, "pub-dates", &format!("<date>{}</date>", escaped(&d)));
        element(&mut out, "dates", &dates);
    }
    for f in ["pub-location", "publisher", "orig-pub", "isbn", "call-num", "electronic-resource-num", "abstract"] {
        element(&mut out, f, &value(f).map_or_default(|v| styled(&v)));
    }
    element(&mut out, "label", &escaped(item.get("citationKey").unwrap_or_default()));
    element(&mut out, "notes", &escaped(&item.extra_with_ids()));
    // EndNote has one field for them.
    let notes: Vec<String> = item.notes.iter().map(|n| crate::item::unescape_html(n)).filter(|n| !n.is_empty()).collect();
    element(&mut out, "research-notes", &escaped(&notes.join("\n\n")));
    for f in ["work-type", "remote-database-name", "language"] {
        element(&mut out, f, &value(f).map_or_default(|v| styled(&v)));
    }
    let mut urls = String::new();
    let mut url = |group: &str, list: Vec<&str>| {
        let list = list.into_iter().fold(String::new(), |mut s, u| {
            element(&mut s, "url", &escaped(u));
            s
        });
        element(&mut urls, group, &list);
    };
    url("web-urls", item.get("url").into_iter().collect());
    let is_pdf = |a: &&Attachment| a.mime_type.as_deref() == Some("application/pdf");
    url("pdf-urls", item.attachments.iter().filter(is_pdf).map(|a| a.path.as_str()).collect());
    url("text-urls", item.attachments.iter().filter(|a| !is_pdf(a)).map(|a| a.path.as_str()).collect());
    element(&mut out, "urls", &urls);
    for f in ["access-date", "custom1", "custom2", "custom3", "custom5", "custom6", "misc1", "misc2"] {
        element(&mut out, f, &value(f).map_or_default(|v| styled(&v)));
    }
    out.push_str("</record>");
    out
}
