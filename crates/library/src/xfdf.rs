//! XFDF (ISO 19444-1), the format PDF programs exchange annotations in: an attachment's
//! annotations written as one, and one read back as records of `annotation.jsonc` (spec 5.2).
//! Both keep places in PDF user space, so nothing here needs the PDF.
//!
//! The names were checked against what other programs write (the samples in PDFBox's tests,
//! PDFTron's, Syncfusion's, ComPDFKit's), which differ in the small things read here: `coords`
//! and `gesture` split by commas or semicolons, words in `contents` or only in
//! `contents-richtext`, a text box's look in `defaultstyle`, `defaultappearance` or attributes.
//!
//! What a record has and XFDF has no place for (`quote` and its context, a pen's pressures, a
//! text box's fit, keys this version doesn't know) goes in one attribute of ours, `record`, as
//! JSON. It is worked out by reading the element back and taking what is missing, so a file of
//! ours always reads back as it was. What XFDF does have is read from there, so that a change
//! another program made is seen.

use crate::annotate::{self, num};
use crate::annotation::{Annotation, Json};
use crate::look::{self, ENDS, TEXT_SIZE, WIDTH, has_line, lists, nums, on_text, usual_opacity};
use crate::{Error, Result, color};
use roxmltree::{Document, Node, ParsingOptions};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::Write as _;
use std::path::Path;

pub const NAMESPACE: &str = "http://ns.adobe.com/xfdf/";
/// Ours, for the attributes `id` and `record`.
const OURS: &str = "https://lanti.reify.ing/xfdf/1";

/// What is read at all: a file of ours of a thousand marks is half a megabyte, one with other
/// programs' embedded appearances some tens.
const MOST_BYTES: usize = 64 << 20;
const MOST_NODES: u32 = 2_000_000;
/// A mark of ours has a dozen attributes and three namespaces, one of another program's not many
/// more. The parser compares each of a tag's attributes with all before it (400,000 on one, a file
/// of 4 MB, took minutes), and copies the namespaces in force for each element that declares one.
const MOST_ATTRIBUTES: usize = 1_000;
const MOST_NAMESPACES: usize = 100;

/// The keys XFDF has a place for in every kind that has them: never in `record`.
const CARRIED: [&str; 19] = ["id", "name", "file", "page", "kind", "color", "opacity", "width", "dash", "rect", "quads", "ink", "line", "points", "comment", "by", "created", "modified", "unlocated"];

/// The kinds, ours and XFDF's.
fn element_of(kind: &str) -> Option<&str> {
    match kind {
        "note" => Some("text"),
        "text" => None,
        k => annotate::KINDS.iter().chain(annotate::DRAWN).find(|x| **x == k).copied(),
    }
}

fn kind_of(element: &str) -> Option<&str> {
    if element == "text" { Some("note") } else { element_of(element).filter(|_| element != "note") }
}

fn word<'a>(a: &'a Annotation, key: &str) -> Option<&'a str> {
    a.get(key).and_then(Json::as_str)
}

fn of(a: &Annotation, key: &str) -> Option<f64> {
    a.get(key).and_then(Json::as_f64).filter(|v| v.is_finite())
}

// ---- Writing ----

/// An attachment's annotations as XFDF, and what was left out of it.
#[derive(Debug, Default)]
pub struct Written {
    pub xml: String,
    /// How many are in it.
    pub count: usize,
    /// Those not found again in the attachment as it is now: their place isn't to be trusted.
    pub unlocated: usize,
    /// Kinds XFDF or this version doesn't know, or with no place, and how many of each.
    pub skipped: BTreeMap<String, usize>,
}

/// The annotations in `list` on attachment `file`.
pub fn write(list: &[Annotation], file: &str) -> Written {
    let mut out = Written::default();
    // One annotation a line and nothing inside one broken up: some programs read the space
    // between the elements of a file laid out for people as part of it.
    let mut body = String::new();
    for a in list.iter().filter(|a| a.file() == Some(file)) {
        if a.unlocated() {
            out.unlocated += 1;
            continue;
        }
        if let Some(e) = whole(a) {
            body.push_str(&e);
            body.push('\n');
            out.count += 1;
        } else {
            *out.skipped.entry(a.kind().to_string()).or_default() += 1;
        }
    }
    out.xml = document(&body, Some(file));
    out
}

fn document(body: &str, file: Option<&str>) -> String {
    let href = file.map_or_default(|f| format!("<f href=\"{}\"/>\n", escaped(f)));
    format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<xfdf xmlns=\"{NAMESPACE}\" xmlns:lanti=\"{OURS}\" xml:space=\"preserve\">\n<annots>\n{body}</annots>\n{href}</xfdf>\n")
}

/// Its element, with what XFDF has no place for beside.
fn whole(a: &Annotation) -> Option<String> {
    let bare = element(a, None)?;
    let back = read(&document(&bare, None)).ok()?.marks.pop()?;
    let mut rest: Vec<(String, Json)> = a.fields.iter().filter(|(k, v)| !CARRIED.contains(&k.as_str()) && back.get(k) != Some(v)).cloned().collect();
    rest.extend(back.fields.iter().filter(|(k, _)| !CARRIED.contains(&k.as_str()) && a.get(k).is_none()).map(|(k, _)| (k.clone(), Json::Null)));
    if rest.is_empty() {
        return Some(bare);
    }
    let mut json = String::new();
    Json::Obj(rest).write(&mut json);
    element(a, Some(&json))
}

