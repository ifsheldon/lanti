//! PubMed XML (`<PubmedArticleSet><PubmedArticle><MedlineCitation>…`): what PubMed's "Save"
//! and NCBI's E-utilities (`efetch … retmode=xml`) give, articles and NCBI Bookshelf books.
//!
//! A port of the import half of Zotero's "PubMed XML" translator (`PubMed XML.js`), Copyright
//! © 2017-2020 Simon Kornblith, Michael Berkowitz, Avram Lyon, Sebastian Karcher, and Rintze
//! Zelle, and of `ZU.capitalizeTitle` (`utilities.js`, Copyright © 2009 Center for History and
//! New Media, George Mason University). Licensed under the GNU Affero General Public License,
//! version 3 or later. Two changes: a journal abbreviation taken from `MedlineTA` is the
//! article's own (the translator searches the whole file, joining every article's), and an
//! author with no first name gets none (the translator's gives "null").

use crate::item::{Attachment, Creator, Item, clean_author, str_to_iso, trim_internal};
use crate::pattern::re;
use crate::xml::{self, N, select, xpath_text};
use crate::{Format, Reader, Source};
use regex::Regex;
use std::sync::OnceLock;

pub const FORMAT: Format = Format { id: "pubmed-xml", name: "PubMed XML", extensions: &["xml"], detect, reader: Reader::Text(read) };

/// `detectImport`: `<PubmedArticleSet>` in the first 1,000 characters. The root of that name
/// is the signature.
fn detect(src: &Source) -> u8 {
    let Some(text) = src.text else { return 0 };
    if xml::root(text).is_some_and(|r| r.name == "PubmedArticleSet") {
        return 95;
    }
    let head = text.get(..text.floor_char_boundary(1000)).unwrap_or_default();
    if head.contains("<PubmedArticleSet>") { 90 } else { 0 }
}

/// The child elements of `n` named `name` whose attribute `attr` is `value`, their text joined
/// with `, ` (`ZU.xpathText(n, 'name[@attr="value"]')`).
fn text_where(from: &[N], path: &str, attr: &str, value: &str) -> Option<String> {
    let texts: Vec<String> = select(from, path).into_iter().filter(|n| n.attribute(attr) == Some(value)).map(xml::text).collect();
    (!texts.is_empty()).then(|| texts.join(", "))
}

const SKIP_WORDS: &[&str] = &["but", "or", "yet", "so", "for", "and", "nor", "a", "an", "the", "at", "by", "from", "in", "into", "of", "on", "to", "with", "up", "down", "as"];

/// `ZU.capitalizeTitle(s, force)`. Without `force` it only tidies white space and ` : ` (the
/// "capitalize titles" preference is off by default); with it, title case: every word that
/// isn't already mixed case capitalised, except short function words inside the title that
/// don't follow a colon, `?` or `!`. HTML tags are kept where they were.
pub(crate) fn capitalize_title(s: &str, force: bool) -> String {
    let s = trim_internal(s).replace(" : ", ": ");
    if !force || s.is_empty() {
        return s;
    }
    static TAGS: OnceLock<Regex> = OnceLock::new();
    let tags: Vec<(usize, String)> = re(&TAGS, r"<[^>]+>").find_iter(&s).map(|m| (m.start(), m.as_str().to_string())).collect();
    let cleaned = re(&TAGS, r"<[^>]+>").replace_all(&s, "").into_owned();
    // The translator's `split` on a one-character delimiter, the delimiters kept.
    let delimiter = |c: char| matches!(c, ' ' | '/' | '\u{2d}' | '\u{ad}' | '\u{2010}'..='\u{2015}' | '\u{2212}' | '\u{2e3a}' | '\u{2e3b}');
    let mut words: Vec<String> = Vec::new();
    let mut cur = String::new();
    for c in cleaned.chars() {
        if delimiter(c) {
            words.push(std::mem::take(&mut cur));
            words.push(c.to_string());
        } else {
            cur.push(c);
        }
    }
    words.push(cur);
    let upper_case = cleaned.to_uppercase() == cleaned;
    let last = words.len().saturating_sub(1);
    let mut previous: Option<usize> = None;
    let mut out = String::new();
    for i in 0..words.len() {
        let w = words.get(i).cloned().unwrap_or_default();
        let is_delimiter = w.chars().count() == 1 && w.chars().all(delimiter);
        let mut new = w.clone();
        if !w.is_empty() && !is_delimiter {
            let lower = w.to_lowercase();
            if upper_case || w == lower {
                static NON_LETTERS: OnceLock<Regex> = OnceLock::new();
                let bare = re(&NON_LETTERS, r"[^a-zA-Z]+").replace(&lower, "");
                let after_colon = previous.and_then(|p| words.get(p)).and_then(|p| p.chars().last()).is_some_and(|c| matches!(c, ':' | '?' | '!'));
                if SKIP_WORDS.contains(&bare.as_ref()) && i != 0 && i != last && !after_colon {
                    new = lower;
                } else {
                    // Punctuation at the start (`¿Qué`) is capitalised with the first letter.
                    let punct = w.chars().take_while(|c| matches!(c, '\'' | '"' | '¡' | '¿' | '“' | '‘' | '„' | '«') || c.is_whitespace()).count();
                    let n = punct + 1;
                    new = w.chars().take(n).collect::<String>().to_uppercase();
                    new.push_str(&w.chars().skip(n).collect::<String>().to_lowercase());
                }
            }
            previous = Some(i);
        }
        out.push_str(&new);
    }
    for (offset, tag) in tags {
        let at = out.floor_char_boundary(offset);
        out.insert_str(at, &tag);
    }
    out
}

