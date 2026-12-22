//! MODS (`<mods xmlns="http://www.loc.gov/mods/v3">`, or a `modsCollection` of them): the
//! Library of Congress's bibliographic XML, which library catalogues, repositories (DSpace,
//! Islandora), govinfo and Zotero's own MODS export write.
//!
//! A port of the import half of Zotero's "MODS" translator (`MODS.js`), Copyright © 2019-2021
//! Simon Kornblith, Richard Karnesky, and Abe Jellinek. Licensed under the GNU Affero General
//! Public License, version 3 or later. Where the translator would throw (an abbreviated title
//! with no `title` in it) the missing part reads as empty instead.

use crate::item::{Attachment, Creator, Item, clean_author, creator_valid_for, field_valid, item_type, primary_creator, trim_internal};
use crate::pattern::re;
use crate::utilities::capitalize_title;
use crate::xml::{self, N};
use crate::{Format, Reader, Source};
use regex::Regex;
use std::sync::OnceLock;

pub const FORMAT: Format = Format { id: "mods", name: "MODS", extensions: &["xml", "mods"], detect, reader: Reader::Text(read) };

/// MODS's namespace: the translator's paths match only elements in it.
pub(crate) const NS: &str = "http://www.loc.gov/mods/v3";

/// `detectImport`: the root element is `mods` or `modsCollection` in MODS's namespace.
fn detect(src: &Source) -> u8 {
    let Some(text) = src.text else { return 0 };
    match xml::root(text) {
        Some(r) if r.namespace == Some(NS) && matches!(r.name, "mods" | "modsCollection") => 100,
        _ => 0,
    }
}

/// `fromMarcGenre`.
const MARC_GENRES: &[(&str, &str)] = &[
    ("art reproduction", "artwork"),
    ("article", "journalArticle"),
    ("autobiography", "book"),
    ("bibliography", "book"),
    ("biography", "book"),
    ("book", "book"),
    ("chart", "artwork"),
    ("comic or graphic novel", "book"),
    ("comic", "book"),
    ("graphic novel", "book"),
    ("comic strip", "artwork"),
    ("conference publication", "conferencePaper"),
    ("dictionary", "dictionaryEntry"),
    ("diorama", "artwork"),
    ("drama", "book"),
    ("encyclopedia", "encyclopediaArticle"),
    ("festschrift", "book"),
    ("fiction", "book"),
    ("filmstrip", "videoRecording"),
    ("folktale", "book"),
    ("graphic", "artwork"),
    ("globe", "map"),
    ("handbook", "book"),
    ("history", "book"),
    ("hymnal", "book"),
    ("humor,satire", "book"),
    ("humor", "book"),
    ("satire", "book"),
    ("journal", "journalArticle"),
    ("kit", "artwork"),
    ("law report or digest", "journalArticle"),
    ("law report", "journalArticle"),
    ("digest", "journalArticle"),
    ("law digest", "journalArticle"),
    ("legal article", "journalArticle"),
    ("legal case and case notes", "case"),
    ("legal case", "case"),
    ("case notes", "case"),
    ("legislation", "statute"),
    ("loose-leaf", "manuscript"),
    ("map", "map"),
    ("memoir", "book"),
    ("microscope slide", "artwork"),
    ("model", "artwork"),
    ("novel", "book"),
    ("online system or service", "webpage"),
    ("online system", "webpage"),
    ("service", "webpage"),
    ("online service", "webpage"),
    ("patent", "patent"),
    ("periodical", "journalArticle"),
    ("picture", "artwork"),
    ("realia", "artwork"),
    ("script", "book"),
    ("slide", "artwork"),
    ("sound", "audioRecording"),
    ("speech", "audioRecording"),
    ("standard or specification", "report"),
    ("standard", "report"),
    ("technical report", "report"),
    ("newspaper", "newspaperArticle"),
    ("theses", "thesis"),
    ("thesis", "thesis"),
    ("transparency", "artwork"),
    ("videorecording", "videoRecording"),
    ("letter", "letter"),
    ("motion picture", "film"),
    ("art original", "artwork"),
    ("web site", "webpage"),
    ("yearbook", "book"),
];

/// `dctGenres`, keys without white space.
const DCT_GENRES: &[(&str, &str)] = &[("image", "artwork"), ("interactiveresource", "webpage"), ("movingimage", "videoRecording"), ("software", "computerProgram"), ("sound", "audioRecording"), ("stillimage", "artwork")];

