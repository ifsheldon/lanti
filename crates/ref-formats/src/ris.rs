//! RIS (`TY  - JOUR` … `ER  - `): what publishers, Google Scholar's "RefMan", EndNote,
//! Mendeley, Citavi and most databases export.
//!
//! A port of Zotero's "RIS" translator, both halves (`RIS.js`), Copyright © 2006-2023
//! Simon Kornblith, Aurimas Vinckevicus, Abe Jellinek. Licensed under the GNU Affero General
//! Public License, version 3 or later. The translator's options are Zotero's defaults: values
//! it has no field for are dropped, not kept in a note (`RIS.import.ignoreUnknown`), and `ID`
//! is ignored (`RIS.import.keepID`). Written a little fuller than the translator does: the citation
//! key as `ID`, `extra` as `M2`, an editor of a type RIS gives none as `ED`.

use crate::item::{Attachment, Creator, Item, clean_doi, js_trim, str_to_date, unescape_html};
use crate::pattern::re;
use crate::tagged::{self, Context, Field, Grammar};
use crate::{Format, Reader, Source};
use regex::Regex;
use std::borrow::Cow;
use std::sync::OnceLock;

pub const FORMAT: Format = Format { id: "ris", name: "RIS", extensions: &["ris", "txt"], detect, reader: Reader::Text(read) };

/// `detectImport`: one of the first five lines with something on them starts `TY  - `.
fn detect(src: &Source) -> u8 {
    let Some(text) = src.text else { return 0 };
    for line in text.split('\n').map(str::trim_start).filter(|l| !l.is_empty()).take(5) {
        let b = line.as_bytes();
        let two = b.starts_with(b"TY  - ");
        let one = b.starts_with(b"TY - ");
        if two || one {
            return 95;
        }
    }
    0
}

/// A RIS tag line: `^([A-Z][A-Z0-9]) {1,2}-(?: (.*))?$`.
fn split(line: &str) -> Option<(&str, &str)> {
    let b = line.as_bytes();
    if b.len() < 4 || !b[0].is_ascii_uppercase() || !(b[1].is_ascii_uppercase() || b[1].is_ascii_digit()) {
        return None;
    }
    let rest = line.get(2..)?;
    let rest = rest.strip_prefix("  -").or_else(|| rest.strip_prefix(" -"))?;
    let value = if rest.is_empty() { "" } else { rest.strip_prefix(' ')? };
    Some((line.get(..2)?, value))
}

/// Some services break one line into several with U+2028 or U+2029; they become a space.
fn clean(line: &str) -> Cow<'_, str> {
    if !line.contains(['\u{2028}', '\u{2029}']) {
        return Cow::Borrowed(line);
    }
    static R: OnceLock<Regex> = OnceLock::new();
    re(&R, r"\s?[\u{2028}\u{2029}]|[\u{2028}\u{2029}]\s?").replace_all(line, " ")
}

/// A continuation line: notes and abstracts keep a line break when the lines don't look
/// wrapped (some line over 85 characters, or the last under 65, or a blank one), keywords and
/// file links always (one a line); the rest are joined with a space.
fn join(f: &mut Field, line: &str, ctx: Context) {
    let clean = js_trim(line);
    let tag = f.tag.as_str();
    let newline = (matches!(tag, "AB" | "N1" | "N2" | "RN") && (ctx.max_line > 85 || ctx.last_line < 65 || clean.is_empty())) || matches!(tag, "KW" | "L1" | "L2" | "L3");
    if newline {
        f.value.push('\n');
    } else if !f.value.ends_with(' ') {
        f.value.push(' ');
    }
    f.value.push_str(clean);
}

const GRAMMAR: Grammar = Grammar { split, start: &["TY"], end: &["ER"], blank_ends: false, trim_start: false, join, clean };

/// A tag's mapping: one field for every type, or by type.
enum Map {
    All(&'static str),
    ByType {
        /// The field for types not listed, unless excluded.
        default: Option<&'static str>,
        exclude: &'static [&'static str],
        /// Field → the types it is for, in the translator's order.
        types: &'static [(&'static str, &'static [&'static str])],
    },
}
use Map::{All, ByType};

const fn by(types: &'static [(&'static str, &'static [&'static str])]) -> Map {
    ByType { default: None, exclude: &[], types }
}