/// `processAuthors`.
fn authors(item: &mut Item, lists: &[N]) {
    for list in lists {
        let kind = if list.attribute("Type") == Some("editors") { "editor" } else { "author" };
        for author in xml::children(*list, "Author") {
            let last = xpath_text(&[author], "LastName");
            let mut first = xpath_text(&[author], "FirstName").filter(|s| !s.is_empty()).or_else(|| xpath_text(&[author], "ForeName"));
            if let (Some(suffix), Some(f)) = (xpath_text(&[author], "Suffix").filter(|s| !s.is_empty()), first.as_mut())
                && !f.is_empty()
            {
                f.push_str(", ");
                f.push_str(&suffix);
            }
            let (has_last, has_first) = (last.as_deref().is_some_and(|s| !s.is_empty()), first.as_deref().is_some_and(|s| !s.is_empty()));
            if has_first || has_last {
                let mut c = clean_author(&format!("{}, {}", last.unwrap_or_default(), first.unwrap_or_default()), kind, true);
                for part in [&mut c.last, &mut c.first].into_iter().flatten() {
                    if part.to_uppercase() == *part {
                        *part = capitalize_title(part, true);
                    }
                }
                item.creators.push(c);
            } else if let Some(name) = xpath_text(&[author], "CollectiveName").filter(|s| !s.is_empty()) {
                item.creators.push(Creator::institution(Some(name), kind));
            }
        }
    }
}

/// A title without its final period.
fn without_period(t: String) -> String {
    match t.strip_suffix('.') {
        Some(s) => s.to_string(),
        None => t,
    }
}

/// `MedlinePgn` with each shortened range written out (`1021-9` → `1021-1029`).
fn expand_pages(pages: &str) -> String {
    static RANGE: OnceLock<Regex> = OnceLock::new();
    re(&RANGE, r"(\d+)-(\d+)")
        .replace_all(pages, |c: &regex::Captures| {
            let (start, end) = (&c[1], &c[2]);
            match start.len().checked_sub(end.len()).filter(|d| *d > 0) {
                Some(diff) => format!("{start}-{}{end}", start.get(..diff).unwrap_or_default()),
                None => c[0].to_string(),
            }
        })
        .into_owned()
}

