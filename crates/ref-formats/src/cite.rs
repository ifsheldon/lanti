//! An item as citation styles take it: CSL's variables, names and dates, the way Zotero hands
//! them to its formatter, and an entry of a bibliography made into one.
//!
//! [`to_csl`] is a port of `Zotero.Utilities.Item.itemToCSLJSON`, `extraToCSL` and
//! `parseParticles` (`utilities_item.js`), Copyright © 2021 Corporation for Digital Scholarship,
//! licensed under the GNU Affero General Public License, version 3 or later; `parseParticles` is
//! from citeproc-js, Copyright © 2009-2019 Frank Bennett, licensed under the same.

use crate::bibtex::Entry;
use crate::date::{Edtf, Ymd, edtf, named_span, era_year, looks_like_edtf, str_to_date};
use crate::item::Item;
use crate::pattern::re;
use crate::schema::{CSL_DATES, CSL_NAMES, CSL_TEXT, CSL_TYPES, creator_in_lower, csl_variable, primary_creator};
use crate::{bibtex_item, latex, names};
use regex::{Captures, Regex};
use serde_json::{Map, Value, json};
use std::sync::OnceLock;

/// Fields whose words a style may set in other letters: braces in them mean something.
const TITLES: &[&str] = &["title", "subtitle", "titleaddon", "shorttitle", "booktitle", "booksubtitle", "journal", "journaltitle", "fjournal", "shortjournal", "maintitle", "series", "origtitle"];

/// The kinds of article whose address isn't said where they have pages.
const PRINTED: &[&str] = &["journalArticle", "newspaperArticle", "magazineArticle"];

/// The entry as CSL data, its citation key the `id`. `addresses`: an article with pages has its URL
/// too (Zotero's setting, off unless asked for).
pub fn entry(e: &Entry, addresses: bool) -> Map<String, Value> {
    let mut item = bibtex_item::read_as(e, |name, tex| latex::rich(tex, TITLES.contains(&name)));
    if let Some(l) = item.get("language").and_then(language_code) {
        item.set("language", Some(l));
    }
    // `month = {May-June}`, of which an item's date has one.
    let said = |name: &str| e.fields.iter().find(|f| f.name.eq_ignore_ascii_case(name)).map(|f| f.value.latex());
    if said("date").is_none()
        && let Some(span) = said("month").zip(said("year")).map(|(m, y)| format!("{m} {y}")).filter(|s| named_span(s).is_some())
    {
        item.set("date", Some(span));
    }
    let item = item.to_write();
    let mut out = to_csl(&item);
    // `and others`: said of the last name, as Zotero does where `et al.` is typed after one.
    for f in &e.fields {
        let kind = match f.name.as_str() {
            "author" => primary_creator(&item.item_type),
            name => creator_in_lower(name, &item.item_type).unwrap_or(if name == "editor" { "editor" } else { continue }),
        };
        if names::and_others(&f.value.latex())
            && let Some(last) = out.get_mut(role(kind, &item.item_type).unwrap_or_default()).and_then(Value::as_array_mut).and_then(|l| l.last_mut()).and_then(Value::as_object_mut)
        {
            last.insert("dropping-particle".into(), "et al.".into());
        }
    }
    out.insert("id".into(), e.key.as_str().into());
    if !addresses && PRINTED.contains(&item.item_type.as_str()) && item.has("pages") {
        out.remove("URL");
        out.remove("accessed");
    }
    out
}

/// CSL's name for a kind of creator.
fn role(kind: &str, ty: &str) -> Option<&'static str> {
    CSL_NAMES.iter().find(|(z, _)| *z == kind).map(|(_, r)| *r).or_else(|| (kind == primary_creator(ty)).then_some("author"))
}