const fn by_default(default: &'static str, types: &'static [(&'static str, &'static [&'static str])]) -> Map {
    ByType { default: Some(default), exclude: &[], types }
}

const TI: Map = by_default("title", &[("subject", &["email"]), ("caseName", &["case"]), ("nameOfAct", &["statute"])]);
const DA: Map = by_default("date", &[("dateEnacted", &["statute"]), ("dateDecided", &["case"]), ("issueDate", &["patent"])]);
const CREATORS: &[(&str, &[&str])] = &[
    ("creators/artist", &["artwork"]),
    ("creators/cartographer", &["map"]),
    ("creators/composer", &["audioRecording"]),
    ("creators/director", &["film", "radioBroadcast", "tvBroadcast", "videoRecording"]),
    ("creators/interviewee", &["interview"]),
    ("creators/inventor", &["patent"]),
    ("creators/podcaster", &["podcast"]),
    ("creators/programmer", &["computerProgram"]),
];

/// `fieldMap`: for import and export.
const FIELD_MAP: &[(&str, Map)] = &[
    ("AB", All("abstractNote")),
    ("AN", All("archiveLocation")),
    ("CN", All("callNumber")),
    ("DB", All("archive")),
    ("DO", All("DOI")),
    ("DP", All("libraryCatalog")),
    ("J2", All("journalAbbreviation")),
    ("KW", All("tags")),
    ("L1", All("attachments/PDF")),
    ("L2", All("attachments/HTML")),
    ("L4", All("attachments/other")),
    ("N1", All("notes")),
    ("ST", All("shortTitle")),
    ("UR", All("url")),
    ("Y2", All("accessDate")),
    ("TI", TI),
    (
        "T2",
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
            ("publicationTitle", &["journalArticle", "magazineArticle", "newspaperArticle"]),
        ]),
    ),
    ("T3", by(&[("legislativeBody", &["hearing", "bill"]), ("series", &["bookSection", "conferencePaper", "journalArticle"]), ("seriesTitle", &["audioRecording"])])),
    ("AU", by_default("creators/author", CREATORS)),
    ("A1", by_default("creators/author", CREATORS)),
    (
        "A2",
        by(&[
            ("creators/sponsor", &["bill"]),
            ("creators/performer", &["audioRecording"]),
            ("creators/presenter", &["presentation"]),
            ("creators/interviewer", &["interview"]),
            ("creators/editor", &["journalArticle", "bookSection", "conferencePaper", "dictionaryEntry", "document", "encyclopediaArticle"]),
            ("creators/seriesEditor", &["book", "report"]),
            ("creators/recipient", &["email", "instantMessage", "letter"]),
            ("reporter", &["case"]),
            ("issuingAuthority", &["patent"]),
        ]),
    ),
    (
        "A3",
        by(&[
            ("creators/contributor", &["thesis"]),
            ("creators/cosponsor", &["bill"]),
            ("creators/producer", &["film", "tvBroadcast", "videoRecording", "radioBroadcast"]),
            ("creators/editor", &["book"]),
            ("creators/seriesEditor", &["bookSection", "conferencePaper", "dictionaryEntry", "encyclopediaArticle", "map"]),
        ]),
    ),
    ("A4", by_default("creators/translator", &[("creators/counsel", &["case"]), ("creators/contributor", &["conferencePaper", "film", "dataset"])])),
    ("C1", by(&[("filingDate", &["patent"]), ("creators/castMember", &["radioBroadcast", "tvBroadcast", "videoRecording"]), ("scale", &["map"]), ("place", &["conferencePaper"])])),
    ("C2", by(&[("issueDate", &["patent"]), ("creators/bookAuthor", &["bookSection"]), ("creators/commenter", &["blogPost"])])),
    ("C3", by(&[("artworkSize", &["artwork"]), ("proceedingsTitle", &["conferencePaper"]), ("country", &["patent"])])),
    ("C4", by(&[("creators/wordsBy", &["audioRecording"]), ("creators/attorneyAgent", &["patent"]), ("genre", &["film"])])),
    ("C5", by(&[("references", &["patent"]), ("audioRecordingFormat", &["audioRecording", "radioBroadcast"]), ("videoRecordingFormat", &["film", "tvBroadcast", "videoRecording"])])),
    ("C6", by(&[("legalStatus", &["patent"])])),
    ("CY", ByType { default: Some("place"), exclude: &["conferencePaper"], types: &[("repositoryLocation", &["dataset"])] }),
    ("DA", DA),
    ("ET", by_default("edition", &[("session", &["bill", "hearing", "statute"]), ("versionNumber", &["computerProgram", "dataset"])])),
    ("IS", ByType { default: Some("issue"), exclude: &["dataset"], types: &[("numberOfVolumes", &["bookSection"])] }),
    ("LA", by_default("language", &[("programmingLanguage", &["computerProgram"])])),
    (
        "M1",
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
        "M3",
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
    ("NV", ByType { default: Some("numberOfVolumes"), exclude: &["bookSection"], types: &[("identifier", &["dataset"])] }),
    ("OP", by(&[("history", &["hearing", "statute", "bill", "case"]), ("priorityNumbers", &["patent"])])),
    (
        "PB",
        by_default(
            "publisher",
            &[
                ("label", &["audioRecording"]),
                ("court", &["case"]),
                ("distributor", &["film"]),
                ("assignee", &["patent"]),
                ("institution", &["report"]),
                ("repository", &["dataset"]),
                ("university", &["thesis"]),
                ("company", &["computerProgram"]),
                ("studio", &["videoRecording"]),
                ("network", &["radioBroadcast", "tvBroadcast"]),
            ],
        ),
    ),
    ("PY", DA),
    ("SE", ByType { default: Some("section"), exclude: &["case"], types: &[] }),
    ("SN", by_default("ISBN", &[("ISSN", &["journalArticle", "magazineArticle", "newspaperArticle"]), ("patentNumber", &["patent"]), ("reportNumber", &["report"])])),
    ("SP", by_default("pages", &[("codePages", &["bill"]), ("numPages", &["book", "thesis", "manuscript"]), ("firstPage", &["case"]), ("runningTime", &["film"])])),
    ("SV", by(&[("seriesNumber", &["bookSection"]), ("docketNumber", &["case"])])),
    ("VL", ByType { default: Some("volume"), exclude: &["patent", "webpage"], types: &[("codeNumber", &["statute"]), ("codeVolume", &["bill"]), ("reporterVolume", &["case"])] }),
];

/// `degenerateImportFieldMap`: import only, and only when `fieldMap` gives nothing; its tags are
/// "deprecated", read after all the others.
const DEGENERATE: &[(&str, Map)] = &[
    ("AD", by_default("unsupported/Author Address", &[("unsupported/Inventor Address", &["patent"])])),
    ("AV", All("archiveLocation")),
    ("BT", by_default("backupPublicationTitle", &[("title", &["book", "manuscript"]), ("bookTitle", &["bookSection"])])),
    ("CA", All("unsupported/Caption")),
    ("CR", All("rights")),
    ("CT", All("title")),
    ("CY", All("place")),
    ("ED", All("creators/editor")),
    ("EP", All("pages")),
    ("H1", All("unsupported/Library Catalog")),
    ("H2", All("unsupported/Call Number")),
    ("ID", All("__ignore")),
    ("IS", by(&[("versionNumber", &["dataset"])])),
    ("JA", All("journalAbbreviation")),
    ("JF", All("publicationTitle")),
    ("JO", by_default("journalAbbreviation", &[("conferenceName", &["conferencePaper"])])),
    ("LB", All("unsupported/Label")),
    ("M1", by_default("extra", &[("issue", &["journalArticle"]), ("numberOfVolumes", &["bookSection"]), ("accessDate", &["webpage"])])),
    ("M2", All("extra")),
    ("M3", All("DOI")),
    ("N2", All("abstractNote")),
    ("NV", All("numberOfVolumes")),
    ("OP", by_default("unsupported/Original Publication", &[("unsupported/Content", &["blogPost", "computerProgram", "film", "presentation", "report", "videoRecording", "webpage"])])),
    ("RI", by_default("unsupported/Reviewed Item", &[("unsupported/Article Number", &["statute"])])),
    ("RN", All("notes")),
    ("SE", by(&[("unsupported/File Date", &["case"])])),
    ("T1", TI),
    ("T2", All("backupPublicationTitle")),
    ("T3", by(&[("series", &["book"])])),
    ("TA", All("unsupported/Translated Author")),
    ("TT", All("unsupported/Translated Title")),
    ("VL", by(&[("unsupported/Patent Version Number", &["patent"]), ("accessDate", &["webpage"])])),
    ("Y1", DA),
];

const MAPS: [&[(&str, Map)]; 2] = [FIELD_MAP, DEGENERATE];

/// `importTypeMap`: the degenerate types and the export map turned round.
const TYPES: &[(&str, &str)] = &[
    ("ABST", "journalArticle"),
    ("ADVS", "film"),
    ("AGGR", "document"),
    ("ANCIENT", "document"),
    ("CHART", "artwork"),
    ("CLSWK", "book"),
    ("CPAPER", "conferencePaper"),
    ("CTLG", "magazineArticle"),
    ("DBASE", "dataset"),
    ("EBOOK", "book"),
    ("ECHAP", "bookSection"),
    ("EDBOOK", "book"),
    ("EJOUR", "journalArticle"),
    ("EQUA", "document"),
    ("FIGURE", "artwork"),
    ("GEN", "journalArticle"),
    ("GOVDOC", "report"),
    ("GRNT", "document"),
    ("INPR", "manuscript"),
    ("JFULL", "journalArticle"),
    ("LEGAL", "case"),
    ("MULTI", "videoRecording"),
    ("MUSIC", "audioRecording"),
    ("PAMP", "manuscript"),
    ("SER", "book"),
    ("STAND", "report"),
    ("UNBILL", "manuscript"),
    ("UNPD", "manuscript"),
    ("WEB", "webpage"),
    ("ART", "artwork"),
    ("SOUND", "audioRecording"),
    ("BILL", "bill"),
    ("BLOG", "blogPost"),
    ("BOOK", "book"),
    ("CHAP", "bookSection"),
    ("CASE", "case"),
    ("COMP", "computerProgram"),
    ("CONF", "conferencePaper"),
    ("DICT", "dictionaryEntry"),
    ("ENCYC", "encyclopediaArticle"),
    ("ICOMM", "email"),
    ("DATA", "dataset"),
    ("MPCT", "film"),
    ("HEAR", "hearing"),
    ("JOUR", "journalArticle"),
    ("PCOMM", "letter"),
    ("MGZN", "magazineArticle"),
    ("MANSCPT", "manuscript"),
    ("MAP", "map"),
    ("NEWS", "newspaperArticle"),
    ("PAT", "patent"),
    ("SLIDE", "presentation"),
    ("RPRT", "report"),
    ("STAT", "statute"),
    ("THES", "thesis"),
    ("VIDEO", "videoRecording"),
    ("ELEC", "webpage"),
];

/// `TagMapper.getField`: the Zotero field (or `creators/…`, `attachments/…`, `unsupported/…`,
/// `__ignore`) for a tag on this type.
fn field_for(ty: &str, tag: &str) -> Option<&'static str> {
    for map in MAPS {
        let found = match map.iter().find(|(t, _)| *t == tag).map(|(_, m)| m) {
            None => None,
            Some(All(f)) => Some(*f),
            Some(ByType { default, exclude, types }) => types.iter().find(|(_, list)| list.contains(&ty)).map(|(f, _)| *f).or_else(|| default.filter(|_| !exclude.contains(&ty))),
        };
        if found.is_some() {
            return found;
        }
    }
    None
}

/// `TagMapper.reverseLookup`: the tag that maps to `field` on this type.
fn tag_for(ty: &str, field: &str) -> Option<&'static str> {
    for map in MAPS {
        for (tag, m) in map {
            match m {
                All(f) if *f == field => return Some(tag),
                All(_) => {}
                ByType { default, exclude, types } => {
                    if types.iter().any(|(f, list)| *f == field && list.contains(&ty)) {
                        return Some(tag);
                    }
                    // `__default` mapped here, unless the type is mapped to another field (the
                    // translator tests the default's string too, with `includes`).
                    if !exclude.contains(&ty) && *default == Some(field) && !types.iter().any(|(_, list)| list.contains(&ty)) && !default.is_some_and(|d| d.contains(ty)) {
                        return Some(tag);
                    }
                }
            }
        }
    }
    None
}