/// One `PubmedArticle`.
fn article(art: N) -> Result<Item, String> {
    let citation = xml::child(art, "MedlineCitation").ok_or("the article has no MedlineCitation")?;
    let article = xml::child(citation, "Article").ok_or("the article has no Article")?;
    let a = [article];
    let preprint = text_where(&a, "PublicationTypeList/PublicationType", "UI", "D000076942").is_some();
    let mut item = Item::new(if preprint { "preprint" } else { "journalArticle" });
    if let Some(title) = xpath_text(&a, "ArticleTitle").filter(|s| !s.is_empty()).or_else(|| xpath_text(&a, "VernacularTitle")).filter(|s| !s.is_empty()) {
        item.set("title", Some(without_period(title)));
    }
    if let Some(pages) = xpath_text(&a, "Pagination/MedlinePgn").filter(|s| !s.is_empty()) {
        item.set("pages", Some(expand_pages(&pages)));
    }
    if preprint {
        item.set("archiveID", text_where(&a, "ELocationID", "EIdType", "pii"));
    } else if !item.has("pages") {
        item.set("pages", text_where(&a, "ELocationID", "EIdType", "pii"));
    }
    if let Some(journal) = xml::child(article, "Journal") {
        let j = [journal];
        item.set("ISSN", xpath_text(&j, "ISSN"));
        let medline_ta = || xml::descendants(art, "MedlineTA").map(xml::text).collect::<Vec<_>>().join(", ");
        if let Some(abbr) = xpath_text(&j, "ISOAbbreviation").filter(|s| !s.is_empty()) {
            item.set("journalAbbreviation", Some(abbr));
        } else if let Some(abbr) = Some(medline_ta()).filter(|s| !s.is_empty()) {
            item.set("journalAbbreviation", Some(abbr));
        }
        if let Some(title) = xpath_text(&j, "Title").filter(|s| !s.is_empty()) {
            let mut title = trim_internal(&title);
            static PLACE: OnceLock<Regex> = OnceLock::new();
            if let Some(c) = re(&PLACE, r" \(([^)]+)\)$").captures(&title) {
                item.set("place", Some(&c[1]));
                let at = c.get(0).map_or(title.len(), |m| m.start());
                title.truncate(at);
            }
            // An acronym in the title (two capitals at a word's start) is left as it is, unless
            // the whole title is in capitals and has more than one word.
            static ACRONYM: OnceLock<Regex> = OnceLock::new();
            let acronym = re(&ACRONYM, r"(?-u:\b)[A-Z]{2}").is_match(&title) && (title.to_uppercase() != title || !title.contains(char::is_whitespace));
            if !acronym {
                title = capitalize_title(&title, true);
            }
            item.set("publicationTitle", Some(title));
        } else if let Some(abbr) = item.get("journalAbbreviation").map(str::to_string) {
            item.set("publicationTitle", Some(abbr));
        }
        if let Some(t) = item.get("publicationTitle").map(|t| capitalize_title(t, false)) {
            item.set("publicationTitle", Some(t));
        }
        if preprint {
            let repository = item.get("publicationTitle").map(str::to_string);
            item.set("repository", repository);
            item.set("publicationTitle", None::<String>);
            item.set("journalAbbreviation", None::<String>);
        }
        if let Some(issue) = xml::child(journal, "JournalIssue") {
            let i = [issue];
            item.set("volume", xpath_text(&i, "Volume"));
            item.set("issue", xpath_text(&i, "Issue"));
            if let Some(date) = xml::child(issue, "PubDate") {
                let d = [date];
                let some = |p: &str| xpath_text(&d, p).filter(|s| !s.is_empty());
                let (day, month, year) = (some("Day"), some("Month"), some("Year"));
                // JavaScript writes a missing part as "null" when it builds these strings.
                let year_s = || year.clone().unwrap_or_else(|| "null".into());
                let date = if let Some(day) = day {
                    let month = month.unwrap_or_else(|| "null".into());
                    if month.chars().any(|c| c.is_ascii_digit()) { str_to_iso(&format!("{}-{month}-{day}", year_s())) } else { str_to_iso(&format!("{month} {day}, {}", year_s())) }
                } else if let Some(month) = month {
                    str_to_iso(&format!("{month}/{}", year_s()))
                } else if year.is_some() {
                    year.clone()
                } else {
                    xpath_text(&d, "MedlineDate")
                };
                item.set("date", date);
            }
        }
    }
    authors(&mut item, &select(&a, "AuthorList"));
    item.set("language", xpath_text(&a, "Language"));
    let c = [citation];
    for heading in select(&c, "MeshHeadingList/MeshHeading") {
        item.tags.extend(xpath_text(&[heading], "DescriptorName"));
    }
    item.tags.extend(select(&c, "KeywordList/Keyword").into_iter().map(xml::text));
    let mut abstract_note = String::new();
    for section in select(&a, "Abstract/AbstractText") {
        let mut paragraph = xml::text(section).trim().to_string();
        if !paragraph.is_empty() {
            paragraph.push('\n');
        }
        if let Some(label) = section.attribute("Label").filter(|l| !l.is_empty() && *l != "UNLABELLED") {
            paragraph = format!("{label}: {paragraph}");
        }
        abstract_note.push_str(&paragraph);
    }
    item.set("abstractNote", Some(abstract_note));
    let ids = select(&[art], "PubmedData/ArticleIdList");
    item.set("DOI", text_where(&ids, "ArticleId", "IdType", "doi"));
    if let Some(pmid) = xpath_text(&c, "PMID").filter(|s| !s.is_empty()) {
        item.set("PMID", Some(pmid));
    }
    if let Some(pmcid) = text_where(&ids, "ArticleId", "IdType", "pmc").filter(|s| !s.is_empty()) {
        item.set("PMCID", Some(pmcid));
    }
    Ok(item)
}