/// The language the letters of `title` are of, when they aren't Latin ones: for an entry that
/// doesn't say its language.
pub fn language_of(title: &str) -> Option<&'static str> {
    let mut counts = [("ja", 0usize), ("ko", 0), ("zh", 0), ("ru", 0), ("el", 0), ("ar", 0), ("he", 0), ("th", 0)];
    let mut latin = 0usize;
    let mut tag = false;
    for (i, c) in title.char_indices() {
        // A tag's letters (`<span class="nocase">`) are nobody's words.
        if tag || c == '<' && title.get(i + 1..).is_some_and(|r| r.starts_with(|c: char| c == '/' || c.is_ascii_alphabetic()) && r.contains('>')) {
            tag = c != '>';
            continue;
        }
        let which = match c {
            '\u{3041}'..='\u{30fa}' | '\u{31f0}'..='\u{31ff}' => 0,
            '\u{1100}'..='\u{11ff}' | '\u{3130}'..='\u{318f}' | '\u{ac00}'..='\u{d7a3}' => 1,
            '\u{3400}'..='\u{4dbf}' | '\u{4e00}'..='\u{9fff}' | '\u{f900}'..='\u{faff}' | '\u{20000}'..='\u{3fffd}' => 2,
            '\u{400}'..='\u{52f}' => 3,
            '\u{370}'..='\u{3ff}' | '\u{1f00}'..='\u{1fff}' => 4,
            '\u{600}'..='\u{6ff}' | '\u{750}'..='\u{77f}' => 5,
            '\u{590}'..='\u{5ff}' => 6,
            '\u{e00}'..='\u{e7f}' => 7,
            c => {
                latin += usize::from(c.is_alphabetic());
                continue;
            }
        };
        if let Some((_, n)) = counts.get_mut(which) {
            *n += 1;
        }
    }
    let [(_, kana), (_, hangul), (_, han), ..] = counts;
    let (lang, most) = counts.into_iter().rev().max_by_key(|(_, n)| *n)?;
    // A Japanese title may be mostly Han, and a word of Han says as much as a longer Latin one.
    match (kana, hangul, han) {
        (1.., _, _) if (kana + han) * 3 > latin => Some("ja"),
        (_, 1.., _) if (hangul + han) * 3 > latin => Some("ko"),
        (0, 0, 1..) if han * 3 > latin => Some("zh"),
        _ => (most > latin).then_some(lang),
    }
}

/// The names BibLaTeX and people have for languages, as the codes styles know.
const LANGUAGES: &[(&str, &str)] = &[
    ("en", "english anglais englisch 英文 英语 英語"),
    ("en-US", "american usenglish"),
    ("en-GB", "british ukenglish"),
    ("en-AU", "australian"),
    ("en-CA", "canadian"),
    ("en-NZ", "newzealand"),
    ("zh", "chinese 中文 汉语 漢語 中国语 中國語"),
    ("zh-CN", "简体中文 chinese-simplified chinese-hans schinese"),
    ("zh-TW", "繁体中文 繁體中文 chinese-traditional chinese-hant tchinese"),
    ("ja", "japanese 日本語 日文 日语 日語"),
    ("ko", "korean 한국어 韩文 韓文"),
    ("de", "german ngerman germanb deutsch allemand 德文 德语"),
    ("de-AT", "austrian naustrian"),
    ("de-CH", "swissgerman nswissgerman"),
    ("fr", "french francais français acadian canadien frenchb französisch 法文 法语"),
    ("es", "spanish español espanol castellano 西班牙语"),
    ("it", "italian italiano"),
    ("pt", "portuguese portuges português"),
    ("pt-BR", "brazil brazilian"),
    ("ru", "russian русский 俄文 俄语"),
    ("uk", "ukrainian українська"),
    ("nl", "dutch nederlands"),
    ("pl", "polish polski"),
    ("cs", "czech čeština"),
    ("sk", "slovak"),
    ("sl", "slovene slovenian"),
    ("hr", "croatian"),
    ("sr", "serbian serbianc"),
    ("bg", "bulgarian"),
    ("ro", "romanian"),
    ("hu", "hungarian magyar"),
    ("el", "greek polutonikogreek"),
    ("la", "latin classiclatin ecclesiasticlatin medievallatin"),
    ("tr", "turkish türkçe"),
    ("da", "danish dansk"),
    ("sv", "swedish svenska"),
    ("nb", "norwegian norsk"),
    ("nn", "nynorsk"),
    ("fi", "finnish suomi"),
    ("et", "estonian"),
    ("lv", "latvian"),
    ("lt", "lithuanian"),
    ("is", "icelandic"),
    ("ga", "irish"),
    ("cy", "welsh"),
    ("ca", "catalan català"),
    ("eu", "basque"),
    ("gl", "galician"),
    ("he", "hebrew"),
    ("ar", "arabic"),
    ("fa", "persian farsi"),
    ("hi", "hindi"),
    ("th", "thai"),
    ("vi", "vietnamese"),
    ("id", "indonesian bahasa bahasai indon"),
    ("ms", "malay malayan bahasam melayu"),
];