fn deprecated(tag: &str) -> bool {
    DEGENERATE.iter().any(|(t, _)| *t == tag)
}

fn has(entry: &[Field], tag: &str) -> bool {
    entry.iter().any(|f| f.tag == tag)
}

fn first_value<'a>(entry: &'a [Field], tag: &str) -> Option<&'a str> {
    entry.iter().find(|f| f.tag == tag).map(|f| f.value.as_str())
}

/// `TagCleaner.changeTag`: give the field at `at` the first of `to`, copies of it after it for
/// the others; none removes it.
fn change_tag(entry: &mut Vec<Field>, at: usize, to: &[&str]) {
    let Some(first) = to.first() else {
        entry.remove(at);
        return;
    };
    entry[at].tag = (*first).to_string();
    for (k, t) in to.iter().enumerate().skip(1) {
        let mut copy = entry[at].clone();
        copy.tag = (*t).to_string();
        entry.insert(at + k, copy);
    }
}

fn change_all(entry: &mut [Field], from: &str, to: &str) {
    for f in entry.iter_mut().filter(|f| f.tag == from) {
        f.tag = to.to_string();
    }
}

/// `ProCiteCleaner`: ProCite writes much of its data as `N1  - Label: value` notes; they are
/// turned into the tags they stand for. Once a note has been turned into a tag, the file is
/// known to be ProCite's and the rest of its quirks are fixed too.
struct ProCite {
    on: bool,
}