/// One `PubmedBookArticle`.
fn book(b: N) -> Result<Item, String> {
    let citation = xml::child(b, "BookDocument").ok_or("the book has no BookDocument")?;
    let c = [citation];
    let section_title = xpath_text(&c, "ArticleTitle").filter(|s| !s.is_empty());
    let mut item = Item::new(if section_title.is_some() { "bookSection" } else { "book" });
    let is_section = section_title.is_some();
    item.set("title", section_title);
    let book = select(&c, "Book[1]");
    if let Some(title) = xpath_text(&book, "BookTitle").filter(|s| !s.is_empty()) {
        item.set(if is_section { "publicationTitle" } else { "title" }, Some(without_period(title)));
    }
    item.set("date", xpath_text(&book, "PubDate/Year"));
    item.set("edition", xpath_text(&book, "Edition"));
    item.set("series", xpath_text(&book, "CollectionTitle"));
    item.set("volume", xpath_text(&book, "Volume"));
    item.set("place", xpath_text(&book, "Publisher/PublisherLocation"));
    item.set("publisher", xpath_text(&book, "Publisher/PublisherName"));
    if is_section {
        authors(&mut item, &select(&c, "AuthorList"));
    }
    authors(&mut item, &select(&book, "AuthorList"));
    item.set("language", xpath_text(&c, "Language"));
    item.set("abstractNote", xpath_text(&c, "Abstract/AbstractText"));
    item.set("rights", xpath_text(&c, "Abstract/CopyrightInformation"));
    item.set("ISBN", xpath_text(&book, "Isbn"));
    let pmid = xpath_text(&c, "PMID").filter(|s| !s.is_empty());
    if let Some(p) = &pmid {
        item.set("extra", Some(format!("PMID: {p}")));
    }
    item.set("callNumber", text_where(&c, "ArticleIdList/ArticleId", "IdType", "bookaccession"));
    if let Some(call) = item.get("callNumber").map(str::to_string) {
        let url = format!("http://www.ncbi.nlm.nih.gov/books/{call}/");
        if pmid.is_some() {
            item.set("url", Some(url.as_str()));
            if is_section {
                item.attachments.push(Attachment { title: "Printable HTML".into(), path: format!("{url}?report=printable"), mime_type: Some("text/html".into()) });
            }
        } else {
            item.attachments.push(Attachment { title: "NCBI Bookshelf entry".into(), path: url, mime_type: Some("text/html".into()) });
        }
    }
    Ok(item)
}

/// Every article of the file, then every book, as the translator reads them.
pub fn read(text: &str) -> Vec<Result<Item, String>> {
    let doc = match xml::parse_file(text) {
        Ok(d) => d,
        Err(e) => return vec![Err(e)],
    };
    let set = doc.root_element();
    if set.tag_name().name() != "PubmedArticleSet" {
        return vec![Err("the file's root isn't PubmedArticleSet".into())];
    }
    let mut out: Vec<Result<Item, String>> = xml::children(set, "PubmedArticle").map(article).collect();
    out.extend(xml::children(set, "PubmedBookArticle").map(book));
    out
}