fn language_code(name: &str) -> Option<&'static str> {
    let name = name.trim().to_lowercase();
    LANGUAGES.iter().find(|(_, names)| names.split(' ').any(|n| n == name)).map(|(code, _)| *code)
}

fn quoted(date: &str) -> Option<&str> {
    let inner = date.trim().strip_prefix(['"', '“'])?.strip_suffix(['"', '”'])?;
    (!inner.is_empty()).then_some(inner)
}

fn edtf_parts(d: &Edtf) -> Value {
    let parts = |(y, m, d): Ymd| std::iter::once(y).chain(m.map(i64::from)).chain(d.map(i64::from)).collect::<Vec<i64>>();
    let ends: Vec<Vec<i64>> = std::iter::once(d.begin).chain(d.end).map(parts).collect();
    let mut out = json!({ "date-parts": ends });
    if let Some(o) = out.as_object_mut().filter(|_| d.circa) {
        o.insert("circa".into(), true.into());
    }
    out
}

/// A field's date: its parts, or its words when it has no year or is one only a person can read.
fn date(s: &str, accessed: bool) -> Value {
    if !accessed {
        if let Some(words) = quoted(s) {
            return json!({ "literal": words });
        }
        if let Some(d) = edtf(s) {
            return edtf_parts(&d);
        }
        if looks_like_edtf(s) {
            return json!({ "literal": s });
        }
    }
    if !accessed && let Some(d) = named_span(s) {
        return edtf_parts(&d);
    }
    let d = str_to_date(s);
    let Some(year) = d.year else { return json!({ "literal": s }) };
    let mut parts = vec![era_year(&year).or_else(|| year.parse().ok()).map_or_else(|| Value::from(year), Value::from)];
    if let Some(m) = d.month {
        parts.push((m + 1).into());
        parts.extend(d.day.filter(|d| *d != 0).map(Value::from));
    }
    let mut out = json!({ "date-parts": [parts] });
    if let Some((o, season)) = out.as_object_mut().zip(d.part.filter(|_| d.month.is_none())) {
        o.insert("season".into(), season.into());
    }
    out
}

/// CSL's names for what `Extra` may have a line for, as they are.
const EXTRA_NAMES: &[&str] = &[
    "abstract", "accessed", "annote", "archive", "archive-place", "author", "authority", "call-number", "chapter-number", "citation-label", "citation-number", "collection-editor", "collection-number", "collection-title", "composer", "container", "container-author", "container-title", "container-title-short", "dimensions", "director", "edition", "editor", "editorial-director", "event", "event-date", "event-place", "first-reference-note-number", "genre", "illustrator", "interviewer", "issue", "issued", "jurisdiction", "keyword", "language", "locator", "medium", "note", "number", "number-of-pages", "number-of-volumes", "original-author", "original-date", "original-publisher", "original-publisher-place", "original-title", "page", "page-first", "publisher", "publisher-place", "recipient", "references", "reviewed-author", "reviewed-title", "scale", "section", "source", "status", "submitted", "title", "title-short", "translator", "type", "version", "volume", "year-suffix",
];

/// `extraToCSL`: the lines that name a field, its name as CSL has it (`Original Date: 1920`).
fn extra(s: &str) -> String {
    static R: OnceLock<Regex> = OnceLock::new();
    re(&R, r"(?m)^([A-Za-z \-]+)(:\s*.+)")
        .replace_all(s, |m: &Captures| {
            let (name, value) = (&m[1], &m[2]);
            let csl = name.to_lowercase().replace(' ', "-");
            let field = match csl.as_str() {
                c if EXTRA_NAMES.contains(&c) => csl,
                "doi" | "isbn" | "issn" | "pmcid" | "pmid" | "url" => csl.to_uppercase(),
                "archive-location" => "archive_location".to_string(),
                _ => zotero_field(name).and_then(|f| csl_variable(&f)).unwrap_or(name).to_string(),
            };
            format!("{field}{value}")
        })
        .into_owned()
}