/// `fromTypeOfResource`.
const TYPES_OF_RESOURCE: &[(&str, &str)] = &[
    ("cartographic", "map"),
    ("sound recording-musical", "audioRecording"),
    ("sound recording-nonmusical", "audioRecording"),
    ("sound recording", "audioRecording"),
    ("still image", "artwork"),
    ("moving image", "videoRecording"),
    ("software, multimedia", "computerProgram"),
];

/// `marcRelators`.
const MARC_RELATORS: &[(&str, &str)] = &[("aut", "author"), ("edt", "editor"), ("ctb", "contributor"), ("pbd", "seriesEditor"), ("trl", "translator"), ("cmp", "composer"), ("lyr", "wordsBy"), ("prf", "performer"), ("cre", "author"), ("rcp", "recipient")];

/// `billTypeMap`, from the Indigo Book.
const BILL_TYPES: &[(&str, &str)] = &[("hr", "H.R."), ("s", "S."), ("hjres", "H.R.J. Res."), ("sjres", "S.J. Res."), ("hconres", "H.R. Con. R."), ("sconres", "S. Con. R."), ("hres", "H.R. Res."), ("sres", "S. Res.")];

fn lookup(table: &[(&str, &'static str)], key: &str) -> Option<&'static str> {
    table.iter().find(|(k, _)| *k == key).map(|(_, v)| *v)
}

/// `modsTypeRegex`, in its order. The newspaper pattern is the translator's: a literal `*`.
fn type_by_pattern(s: &str) -> Option<&'static str> {
    static BLOG: OnceLock<Regex> = OnceLock::new();
    static JOURNAL: OnceLock<Regex> = OnceLock::new();
    static MAGAZINE: OnceLock<Regex> = OnceLock::new();
    static NEWSPAPER: OnceLock<Regex> = OnceLock::new();
    [(&BLOG, r"(?i)(?-u:\b)blog", "blogPost"), (&JOURNAL, r"(?i)journal\s*article", "journalArticle"), (&MAGAZINE, r"(?i)magazine\s*article", "magazineArticle"), (&NEWSPAPER, r"(?i)newspaper\*article", "newspaperArticle")].into_iter().find(|(cell, pat, _)| re(cell, pat).is_match(s)).map(|(_, _, t)| t)
}

fn is_m(n: &N, name: &str) -> bool {
    n.is_element() && n.tag_name().namespace() == Some(NS) && n.tag_name().name() == name
}

/// `m:name` children of `n`.
fn kids<'a, 'i>(n: N<'a, 'i>, name: &'a str) -> impl Iterator<Item = N<'a, 'i>> + 'a {
    n.children().filter(move |c| is_m(c, name))
}

fn kid<'a, 'i>(n: N<'a, 'i>, name: &str) -> Option<N<'a, 'i>> {
    n.children().find(|c| is_m(c, name))
}

/// `.//m:name`: the descendants of `n` so named.
fn below<'a, 'i>(n: N<'a, 'i>, name: &'a str) -> impl Iterator<Item = N<'a, 'i>> + 'a {
    n.descendants().skip(1).filter(move |c| is_m(c, name))
}

/// The nodes a child path selects from each of `from`, in order (`ZU.xpath(nodes, 'm:a/m:b')`).
fn path<'a, 'i>(from: &[N<'a, 'i>], p: &str) -> Vec<N<'a, 'i>> {
    let mut cur = from.to_vec();
    for step in p.split('/') {
        cur = cur.iter().flat_map(|n| n.children().filter(|c| is_m(c, step)).collect::<Vec<_>>()).collect();
    }
    cur
}

/// `ZU.xpathText` with a delimiter: the texts joined, `None` when nothing is selected.
fn joined<'a, 'i: 'a>(nodes: impl IntoIterator<Item = N<'a, 'i>>, sep: &str) -> Option<String> {
    let texts: Vec<String> = nodes.into_iter().map(xml::text).collect();
    (!texts.is_empty()).then(|| texts.join(sep))
}

fn some(s: Option<String>) -> Option<String> {
    s.filter(|s| !s.is_empty())
}

/// An element's text when it is its only child and a text node (XPath's `text()="…"`).
fn text_is(n: &N, value: &str) -> bool {
    n.children().any(|c| c.is_text() && c.text() == Some(value))
}

/// `processTitleInfo`.
fn title_info(t: N) -> String {
    let first = |name: &str| kid(t, name).map(xml::text);
    let mut title = first("title").unwrap_or_default().trim().to_string();
    if let Some(sub) = some(first("subTitle")) {
        title = format!("{}: {}", title.trim_suffix(':'), sub.trim());
    }
    if let Some(non_sort) = some(first("nonSort")) {
        title = format!("{} {title}", non_sort.trim());
    }
    let number = some(first("partNumber"));
    let name = some(first("partName"));
    let base = title.trim_suffix('.').to_string();
    match (number, name) {
        (Some(n), Some(p)) => format!("{base}. {}: {}", n.trim(), p.trim()),
        (Some(x), None) | (None, Some(x)) => format!("{base}. {}", x.trim()),
        (None, None) => title,
    }
}

/// `processTitle`.
fn title(ctx: N) -> Option<String> {
    let untyped = || kids(ctx, "titleInfo").filter(|t| t.attribute("type").is_none());
    if let Some(t) = untyped().find(|t| kid(*t, "title").is_some()) {
        return Some(title_info(t));
    }
    if let Some(t) = some(untyped().next().map(xml::text)) {
        return Some(t);
    }
    kids(ctx, "titleInfo").next().map(xml::text)
}

fn genres<'a, 'i>(ctx: N<'a, 'i>, authority: Option<&'a [&'a str]>) -> impl Iterator<Item = String> + 'a {
    kids(ctx, "genre").filter(move |g| authority.is_none_or(|a| g.attribute("authority").is_some_and(|v| a.contains(&v)))).map(xml::text)
}

fn no_space(s: &str) -> String {
    s.chars().filter(|c| !c.is_whitespace()).collect()
}

/// `processGenre`.
fn genre(ctx: N) -> Option<&'static str> {
    if let Some(t) = genres(ctx, Some(&["local"])).find_map(|g| item_type(&g).map(|t| t.0)) {
        return Some(t);
    }
    if let Some(t) = genres(ctx, Some(&["marcgt", "marc"])).find_map(|g| lookup(MARC_GENRES, &g)) {
        return Some(t);
    }
    if let Some(t) = genres(ctx, Some(&["dct"])).find_map(|g| lookup(DCT_GENRES, &no_space(&g))) {
        return Some(t);
    }
    genres(ctx, None).find_map(|g| item_type(&g).map(|t| t.0).or_else(|| lookup(MARC_GENRES, &g)).or_else(|| lookup(DCT_GENRES, &no_space(&g))).or_else(|| type_by_pattern(&g)))
}

