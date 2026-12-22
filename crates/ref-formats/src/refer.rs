//! EndNote tagged, Refer and BibIX (`%0 Journal Article`, `%A Name`, a blank line between
//! records): Google Scholar's "EndNote" export, CNKI's and Wanfang's EndNote export, library
//! catalogues.
//!
//! A port of the import half of Zotero's "Refer/BibIX" translator (`ReferBibIX.js`), by Simon
//! Kornblith, part of Zotero, licensed under the GNU Affero General Public License, version 3
//! or later. One rule of ours on top: `%R` holding a DOI (EndNote's "Electronic Resource
//! Number", where Google Scholar, CNKI and Wanfang put it) is the DOI; the translator files
//! every `%R` as the item's type, which drops it for most types, and a DOI is what finds the
//! paper again and tells a duplicate.

use crate::item::{Creator, Item, clean_author, clean_doi};
use crate::tagged::{self, Field, Grammar};
use crate::{Format, Reader, Source};

pub const FORMAT: Format = Format { id: "refer", name: "EndNote tagged", extensions: &["enw", "refer", "txt"], detect, reader: Reader::Text(read) };

/// A tag line, `%X value`: `%`, any one character, a space.
fn split(line: &str) -> Option<(&str, &str)> {
    let rest = line.strip_prefix('%')?;
    let c = rest.chars().next()?;
    let after = rest.get(c.len_utf8()..)?;
    Some((rest.get(..c.len_utf8())?, after.strip_prefix(' ')?))
}

const GRAMMAR: Grammar = Grammar { split, start: &[], end: &[], blank_ends: true, trim_start: true, join: tagged::join_newline, clean: tagged::unchanged };

/// `detectImport`: the first two lines with something on them are tag lines, `%` and a capital,
/// a digit, `*` or `$`, then a space and a value. Ours is anchored at the line's start (the
/// translator's pattern matches anywhere in it). The record type first (`%0 `) is surer.
fn detect(src: &Source) -> u8 {
    let Some(text) = src.text else { return 0 };
    let tagged = |l: &str| {
        let b = l.as_bytes();
        b.len() > 3 && b[0] == b'%' && (b[1].is_ascii_uppercase() || b[1].is_ascii_digit() || b[1] == b'*' || b[1] == b'$') && b[2] == b' ' && !l.get(3..).unwrap_or_default().is_empty()
    };
    let mut lines = text.split('\n').map(str::trim_start).filter(|l| !l.is_empty());
    let (Some(a), Some(b)) = (lines.next(), lines.next()) else { return 0 };
    match (tagged(a), tagged(b)) {
        (true, true) if a.starts_with("%0 ") => 85,
        (true, true) => 60,
        _ => 0,
    }
}

/// `fieldMap`: tags added to a field, `, ` between repeats.
const FIELDS: &[(&str, &str)] = &[
    ("T", "title"),
    ("S", "series"),
    ("V", "volume"),
    ("N", "issue"),
    ("C", "place"),
    ("I", "publisher"),
    ("R", "type"),
    ("P", "pages"),
    ("W", "archiveLocation"),
    ("*", "rights"),
    ("@", "ISBN"),
    ("L", "callNumber"),
    ("M", "accessionNumber"),
    ("U", "url"),
    ("7", "edition"),
    ("X", "abstractNote"),
    ("G", "language"),
];

/// `inputFieldMap`: tags that set a field, the last one winning.
const SET_FIELDS: &[(&str, &str)] = &[("J", "publicationTitle"), ("B", "publicationTitle"), ("9", "type")];

/// `typeMap`: the export's names, read back.
const TYPES: &[(&str, &str)] = &[
    ("book", "Book"),
    ("bookSection", "Book Section"),
    ("journalArticle", "Journal Article"),
    ("magazineArticle", "Magazine Article"),
    ("newspaperArticle", "Newspaper Article"),
    ("thesis", "Thesis"),
    ("letter", "Personal Communication"),
    ("manuscript", "Unpublished Work"),
    ("interview", "Personal Communication"),
    ("film", "Film or Broadcast"),
    ("artwork", "Artwork"),
    ("webpage", "Web Page"),
    ("report", "Report"),
    ("bill", "Bill"),
    ("case", "Case"),
    ("hearing", "Hearing"),
    ("patent", "Patent"),
    ("statute", "Statute"),
    ("email", "Personal Communication"),
    ("map", "Map"),
    ("blogPost", "Web Page"),
    ("instantMessage", "Personal Communication"),
    ("forumPost", "Web Page"),
    ("audioRecording", "Audiovisual Material"),
    ("presentation", "Report"),
    ("videoRecording", "Audiovisual Material"),
    ("tvBroadcast", "Film or Broadcast"),
    ("radioBroadcast", "Film or Broadcast"),
    ("podcast", "Audiovisual Material"),
    ("computerProgram", "Computer Program"),
    ("conferencePaper", "Conference Paper"),
    ("document", "Generic"),
    ("encyclopediaArticle", "Encyclopedia"),
    ("dictionaryEntry", "Dictionary"),
];