const PROCITE_ROLES: &[(&str, &str)] = &[
    ("actor", "castMember"),
    ("author", "author"),
    ("cartographer", "cartographer"),
    ("composer", "composer"),
    ("composed", "composer"),
    ("director", "director"),
    ("directed", "director"),
    ("performer", "performer"),
    ("performed", "performer"),
    ("producer", "producer"),
    ("produced", "producer"),
    ("editor", "editor"),
    ("ed", "editor"),
    ("edited", "editor"),
    ("editor-in-chief", "editor"),
    ("compiler", "editor"),
    ("compiled", "editor"),
    ("collected", "editor"),
    ("assembled", "editor"),
    ("presenter", "presenter"),
    ("presented", "presenter"),
    ("translator", "translator"),
    ("translated", "translator"),
    ("introduction", "contributor"),
];

const PROCITE_FIELDS: &[(&str, &str)] = &[
    ("Call Number", "callNumber"),
    ("Edition", "edition"),
    ("ISBN", "ISBN"),
    ("Language", "language"),
    ("Publisher Name", "publisher"),
    ("Series Title", "series"),
    ("Proceedings Title", "proceedingsTitle"),
    ("Page(s)", "pages"),
    ("Volume ID", "volume"),
    ("Issue ID", "issue"),
    ("Issue Identification", "issue"),
    ("Series Volume ID", "seriesNumber"),
    ("Scale", "scale"),
    ("Place of Publication", "place"),
    // Misspelt in ProCite's export filter.
    ("Histroy", "history"),
    ("Size", "artworkSize"),
];

/// `([A-Za-z,\s]+)\s*:\s*([\s\S]*)`, not anchored.
fn label_split(s: &str) -> Option<(String, String)> {
    static R: OnceLock<Regex> = OnceLock::new();
    let c = re(&R, r"([A-Za-z,\s]+)\s*:\s*([\s\S]*)").captures(s)?;
    Some((c.get(1)?.as_str().to_string(), c.get(2).map_or_default(|m| m.as_str().to_string())))
}

impl ProCite {
    fn change(&mut self, entry: &mut Vec<Field>, at: usize, to: &[&str]) {
        change_tag(entry, at, to);
        self.on = true;
    }

    /// `_remapPreceedingTags`: the run of one tag of `allowed` just before `start` becomes `to`.
    /// `Some(n)`: changed, `n` fields added; `None`: nothing to change.
    fn remap_before(&mut self, entry: &mut Vec<Field>, start: usize, allowed: &[&str], to: &[&str]) -> Option<usize> {
        let mut tag: Option<String> = None;
        let mut added = 0;
        for i in (0..start).rev() {
            if tag.as_ref().is_some_and(|t| *t != entry[i].tag) {
                return Some(added);
            }
            tag = Some(entry[i].tag.clone());
            if !allowed.contains(&entry[i].tag.as_str()) {
                return None;
            }
            self.change(entry, i, to);
            added += to.len() - 1;
        }
        tag.map(|_| added)
    }

    fn clean(&mut self, entry: &mut Vec<Field>, ty: &str) {
        if self.on {
            let t = first_value(entry, "TY");
            if matches!(t, Some("CHAP" | "BOOK")) && has(entry, "VL") {
                change_all(entry, "VL", "ET");
            }
        }
        let (mut extent, mut packaging) = (None, None);
        let mut i = 0;
        while i < entry.len() {
            let parsed = if entry[i].tag == "N1" { label_split(js_trim(&entry[i].value)) } else { None };
            let Some((label, value)) = parsed else {
                i += 1;
                continue;
            };
            match label.as_str() {
                "Author, Subsidiary" | "Author, Monographic" => {
                    let tag = if has(entry, "A1") { if has(entry, "A2") { "A3" } else { "A2" } } else { "A1" };
                    static SEMI: OnceLock<Regex> = OnceLock::new();
                    let authors: Vec<&str> = re(&SEMI, r";\s*").split(&value).collect();
                    self.change(entry, i, &[tag]);
                    entry[i].value = fix_author(authors[0]);
                    // Each inserted right after the first, as the translator does: the rest
                    // end up in reverse order.
                    for a in &authors[1..] {
                        let mut copy = entry[i].clone();
                        copy.value = (*a).to_string();
                        entry.insert(i + 1, copy);
                    }
                    i += authors.len() - 1;
                }
                "Artist Role" | "Series Editor Role" | "Editor/Compiler Role" | "Cartographer Role" | "Composer Role" | "Producer Role" | "Director Role" | "Performer Role" | "Author Role" => {
                    let mut tags: Vec<&str> = Vec::new();
                    let mut failed = false;
                    for role in normalize_roles(&value) {
                        let Some((_, creator)) = PROCITE_ROLES.iter().find(|(r, _)| *r == role) else { continue };
                        let Some(tag) = tag_for(ty, &format!("creators/{creator}")) else {
                            failed = true;
                            break;
                        };
                        if !tags.contains(&tag) {
                            tags.push(tag);
                        }
                    }
                    if !failed
                        && !tags.is_empty()
                        && let Some(added) = self.remap_before(entry, i, &["A1", "A2", "A3"], &tags)
                    {
                        // The translator removes the field at the note's old place even when
                        // fields were added before it.
                        self.change(entry, i, &[]);
                        i += added;
                        continue;
                    }
                }
                "Record ID" | "Record Number" => {
                    self.change(entry, i, &["ID"]);
                    entry[i].value = value;
                }
                "Notes" => entry[i].value = value,
                "Connective Phrase" => {
                    if js_trim(&value).to_lowercase() == "in" {
                        self.change(entry, i, &[]);
                        continue;
                    }
                }
                "Extent of Work" => extent = Some(i),
                "Packaging Method" => packaging = Some(i),
                other => {
                    if let Some((_, field)) = PROCITE_FIELDS.iter().find(|(l, _)| *l == other)
                        && let Some(tag) = tag_for(ty, field)
                    {
                        self.change(entry, i, &[tag]);
                        entry[i].value = value;
                    }
                }
            }
            i += 1;
        }
        if let Some(e) = extent {
            self.extent(entry, ty, e, packaging);
        }
        if !self.on {
            return;
        }
        let t = first_value(entry, "TY").map(str::to_string);
        let t = t.as_deref();
        if t == Some("CHAP") {
            let mut titles = vec!["T3", "T2", "TI"];
            let mut i = 0;
            while i < entry.len() && !titles.is_empty() {
                if matches!(entry[i].tag.as_str(), "TI" | "T1" | "T2" | "T3")
                    && let Some(new) = titles.pop()
                    && entry[i].tag != new
                {
                    self.change(entry, i, &[new]);
                }
                i += 1;
            }
        }
        if t == Some("BOOK") && has(entry, "IS") {
            change_all(entry, "IS", "VL");
        }
        if matches!(t, Some("CHAP" | "BOOK")) && entry.iter().filter(|f| f.tag == "VL").count() > 1
            && let Some(at) = entry.iter().position(|f| f.tag == "VL")
        {
            self.change(entry, at, &["ET"]);
        }
        if t == Some("COMP") && has(entry, "IS") {
            change_all(entry, "IS", "ET");
        }
        if t == Some("BILL") {
            change_all(entry, "CY", "T2");
            change_all(entry, "VL", "M1");
            change_all(entry, "SP", "SE");
        }
        if t == Some("ART") {
            change_all(entry, "M1", "M3");
        }
    }