fn marc_authority(n: &N) -> bool {
    n.attribute("authority").is_some_and(|a| a.contains("marc") || a.contains("MARC"))
}

/// `processItemType`. `scope` is the document the record came in, for the two paths that
/// search all of it (`//m:billNumber`, `//m:congCommittee`).
fn item_type_of(ctx: N, scope: N) -> &'static str {
    if let Some(t) = genre(ctx) {
        return t;
    }
    for t in kids(ctx, "typeOfResource") {
        let s = xml::text(t);
        let s = s.trim();
        if let Some(ty) = lookup(TYPES_OF_RESOURCE, s).or_else(|| type_by_pattern(s)) {
            return ty;
        }
    }
    let hosts: Vec<N> = kids(ctx, "relatedItem").filter(|h| h.attribute("type") == Some("host")).collect();
    if let Some(t) = hosts.iter().find_map(|h| genre(*h)) {
        return t;
    }
    let periodical = path(&hosts, "originInfo/issuance").iter().any(|i| text_is(i, "continuing") || text_is(i, "serial"));
    if path(&[ctx], "physicalDescription/internetMediaType").iter().any(|m| xml::text(*m).trim() == "text/html") {
        return "webpage";
    }
    if path(&[ctx], "name/role/roleTerm").iter().any(|r| r.attribute("type") == Some("code") && marc_authority(r) && text_is(r, "rcp")) {
        return "letter";
    }
    if below(scope, "billNumber").next().is_some() || is_m(&scope, "billNumber") {
        return "bill";
    }
    if below(scope, "congCommittee").next().is_some() || is_m(&scope, "congCommittee") {
        return "hearing";
    }
    if !hosts.is_empty() {
        return if periodical { "journalArticle" } else { "bookSection" };
    }
    "document"
}