/// `inputTypeMap`: looked at first.
const INPUT_TYPES: &[(&str, &str)] = &[
    ("Ancient Text", "book"),
    ("Audio", "audioRecording"),
    ("Audiovisual Material", "videoRecording"),
    ("Generic", "book"),
    ("Chart or Table", "artwork"),
    ("Classical Work", "book"),
    ("Conference Proceedings", "conferencePaper"),
    ("Conference Paper", "conferencePaper"),
    ("Edited Book", "book"),
    ("Electronic Article", "journalArticle"),
    ("Electronic Book", "book"),
    ("Equation", "artwork"),
    ("Figure", "artwork"),
    ("Government Document", "document"),
    ("Grant", "document"),
    ("Legal Rule or Regulation", "statute"),
    ("Online Database", "webpage"),
    ("Online Multimedia", "webpage"),
    ("Electronic Source", "webpage"),
];

/// `processTag`.
fn process(item: &mut Item, f: &Field) {
    let value = f.value.trim();
    let tag = f.tag.as_str();
    if tag == "R"
        && let Some(doi) = clean_doi(value).filter(|d| value.trim_start_matches("https://doi.org/").trim_start_matches("http://dx.doi.org/").trim_start_matches("doi:") == d)
    {
        if !item.has("DOI") {
            item.set("DOI", Some(doi));
        }
        return;
    }
    if let Some((_, field)) = FIELDS.iter().find(|(t, _)| *t == tag) {
        let joined = match item.get(field) {
            Some(have) => format!("{have}, {value}"),
            None => value.to_string(),
        };
        item.set(field, Some(joined));
        return;
    }
    if let Some((_, field)) = SET_FIELDS.iter().find(|(t, _)| *t == tag) {
        item.set(field, Some(value));
        return;
    }
    match tag {
        "0" => {
            if let Some((_, ty)) = INPUT_TYPES.iter().find(|(n, _)| *n == value) {
                item.item_type = (*ty).to_string();
            } else if let Some((ty, _)) = TYPES.iter().find(|(_, n)| *n == value) {
                item.item_type = (*ty).to_string();
            }
        }
        "A" | "E" | "Y" => {
            let kind = match tag {
                "A" => "author",
                "E" => "editor",
                _ => "translator",
            };
            item.creators.push(clean_author(value, kind, value.contains(',')));
        }
        "Q" => item.creators.push(Creator::institution(Some(value.to_string()), "author")),
        "H" | "O" => {
            let joined = match item.get("extra") {
                Some(e) => format!("{e}\n{value}"),
                None => value.to_string(),
            };
            item.set("extra", Some(joined));
        }
        "Z" => item.notes.push(value.to_string()),
        "D" => match item.get("date").map(str::to_string) {
            Some(d) if !d.contains(value) => item.set("date", Some(format!("{d} {value}"))),
            Some(_) => {}
            None => item.set("date", Some(value)),
        },
        "8" => match item.get("date").map(str::to_string) {
            Some(d) if !value.contains(&d) => item.set("date", Some(format!("{d} {value}"))),
            Some(_) => {}
            None => item.set("date", Some(value)),
        },
        "K" => item.tags.extend(value.split('\n').map(str::to_string)),
        _ => {}
    }
}

/// Every record, a book unless its `%0` says otherwise.
pub fn read(text: &str) -> Vec<Result<Item, String>> {
    tagged::read(text, &GRAMMAR)
        .into_iter()
        .map(|record| {
            let mut item = Item::new("book");
            item.source = tagged::source(&record);
            for f in &record {
                process(&mut item, f);
            }
            Ok(item)
        })
        .collect()
}