    /// "Extent of Work" (with "Packaging Method" for its unit): pages or volumes.
    fn extent(&mut self, entry: &mut Vec<Field>, ty: &str, at: usize, packaging: Option<usize>) {
        static BOTH: OnceLock<Regex> = OnceLock::new();
        static NUMBER: OnceLock<Regex> = OnceLock::new();
        static UNIT: OnceLock<Regex> = OnceLock::new();
        let Some((_, mut extent)) = label_split(&entry[at].value) else { return };
        let unit_of = |u: &str| if u.starts_with(['p', 'P']) { "numPages" } else { "numberOfVolumes" };
        let mut drop_packaging = false;
        let units = if let Some(c) = re(&BOTH, r"(?i)^(\d+)\s*(pages?|p(?:p|gs?)?|vols?|volumes?)\.?$").captures(&extent) {
            let u = unit_of(c.get(2).map_or("", |m| m.as_str()));
            extent = c.get(1).map_or_default(|m| m.as_str().to_string());
            Some(u)
        } else if let Some(p) = packaging
            && re(&NUMBER, r"^\s*\d+\s*$").is_match(&extent)
            && let Some(c) = re(&UNIT, r"(?i):\s*(pages?|p(?:p|gs?)?|vols?|volumes?)\.?\s*$").captures(&entry[p].value)
        {
            extent = extent.trim().to_string();
            drop_packaging = true;
            Some(unit_of(c.get(1).map_or("", |m| m.as_str())))
        } else {
            None
        };
        if let Some(units) = units
            && let Some(tag) = tag_for(ty, units)
        {
            entry[at].value = extent;
            self.change(entry, at, &[tag]);
            if drop_packaging && let Some(p) = packaging {
                self.change(entry, p, &[]);
            }
        }
    }
}

/// `_normalizeAuthorRole`.
fn normalize_roles(role: &str) -> Vec<String> {
    static DROP: OnceLock<Regex> = OnceLock::new();
    static SPLIT: OnceLock<Regex> = OnceLock::new();
    let r = re(&DROP, r"s(?-u:\b)|\.|\s+by(?-u:\b)|with an\s*").replace_all(&role.to_lowercase(), "").into_owned();
    re(&SPLIT, r"\s*(?:,|and)\s*").split(&r).map(str::to_string).collect()
}

/// `_fixAuthor`: "First Last" as "Last, First".
fn fix_author(author: &str) -> String {
    if author.contains(',') || !author.trim().contains(' ') {
        return author.to_string();
    }
    let a = author.trim();
    match a.rsplit_once(' ') {
        Some((first, last)) => format!("{last}, {first}"),
        None => a.to_string(),
    }
}

/// `EndNoteCleaner`: an edited book's authors are its editors.
fn clean_endnote(entry: &mut [Field]) {
    if first_value(entry, "TY") == Some("EDBOOK") {
        change_all(entry, "AU", "A3");
    }
}

/// `CitaviCleaner`: Citavi lists libraries and call numbers as repeated `H1` and `H2`; the
/// first pair becomes `DP` and `CN`, unless those are there.
fn clean_citavi(entry: &mut Vec<Field>) {
    if has(entry, "CN") || has(entry, "DP") || (!has(entry, "H1") && !has(entry, "H2")) {
        return;
    }
    if !has(entry, "H1") {
        if let Some(at) = entry.iter().position(|f| f.tag == "H2") {
            change_tag(entry, at, &["CN"]);
        }
        return;
    }
    if let Some(i) = entry.windows(2).position(|w| w[0].tag == "H1" && w[1].tag == "H2") {
        change_tag(entry, i, &["DP"]);
        change_tag(entry, i + 1, &["CN"]);
    }
}

/// `EmbaseCleaner`: Embase puts affiliations in `M1`, otherwise read as the issue.
fn clean_embase(entry: &mut [Field]) {
    if has(entry, "M1") && entry.iter().any(|f| f.tag == "DB" && js_trim(&f.value).eq_ignore_ascii_case("embase")) {
        change_all(entry, "M1", "AD");
    }
}

/// What a tag's value became.
enum Value {
    None,
    Text(String),
    Creator(Creator),
    Tags(Vec<String>),
    Note(String),
}