/// `processCreator`: `None` for a name with nothing in it, or whose only roles are publisher
/// and distributor (they aren't creators; the publisher comes in from `originInfo`).
fn creator(name: N, ty: &str, default: &str) -> Option<Creator> {
    let parts = |t: &'static str| kids(name, "namePart").filter(move |p| p.attribute("type") == Some(t));
    let first = some(joined(parts("given"), " "));
    let mut last = some(joined(parts("family"), " "));
    let mut c = Creator::person(first, None, "");
    if last.is_none() {
        let personal = name.attribute("type") == Some("personal");
        let backup = some(joined(kids(name, "namePart").filter(|p| !matches!(p.attribute("type"), Some("date" | "termsOfAddress"))), if personal { " " } else { ": " }))?;
        if personal {
            static DATES: OnceLock<Regex> = OnceLock::new();
            let cleaned = re(&DATES, r"[\[(][^A-Za-z]*[\])]").replace_all(&backup, "");
            c = clean_author(&cleaned, "", cleaned.contains(','));
            last.clone_from(&c.last);
        } else {
            last = Some(trim_internal(&backup));
            c.single = true;
        }
    }
    let last = some(last)?;
    c.last = Some(last);
    c.kind = String::new();
    for role in path(&[name], "role/roleTerm").into_iter().filter(|r| matches!(r.attribute("type"), Some("text") | None)) {
        let r = xml::text(role).to_lowercase();
        if creator_valid_for(&r, ty) {
            c.kind = r;
        }
    }
    if ty == "bill" && name.attribute("type") == Some("corporate") {
        c.kind = "contributor".into();
    }
    let mut only_publisher: Option<bool> = None;
    if c.kind.is_empty() {
        for role in path(&[name], "role/roleTerm").into_iter().filter(|r| r.attribute("type") == Some("code") && marc_authority(r)) {
            let r = xml::text(role).to_lowercase();
            if r == "pbl" || r == "dst" {
                only_publisher.get_or_insert(true);
            } else {
                only_publisher = Some(false);
            }
            if let Some(kind) = lookup(MARC_RELATORS, &r).filter(|k| creator_valid_for(k, ty)) {
                c.kind = kind.into();
            }
        }
        if c.kind.is_empty() {
            c.kind = default.into();
        }
    }
    if only_publisher == Some(true) {
        return None;
    }
    Some(c)
}

/// `processCreators`.
fn creators(ctx: N, item: &mut Item, default: &str) {
    for name in kids(ctx, "name") {
        if let Some(c) = creator(name, &item.item_type, default) {
            item.creators.push(c);
        }
    }
}

/// A number as JavaScript holds it after the translator's arithmetic on running times, which
/// mixes the strings a pattern captured with numbers (`"5" + 1.25` is `"51.25"`).
#[derive(Clone)]
enum Js {
    Num(f64),
    Str(String),
}

impl Js {
    fn num(&self) -> f64 {
        match self {
            Js::Num(n) => *n,
            Js::Str(s) => s.parse().unwrap_or(f64::NAN),
        }
    }

    fn show(&self) -> String {
        match self {
            Js::Num(n) => format!("{n}"),
            Js::Str(s) => s.clone(),
        }
    }

    /// `a += b`.
    fn add(&self, b: f64) -> Js {
        match self {
            Js::Num(n) => Js::Num(n + b),
            Js::Str(s) => Js::Str(format!("{s}{b}")),
        }
    }

    /// `if (a < 10) a = '0' + a`.
    fn pad(self) -> Js {
        if self.num() < 10.0 { Js::Str(format!("0{}", self.show())) } else { self }
    }
}

/// The running time the translator reads from an extent like `ca. 46 min.`.
fn running_time(s: &str) -> Option<String> {
    static DIGITS: OnceLock<Regex> = OnceLock::new();
    static UNITS: OnceLock<Regex> = OnceLock::new();
    static CLOCK: OnceLock<Regex> = OnceLock::new();
    if let Some(c) = re(&DIGITS, r"(?-u:\b)(\d{2,3})(\d{2})(\d{2})(?-u:\b)").captures(s) {
        return Some(format!("{}:{}:{}", &c[1], &c[2], &c[3]));
    }
    const UNIT: &str = r"((?:hours?|hrs?)|(?:minutes?|mins?)|(?:seconds?|secs?))";
    let pat = format!(r"(?i)((\d+)\s*{UNIT}\.?\s+)?((\d+)\s*{UNIT}\.?\s+)?((\d+)\s*{UNIT}\.?)");
    if let Some(c) = re(&UNITS, &pat).captures(s) {
        let (mut hrs, mut mins, mut secs) = (Js::Num(0.0), Js::Num(0.0), Js::Num(0.0));
        // The translator's loop looks at groups 2, 4 and 6 as units and the group before each
        // as its number; only group 6 is a unit, so only the middle pair is ever read.
        for i in [2, 4, 6] {
            let (Some(unit), Some(value)) = (c.get(i), c.get(i - 1)) else { continue };
            let value = Js::Str(value.as_str().to_string());
            match unit.as_str().chars().next().map(|c| c.to_ascii_lowercase()) {
                Some('h') => hrs = value,
                Some('m') => mins = value,
                Some('s') => secs = value,
                _ => {}
            }
        }
        if secs.num() > 59.0 {
            mins = mins.add(secs.num() / 60.0);
            secs = Js::Num(secs.num() % 60.0);
        }
        secs = secs.pad();
        if mins.num() > 59.0 {
            hrs = hrs.add(hrs.num() / 60.0);
            mins = Js::Num(mins.num() % 60.0);
        }
        mins = mins.pad();
        let h = hrs.num();
        let lead = if h != 0.0 && !h.is_nan() { format!("{}:", hrs.show()) } else { String::new() };
        return Some(format!("{lead}{}:{}", mins.show(), secs.show()));
    }
    re(&CLOCK, r"(?-u:\b)(\d{0,3}:\d{1,2}:\d{2})(?-u:\b)").captures(s).map(|c| c[1].to_string())
}

