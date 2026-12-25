//! The little of XPath and the DOM the translators use, over `roxmltree`: child steps by
//! element name (`journal_issue/journal_volume/volume`, `titles[1]/title[1]`, `a|b`, a final
//! `@attribute`), `textContent`, `innerHTML`, and `querySelector`'s first descendant. Names
//! are matched by their local part, as the translators' unprefixed paths and selectors match
//! in the documents these services send.

use crate::bibtex::Comment;
use crate::{Format, Reader};
use roxmltree::Node;

pub type N<'a, 'i> = Node<'a, 'i>;

/// Whether XML 1.0 can hold `c`, escaped or not: one it can't makes the file one no reader takes.
pub(crate) fn allowed(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\r' | '\u{20}'..='\u{fffd}' | '\u{10000}'..)
}

/// Element children of `n` named `name`.
pub fn children<'a, 'i>(n: N<'a, 'i>, name: &'a str) -> impl Iterator<Item = N<'a, 'i>> + 'a {
    n.children().filter(move |c| c.is_element() && c.tag_name().name() == name)
}

/// A namespace, for the formats whose translator selects by it (`m:titleInfo`).
#[derive(Clone, Copy, Debug)]
pub struct Ns<'n>(pub &'n str);

impl<'n> Ns<'n> {
    /// Whether `n` is its element `name`.
    pub fn is(self, n: N, name: &str) -> bool {
        n.is_element() && n.tag_name().namespace() == Some(self.0) && n.tag_name().name() == name
    }

    /// The children of `n` so named.
    pub fn children<'a, 'i>(self, n: N<'a, 'i>, name: &'n str) -> impl Iterator<Item = N<'a, 'i>> {
        n.children().filter(move |c| self.is(*c, name))
    }

    /// The elements below `n` (not `n` itself) so named, in document order.
    pub fn descendants<'a, 'i>(self, n: N<'a, 'i>, name: &'n str) -> impl Iterator<Item = N<'a, 'i>> {
        n.descendants().skip(1).filter(move |d| self.is(*d, name))
    }
}

/// The nodes a relative path selects from each of `from`, in document order. A step is a name,
/// `name[1]` for the first only, or names joined by `|`.
pub fn select<'a, 'i>(from: &[N<'a, 'i>], path: &str) -> Vec<N<'a, 'i>> {
    let mut cur: Vec<N<'a, 'i>> = from.to_vec();
    for step in path.split('/').filter(|s| !s.is_empty() && *s != ".") {
        let (names, first) = match step.strip_suffix("[1]") {
            Some(s) => (s, true),
            None => (step, false),
        };
        let names: Vec<&str> = names.split('|').map(str::trim).collect();
        let mut next = Vec::new();
        for n in &cur {
            let mut hits = n.children().filter(|c| c.is_element() && names.contains(&c.tag_name().name()));
            if first {
                next.extend(hits.next());
            } else {
                next.extend(hits);
            }
        }
        cur = next;
    }
    cur
}

/// `node.textContent`: all the text below it.
pub fn text(n: N) -> String {
    if n.is_text() {
        return n.text().unwrap_or_default().to_string();
    }
    n.descendants().filter(roxmltree::Node::is_text).filter_map(|d| d.text()).collect()
}

/// `ZU.xpathText`: the text of every node the path selects, joined with `, `; a final step
/// `@name` takes that attribute. `None` when nothing is selected.
pub fn xpath_text(from: &[N], path: &str) -> Option<String> {
    let (elems, attr) = match path.rsplit_once('@') {
        Some((p, a)) => (p.trim_end_matches('/'), Some(a)),
        None => (path, None),
    };
    let nodes = select(from, elems);
    let texts: Vec<String> = match attr {
        Some(a) => nodes.iter().filter_map(|n| n.attribute(a).map(str::to_string)).collect(),
        None => nodes.iter().map(|n| text(*n)).collect(),
    };
    (!texts.is_empty()).then(|| texts.join(", "))
}