/// A record's state beyond the item: values held back until all tags are read.
#[derive(Default)]
struct Backups {
    publication_title: Option<String>,
    num_pages: Option<String>,
    end_page: Option<String>,
    date: Option<(&'static str, String)>,
    access_date: Option<(&'static str, String)>,
}

/// `processTag`: false (the tag left for later) for an empty value or, until `deprecated_too`,
/// a deprecated tag.
fn process(item: &mut Item, b: &mut Backups, f: &Field, deprecated_too: bool) -> bool {
    let tag = f.tag.as_str();
    let raw_value = js_trim(&f.value);
    if raw_value.is_empty() || (!deprecated_too && deprecated(tag)) {
        return false;
    }
    let field = field_for(&item.item_type, tag).unwrap_or("unknown");
    let (mut z0, z1) = match field.split_once('/') {
        Some((a, b)) => (a, b),
        None => (field, ""),
    };
    let mut value = if matches!(tag, "N1" | "RN" | "AB") { raw_value.to_string() } else { unescape_html(raw_value) };
    let mut process_fields = true;
    let mut out = Value::None;
    let mut held = false;
    match tag {
        "N1" | "RN" => {
            // EndNote sometimes repeats the title as a note.
            if item.get("title") == Some(value.as_str()) {
                held = true;
                process_fields = false;
            } else if !has_html_tag(&value) {
                value = format!("<p>{}</p>", value.replace("\n\n", "</p><p>").replace('\n', "<br/>").replace('\t', "&nbsp;&nbsp;&nbsp;&nbsp;").replace("  ", "&nbsp;&nbsp;"));
            }
        }
        "EP" => {
            match item.get("pages").map(str::to_string) {
                Some(p) if !p.contains('-') => item.set("pages", Some(format!("{p}-{value}"))),
                Some(_) => b.num_pages = Some(value.clone()),
                None => b.end_page = Some(value.clone()),
            }
            held = true;
        }
        "M1" if z0 == "accessDate" => {
            b.access_date = Some(("accessDate", date(&value, "accessDate")));
            held = true;
            process_fields = false;
        }
        "M3" if z0 == "DOI" => match clean_doi(&value) {
            Some(d) => value = d,
            None => z0 = "unknown",
        },
        "VL" if z0 == "accessDate" => {
            if b.access_date.is_none() {
                b.access_date = Some(("accessDate", date(&value, "accessDate")));
            }
            held = true;
            process_fields = false;
        }
        "PY" => {
            b.date = Some((z0, date(&value, z0)));
            held = true;
            process_fields = false;
        }
        // RefMan puts PubMed ids in UR sometimes.
        "UR" if value.contains("PM:") => {
            value = format!("PMID: {}", value.chars().skip(3).collect::<String>());
            z0 = "extra";
        }
        _ => {}
    }
    if held {
        return true;
    }
    if process_fields {
        match z0 {
            "__ignore" => return true,
            "backupPublicationTitle" => {
                b.publication_title = Some(value);
                return true;
            }
            "creators" => {
                static COMMA: OnceLock<Regex> = OnceLock::new();
                let last = re(&COMMA, r"\s*,\s*").split(&value).next().unwrap_or_default().to_string();
                static LEAD: OnceLock<Regex> = OnceLock::new();
                let first = re(&LEAD, r"^\s*,\s*").replace(value.get(last.len()..).unwrap_or_default(), "").into_owned();
                out = Value::Creator(if first.is_empty() { Creator::institution(Some(last), z1) } else { Creator::person(Some(first), Some(last), z1) });
            }
            "date" | "accessDate" | "filingDate" | "issueDate" | "dateEnacted" | "dateDecided" => out = Value::Text(date(&value, z0)),
            "tags" => {
                static SPLIT: OnceLock<Regex> = OnceLock::new();
                let mut tags: Vec<String> = re(&SPLIT, r"\s*(?:[\r\n]+\s*)+(?:%K\s+)?|\s*(?:;\s*)+").split(&value).map(str::to_string).collect();
                if tags.first().is_some_and(String::is_empty) {
                    tags.remove(0);
                }
                if tags.last().is_some_and(String::is_empty) {
                    tags.pop();
                }
                if !tags.is_empty() {
                    out = Value::Tags(tags);
                }
            }
            "notes" => out = Value::Note(if z1.is_empty() { value } else { format!("{z1}: {value}") }),
            "attachments" => {
                attach(item, &value, z1);
                return true;
            }
            "unsupported" => out = Value::Text(if z1.is_empty() { value } else { format!("{z1}: {value}") }),
            _ => out = Value::Text(value),
        }
    }
    apply(item, z0, out);
    true
}

fn has_html_tag(s: &str) -> bool {
    s.split_once('<').is_some_and(|(_, after)| after.split_once('>').is_some_and(|(inside, _)| !inside.is_empty()))
}

/// RIS's file links as the item's attachments (EndNote's `internal-pdf://` as `PDF/`).
fn attach(item: &mut Item, value: &str, kind: &str) {
    static TITLE: OnceLock<Regex> = OnceLock::new();
    static INTERNAL: OnceLock<Regex> = OnceLock::new();
    for line in value.split('\n') {
        let url = re(&INTERNAL, r"(?i)^internal-pdf://").replace(line, "PDF/").trim().to_string();
        if url.is_empty() {
            continue;
        }
        let mut title = re(&TITLE, r"([^/\\]+)(?:\.\w{1,8})$").captures(&url).and_then(|c| c.get(1)).map_or_else(|| "Attachment".to_string(), |m| decode_uri_component(m.as_str()).unwrap_or_else(|| m.as_str().to_string()));
        let mut mime_type = None;
        if kind == "HTML" {
            title = "Full Text (HTML)".into();
            mime_type = Some("text/html".to_string());
        }
        item.attachments.push(Attachment { title, path: url, mime_type });
    }
}

/// JavaScript's `decodeURIComponent`; `None` where it would throw.
fn decode_uri_component(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let hex = s.get(i + 1..i + 3).filter(|h| h.bytes().all(|c| c.is_ascii_hexdigit()))?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// `applyValue`, with the translator's default of dropping what has no field.
fn apply(item: &mut Item, field: &str, value: Value) {
    match (field, value) {
        (_, Value::None) | ("unknown" | "unsupported", _) => {}
        (_, Value::Creator(c)) => item.creators.push(c),
        (_, Value::Tags(t)) => item.tags.extend(t),
        (_, Value::Note(n)) => {
            if !n.is_empty() {
                item.notes.push(n);
            }
        }
        (_, Value::Text(v)) if v.is_empty() => {}
        ("extra", Value::Text(v)) => {
            let joined = match item.get("extra") {
                Some(e) => format!("{e}\n{v}"),
                None => v,
            };
            item.set("extra", Some(joined));
        }
        ("DOI", Value::Text(v)) => item.set("DOI", clean_doi(&v)),
        (f, Value::Text(v)) => {
            if !item.has(f) {
                item.set(f, Some(v));
            }
        }
    }
}

/// `dateRIStoZotero`: `YYYY/MM/DD/other` (all but the year optional, zeros meaning unknown) as
/// `YYYY-MM-DD`; an access date as an SQL date and time; anything else as it is, except a month
/// and day without a year, which waits for `PY` behind `0000`.
fn date(ris: &str, field: &str) -> String {
    static FULL: OnceLock<Regex> = OnceLock::new();
    static YEAR: OnceLock<Regex> = OnceLock::new();
    static DAY: OnceLock<Regex> = OnceLock::new();
    static WORD: OnceLock<Regex> = OnceLock::new();
    let mut parts: Vec<String> = Vec::new();
    let mut time_check = None;
    if let Some(c) = re(&FULL, r"^(\d+)(?:/(\d{0,2})(?:/(\d{0,2})(?:(?:/|\s)([^/]*))?)?)?$").captures(ris) {
        for g in 1..=3 {
            match c.get(g) {
                Some(m) => parts.push(m.as_str().to_string()),
                None => break,
            }
        }
        time_check = c.get(4).map(|m| m.as_str().to_string());
    } else {
        let y = re(&YEAR, r"(?-u:\b)\d{4}(?-u:\b)").find(ris);
        let d = re(&DAY, r"(?-u:\b)(?:[1-3]\d|[1-9])(?-u:\b)").find(ris);
        let w = re(&WORD, r"[A-Za-z]+").find(ris);
        if y.is_none()
            && let Some(w) = w
        {
            return format!("0000 {}{}", w.as_str(), d.map_or_default(|d| format!(" {}", d.as_str())));
        }
        if field != "accessDate" {
            return ris.to_string();
        }
        let parsed = str_to_date(ris);
        let Some(year) = parsed.year else { return ris.to_string() };
        parts = vec![year, parsed.month.map_or_else(|| "1".into(), |m| (m + 1).to_string()), parsed.day.map_or_else(|| "1".into(), |d| d.to_string())];
    }
    // Unknown parts given as 0: dropped with what follows.
    for i in 0..3 {
        let Some(p) = parts.get_mut(i) else { break };
        *p = p.trim_start_matches('0').to_string();
        if p.is_empty() {
            parts.truncate(i);
            break;
        }
    }
    if field == "accessDate" {
        let Some(year) = parts.first() else { return ris.to_string() };
        let month = parts.get(1).and_then(|m| m.parse::<u32>().ok()).unwrap_or(1);
        let day = parts.get(2).and_then(|d| d.parse::<u32>().ok()).unwrap_or(1);
        let mut out = format!("{year:0>4}-{month:02}-{day:02}");
        static TIME: OnceLock<Regex> = OnceLock::new();
        if let Some(t) = time_check.as_deref()
            && let Some(c) = re(&TIME, r"(?i)(?-u:\b)([0-2]?[1-9]):(\d{2})(?::(\d{2}))\s*(am|pm)?").captures(t)
        {
            let mut hour: u32 = c.get(1).and_then(|m| m.as_str().parse().ok()).unwrap_or(0);
            match c.get(4).map(|m| m.as_str().to_ascii_lowercase()).as_deref() {
                Some("pm") if hour < 12 => hour += 12,
                Some("am") if hour == 12 => hour = 0,
                _ => {}
            }
            let (m, s) = (c.get(2).map_or("00", |m| m.as_str()), c.get(3).map_or("00", |m| m.as_str()));
            out = format!("{out} {hour:02}:{m}:{s}");
        }
        return out;
    }
    match parts.as_slice() {
        [] => String::new(),
        [y] => format!("{y:0>4}"),
        [y, m] => format!("{y:0>4}-{m:0>2}"),
        [y, m, d, ..] => format!("{y:0>4}-{m:0>2}-{d:0>2}"),
    }
}

/// `completeItem`: the values held back put in place, and the translator's repairs.
fn complete(item: &mut Item, b: Backups) {
    if let Some(t) = b.publication_title
        && !item.has("publicationTitle")
    {
        item.set("publicationTitle", Some(t));
    }
    if let Some(n) = b.num_pages
        && !item.has("numPages")
    {
        item.set("numPages", Some(n));
    }
    if let Some(end) = b.end_page {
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
    if let Some((field, v)) = b.date {
        match item.get(field).map(str::to_string) {
            None => item.set(field, Some(v)),
            Some(have) => {
                static ZEROS: OnceLock<Regex> = OnceLock::new();
                let replaced = re(&ZEROS, r"(?-u:\b)0000(?-u:\b)").replace(&have, regex::NoExpand(&v)).into_owned();
                item.set(field, Some(replaced));
            }
        }
    }
    if let Some((field, v)) = b.access_date
        && !item.has(field)
    {
        item.set(field, Some(v));
    }
    if let Some(d) = item.get("DOI").and_then(clean_doi) {
        item.set("DOI", Some(d));
    }
    // Nature and others give only the abbreviation; EndNote sometimes only the short title.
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
}

/// Every record: its type from `TY` (a journal article when it has none or one RIS doesn't
/// define), the cleaners, then every tag, the deprecated ones last.
pub fn read(text: &str) -> Vec<Result<Item, String>> {
    let mut procite = ProCite { on: false };
    let mut out = Vec::new();
    for mut entry in tagged::read(text, &GRAMMAR) {
        let ty = first_value(&entry, "TY").map(|t| js_trim(t).to_uppercase()).and_then(|t| TYPES.iter().find(|(r, _)| *r == t).map(|(_, z)| *z)).unwrap_or("journalArticle");
        let mut item = Item::new(ty);
        item.source = tagged::source(&entry);
        procite.clean(&mut entry, ty);
        clean_endnote(&mut entry);
        clean_citavi(&mut entry);
        clean_embase(&mut entry);
        let mut b = Backups::default();
        let mut later = Vec::new();
        for f in entry.iter().filter(|f| f.tag != "TY" && f.tag != "ER") {
            if !process(&mut item, &mut b, f, false) {
                later.push(f);
            }
        }
        for f in later {
            process(&mut item, &mut b, f, true);
        }
        complete(&mut item, b);
        out.push(Ok(item));
    }
    out
}

/// `exportOrder`: the tags in the order they are written.
const ORDER: &[&str] = &["TI", "AU", "T2", "A2", "T3", "A3", "A4", "AB", "C1", "C2", "C3", "C4", "C5", "C6", "CN", "CY", "DA", "PY", "DO", "DP", "ET", "VL", "IS", "SP", "J2", "LA", "M1", "M3", "NV", "OP", "PB", "SE", "SN", "ST", "SV", "UR", "AN", "DB", "Y2"];

/// `degenerateExportTypeMap`, and Zotero's newer types: written as a type that reads back as another.
const DEGENERATE_TYPES: &[(&str, &str)] = &[("interview", "PCOMM"), ("instantMessage", "ICOMM"), ("forumPost", "ICOMM"), ("tvBroadcast", "MPCT"), ("radioBroadcast", "SOUND"), ("podcast", "SOUND"), ("standard", "STAND")];

/// The field a tag is written from: `fieldMap` alone, as the translator exports.
fn field_to_write(ty: &str, tag: &str) -> Option<&'static str> {
    FIELD_MAP.iter().find(|(t, _)| *t == tag)?;
    field_for(ty, tag).filter(|f| !DEGENERATE.iter().any(|(t, m)| *t == tag && matches!(m, All(d) if d == f)) || matches!(tag, "CY" | "NV"))
}

/// One tag line; a value's further lines follow it, none of them able to pass for a tag.
fn tag_line(out: &mut String, tag: &str, value: &str) {
    let mut lines = value.trim().lines().map(str::trim_end);
    let Some(first) = lines.next().filter(|l| !l.is_empty()) else { return };
    out.push_str(tag);
    out.push_str("  - ");
    out.push_str(first);
    out.push_str("\r\n");
    for l in lines {
        if split(l).is_some() {
            out.push(' ');
        }
        out.push_str(l);
        out.push_str("\r\n");
    }
}

/// A text on one line.
fn one_line(s: &str) -> String {
    crate::item::trim_internal(s)
}

/// `doExport` for one item ([`Item::to_write`]).
pub fn write(item: &Item) -> String {
    let ty = item.item_type.as_str();
    let ris = DEGENERATE_TYPES.iter().find(|(z, _)| *z == ty).map(|(_, r)| *r).or_else(|| TYPES.iter().rev().find(|(_, z)| *z == ty).map(|(r, _)| *r)).filter(|_| ty != "document").unwrap_or("GEN");
    // What it will be read as: where its own type gives a tag nothing, that one's fields may.
    let read_as = TYPES.iter().find(|(r, _)| *r == ris).map_or("journalArticle", |(_, z)| z);
    let mut out = String::new();
    tag_line(&mut out, "TY", ris);
    let mut done: Vec<&str> = Vec::new();
    let mut written = vec![false; item.creators.len()];
    for tag in ORDER {
        for field in [field_to_write(ty, tag), field_to_write(read_as, tag)].into_iter().flatten() {
            if let Some(kind) = field.strip_prefix("creators/") {
                let mut any = false;
                for (c, w) in item.creators.iter().zip(&mut written).filter(|(c, w)| c.kind == kind && !**w) {
                    let name = [c.last.as_deref(), c.first.as_deref()].into_iter().flatten().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ");
                    tag_line(&mut out, tag, &one_line(&name));
                    (*w, any) = (true, true);
                }
                if any {
                    break;
                }
                continue;
            }
            // The year alone goes in `PY` too, for readers that know only that.
            if field == "extra" || (done.contains(&field) && *tag != "PY") {
                continue;
            }
            let Some(v) = item.get(field).or_else(|| item.legacy(field)) else { continue };
            done.push(field);
            let d = str_to_date(v);
            match (*tag, d.year) {
                ("PY", Some(y)) => tag_line(&mut out, tag, &format!("{y:0>4}")),
                ("DA" | "Y2", Some(y)) => tag_line(&mut out, tag, &format!("{y:0>4}/{}/{}/", d.month.map_or_default(|m| format!("{:02}", m + 1)), d.day.map_or_default(|d| format!("{d:02}")))),
                ("SP", _) => {
                    static RANGE: OnceLock<Regex> = OnceLock::new();
                    match re(&RANGE, r"^(.+?)[-\u{AD}\u{2010}-\u{2015}\u{2212}\u{2E3A}\u{2E3B}\s]+(.+)$").captures(v.trim()).filter(|_| field == "pages") {
                        Some(c) => {
                            tag_line(&mut out, "SP", c.get(1).map_or("", |m| m.as_str()));
                            tag_line(&mut out, "EP", c.get(2).map_or("", |m| m.as_str()));
                        }
                        None => tag_line(&mut out, "SP", v),
                    }
                }
                ("AB", _) => tag_line(&mut out, tag, v),
                _ => tag_line(&mut out, tag, &one_line(v)),
            }
            break;
        }
    }
    for (c, _) in item.creators.iter().zip(&written).filter(|(c, w)| c.kind == "editor" && !**w) {
        let name = [c.last.as_deref(), c.first.as_deref()].into_iter().flatten().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ");
        tag_line(&mut out, "ED", &one_line(&name));
    }
    for a in &item.attachments {
        let tag = match a.mime_type.as_deref() {
            Some("application/pdf") => "L1",
            Some("text/html") => "L2",
            _ => "L4",
        };
        tag_line(&mut out, tag, &one_line(&a.path));
    }
    for line in item.extra_with_ids().lines() {
        tag_line(&mut out, "M2", line);
    }
    for n in &item.notes {
        // Text, which every program shows; Zotero writes its HTML.
        tag_line(&mut out, "N1", &crate::item::unescape_html(n));
    }
    for t in &item.tags {
        tag_line(&mut out, "KW", &one_line(t));
    }
    if let Some(k) = item.get("citationKey") {
        tag_line(&mut out, "ID", k);
    }
    out.push_str("ER  - \r\n\r\n");
    out
}