/// A field's name written out (`Publication Title`) as Zotero's own.
fn zotero_field(name: &str) -> Option<String> {
    static R: OnceLock<Regex> = OnceLock::new();
    let name = re(&R, " ([A-Z])").replace(name, "$1").into_owned();
    let mut chars = name.chars();
    let first = chars.next()?;
    // Not an acronym.
    Some(if chars.as_str().starts_with(|c: char| !c.is_uppercase()) { format!("{}{}", first.to_lowercase(), chars.as_str()) } else { name })
}

/// The dates `Extra` has lines for, taken from them: they stand before the fields' own. The
/// formatter reads the lines that are left.
fn extra_dates(out: &mut Map<String, Value>) {
    static LINE: OnceLock<Regex> = OnceLock::new();
    let Some(note) = out.get("note").and_then(Value::as_str).map(str::to_string) else { return };
    let mut lines: Vec<&str> = note.split('\n').collect();
    for (i, line) in lines.iter_mut().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let Some(m) = re(&LINE, r"^([-_a-z]+|[A-Z]+):\s*([^}]+)$").captures(line) else {
            if i == 0 {
                continue;
            }
            break;
        };
        if !["issued", "event-date", "original-date", "publication-date", "available-date", "submitted"].contains(&&m[1]) {
            continue;
        }
        let value = m[2].trim();
        let Some(date) = quoted(value).map(|q| json!({ "literal": q })).or_else(|| edtf(value).map(|d| edtf_parts(&d))) else { continue };
        out.insert(m[1].to_string(), date);
        *line = "";
    }
    out.insert("note".into(), lines.join("\n").into());
}

/// The particles at the start of `name` and the rest of it: words with a small first letter, and
/// what an apostrophe or a hyphen joins on.
fn leading(name: &str) -> (Vec<&str>, &str) {
    static R: OnceLock<Regex> = OnceLock::new();
    let mut rest = name;
    let mut found = Vec::new();
    while let Some(m) = re(&R, r"^([^ ]+(?:-|\u{2bb}|\u{2019}| |') *)(.+)$").captures(rest) {
        let (Some(p), Some(r)) = (m.get(1), m.get(2)) else { break };
        if !small_first(p.as_str()) {
            break;
        }
        found.push(p.as_str());
        rest = r.as_str();
    }
    (found, rest)
}

/// The same at the end of a given name (`Ludwig van`).
fn trailing(name: &str) -> (&str, String) {
    let mut rest = name;
    let mut found: Vec<String> = Vec::new();
    // The expression is Zotero's, run on the name reversed: a word after a space, or after an
    // apostrophe and a space.
    while let Some(at) = rest.rfind(' ').filter(|at| *at > 0) {
        let start = rest.get(..at).map_or(0, |r| r.trim_end_matches(' ').len());
        let Some(p) = rest.get(start..).filter(|p| start > 0 && small_first(p) && !p.ends_with(' ')) else { break };
        found.push(p.to_string());
        rest = rest.get(..start).unwrap_or_default();
    }
    found.reverse();
    (rest, found.concat().trim().to_string())
}

fn small_first(s: &str) -> bool {
    s.trim_start_matches(|c: char| c.is_whitespace() || matches!(c, '-' | '\'' | '\u{2bb}' | '\u{2019}')).chars().next().is_some_and(|c| !c.to_uppercase().eq([c]))
}