/// `querySelector(name)`: the first descendant element so named.
pub fn first<'a, 'i>(n: N<'a, 'i>, name: &str) -> Option<N<'a, 'i>> {
    n.descendants().skip(1).find(|d| d.is_element() && d.tag_name().name() == name)
}

/// The text of the first descendant so named, or `""` (the translators' `text(node, sel)`).
pub fn first_text(n: N, name: &str) -> String {
    first(n, name).map_or_default(text)
}

/// `element.innerHTML` of an XML element as the browser serialises it, with the text already
/// unescaped (the Crossref translator's `innerXML` undoes `&amp;`, `&lt;`, `&gt;` and `&quot;`
/// right after): child elements as tags around their content, text as it reads. Walked with a
/// stack of open elements, not by recursion: a title nested 100,000 elements deep overflowed
/// the thread's stack and aborted the process.
pub fn inner_xml(n: N) -> String {
    let mut out = String::new();
    let mut open: Vec<(N, String)> = Vec::new();
    for d in n.descendants().skip(1) {
        while let Some((top, name)) = open.last()
            && d.parent() != Some(*top)
        {
            close_tag(name, &mut out);
            open.pop();
        }
        if d.is_text() {
            out.push_str(d.text().unwrap_or_default());
        } else if d.is_element() {
            let name = qualified_name(d);
            out.push('<');
            out.push_str(&name);
            for a in d.attributes() {
                out.push(' ');
                out.push_str(a.name());
                out.push_str("=\"");
                out.push_str(a.value());
                out.push('"');
            }
            if d.has_children() {
                out.push('>');
                open.push((d, name));
            } else {
                out.push_str("/>");
            }
        }
    }
    while let Some((_, name)) = open.pop() {
        close_tag(&name, &mut out);
    }
    out
}

fn close_tag(name: &str, out: &mut String) {
    out.push_str("</");
    out.push_str(name);
    out.push('>');
}

/// An element's name as written: `prefix:name` when its namespace has a prefix.
pub fn qualified_name(n: N) -> String {
    match n.tag_name().namespace().and_then(|ns| n.lookup_prefix(ns)) {
        Some(p) if !p.is_empty() => format!("{p}:{}", n.tag_name().name()),
        _ => n.tag_name().name().to_string(),
    }
}

/// Parse a service's XML: a DOCTYPE is allowed and ignored, as the translators' `DOMParser`
/// allows it, but a document that declares an entity is refused. roxmltree expands internal
/// entities in full, so one big entity referenced 2,000 times (a 104 KB reply) grew to 2.4 GB
/// and took 27 s; none of the services asked declares any (Crossref, DataCite, arXiv, MARCXML).
pub fn parse(s: &str) -> Result<roxmltree::Document<'_>, String> {
    parse_as(s, "the answer")
}

/// Parse a reference file's XML, as [`parse`] does a service's (a DOCTYPE ignored, entity
/// declarations refused, nothing fetched: roxmltree has no resolver for external entities unless
/// it is given one), after its declared encoding is checked ([`check_encoding`]).
pub fn parse_file(s: &str) -> Result<roxmltree::Document<'_>, String> {
    check_encoding(s)?;
    parse_as(s, "the file")
}

/// Whether a file's text can be what its XML declaration says: the text is UTF-8 by now
/// ([`crate::decode`]: UTF-8, or UTF-16 with a byte-order mark), which is what a declaration of
/// UTF-8 or UTF-16 means. A file declaring another encoding (ISO-8859-1, GB2312) is refused
/// unless it is all ASCII, which reads the same in every one of them: its other characters would
/// otherwise be read as the wrong ones.
pub fn check_encoding(s: &str) -> Result<(), String> {
    if let Some(enc) = declared_encoding(s)
        && !matches!(enc.to_ascii_lowercase().as_str(), "utf-8" | "utf8" | "utf-16" | "utf-16le" | "utf-16be" | "us-ascii" | "ascii")
        && !s.is_ascii()
    {
        return Err(format!("the file says it is in {enc}, which isn't read: save it as UTF-8 and add it again"));
    }
    Ok(())
}