/// `processExtent`: pages, volume, issue, page count, volume count, running time and size from
/// an extent statement (MARC 300 and 306: `xii, 322 p. : ill. ; 24 cm.`), each only if the
/// type has the field and it isn't set yet.
fn extent(e: &str, item: &mut Item) {
    // `^(.*?)(?=[:;]|$)(?::.*?(?=;|$))?(?:;(.*))?$`, where `.` stops at a line end: the extent
    // up to the first `:` or `;`, then other details up to a `;`, then the dimensions.
    let (first, dims): (Option<&str>, Option<&str>) = if e.contains('\n') {
        (None, None)
    } else {
        let cut = e.find([':', ';']).unwrap_or(e.len());
        let (head, rest) = e.split_at(cut);
        let rest = match rest.strip_prefix(':') {
            Some(r) => r.get(r.find(';').unwrap_or(r.len())..).unwrap_or_default(),
            None => rest,
        };
        (Some(head), rest.strip_prefix(';'))
    };
    let ty = item.item_type.clone();
    let wants = |item: &Item, f: &str| !item.has(f) && field_valid(f, &ty);
    if let Some(head) = first.filter(|h| !h.is_empty()) {
        let head = head.split('+').next().unwrap_or_default();
        static PAGES: OnceLock<Regex> = OnceLock::new();
        static VOLUME: OnceLock<Regex> = OnceLock::new();
        static ISSUE: OnceLock<Regex> = OnceLock::new();
        static NUM_PAGES: OnceLock<Regex> = OnceLock::new();
        static VOLUMES: OnceLock<Regex> = OnceLock::new();
        static SPACE: OnceLock<Regex> = OnceLock::new();
        if wants(item, "pages")
            && let Some(c) = re(&PAGES, r"(?i)(?-u:\b)p(?:ages?)?\.?\s+([a-z]?\d+(?:\s*-\s*[a-z]?\d+))").captures(head)
        {
            item.set("pages", Some(re(&SPACE, r"\s+").replace(&c[1], "").into_owned()));
        }
        if wants(item, "volume")
            && let Some(c) = re(&VOLUME, r"(?i)(?-u:\b)v(?:ol(?:ume)?)?\.?\s+(\d+)").captures(head)
        {
            item.set("volume", Some(&c[1]));
        }
        if wants(item, "issue")
            && let Some(c) = re(&ISSUE, r"(?i)(?-u:\b)(?:no?|iss(?:ue)?)\.?\s+(\d+)").captures(head)
        {
            item.set("issue", Some(&c[1]));
        }
        if wants(item, "numPages")
            && let Some(c) = re(&NUM_PAGES, r"(?i)(\d+)\s*p(?:ages?)?(?-u:\b)").captures(head)
        {
            item.set("numPages", Some(&c[1]));
        }
        if wants(item, "numberOfVolumes")
            && let Some(c) = re(&VOLUMES, r"(?i)(\d+)\s+(?:v(?:olumes?)?|scores?|sound|video)(?-u:\b)").captures(head)
        {
            item.set("numberOfVolumes", Some(&c[1]));
        }
        if wants(item, "runningTime")
            && let Some(t) = running_time(head)
        {
            item.set("runningTime", Some(t));
        }
    }
    if let Some(dims) = dims.filter(|d| !d.is_empty())
        && wants(item, "artworkSize")
    {
        let dims = dims.split('+').next().unwrap_or_default();
        static DIM: OnceLock<Regex> = OnceLock::new();
        if let Some(m) = re(&DIM, r"(?i)(?:(?:(?:\d+\s+)?\d+/)?\d+\s*x\s*)?(?:(?:\d+\s+)?\d+/)?\d+\s*(?:cm|mm|m|in|ft)\.").find(dims) {
            item.set("artworkSize", Some(m.as_str()));
        }
    }
}

