//! Citavi XML (`<CitaviExchangeData Version="5…">`): a Citavi 5 or 6 project exported as XML,
//! its references, persons, periodicals, keywords, groups, knowledge items and locations each
//! a list of its own, tied together by ids.
//!
//! A port of the import half of Zotero's "Citavi 5 XML" translator (`Citavi 5 XML.js`),
//! Copyright © 2016 Philipp Zumstein, with Tomasz Najdek's categories. Licensed under the GNU
//! Affero General Public License, version 3 or later. Left out, as this crate has no place for
//! them: categories (Zotero makes them collections), tasks (standalone notes), the links
//! between a contribution and its book, and the tags the translator puts on notes. Where the
//! translator would throw (a contribution whose book isn't in the file, a location whose
//! Citavi 6 address isn't JSON) the record is read without that part.

use crate::item::{Attachment, Creator, Item, field_valid};
use crate::xml::{self, N, xpath_text};
use crate::{Format, Reader, Source};
use std::collections::HashMap;

pub const FORMAT: Format = Format { id: "citavi-xml", name: "Citavi XML", extensions: &["xml", "ctv5", "ctv6"], detect, reader: Reader::Text(read) };

/// `detectImport`: `<CitaviExchangeData` in the first 1,000 characters; the root of that name
/// is the signature.
fn detect(src: &Source) -> u8 {
    let Some(text) = src.text else { return 0 };
    if xml::root(text).is_some_and(|r| r.name == "CitaviExchangeData") {
        return 95;
    }
    let head = text.get(..text.floor_char_boundary(1000)).unwrap_or_default();
    if head.contains("<CitaviExchangeData") { 90 } else { 0 }
}

/// `typeMapping`: Citavi's reference types.
const TYPES: &[(&str, &str)] = &[
    ("ArchiveMaterial", "manuscript"),
    ("AudioBook", "book"),
    ("AudioOrVideoDocument", "document"),
    ("Book", "book"),
    ("BookEdited", "book"),
    ("Broadcast", "tvBroadcast"),
    ("CollectedWorks", "book"),
    ("ComputerProgram", "computerProgram"),
    ("ConferenceProceedings", "book"),
    ("Contribution", "bookSection"),
    ("ContributionInLegalCommentary", "bookSection"),
    ("CourtDecision", "case"),
    ("File", "manuscript"),
    ("InternetDocument", "webpage"),
    ("InterviewMaterial", "interview"),
    ("JournalArticle", "journalArticle"),
    ("Lecture", "presentation"),
    ("LegalCommentary", "book"),
    ("Manuscript", "manuscript"),
    ("Map", "map"),
    ("Movie", "videoRecording"),
    ("MusicTrack", "audioRecording"),
    ("MusicAlbum", "audioRecording"),
    ("NewsAgencyReport", "report"),
    ("NewspaperArticle", "newspaperArticle"),
    ("Patent", "patent"),
    ("PersonalCommunication", "email"),
    ("PressRelease", "report"),
    ("RadioPlay", "podcast"),
    ("SpecialIssue", "book"),
    ("Standard", "report"),
    ("StatuteOrRegulation", "statute"),
    ("Thesis", "thesis"),
    ("Unknown", "document"),
    ("UnpublishedWork", "report"),
];

/// The document's elements by their `id` (`getElementById`), and its one-to-many link lists
/// (`ReferenceAuthors/OnetoN` and the like: `refid;id;id`), each read once.
struct Doc<'a, 'i> {
    ids: HashMap<&'a str, N<'a, 'i>>,
    links: HashMap<&'a str, Vec<String>>,
}

impl<'a, 'i> Doc<'a, 'i> {
    fn new(root: N<'a, 'i>) -> Self {
        let mut ids = HashMap::new();
        let mut links: HashMap<&'a str, Vec<String>> = HashMap::new();
        for n in root.descendants().filter(roxmltree::Node::is_element) {
            if let Some(id) = n.attribute("id") {
                ids.entry(id).or_insert(n);
            }
            if n.tag_name().name() == "OnetoN"
                && let Some(list) = n.parent_element()
            {
                links.entry(list.tag_name().name()).or_default().push(first_text(n));
            }
        }
        Doc { ids, links }
    }