fn escaped(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            // Kept as they are: a reader makes a space of a plain line end in an attribute.
            '\n' | '\r' | '\t' => write!(out, "&#{};", u32::from(c)).unwrap_or_default(),
            // XML has no way to write the other control characters.
            c if c < ' ' || matches!(c, '\u{fffe}' | '\u{ffff}') => {}
            c => out.push(c),
        }
    }
    out
}

fn number(v: f64) -> String {
    if let Json::Num(s) = num(v) { s } else { String::new() }
}

fn joined(v: &[f64]) -> String {
    v.iter().map(|v| number(*v)).collect::<Vec<_>>().join(",")
}

/// Points as `x,y;x,y`.
fn points(v: &[f64]) -> String {
    v.as_chunks::<2>().0.iter().map(|p| joined(p)).collect::<Vec<_>>().join(";")
}

/// The box around points, `by` wider on each side.
fn around(v: &[f64], by: f64) -> Option<[f64; 4]> {
    look::around(v.as_chunks::<2>().0.iter().copied()).map(|b| [b[0] - by, b[1] - by, b[2] + by, b[3] + by])
}

fn rgb(a: &Annotation, key: &str) -> Option<[u8; 3]> {
    color::parse(word(a, key)?, a.kind())
}

fn code(c: [u8; 3]) -> String {
    color::hex(c).to_ascii_uppercase()
}

#[expect(clippy::too_many_lines, reason = "one kind after another, each a few lines")]
fn element(a: &Annotation, record: Option<&str>) -> Option<String> {
    let kind = a.kind();
    let tag = element_of(kind)?;
    let mut out = format!("<{tag}");
    let mut attr = |k: &str, v: &str| write!(out, " {k}=\"{}\"", escaped(v)).unwrap_or_default();
    attr("page", &a.page()?.checked_sub(1)?.to_string());
    let width = of(a, "width").unwrap_or(WIDTH);
    let rect = look::rect(a);
    let line = a.get("line").map(nums).filter(|l| l.len() == 4);
    let corners = a.get("points").map(nums).filter(|p| p.len() >= 4);
    let strokes: Vec<Vec<f64>> = lists(a, "ink").into_iter().filter(|s| s.len() >= 2).collect();
    let quads: Vec<Vec<f64>> = lists(a, "quads").into_iter().filter(|q| q.len() == 8).collect();
    let area = match kind {
        k if on_text(k) => around(&quads.concat(), 0.0)?,
        "ink" => around(&strokes.concat(), width / 2.0)?,
        // An arrow's head is wider than its line.
        "line" => around(line.as_ref()?, width * 5.0)?,
        "polygon" | "polyline" => around(corners.as_ref()?, width)?,
        // A box's `rect` in the record is the middle of its line, in XFDF the outside of it.
        "square" | "circle" => around(rect.as_ref()?, width / 2.0)?,
        _ => around(rect.as_ref()?, 0.0)?,
    };
    attr("rect", &joined(&area));
    match (word(a, "name"), a.id()) {
        (Some(n), id) => {
            attr("name", n);
            if let Some(id) = id {
                attr("lanti:id", id);
            }
        }
        (None, Some(id)) => attr("name", id),
        (None, None) => {}
    }
    if let Some(by) = word(a, "by") {
        attr("title", by);
    }
    for (key, k) in [("created", "creationdate"), ("modified", "date")] {
        if let Some(d) = word(a, key).and_then(pdf_date) {
            attr(k, &d);
        }
    }
    attr("flags", if kind == "note" { "print,nozoom,norotate" } else { "print" });
    if let Some(o) = of(a, "opacity").or_else(|| Some(usual_opacity(kind)).filter(|o| *o < 1.0)) {
        attr("opacity", &number(o));
    }
    let main = rgb(a, "color").unwrap_or_else(|| look::usual_color(kind));
    let fill = rgb(a, "fill");
    if kind == "freetext" {
        // A text box's `color` is what is behind its words.
        if let Some(f) = fill {
            attr("color", &code(f));
        }
        attr("width", if a.get("border").is_some() { "1" } else { "0" });
        let align = match word(a, "align") {
            Some("center") => "centered",
            Some("right") => "right",
            _ => "left",
        };
        attr("justification", align);
        attr("intent", "FreeText");
    } else {
        attr("color", &code(main));
        if let Some(f) = fill {
            attr("interior-color", &code(f));
        }
    }
    if has_line(kind) {
        attr("width", &number(width));
        if let Some(d) = a.get("dash").map(nums).filter(|d| !d.is_empty()) {
            attr("style", "dash");
            attr("dashes", &joined(&d));
        }
    }
    let mut inside = String::new();
    match kind {
        // From a line's top left, right and down as it is read; the record's are from its
        // bottom left.
        k if on_text(k) => attr("coords", &quads.iter().map(|q| joined(&[q[4], q[5], q[6], q[7], q[0], q[1], q[2], q[3]])).collect::<Vec<_>>().join(",")),
        "note" => attr("icon", "Comment"),
        "ink" => {
            inside = strokes.iter().map(|s| format!("<gesture>{}</gesture>", points(s))).collect();
            inside = format!("<inklist>{inside}</inklist>");
        }
        "line" => {
            let l = line?;
            attr("start", &joined(&l[..2]));
            attr("end", &joined(&l[2..]));
            let ends = a.get("ends").and_then(Json::as_array).unwrap_or_default();
            for (i, k) in ["head", "tail"].into_iter().enumerate() {
                let e = ends.get(i).and_then(Json::as_str).unwrap_or("none");
                attr(k, ENDS.iter().find(|x| x.0 == e).map_or("None", |x| x.1));
            }
        }
        "polygon" | "polyline" => inside = format!("<vertices>{}</vertices>", points(&corners?)),
        "caret" => attr("symbol", "None"),
        "freetext" => {
            let size = number(of(a, "size").unwrap_or(TEXT_SIZE));
            let [r, g, b] = main.map(|v| format!("{:.3}", f64::from(v) / 255.0));
            let edge = rgb(a, "border").map_or_default(|c| {
                let [r, g, b] = c.map(|v| format!("{:.3}", f64::from(v) / 255.0));
                format!("{r} {g} {b} RG ")
            });
            let font = word(a, "font").unwrap_or("Helvetica");
            let (resource, family) = STANDARD.iter().find(|f| f.1 == font).map_or(("Helv", font), |f| (f.0, f.1));
            inside = format!("<defaultappearance>{edge}{r} {g} {b} rg /{resource} {size} Tf</defaultappearance><defaultstyle>font: {} {size}pt; color: {}</defaultstyle>", escaped(family), code(main));
        }
        _ => {}
    }
    if let Some(r) = record {
        attr("lanti:record", r);
    }
    let words = word(a, "comment").filter(|c| !c.is_empty()).map_or_default(|c| format!("<contents>{}</contents>", escaped(c)));
    if words.is_empty() && inside.is_empty() {
        out.push_str("/>");
    } else {
        write!(out, ">{words}{inside}</{tag}>").unwrap_or_default();
    }
    Some(out)
}