/// `processIdentifiers`: ISBNs and ISSNs from anywhere below `ctx`; the DOI from its own
/// `identifier`, replacing (or clearing) one set before, as in the translator.
fn identifiers(ctx: N, item: &mut Item) {
    let typed = |t: &'static str| below(ctx, "identifier").filter(move |i| i.attribute("type") == Some(t));
    static ISBN: OnceLock<Regex> = OnceLock::new();
    static DASH: OnceLock<Regex> = OnceLock::new();
    static ISSN: OnceLock<Regex> = OnceLock::new();
    let isbns: Vec<String> = typed("isbn").filter_map(|i| re(&ISBN, r"(?i)(?:[\dX]{10}|\d{13})").find(&re(&DASH, r"\s*-\s*").replace_all(&xml::text(i), "")).map(|m| m.as_str().to_string())).collect();
    if !isbns.is_empty() {
        item.set("ISBN", Some(isbns.join(", ")));
    }
    let issns: Vec<String> = typed("issn").filter_map(|i| re(&ISSN, r"(?i)(?-u:\b)\d{4}\s*-?\s*\d{4}(?-u:\b)").find(&xml::text(i)).map(|m| m.as_str().to_string())).collect();
    if !issns.is_empty() {
        item.set("ISSN", Some(issns.join(", ")));
    }
    item.set("DOI", joined(kids(ctx, "identifier").filter(|i| i.attribute("type") == Some("doi")), ", "));
}

/// Which elements a path's predicate keeps.
type Rule<'r> = dyn Fn(&N) -> bool + 'r;

/// `getFirstResult`: the text of the first node the first selecting rule finds in `nodes`.
fn first_result(nodes: &[N], rules: &[&Rule], name: &str) -> Option<String> {
    rules.iter().find_map(|rule| nodes.iter().flat_map(|n| kids(*n, name)).find(|c| rule(c)).map(xml::text))
}

/// `getFirstResult` with rules on elements of different names: `(name, rule)` pairs in order.
fn first_of(nodes: &[N], rules: &[(&str, &Rule)]) -> Option<String> {
    rules.iter().find_map(|(name, rule)| nodes.iter().flat_map(|n| kids(*n, name)).find(|c| rule(c)).map(xml::text))
}

fn not_end(n: &N) -> bool {
    n.attribute("point") != Some("end")
}