    fn by_id(&self, id: &str) -> Option<N<'a, 'i>> {
        self.ids.get(id).copied()
    }

    /// `ZU.xpathText(doc, '//<list>/OnetoN[starts-with(text(), "<id>")]')`.
    fn starting(&self, list: &str, id: &str) -> Option<String> {
        let hits: Vec<&str> = self.links.get(list).map_or_default(|l| l.iter().filter(|t| t.starts_with(id)).map(String::as_str).collect());
        (!hits.is_empty()).then(|| hits.join(", "))
    }

    /// The same with `contains(text(), "<id>")`, each hit whole.
    fn containing(&self, list: &str, id: &str) -> Vec<&str> {
        self.links.get(list).map_or_default(|l| l.iter().filter(|t| t.contains(id)).map(String::as_str).collect())
    }

    /// `Name` of each id after the first (`attachName`).
    fn names(&self, ids: Option<String>) -> Vec<String> {
        let Some(ids) = ids.filter(|s| !s.is_empty()) else { return Vec::new() };
        ids.split(';').skip(1).map(|id| self.by_id(id).and_then(|n| xpath_text(&[n], "Name")).unwrap_or_default()).collect()
    }

    /// `attachPersons`.
    fn persons(&self, item: &mut Item, ids: Option<String>, kind: &str) {
        let Some(ids) = ids.filter(|s| !s.is_empty()) else { return };
        for id in ids.split(';').skip(1) {
            let Some(p) = self.by_id(id) else { continue };
            let get = |f: &str| xpath_text(&[p], f).filter(|s| !s.is_empty());
            let (last, first, middle) = (get("LastName"), get("FirstName"), get("MiddleName"));
            match (last, first) {
                (Some(last), Some(mut first)) => {
                    if let Some(m) = middle {
                        first.push(' ');
                        first.push_str(&m);
                    }
                    item.creators.push(Creator::person(Some(first), Some(last), kind));
                }
                (Some(last), None) => item.creators.push(Creator::institution(Some(last), kind)),
                _ => {}
            }
        }
    }
}

/// XPath's `text()` in a string test: the element's first text node.
fn first_text(n: N) -> String {
    n.children().find(roxmltree::Node::is_text).and_then(|t| t.text()).unwrap_or_default().to_string()
}

fn add_extra(item: &mut Item, prefix: &str, text: Option<String>) {
    if let Some(t) = text.filter(|s| !s.is_empty()) {
        let extra = format!("{}{prefix}: {t}\n", item.get("extra").unwrap_or_default());
        item.set("extra", Some(extra));
    }
}

/// `extractPages`: the last line, digits and dashes only.
fn pages(s: Option<String>) -> String {
    let Some(s) = s else { return String::new() };
    s.split('\n').next_back().unwrap_or_default().chars().filter(|c| c.is_ascii_digit() || matches!(c, '-' | '–')).collect()
}