/// The standard fonts as a text box's appearance names them, and as the record does.
const STANDARD: [(&str, &str); 12] = [
    ("Helv", "Helvetica"),
    ("HeBo", "Helvetica-Bold"),
    ("HeOb", "Helvetica-Oblique"),
    ("HeBO", "Helvetica-BoldOblique"),
    ("TiRo", "Times-Roman"),
    ("TiBo", "Times-Bold"),
    ("TiIt", "Times-Italic"),
    ("TiBI", "Times-BoldItalic"),
    ("Cour", "Courier"),
    ("CoBo", "Courier-Bold"),
    ("CoOb", "Courier-Oblique"),
    ("CoBO", "Courier-BoldOblique"),
];

/// `2026-12-20T10:00:00Z` (or `+08:00`) as `D:20261220100000Z` (or `+08'00'`).
fn pdf_date(s: &str) -> Option<String> {
    let (date, rest) = s.split_once(['T', ' '])?;
    let digits = |s: &str| s.chars().filter(char::is_ascii_digit).collect::<String>();
    let (time, zone) = rest.split_at(rest.find(['Z', '+', '-']).unwrap_or(rest.len()));
    let time = digits(time.split('.').next().unwrap_or_default());
    let date = digits(date);
    if date.len() != 8 || time.len() != 6 {
        return None;
    }
    let zone = match zone.split_at_checked(1) {
        Some((sign @ ("+" | "-"), z)) => {
            let z = digits(z);
            format!("{sign}{}'{}'", z.get(..2)?, z.get(2..4).unwrap_or("00"))
        }
        _ => "Z".to_string(),
    };
    Some(format!("D:{date}{time}{zone}"))
}

/// The other way; a date with no zone is taken as UTC, there being nothing to tell it by.
pub fn iso_date(s: &str) -> Option<String> {
    let s = s.trim().trim_prefix("D:");
    let n = s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len());
    let (digits, zone) = s.split_at(n);
    if n < 8 {
        return None;
    }
    let part = |at: usize| digits.get(at..at + 2).unwrap_or("00");
    let z: String = zone.chars().filter(char::is_ascii_digit).collect();
    let zone = match zone.chars().next() {
        Some(sign @ ('+' | '-')) if z.bytes().any(|b| b != b'0') => format!("{sign}{}:{}", z.get(..2)?, z.get(2..4).unwrap_or("00")),
        _ => "Z".to_string(),
    };
    Some(format!("{}-{}-{}T{}:{}:{}{zone}", digits.get(..4)?, part(4), part(6), part(8), part(10), part(12)))
}

// ---- Reading ----