/// One `mods` record. `scope` is the document it came in (see [`item_type_of`]).
pub(crate) fn item(mods: N, scope: N) -> Item {
    let mut item = Item::new("document");
    item.source = xml::leaves(mods);
    item.set("title", title(mods));
    if let Some(abbr) = kids(mods, "titleInfo").find(|t| t.attribute("type") == Some("abbreviated")) {
        item.set("shortTitle", Some(title_info(abbr)));
    }
    item.item_type = item_type_of(mods, scope).to_string();
    let ty = item.item_type.clone();
    let default = primary_creator(&ty);
    creators(mods, &mut item, default);
    item.set("source", joined(path(&[mods], "recordInfo/recordContentSource"), ", "));
    item.set("accessionNumber", joined(path(&[mods], "recordInfo/recordIdentifier"), ", "));
    item.set("rights", joined(kids(mods, "accessCondition"), ", "));

    // US government extensions (govinfo).
    if ty == "hearing" || ty == "bill" {
        let ext = || kids(mods, "extension");
        let committee = ext().flat_map(|e| kids(e, "congCommittee")).flat_map(|c| kids(c, "name")).filter(|n| n.attribute("type") == Some("authority-standard"));
        item.set("committee", joined(committee, ", "));
        // `m:extension/m:chamber|m:extension/m:originChamber`, in document order.
        let either = |a: &'static str, b: &'static str| joined(ext().flat_map(|e| e.children().filter(|c| is_m(c, a) || is_m(c, b)).collect::<Vec<_>>()), ", ");
        let first_of = |a: &'static str, b: &'static str| joined(ext().flat_map(|e| e.children().filter(|c| is_m(c, a)).chain(kids(e, b).take(1)).collect::<Vec<_>>()), ", ");
        if let Some(chamber) = some(either("chamber", "originChamber")) {
            item.set("legislativeBody", Some(capitalize_title(&chamber, true)));
        }
        item.set("session", joined(ext().flat_map(|e| kids(e, "congress")), ", "));
        item.set("documentNumber", joined(ext().flat_map(|e| kids(e, "number")), ", "));
        if ty == "bill" {
            item.creators.clear();
            item.set("shortTitle", first_of("chamber", "shortTitle"));
            if let Some(short) = item.get("shortTitle").map(str::to_string) {
                let long = item.get("title").map(str::to_string);
                item.set("abstractNote", long);
                item.set("title", Some(short));
            }
            let bill_number = either("chamber", "billNumber").unwrap_or_else(|| "null".into());
            let bill_type = either("chamber", "docClass");
            item.set("billNumber", Some(match bill_type.as_deref().and_then(|t| lookup(BILL_TYPES, t)) {
                Some(t) => format!("{t} {bill_number}"),
                None => bill_number,
            }));
            if let Some(usc) = ext().find_map(|e| kid(e, "USCode")) {
                item.set("code", Some("U.S.C."));
                item.set("codeVolume", usc.attribute("title"));
                let sections: Vec<&str> = xml::descendants(usc, "section").map(|s| s.attribute("number").unwrap_or("null")).collect();
                item.set("codePages", Some(sections.join(", ")));
            }
            item.set("accessionNumber", None::<String>);
        }
    }

    let mut parts: Vec<N> = Vec::new();
    let mut origin: Vec<N> = Vec::new();
    for host in kids(mods, "relatedItem").filter(|h| h.attribute("type") == Some("host")) {
        if !item.has("publicationTitle") {
            item.set("publicationTitle", title(host));
        }
        if !item.has("journalAbbreviation")
            && let Some(abbr) = kids(host, "titleInfo").find(|t| t.attribute("type") == Some("abbreviated"))
        {
            item.set("journalAbbreviation", Some(title_info(abbr)));
        }
        creators(host, &mut item, "contributor");
        identifiers(host, &mut item);
        parts.extend(kids(host, "part"));
        origin.extend(kids(host, "originInfo"));
    }
    if !item.has("publicationTitle") {
        let abbr = item.get("journalAbbreviation").map(str::to_string);
        item.set("publicationTitle", abbr);
    }
    for series in below(mods, "relatedItem").filter(|s| s.attribute("type") == Some("series")) {
        let name = joined(path(&[series], "titleInfo/title"), ", ");
        if field_valid("series", &ty) {
            item.set("series", name);
        } else if field_valid("seriesTitle", &ty) {
            item.set("seriesTitle", name);
        }
        if !item.has("seriesText") {
            item.set("seriesText", joined(path(&[series], "titleInfo/subTitle"), ", "));
        }
        if !item.has("seriesNumber") {
            let number = path(&[series], "part/detail").into_iter().filter(|d| d.attribute("type") == Some("volume")).flat_map(|d| kids(d, "number")).next().or_else(|| path(&[series], "titleInfo/partNumber").into_iter().next());
            item.set("seriesNumber", number.map(xml::text));
        }
        creators(series, &mut item, "seriesEditor");
    }
    parts.extend(kids(mods, "part"));
    origin.extend(kids(mods, "originInfo"));

    if !parts.is_empty() {
        for detail in ["volume", "issue", "section"] {
            let details: Vec<N> = parts.iter().flat_map(|p| kids(*p, "detail")).filter(|d| d.attribute("type") == Some(detail)).collect();
            let value = details.iter().flat_map(|d| kids(*d, "number")).next().or_else(|| details.first().copied());
            item.set(detail, value.map(xml::text));
        }
        for e in parts.iter().flat_map(|p| kids(*p, "extent")) {
            if matches!(e.attribute("unit"), Some("pages" | "page")) {
                if item.has("pages") {
                    continue;
                }
                let start = some(kid(e, "start").map(xml::text));
                let end = some(kid(e, "end").map(xml::text));
                let pages = match (start, end) {
                    (Some(s), Some(e)) if s == e => Some(s),
                    (Some(s), Some(e)) => Some(format!("{s}-{e}")),
                    (Some(x), None) | (None, Some(x)) => Some(x),
                    (None, None) => None,
                };
                if pages.is_some() {
                    item.set("pages", pages);
                }
            } else {
                extent(&xml::text(e), &mut item);
            }
        }
        item.set("date", first_result(&parts, &[&|d| not_end(d) && d.attribute("encoding").is_some(), &not_end, &|_| true], "date"));
    }
    for e in path(&[mods], "physicalDescription/extent") {
        extent(&xml::text(e), &mut item);
    }
    identifiers(mods, &mut item);

    if !origin.is_empty() {
        if let Some(e) = origin.iter().flat_map(|o| kids(*o, "edition")).next() {
            item.set("edition", Some(xml::text(e)));
        }
        if let Some(p) = path(&origin, "place/placeTerm").into_iter().find(|p| p.attribute("type") == Some("text")) {
            item.set("place", Some(xml::text(p)));
        }
        if let Some(p) = origin.iter().flat_map(|o| kids(*o, "publisher")).next() {
            item.set("publisher", Some(xml::text(p)));
            if ty == "webpage" && !item.has("publicationTitle") {
                item.set("publicationTitle", Some(xml::text(p)));
            }
        }
        let encoded = |d: &N| d.attribute("encoding").is_some();
        let any = |_: &N| true;
        let date = some(first_of(
            &origin,
            &[("copyrightDate", &encoded), ("copyrightDate", &any), ("dateIssued", &|d| not_end(d) && encoded(d)), ("dateIssued", &not_end), ("dateIssued", &any), ("dateCreated", &encoded), ("dateCreated", &any)],
        ));
        if date.is_some() {
            item.set("date", date);
        }
        item.set("lastModified", first_result(&origin, &[&encoded, &|_| true], "dateModified"));
        item.set("accessDate", first_result(&origin, &[&encoded, &|d| !encoded(d)], "dateCaptured"));
    }
    item.set("callNumber", joined(kids(mods, "classification"), ", "));
    item.set("archiveLocation", joined(below(mods, "location").flat_map(|l| kids(l, "physicalLocation")), "; "));

    for url in path(&[mods], "location/url") {
        let access = url.attribute("access");
        let usage = url.attribute("usage");
        let href = xml::text(url);
        if access == Some("raw object") {
            static HTML: OnceLock<Regex> = OnceLock::new();
            static JPEG: OnceLock<Regex> = OnceLock::new();
            let mime = if href.ends_with(".pdf") {
                Some("application/pdf")
            } else if re(&HTML, r"\.html?$").is_match(&href) {
                Some("text/html")
            } else if re(&JPEG, r"\.jpe?g$").is_match(&href) {
                Some("image/jpeg")
            } else if href.ends_with(".png") {
                Some("image/png")
            } else {
                None
            };
            item.attachments.push(Attachment { title: url.attribute("displayLabel").filter(|s| !s.is_empty()).unwrap_or("Attachment").to_string(), path: href.clone(), mime_type: mime.map(str::to_string) });
        }
        if (!item.has("url") || matches!(usage, Some("primary" | "primary display"))) && access != Some("preview") {
            item.set("url", Some(href));
        }
        if !item.has("accessDate") {
            item.set("accessDate", url.attribute("dateLastAccessed"));
        }
    }
    item.set("abstractNote", joined(kids(mods, "abstract"), "\n\n"));

    for note in kids(mods, "note") {
        let prefix = note.attribute("type").map(|t| format!("{t}: ")).unwrap_or_default();
        item.notes.push(format!("{prefix}{}", xml::text(note)));
    }
    for toc in kids(mods, "tableOfContents") {
        item.notes.push(format!("Table of Contents: {}", xml::text(toc)));
    }
    item.tags.extend(path(&[mods], "subject/topic").into_iter().map(|t| trim_internal(&xml::text(t))));
    if field_valid("scale", &ty)
        && let Some(scale) = some(joined(path(&[mods], "subject/cartographics/scale"), ", "))
    {
        static SCALE: OnceLock<Regex> = OnceLock::new();
        if let Some(m) = re(&SCALE, r"1\s*:\s*\d+(?:,\d+)").find(&scale) {
            item.set("scale", Some(m.as_str()));
        }
    }
    let mut names = Vec::new();
    let mut codes = Vec::new();
    for lang in kids(mods, "language") {
        let terms: Vec<N> = kids(lang, "languageTerm").collect();
        let mut nodes = lang.children();
        if terms.is_empty()
            && let (Some(only), None) = (nodes.next(), nodes.next())
            && only.is_text()
        {
            codes.push(only.text().unwrap_or_default().to_string());
            continue;
        }
        for term in terms {
            match term.attribute("type") {
                Some("text") => names.push(xml::text(term)),
                Some("code") => codes.push(xml::text(term)),
                _ if term.attribute("authority").is_some() => codes.push(xml::text(term)),
                _ => {}
            }
        }
    }
    item.set("language", Some(if codes.is_empty() { names } else { codes }.join("; ")));
    item
}

/// The `mods` records of a document: the root, or the children of a `modsCollection` root.
pub(crate) fn records<'a, 'i>(root: N<'a, 'i>) -> Vec<N<'a, 'i>> {
    if is_m(&root, "mods") {
        vec![root]
    } else if is_m(&root, "modsCollection") {
        kids(root, "mods").collect()
    } else {
        Vec::new()
    }
}

/// Every record of a MODS file.
pub fn read(text: &str) -> Vec<Result<Item, String>> {
    let doc = match xml::parse_file(text) {
        Ok(d) => d,
        Err(e) => return vec![Err(e)],
    };
    records(doc.root_element()).into_iter().map(|m| Ok(item(m, doc.root()))).collect()
}