/// One `Reference`.
fn reference(r: N, doc: &Doc, root: N, version: &str, tags: &HashMap<String, Vec<String>>) -> (String, Item, bool) {
    let get = |f: &str| xpath_text(&[r], f).filter(|s| !s.is_empty());
    let ty = get("ReferenceType");
    let mut item = Item::new(ty.as_deref().and_then(|t| TYPES.iter().find(|(c, _)| *c == t)).map_or("journalArticle", |(_, z)| z));
    item.source = xml::leaves(r);
    let id = r.attribute("id").unwrap_or_default().to_string();
    let mut title = xpath_text(&[r], "Title");
    if let Some(sub) = get("Subtitle") {
        title = Some(format!("{}: {sub}", title.unwrap_or_default()));
    }
    item.set("title", title);
    for (field, tag) in [("abstractNote", "Abstract"), ("url", "OnlineAddress"), ("volume", "Volume"), ("issue", "Number"), ("DOI", "DOI"), ("ISBN", "ISBN"), ("edition", "Edition"), ("place", "PlaceOfPublication"), ("numberOfVolumes", "NumberOfVolumes")] {
        item.set(field, xpath_text(&[r], tag));
    }
    add_extra(&mut item, "PMID", get("PubMedID"));
    add_extra(&mut item, "Citation Key", get("BibTeXKey"));
    item.set("pages", Some(pages(get("PageRange"))));
    item.set("numPages", Some(pages(get("PageCount"))));
    item.set("date", get("DateForSorting").or_else(|| get("Date")).or_else(|| get("Year")));
    item.set("accessDate", xpath_text(&[r], "AccessDate"));
    for field in ["Notes", "TableOfContents", "Evaluation"] {
        item.notes.extend(get(field));
    }
    if let Some(series) = get("SeriesTitleID") {
        item.set("series", doc.by_id(&series).and_then(|n| xpath_text(&[n], "Name")));
    }
    if let Some(periodical) = get("PeriodicalID") {
        let p = doc.by_id(&periodical);
        let pget = |f: &str| p.and_then(|n| xpath_text(&[n], f)).filter(|s| !s.is_empty());
        item.set("publicationTitle", pget("Name"));
        item.set("ISSN", pget("ISSN"));
        item.set("journalAbbreviation", pget("StandardAbbreviation").or_else(|| pget("UserAbbreviation1")).or_else(|| pget("UserAbbreviation2")));
    }
    doc.persons(&mut item, doc.starting("ReferenceAuthors", &id), "author");
    doc.persons(&mut item, doc.starting("ReferenceEditors", &id), "editor");
    doc.persons(&mut item, doc.starting("ReferenceCollaborators", &id), "contributor");
    doc.persons(&mut item, doc.starting("ReferenceOrganizations", &id), "contributor");
    let publishers = doc.names(doc.starting("ReferencePublishers", &id));
    if !publishers.is_empty() {
        item.set("publisher", Some(publishers.join("; ")));
    }
    let keywords = doc.names(doc.starting("ReferenceKeywords", &id));
    if !keywords.is_empty() {
        item.tags = keywords;
    }
    if let Some(t) = tags.get(&id) {
        item.tags.extend(t.iter().cloned());
    }
    // Knowledge items (quotations, summaries) on this reference, each a note.
    for k in xml::descendants(root, "KnowledgeItem").filter(|k| xml::children(*k, "ReferenceID").any(|c| xml::text(c) == id)) {
        let kget = |f: &str| xpath_text(&[k], f).filter(|s| !s.is_empty());
        let mut note = String::new();
        if let Some(t) = kget("CoreStatement") {
            note.push_str("<h1>");
            note.push_str(&t);
            note.push_str("</h1>\n");
        }
        if let Some(t) = kget("Text") {
            note.push_str("<p>");
            note.push_str(&t);
            note.push_str("</p>\n");
        }
        let p = pages(kget("PageRange"));
        if !p.is_empty() {
            note.push_str("<i>");
            note.push_str(&p);
            note.push_str("</i>");
        }
        if !note.is_empty() {
            item.notes.push(note);
        }
    }
    let mut only_library = Vec::new();
    let mut only_call_number = Vec::new();
    for loc in xml::descendants(root, "Locations").flat_map(|l| xml::children(l, "Location")).filter(|l| xml::children(*l, "ReferenceID").any(|c| xml::text(c) == id)) {
        let lget = |f: &str| xpath_text(&[loc], f).filter(|s| !s.is_empty());
        let mut address = lget("Address");
        if !version.starts_with('5') {
            // Citavi 6 writes the address as JSON with the link in `UriString`.
            address = address.and_then(|a| serde_json::from_str::<serde_json::Value>(&a).ok()).and_then(|j| j.get("UriString").and_then(|u| u.as_str()).map(str::to_string)).filter(|s| !s.is_empty());
        }
        let kind = lget("MirrorsReferencePropertyId");
        if let Some(address) = address {
            if kind.as_deref() == Some("Doi") && !item.has("DOI") {
                item.set("DOI", Some(address));
            } else if kind.as_deref() == Some("PubMedId") && !item.get("extra").is_some_and(|e| e.contains("PMID")) {
                add_extra(&mut item, "PMID", Some(address));
            } else if address.starts_with("http://") || address.starts_with("https://") {
                item.attachments.push(Attachment { title: "Online".into(), path: address, mime_type: None });
            } else {
                item.attachments.push(Attachment { title: "Full Text".into(), path: address, mime_type: None });
            }
        }
        let library_name = |id: &str| doc.by_id(id).and_then(|n| xpath_text(&[n], "Name"));
        match (lget("CallNumber"), lget("LibraryID")) {
            (Some(call), Some(lib)) => {
                item.set("callNumber", Some(call));
                item.set("libraryCatalog", library_name(&lib));
            }
            (Some(call), None) => only_call_number.push(call),
            (None, Some(lib)) => only_library.push(library_name(&lib)),
            (None, None) => {}
        }
    }
    if !item.has("callNumber") {
        if let Some(call) = only_call_number.into_iter().next() {
            item.set("callNumber", Some(call));
        } else if let Some(lib) = only_library.into_iter().next() {
            item.set("libraryCatalog", lib);
        }
    }
    // The translator keeps the DOI in Extra for every type but these two, from when only they
    // had the field; it goes there only for a type that still has none (the BibTeX export
    // would otherwise write it twice).
    if let Some(doi) = item.get("DOI").map(str::to_string)
        && !matches!(item.item_type.as_str(), "journalArticle" | "conferencePaper")
        && !field_valid("DOI", &item.item_type)
    {
        add_extra(&mut item, "DOI", Some(doi));
    }
    (id, item, ty.as_deref() == Some("Contribution"))
}