fn parse_as<'i>(s: &'i str, what: &str) -> Result<roxmltree::Document<'i>, String> {
    if s.contains("<!ENTITY") {
        return Err(format!("{what} declares XML entities, which are refused"));
    }
    roxmltree::Document::parse_with_options(s, roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() }).map_err(|e| format!("{what} isn't XML: {e}"))
}

/// The `encoding` of the XML declaration that opens `s`, if it has one.
fn declared_encoding(s: &str) -> Option<&str> {
    let decl = s.trim_start_matches('\u{feff}').strip_prefix("<?xml")?;
    let decl = decl.get(..decl.find("?>")?)?;
    let (_, rest) = decl.split_once("encoding")?;
    let rest = rest.trim_start().strip_prefix('=')?.trim_start();
    let quote = rest.chars().next().filter(|c| matches!(c, '"' | '\''))?;
    let rest = rest.get(1..)?;
    rest.get(..rest.find(quote)?)
}

/// The element children of `n`.
pub fn elements<'a, 'i>(n: N<'a, 'i>) -> impl Iterator<Item = N<'a, 'i>> {
    n.children().filter(roxmltree::Node::is_element)
}

/// The first element child of `n` named `name` (by its local part).
pub fn child<'a, 'i>(n: N<'a, 'i>, name: &str) -> Option<N<'a, 'i>> {
    n.children().find(|c| c.is_element() && c.tag_name().name() == name)
}

/// The elements below `n` (not `n` itself) named `name`, in document order: XPath's `.//name`.
pub fn descendants<'a, 'i>(n: N<'a, 'i>, name: &'a str) -> impl Iterator<Item = N<'a, 'i>> + 'a {
    n.descendants().skip(1).filter(move |d| d.is_element() && d.tag_name().name() == name)
}

/// An attribute by its local name, in any namespace or none (`xlink:href` as `href`), as the
/// translators' `getAttribute` with a prefixed name finds it in the documents they read.
pub fn attr<'a>(n: N<'a, '_>, name: &str) -> Option<&'a str> {
    n.attributes().find(|a| a.name() == name).map(|a| a.value())
}

/// The start of a text, 1,000 bytes: about how far the translators' detectors look.
pub fn head(text: &str) -> &str {
    text.get(..text.floor_char_boundary(1000)).unwrap_or_default()
}

/// The root element of an XML text as its start tag reads, without parsing the document: what
/// the detectors look at, since a root element and its namespace are a format's signature.
#[derive(Clone, Copy, Debug)]
pub struct Root<'a> {
    /// The local name (`mods` for `<mods:mods>`).
    pub name: &'a str,
    /// The namespace the root element is in, from the `xmlns` declarations on it; `None` when
    /// it is in none, or its prefix is declared nowhere on it.
    pub namespace: Option<&'a str>,
    /// The text from the start up to the end of the root's start tag (the prolog, any DOCTYPE
    /// and the tag with every namespace it declares).
    pub head: &'a str,
}