/// `parseParticles`: a family name and a given one, with the particles and the suffix that are
/// written in them told apart.
fn particles(family: &str, given: &str) -> Map<String, Value> {
    static SUFFIX: OnceLock<Regex> = OnceLock::new();
    let mut out = Map::new();
    let (found, family) = leading(family);
    out.insert("family".into(), family.into());
    let joined = found.concat();
    let mut before = joined.trim().to_string();
    if joined.ends_with(' ') && before.ends_with(['\'', '\u{2019}']) {
        before.push(' ');
    }
    let mut dropping = None;
    let mut given = given;
    let mut suffix = None;
    // `Martin Luther, Jr.`
    if let Some(m) = re(&SUFFIX, r"\s*,!*\s*").find(given) {
        let after = given.get(m.end()..).unwrap_or_default();
        if after.replace('.', "") == "et al" {
            dropping = Some(after.to_string());
            out.insert("comma-dropping-particle".into(), ",".into());
        } else {
            if m.as_str().chars().filter(|c| !c.is_whitespace()).count() == 2 {
                out.insert("comma-suffix".into(), true.into());
            }
            suffix = Some(after.to_string());
        }
        given = given.get(..m.start()).unwrap_or_default();
    }
    // `Sammy III`, where Zotero writes `Davis, S. I.`; `V` may be an initial.
    if suffix.is_none() && dropping.is_none()
        && let Some((name, last)) = given.trim_end().rsplit_once(' ')
        && !name.trim().is_empty()
        && matches!(last, "Jr" | "Jr." | "Sr" | "Sr." | "II" | "III" | "IV")
    {
        suffix = Some(last.to_string());
        given = name.trim_end();
    }
    let (given, after) = trailing(given);
    out.insert("given".into(), given.into());
    if !after.is_empty() {
        dropping = Some(after);
    }
    for (k, v) in [("non-dropping-particle", Some(before)), ("suffix", suffix), ("dropping-particle", dropping)] {
        if let Some(v) = v.filter(|v| !v.is_empty()) {
            out.insert(k.into(), v.into());
        }
    }
    out
}

/// `itemToCSLJSON`, without an `id`.
pub fn to_csl(item: &Item) -> Map<String, Value> {
    static ISBN: OnceLock<Regex> = OnceLock::new();
    let ty = item.item_type.as_str();
    let mut out = Map::new();
    out.insert("type".into(), CSL_TYPES.iter().find(|(_, z)| z.split(' ').any(|z| z == ty)).map_or("document", |(c, _)| c).into());
    let of_event = ["audioRecording", "presentation", "videoRecording"].contains(&ty);
    for (var, fields) in CSL_TEXT.iter().filter(|(v, _)| *v != "shortTitle") {
        let fields = match *var {
            "event-place" if of_event => "place",
            "publisher-place" if of_event => continue,
            _ => fields,
        };
        let Some((field, v)) = fields.split(' ').find_map(|f| Some((f, item.legacy(f)?))) else { continue };
        let v = match field {
            // The first of them.
            "ISBN" => re(&ISBN, r"(?i)^(?:97[89]-?)?(?:\d-?){9}[\dx]").find(v).filter(|m| !v.get(m.end()..).is_some_and(|r| r.starts_with(|c: char| c == '-' || c == '_' || c.is_ascii_alphanumeric()))).map_or(v, |m| m.as_str()).to_string(),
            "extra" => extra(v),
            _ => v.to_string(),
        };
        // In quotes, and none inside them.
        let v = v.strip_prefix('"').and_then(|r| r.strip_suffix('"')).filter(|r| !r.contains('"')).map_or_else(|| v.clone(), str::to_string);
        out.insert((*var).to_string(), v.into());
    }
    for c in &item.creators {
        let Some(role) = role(&c.kind, ty) else { continue };
        let (first, last) = (c.first.as_deref().unwrap_or_default(), c.last.as_deref().unwrap_or_default());
        let who = if c.first.is_none() {
            json!({ "literal": last })
        } else if first.is_empty() || last.is_empty() {
            json!({ "family": last, "given": first })
        } else if let Some(whole) = last.strip_prefix('"').and_then(|l| l.strip_suffix('"')) {
            json!({ "family": whole, "given": first })
        } else {
            Value::Object(particles(last, first))
        };
        if let Value::Array(list) = out.entry(role).or_insert_with(|| Value::Array(Vec::new())) {
            list.push(who);
        }
    }
    for (var, field) in CSL_DATES {
        // There is no year 0: it says that the year isn't known.
        if let Some(d) = item.legacy(field).filter(|d| !d.trim().bytes().all(|b| b == b'0')) {
            out.insert((*var).to_string(), date(d, *field == "accessDate"));
        }
    }
    extra_dates(&mut out);
    out
}