/// The marks of an XFDF file, as records without a `file`.
#[derive(Debug, Default)]
pub struct Read {
    /// Each with its `id` when it is one of ours, or another program's name for it as `name`.
    pub marks: Vec<Annotation>,
    /// Elements that aren't marks this version keeps (a link, a stamp...), and how many of each;
    /// [`UNSEEN`], those another program was told not to show.
    pub skipped: BTreeMap<String, usize>,
}

pub const UNSEEN: &str = "hidden";

/// Whether `name` is an id as `annotate::new_id` makes them, so ours.
pub fn is_own_id(name: &str) -> bool {
    (4..=8).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_digit() || b.is_ascii_lowercase()) && !name.bytes().all(|b| b.is_ascii_digit())
}

/// A file's bytes, from outside and not to be trusted: at most [`MOST_BYTES`], no DTD (so no
/// entities), and the PDF it names isn't looked at.
pub fn read_bytes(bytes: &[u8]) -> Result<Read> {
    if bytes.len() > MOST_BYTES {
        return Err(bad(format!("it is over {} MB, the most read", MOST_BYTES >> 20)));
    }
    let text = lanti_ref_formats::decode(bytes).ok_or_else(|| bad("it isn't UTF-8 text".into()))?;
    within_reason(&text)?;
    read(&text)
}

fn bad(why: String) -> Error {
    Error::new("invalid_xfdf", why)
}

/// Refuse what the parser would take minutes over ([`MOST_ATTRIBUTES`], [`MOST_NAMESPACES`]), by
/// one look at the tags. Whether they are XML otherwise is the parser's to say.
fn within_reason(text: &str) -> Result<()> {
    let mut prefixes: HashSet<&str> = HashSet::new();
    let mut rest = text;
    while let Some((_, tag)) = rest.split_once('<') {
        let past = |end: &str| tag.split_once(end).map_or("", |t| t.1);
        rest = match tag {
            t if t.starts_with("!--") => past("-->"),
            t if t.starts_with("![CDATA[") => past("]]>"),
            t if t.starts_with('?') => past("?>"),
            t if t.starts_with(['!', '/']) => past(">"),
            _ => {
                let mut left = tag;
                let mut attributes = 0;
                loop {
                    let Some(at) = left.find(['=', '>', '"', '\'']) else { break "" };
                    let (before, from) = left.split_at(at);
                    let mut next = from.chars();
                    match next.next() {
                        Some('=') => {
                            attributes += 1;
                            let name = before.trim_end();
                            let name = name.rsplit(|c: char| c.is_whitespace()).next().unwrap_or(name);
                            if let Some(prefix) = name.strip_prefix("xmlns") {
                                prefixes.insert(prefix);
                            }
                            left = next.as_str();
                        }
                        Some(q @ ('"' | '\'')) => left = next.as_str().split_once(q).map_or("", |t| t.1),
                        _ => break next.as_str(),
                    }
                    if attributes > MOST_ATTRIBUTES || prefixes.len() > MOST_NAMESPACES {
                        return Err(bad("an element in it has more attributes, or it more namespaces, than any program writes".into()));
                    }
                }
            }
        };
    }
    Ok(())
}

fn read(text: &str) -> Result<Read> {
    let doc = Document::parse_with_options(text, ParsingOptions { allow_dtd: false, nodes_limit: MOST_NODES, ..ParsingOptions::default() }).map_err(|e| match e {
        roxmltree::Error::DtdDetected => bad("it declares a DTD or entities, which are refused".into()),
        e => bad(format!("it isn't XML: {e}")),
    })?;
    let root = doc.root_element();
    if root.tag_name().name() != "xfdf" {
        return Err(bad(format!("it is <{}>, not <xfdf>", root.tag_name().name())));
    }
    let mut out = Read::default();
    // A mark's name and its place in `marks`, for the replies to it, and a reply's for those to it.
    let mut named: BTreeMap<&str, usize> = BTreeMap::new();
    let elements = |n: Node<'_, '_>| n.is_element();
    for n in root.children().filter(|n| elements(*n) && n.tag_name().name() == "annots").flat_map(|n| n.children()).filter(|n| elements(*n)) {
        let tag = n.tag_name().name();
        let name = n.attribute("name").filter(|s| !s.is_empty());
        // Someone set a state ("Accepted") on a mark: no words, and nothing to draw.
        if n.attribute("statemodel").is_some() {
            continue;
        }
        let grouped = n.attribute("replyType").is_some_and(|t| t.eq_ignore_ascii_case("group"));
        if !grouped && let Some(&at) = n.attribute("inreplyto").and_then(|r| named.get(r)) {
            if let (Some(parent), Some(words)) = (out.marks.get_mut(at), words_of(n)) {
                join_reply(parent, n.attribute("title"), &words);
            }
            if let Some(name) = name {
                named.insert(name, at);
            }
            continue;
        }
        if n.attribute("flags").is_some_and(|f| f.split(',').any(|f| f.trim() == UNSEEN)) {
            *out.skipped.entry(UNSEEN.to_string()).or_default() += 1;
            continue;
        }
        let Some(mut a) = kind_of(tag).and_then(|k| mark(n, k)) else {
            *out.skipped.entry(tag.to_string()).or_default() += 1;
            continue;
        };
        // A name two marks have tells neither from the other.
        if let Some(name) = name
            && named.insert(name, out.marks.len()).is_some()
        {
            a.unset("id");
            a.unset("name");
        }
        out.marks.push(a);
    }
    Ok(out)
}

