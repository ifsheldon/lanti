//! The little of XPath and the DOM the translators use, over `roxmltree`: child steps by
//! element name (`journal_issue/journal_volume/volume`, `titles[1]/title[1]`, `a|b`, a final
//! `@attribute`), `textContent`, `innerHTML`, and `querySelector`'s first descendant. Names
//! are matched by their local part, as the translators' unprefixed paths and selectors match
//! in the documents these services send.

use roxmltree::Node;

pub type N<'a, 'i> = Node<'a, 'i>;

/// Element children of `n` named `name`.
pub fn children<'a, 'i>(n: N<'a, 'i>, name: &'a str) -> impl Iterator<Item = N<'a, 'i>> + 'a {
    n.children().filter(move |c| c.is_element() && c.tag_name().name() == name)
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
    first(n, name).map(text).unwrap_or_default()
}

/// `element.innerHTML` of an XML element as the browser serialises it, with the text already
/// unescaped (the Crossref translator's `innerXML` undoes `&amp;`, `&lt;`, `&gt;` and `&quot;`
/// right after): child elements as tags around their content, text as it reads.
pub fn inner_xml(n: N) -> String {
    let mut out = String::new();
    for c in n.children() {
        write_node(c, &mut out);
    }
    out
}

fn write_node(n: N, out: &mut String) {
    if n.is_text() {
        out.push_str(n.text().unwrap_or_default());
        return;
    }
    if !n.is_element() {
        return;
    }
    let name = match n.tag_name().namespace().and_then(|ns| n.lookup_prefix(ns)) {
        Some(p) if !p.is_empty() => format!("{p}:{}", n.tag_name().name()),
        _ => n.tag_name().name().to_string(),
    };
    out.push('<');
    out.push_str(&name);
    for a in n.attributes() {
        out.push(' ');
        out.push_str(a.name());
        out.push_str("=\"");
        out.push_str(a.value());
        out.push('"');
    }
    if n.children().next().is_none() {
        out.push_str("/>");
        return;
    }
    out.push('>');
    for c in n.children() {
        write_node(c, out);
    }
    out.push_str("</");
    out.push_str(&name);
    out.push('>');
}

/// Parse a service's XML: a DOCTYPE is allowed and ignored, as the translators' `DOMParser`
/// allows it, but a document that declares an entity is refused. roxmltree expands internal
/// entities in full, so one big entity referenced 2,000 times (a 104 KB reply) grew to 2.4 GB
/// and took 27 s; none of the services asked declares any (Crossref, DataCite, arXiv, MARCXML).
pub fn parse(s: &str) -> Result<roxmltree::Document<'_>, String> {
    if s.contains("<!ENTITY") {
        return Err("the answer declares XML entities, which are refused".into());
    }
    roxmltree::Document::parse_with_options(s, roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() }).map_err(|e| format!("the answer isn't XML: {e}"))
}