/// [`Root`] of `text`: the XML declaration, comments, processing instructions and a DOCTYPE are
/// stepped over. `None` when what comes first isn't an element. Reads at most the first 64 KB.
pub fn root(text: &str) -> Option<Root<'_>> {
    let limit = text.floor_char_boundary(64 * 1024);
    let s = text.get(..limit)?;
    let mut i = s.len() - s.trim_start_matches(['\u{feff}', ' ', '\t', '\n', '\r']).len();
    loop {
        let rest = s.get(i..)?;
        if rest.starts_with("<?") {
            i += rest.find("?>")? + 2;
        } else if rest.starts_with("<!--") {
            i += rest.find("-->")? + 3;
        } else if rest.starts_with("<!DOCTYPE") || rest.starts_with("<!doctype") {
            // An internal subset in brackets may hold `>`.
            let mut depth = 0usize;
            let end = rest.char_indices().find(|&(_, c)| {
                match c {
                    '[' => depth += 1,
                    ']' => depth = depth.saturating_sub(1),
                    '>' if depth == 0 => return true,
                    _ => {}
                }
                false
            })?;
            i += end.0 + 1;
        } else {
            let tag = rest.strip_prefix('<')?;
            let end = tag.find('>')?;
            let tag = tag.get(..end)?;
            let qname = tag.split(|c: char| c.is_whitespace() || c == '/').next().unwrap_or_default();
            if qname.is_empty() {
                return None;
            }
            let (prefix, name) = qname.split_once(':').unwrap_or(("", qname));
            let wanted = if prefix.is_empty() { "xmlns".to_string() } else { format!("xmlns:{prefix}") };
            let namespace = attributes(tag.get(qname.len()..).unwrap_or_default()).find(|(k, _)| *k == wanted).map(|(_, v)| v).filter(|v| !v.is_empty());
            return Some(Root { name, namespace, head: s.get(..i + 1 + end + 1)? });
        }
        i += s.get(i..)?.len() - s.get(i..)?.trim_start().len();
    }
}

/// The `name="value"` pairs of a start tag's text after its name.
fn attributes(mut s: &str) -> impl Iterator<Item = (&str, &str)> {
    std::iter::from_fn(move || {
        let (name, rest) = s.split_once('=')?;
        let rest = rest.trim_start();
        let quote = rest.chars().next().filter(|c| matches!(c, '"' | '\''))?;
        let rest = rest.get(1..)?;
        let end = rest.find(quote)?;
        let value = rest.get(..end)?;
        s = rest.get(end + 1..)?;
        Some((name.trim(), value))
    })
}

/// Tags that dress a run of text: the element around them is the field.
const DRESS: &[&str] = &["style", "i", "b", "u", "sub", "sup", "sc", "inf", "p", "title-short"];

/// Every piece of text under `n`, by the name of its element with its parent's before it
/// (`titles/alt-title`): a record's fields as they are, for [`crate::audit`].
pub fn leaves(n: N) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for e in n.descendants().filter(N::is_element) {
        let dress = |c: &N| DRESS.contains(&c.tag_name().name());
        if (dress(&e) && e != n) || elements(e).any(|c| !dress(&c)) {
            continue;
        }
        let value = text(e);
        if value.trim().is_empty() {
            continue;
        }
        let name = e.tag_name().name();
        out.push((e.parent_element().filter(|_| e != n).map_or_else(|| name.to_string(), |p| format!("{}/{name}", p.tag_name().name())), value));
    }
    out
}

/// A file's comments, each with the record it stands before or in ([`Reader::Xml`]'s `record`);
/// before the first when the elements aren't as many as its `records`.
pub fn comments(text: &str, format: &Format, records: usize) -> Vec<Comment> {
    let Ok(doc) = parse_file(text) else { return Vec::new() };
    let names = if let Reader::Xml { record, .. } = format.reader { record } else { &[] };
    let mut ends: Vec<usize> = Vec::new();
    for n in doc.root().descendants().filter(|n| n.is_element() && names.contains(&n.tag_name().name())) {
        if ends.last().is_none_or(|e| n.range().start >= *e) {
            ends.push(n.range().end);
        }
    }
    let known = ends.len() == records;
    doc.root()
        .descendants()
        .filter(Node::is_comment)
        .filter_map(|n| {
            let text = n.text().map(str::trim).filter(|t| !t.is_empty())?;
            Some(Comment { text: text.to_string(), entry: if known { ends.partition_point(|e| *e <= n.range().start) } else { 0 } })
        })
        .collect()
}