/// A reply's words at the end of what it answers, the record having one comment and no replies.
pub fn join_reply(parent: &mut Annotation, by: Option<&str>, words: &str) {
    let mut all = word(parent, "comment").map_or_default(|c| format!("{c}\n\n"));
    if let Some(by) = by.filter(|b| !b.is_empty()) {
        write!(all, "{by}: ").unwrap_or_default();
    }
    all.push_str(words);
    parent.set("comment", Json::Str(all));
}

fn child<'a, 'i>(n: Node<'a, 'i>, name: &str) -> Option<Node<'a, 'i>> {
    n.children().find(|c| c.is_element() && c.tag_name().name() == name)
}

fn text(n: Node<'_, '_>) -> String {
    n.descendants().filter(Node::is_text).filter_map(|t| t.text()).collect()
}

/// A mark's words: plain, else those of its rich text, a paragraph a line.
fn words_of(n: Node<'_, '_>) -> Option<String> {
    let plain = child(n, "contents").map(text).filter(|t| !t.trim().is_empty());
    let words = plain.or_else(|| {
        let body = child(n, "contents-richtext")?;
        let lines: Vec<String> = body.descendants().filter(|p| p.tag_name().name() == "p").map(text).collect();
        Some(if lines.is_empty() { text(body) } else { lines.join("\n") })
    })?;
    let words = if ours(n) { words } else { words.trim().to_string() };
    (!words.trim().is_empty()).then_some(words)
}

/// Whether the file is one of ours, whose space inside `contents` is the words' own.
fn ours(n: Node<'_, '_>) -> bool {
    n.document().root_element().namespaces().any(|s| s.uri() == OURS)
}

fn floats(s: &str) -> Vec<f64> {
    s.split([',', ';', ' ', '\n', '\t']).map(str::trim).filter(|p| !p.is_empty()).map_while(|p| p.parse::<f64>().ok().filter(|v| v.is_finite())).collect()
}

fn json(v: &[f64]) -> Json {
    Json::Arr(v.iter().map(|v| num(*v)).collect())
}