/// Every reference of a Citavi project, contributions (chapters) last with their book's
/// details, as the translator completes them.
pub fn read(text: &str) -> Vec<Result<Item, String>> {
    let parsed = match xml::parse_file(text) {
        Ok(d) => d,
        Err(e) => return vec![Err(e)],
    };
    let root = parsed.root();
    let doc = Doc::new(root);
    let version = xml::descendants(root, "CitaviExchangeData").chain(std::iter::once(parsed.root_element())).find(|n| n.tag_name().name() == "CitaviExchangeData").and_then(|n| n.attribute("Version")).unwrap_or_default();
    // Groups become tags on the references and knowledge items they hold.
    let mut tags: HashMap<String, Vec<String>> = HashMap::new();
    for group in xml::descendants(root, "Groups").flat_map(|g| xml::children(g, "Group")) {
        let id = group.attribute("id").unwrap_or_default();
        let name = xpath_text(&[group], "Name").unwrap_or_default();
        for link in doc.containing("ReferenceGroups", id).into_iter().chain(doc.containing("KnowledgeItemGroups", id)) {
            let refid = link.split(';').next().unwrap_or_default().to_string();
            tags.entry(refid).or_default().push(name.clone());
        }
    }
    let refs: Vec<(String, Item, bool)> = xml::descendants(root, "References").flat_map(|r| xml::children(r, "Reference")).map(|r| reference(r, &doc, root, version, &tags)).collect();
    let by_id: HashMap<&str, &Item> = refs.iter().map(|(id, item, _)| (id.as_str(), item)).collect();
    let mut out: Vec<Result<Item, String>> = refs.iter().filter(|(_, _, contribution)| !contribution).map(|(_, item, _)| Ok(item.clone())).collect();
    for (id, item, _) in refs.iter().filter(|(_, _, contribution)| *contribution) {
        let mut item = item.clone();
        let container = doc.containing("ReferenceReferences", id).join(", ");
        if !container.is_empty()
            && let Some(book) = by_id.get(container.split(';').next().unwrap_or_default())
        {
            if book.get("type") == Some("ConferenceProceedings") {
                item.item_type = "conferencePaper".into();
            }
            item.set("publicationTitle", book.get("title"));
            for f in ["place", "publisher", "ISBN", "volume", "edition", "series"] {
                item.set(f, book.get(f));
            }
            for c in &book.creators {
                let mut c = c.clone();
                if c.kind == "author" {
                    c.kind = "bookAuthor".into();
                }
                item.creators.push(c);
            }
        }
        out.push(Ok(item));
    }
    out
}