fn mark(n: Node<'_, '_>, kind: &str) -> Option<Annotation> {
    let attr = |k: &str| n.attribute(k).map(str::trim).filter(|v| !v.is_empty());
    let one = |k: &str| attr(k).and_then(|v| v.parse::<f64>().ok()).filter(|v| v.is_finite());
    let shade = |k: &str| attr(k).filter(|v| v.starts_with('#')).and_then(|v| color::parse(v, kind));
    let mut a = Annotation::default();
    let mut set = |k: &str, v: Json| a.set(k, v);
    let page = attr("page")?.parse::<u64>().ok()?;
    set("page", Json::num(page.checked_add(1)?));
    set("kind", Json::Str(kind.to_string()));
    let words = |s: &str| Json::Str(s.to_string());
    match (n.attribute((OURS, "id")), attr("name")) {
        (Some(id), name) if is_own_id(id) => {
            set("id", words(id));
            if let Some(name) = name {
                set("name", words(name));
            }
        }
        (_, Some(name)) => set(if is_own_id(name) { "id" } else { "name" }, words(name)),
        _ => {}
    }
    let mut width = one("width").unwrap_or(1.0).clamp(0.0, 48.0);
    let rect = attr("rect").map(floats).filter(|r| r.len() == 4).map(|r| [r[0].min(r[2]), r[1].min(r[3]), r[0].max(r[2]), r[1].max(r[3])]);
    let list = |name: &str| child(n, name).map(|c| floats(&text(c)));
    match kind {
        k if on_text(k) => {
            // The four corners in whatever order: the box around them, as the record has it.
            let quads: Vec<[f64; 8]> = floats(attr("coords")?).as_chunks::<8>().0.iter().filter_map(|q| around(q, 0.0)).map(|[x0, y0, x1, y1]| [x0, y0, x1, y0, x0, y1, x1, y1]).collect();
            if quads.is_empty() {
                return None;
            }
            set("quads", annotate::quads_json(&quads));
        }
        "ink" => {
            let strokes: Vec<Json> = child(n, "inklist")?.children().filter(|g| g.tag_name().name() == "gesture").map(|g| floats(&text(g))).filter(|s| s.len() >= 2 && s.len() % 2 == 0).map(|s| json(&s)).collect();
            if strokes.is_empty() {
                return None;
            }
            set("ink", Json::Arr(strokes));
        }
        "line" => {
            let l: Vec<f64> = ["start", "end"].iter().filter_map(|k| attr(k)).flat_map(floats).collect();
            if l.len() != 4 {
                return None;
            }
            set("line", json(&l));
            let end = |k: &str| attr(k).and_then(|e| ENDS.iter().find(|x| x.1.eq_ignore_ascii_case(e))).map_or("none", |x| x.0);
            let ends = [end("head"), end("tail")];
            if ends != ["none", "none"] {
                set("ends", Json::Arr(ends.map(words).into()));
            }
        }
        "polygon" | "polyline" => {
            let mut p = list("vertices")?;
            // Some close a polygon by giving its first corner again.
            if kind == "polygon" && p.len() > 6 && p.get(..2) == p.get(p.len() - 2..) {
                p.truncate(p.len() - 2);
            }
            if p.len() % 2 != 0 || p.len() < if kind == "polygon" { 6 } else { 4 } {
                return None;
            }
            set("points", json(&p));
        }
        "square" | "circle" => {
            let [x0, y0, x1, y1] = rect?;
            // How far in from `rect` the box itself is, when it says.
            let f = attr("fringe").map(floats).filter(|f| f.len() == 4 && f.iter().any(|v| *v > 0.0)).unwrap_or_else(|| vec![width / 2.0; 4]);
            let r = [x0 + f[0], y0 + f[1], x1 - f[2], y1 - f[3]];
            set("rect", annotate::rect_json(if r[0] < r[2] && r[1] < r[3] { r } else { [x0, y0, x1, y1] }));
        }
        _ => set("rect", annotate::rect_json(rect?)),
    }
    let mut main = shade("color");
    if kind == "freetext" {
        let style = Style::of(n);
        if let Some(c) = main {
            set("fill", Json::Str(color::hex(c)));
        }
        main = Some(style.color.unwrap_or_default());
        if one("width").is_some_and(|w| w > 0.0) {
            set("border", Json::Str(color::hex(style.edge.or(style.color).unwrap_or_default())));
        }
        set("size", num(style.size.unwrap_or(TEXT_SIZE)));
        if let Some(f) = style.font {
            set("font", Json::Str(f));
        }
        let align = attr("justification").map_or("left", |j| match j {
            "centered" | "center" | "1" => "center",
            "right" | "2" => "right",
            _ => "left",
        });
        if align != "left" {
            set("align", words(align));
        }
        width = 0.0;
    } else if let Some(c) = shade("interior-color").filter(|_| has_line(kind)) {
        set("fill", Json::Str(color::hex(c)));
    }
    if let Some(c) = main {
        set("color", Json::Str(color::hex(c)));
    }
    if has_line(kind) {
        set("width", num(width));
        if let Some(d) = attr("dashes").map(floats).filter(|d| !d.is_empty() && attr("style").is_none_or(|s| s.eq_ignore_ascii_case("dash"))) {
            set("dash", json(&d));
        }
    }
    let opacity = one("opacity").unwrap_or(1.0).clamp(0.0, 1.0);
    if (opacity - usual_opacity(kind)).abs() > 0.004 {
        set("opacity", num(opacity));
    }
    if let Some(by) = attr("title") {
        set("by", words(by));
    }
    for (k, key) in [("creationdate", "created"), ("date", "modified")] {
        if let Some(d) = attr(k).and_then(iso_date) {
            set(key, Json::Str(d));
        }
    }
    if let Some(w) = words_of(n) {
        set("comment", Json::Str(w));
    }
    // What of the record XFDF has no place for, if one of ours: never what it has.
    if let Some(Ok(Json::Obj(rest))) = n.attribute((OURS, "record")).map(Json::parse) {
        for (k, v) in rest.into_iter().filter(|(k, _)| !CARRIED.contains(&k.as_str())) {
            if v == Json::Null {
                a.unset(&k);
            } else {
                a.set(&k, v);
            }
        }
    }
    Some(a)
}

/// How a text box's words are set: its style, then its appearance, then its rich text's style,
/// the first that says each thing.
#[derive(Default)]
pub struct Style {
    pub color: Option<[u8; 3]>,
    /// Its frame's colour.
    pub edge: Option<[u8; 3]>,
    pub size: Option<f64>,
    /// None for Helvetica.
    pub font: Option<String>,
}

impl Style {
    fn of(n: Node<'_, '_>) -> Style {
        let mut s = Style { color: n.attribute("TextColor").and_then(|c| color::parse(c, "")), size: n.attribute("FontSize").and_then(|v| v.parse().ok()), ..Style::default() };
        if let Some(rich) = child(n, "contents-richtext") {
            for css in rich.descendants().filter_map(|d| d.attribute("style")) {
                s.css(css);
            }
        }
        if let Some(css) = child(n, "defaultstyle") {
            s.css(&text(css));
        }
        if let Some(da) = child(n, "defaultappearance") {
            s.appearance(&text(da));
        }
        s.checked()
    }

    /// From the annotation's `/DS` and `/DA` in a PDF.
    pub fn of_pdf(css: Option<&str>, da: Option<&str>) -> Style {
        let mut s = Style::default();
        if let Some(css) = css {
            s.css(css);
        }
        if let Some(da) = da {
            s.appearance(da);
        }
        s.checked()
    }

    fn checked(mut self) -> Style {
        self.size = self.size.filter(|v| v.is_finite() && *v > 0.0).map(|v| v.clamp(4.0, 144.0));
        self
    }

    fn css(&mut self, css: &str) {
        let points = |v: &str| v.trim().strip_suffix("pt").and_then(|v| v.trim().parse::<f64>().ok());
        for (k, v) in css.split(';').filter_map(|d| d.split_once(':')) {
            let v = v.trim();
            match k.trim().to_ascii_lowercase().as_str() {
                "color" => self.color = self.color.or_else(|| color::parse(v, "")),
                "font-size" => self.size = self.size.or_else(|| points(v)),
                "font-family" => self.family(v),
                // `12pt Helvetica`, `Helvetica 12pt`, and `'Times New Roman',serif 9pt`.
                "font" => {
                    let size = v.split_whitespace().find_map(points);
                    self.size = self.size.or(size);
                    let name: Vec<&str> = v.split_whitespace().filter(|w| points(w).is_none() && !matches!(*w, "bold" | "italic" | "normal")).collect();
                    self.family(&name.join(" "));
                }
                _ => {}
            }
        }
    }

    fn family(&mut self, name: &str) {
        let name = name.split(',').next().unwrap_or_default().trim().trim_matches(['\'', '"']);
        if self.font.is_none() && !name.is_empty() && name.len() < 100 {
            self.font = record_font(name);
        }
    }

    /// `1 0 0 RG 0 0 1 rg /Helv 12 Tf`.
    fn appearance(&mut self, da: &str) {
        let w: Vec<&str> = da.split_whitespace().collect();
        let shade = |op: &str, n: usize| {
            let at = w.iter().position(|x| *x == op)?;
            let v: Vec<f64> = w.get(at.checked_sub(n)?..at)?.iter().filter_map(|x| x.parse::<f64>().ok()).filter(|v| (0.0..=1.0).contains(v)).collect();
            (v.len() == n).then(|| [v[0], v[n / 2], v[n - 1]].map(byte))
        };
        self.color = self.color.or_else(|| shade("rg", 3)).or_else(|| shade("g", 1));
        self.edge = self.edge.or_else(|| shade("RG", 3)).or_else(|| shade("G", 1));
        if let Some(at) = w.iter().position(|x| *x == "Tf").filter(|at| *at >= 2) {
            self.size = self.size.or_else(|| w[at - 1].parse().ok());
            if self.font.is_none()
                && let Some(f) = STANDARD.iter().find(|f| w[at - 2].trim_start_matches('/') == f.0)
            {
                self.font = record_font(f.1);
            }
        }
    }
}

#[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "0 to 1 checked by the caller")]
fn byte(v: f64) -> u8 {
    (v * 255.0).round() as u8
}

/// A font as the record names it: none for Helvetica, which a text box is in when nothing is said.
fn record_font(name: &str) -> Option<String> {
    match name {
        "Helvetica" | "Helv" | "Arial" => None,
        "Times" | "Times New Roman" | "TimesNewRoman" | "TiRo" => Some("Times-Roman".into()),
        "Courier New" | "Cour" => Some("Courier".into()),
        n => Some(n.to_string()),
    }
}

// ---- Joining an item's ----

/// What [`merge`] did.
#[derive(Debug, Default)]
pub struct Merged {
    /// The records added, as the file has them.
    pub added: Vec<Annotation>,
    /// How many were there already, the same.
    pub same: usize,
    /// The ids of those there already that aren't the same: left as they are.
    pub conflicts: Vec<String>,
}

/// Put `marks` (as [`read_bytes`] gives them, their quotes filled in) among the item's, on its
/// attachment `file`, and keep `hidden` (`AnnotationFile::hide`), in one write; none with
/// `dry_run`. A mark the file has already ([`Index`]) isn't added again, nor the one there changed.
pub fn merge(item_dir: &Path, file: &str, marks: Vec<Annotation>, hidden: &[String], dry_run: bool) -> Result<Merged> {
    annotate::with_file(item_dir, !dry_run, |f| {
        let mut out = Merged::default();
        let seed = annotate::id_seed();
        let mut index = Index::default();
        for (at, x) in f.annotations.iter().enumerate().filter(|(_, x)| x.file() == Some(file)) {
            index.add(at, x);
        }
        let mut ids: HashSet<String> = f.annotations.iter().filter_map(|x| x.id().map(str::to_string)).collect();
        for (n, mut a) in marks.into_iter().enumerate() {
            a.set("file", Json::Str(file.to_string()));
            if let Some(there) = index.find(&a).first().and_then(|at| f.annotations.get(*at)) {
                if same(there, &a) {
                    out.same += 1;
                } else {
                    out.conflicts.push(there.id().unwrap_or_default().to_string());
                }
                continue;
            }
            if let Some(id) = a.id().map(str::to_string)
                && ids.contains(&id)
            {
                // The id is another attachment's mark's here: this one keeps it as its name.
                if a.get("name").is_none() {
                    a.set("name", Json::Str(id));
                }
                a.unset("id");
            }
            if a.id().is_none() {
                a.set("id", Json::Str(annotate::free_id(seed.wrapping_add(n as u64), |id| ids.contains(id))));
            }
            ids.extend(a.id().map(str::to_string));
            index.add(f.annotations.len(), &a);
            f.insert(a.clone());
            out.added.push(a);
        }
        f.hide(file, hidden);
        Ok(out)
    })
}

/// Finds, among marks, those that a mark from outside is: with its id or its name, or, for one with
/// neither, of the same kind in the same place. Looking through them all for each took 1.6 s for
/// 8,000 marks.
#[derive(Default)]
pub struct Index {
    /// By id and by name.
    named: HashMap<String, Vec<usize>>,
    /// By kind and page.
    placed: HashMap<(String, Option<u64>), Vec<Placed>>,
}

struct Placed {
    at: usize,
    place: Vec<f64>,
}

fn names(a: &Annotation) -> impl Iterator<Item = &str> {
    [a.id(), word(a, "name")].into_iter().flatten()
}

/// Where a mark is, as numbers to compare: each array's, after how many it has.
fn place_of(a: &Annotation) -> Vec<f64> {
    fn flat(v: &Json, out: &mut Vec<f64>) {
        match v {
            #[expect(clippy::cast_precision_loss, reason = "a file has no 2^53 numbers")]
            Json::Arr(a) => {
                out.push(a.len() as f64);
                a.iter().for_each(|v| flat(v, out));
            }
            v => out.push(v.as_f64().unwrap_or_default()),
        }
    }
    let mut out = Vec::new();
    if let Some(v) = ["quads", "rect", "ink", "line", "points"].iter().find_map(|k| a.get(k)) {
        flat(v, &mut out);
    }
    out
}

impl Index {
    pub fn of<'a>(marks: impl IntoIterator<Item = &'a Annotation>) -> Index {
        let mut out = Index::default();
        for (at, a) in marks.into_iter().enumerate() {
            out.add(at, a);
        }
        out
    }

    /// The mark `a`, to be known as `at`: larger than any before it.
    fn add(&mut self, at: usize, a: &Annotation) {
        for n in names(a) {
            self.named.entry(n.to_string()).or_default().push(at);
        }
        self.placed.entry((a.kind().to_string(), a.page())).or_default().push(Placed { at, place: place_of(a) });
    }

    /// Those that `a` is, in order.
    pub fn find(&self, a: &Annotation) -> Vec<usize> {
        let mut out: Vec<usize> = names(a).filter_map(|n| self.named.get(n)).flatten().copied().collect();
        if names(a).next().is_none() {
            let place = place_of(a);
            let near = self.placed.get(&(a.kind().to_string(), a.page())).into_iter().flatten();
            out.extend(near.filter(|p| p.place.len() == place.len() && p.place.iter().zip(&place).all(|(x, y)| (x - y).abs() < NEAR)).map(|p| p.at));
        }
        out.sort_unstable();
        out.dedup();
        out
    }
}

/// How far being written by one program and another moves a number.
const NEAR: f64 = 0.05;

/// Whether two records are the same mark drawn the same with the same words, as far as XFDF has a
/// place for it: when it was made or changed, and the text under it (which another program
/// doesn't give), aren't compared.
pub fn same(a: &Annotation, b: &Annotation) -> bool {
    let plain = |a: &Annotation| -> Option<Vec<(String, Json)>> {
        let mut m = read(&document(&whole(a)?, None)).ok()?.marks.pop()?;
        m.fields.retain(|(k, _)| !matches!(k.as_str(), "id" | "name" | "created" | "modified" | "quote" | "before" | "after"));
        m.fields.sort_by(|a, b| a.0.cmp(&b.0));
        Some(m.fields)
    };
    let kind = a.kind();
    let (Some(a), Some(b)) = (plain(a), plain(b)) else { return false };
    a.len() == b.len() && a.iter().zip(&b).all(|(a, b)| a.0 == b.0 && close_in(kind, &a.0, &a.1, &b.1))
}

/// [`close`], of what two marks of `kind` have under `key`. A note is drawn as an icon at a corner of
/// its rectangle, whatever the size (one made from a quote spans the text): the same corner is the
/// same place.
pub fn close_in(kind: &str, key: &str, a: &Json, b: &Json) -> bool {
    if kind == "note" && key == "rect"
        && let (&[ax, ay, ar, at], &[bx, by, br, bt]) = (&nums(a)[..], &nums(b)[..])
    {
        let near = |a: f64, b: f64| (a - b).abs() < NEAR;
        return (near(ax, bx) || near(ar, br)) && (near(ay, by) || near(at, bt));
    }
    close(a, b)
}

/// Equal, numbers to within [`NEAR`].
fn close(a: &Json, b: &Json) -> bool {
    match (a, b) {
        (Json::Arr(a), Json::Arr(b)) => a.len() == b.len() && a.iter().zip(b).all(|(a, b)| close(a, b)),
        (Json::Num(_), Json::Num(_)) => a.as_f64().zip(b.as_f64()).is_some_and(|(a, b)| (a - b).abs() < NEAR),
        (Json::Str(x), Json::Str(y)) => x == y || color::parse(x, "").zip(color::parse(y, "")).is_some_and(|(x, y)| x.iter().zip(y).all(|(x, y)| x.abs_diff(y) <= 1)),
        _ => a == b,
    }
}
