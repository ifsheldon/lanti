//! RDF/XML read into triples, for the RDF translators ([`crate::rdf`], [`crate::bibliontology`]).
//!
//! Written for this crate on `roxmltree`, after the RDF/XML grammar; it reads what Zotero's own
//! parser (`rdfparser.js`, the Tabulator parser) reads, and keeps its behaviour where the
//! translators depend on it: node elements typed by their name, `rdf:about`, `rdf:ID`,
//! `rdf:nodeID` and blank nodes, `rdf:resource`, property attributes, `rdf:li` numbered per node,
//! `rdf:parseType="Resource"` and `"Literal"`, literals with `xml:lang` (the language is read and
//! dropped: no translator looks at it), `xml:base`, and a root that isn't `rdf:RDF` read as a node
//! element. Triples keep the document's order, as Zotero's store does, since the translators take
//! the first match and items come out in the order their subjects first appear.
//!
//! What it doesn't do: `rdf:parseType="Collection"` gives an empty blank node (Zotero's store
//! makes a list no translator reads); no reification; attributes without a namespace are skipped
//! (Zotero's parser stops at them). A DOCTYPE is refused, so no entity is ever expanded, and an
//! XML declaration naming an encoding other than UTF-8 or UTF-16 is refused with why: the text
//! has already been read as UTF-8 ([`crate::decode`]). Nothing is fetched.

use crate::item::Item;
use std::collections::{HashMap, HashSet};

pub const RDF: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#";
const XML: &str = "http://www.w3.org/XML/1998/namespace";

/// Elements nested deeper than this are refused: the reader recurses once per level, and no
/// real RDF/XML file nests more than a dozen.
const MAX_DEPTH: usize = 256;

/// A resource: an IRI, or a blank node numbered in the order it was made.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Node {
    Iri(String),
    Blank(usize),
}

/// What a property points to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Object {
    Node(Node),
    Literal(String),
}

#[derive(Debug)]
pub struct Triple {
    pub subject: Node,
    pub predicate: String,
    pub object: Object,
}

/// The triples of a document, indexed by subject and by object.
#[derive(Debug, Default)]
pub struct Graph {
    pub triples: Vec<Triple>,
    by_subject: HashMap<Node, Vec<usize>>,
    by_object: HashMap<Node, Vec<usize>>,
    /// Every subject, in the order it first was one (Zotero's `getAllResources`).
    subjects: Vec<Node>,
}

impl Graph {
    fn add(&mut self, subject: Node, predicate: String, object: Object) {
        let i = self.triples.len();
        match self.by_subject.get_mut(&subject) {
            Some(v) => v.push(i),
            None => {
                self.subjects.push(subject.clone());
                self.by_subject.insert(subject.clone(), vec![i]);
            }
        }
        if let Object::Node(n) = &object {
            self.by_object.entry(n.clone()).or_default().push(i);
        }
        self.triples.push(Triple { subject, predicate, object });
    }

    pub fn subjects(&self) -> &[Node] {
        &self.subjects
    }

    /// The triples with this subject, in order.
    pub fn out<'a>(&'a self, s: &Node) -> impl Iterator<Item = &'a Triple> + use<'a> {
        self.by_subject.get(s).into_iter().flatten().filter_map(|&i| self.triples.get(i))
    }

    /// The items found, each with the text its node says as its fields ([`Item::source`], for
    /// [`crate::audit`]): by the property's own name, and what the nodes it points to say (its
    /// journal, its authors). A node that is another item (`dc:relation`) says its own.
    pub fn with_sources<'a>(&'a self, found: Vec<(&'a Node, Item)>) -> Vec<Item> {
        let items: HashSet<&Node> = found.iter().map(|(n, _)| *n).collect();
        let sourced = |(n, mut item): (&'a Node, Item)| {
            item.source = self.literals(n, &items);
            item
        };
        found.into_iter().map(sourced).collect()
    }

    fn literals<'a>(&'a self, n: &'a Node, items: &HashSet<&Node>) -> Vec<(String, String)> {
        // A journal and its series are two steps away; further ones are other works.
        const FAR: usize = 3;
        let mut out = Vec::new();
        // Each node once, nearest first: three of them with 400 links between each two are 64
        // million ways to go.
        let mut seen = HashSet::from([n]);
        let mut next = vec![(n, "")];
        for depth in 0..=FAR {
            for (n, under) in std::mem::take(&mut next) {
                for t in self.out(n) {
                    let own = t.predicate.rsplit(['#', '/']).next().unwrap_or(&t.predicate);
                    match &t.object {
                        Object::Literal(v) if v.trim().is_empty() => {}
                        Object::Literal(v) => out.push((if under.is_empty() { own.to_string() } else { format!("{under}/{own}") }, v.clone())),
                        Object::Node(o) if depth < FAR && !items.contains(o) && seen.insert(o) => next.push((o, own)),
                        Object::Node(_) => {}
                    }
                }
            }
        }
        out
    }

    /// The triples with this object, in order.
    pub fn incoming<'a>(&'a self, o: &Node) -> impl Iterator<Item = &'a Triple> + use<'a> {
        self.by_object.get(o).into_iter().flatten().filter_map(|&i| self.triples.get(i))
    }

    /// The objects of `s`'s `ns`+`local` properties (`getTargets`).
    pub fn targets<'a>(&'a self, s: &Node, ns: &str, local: &str) -> impl Iterator<Item = &'a Object> {
        self.out(s).filter(move |t| is(&t.predicate, ns, local)).map(|t| &t.object)
    }

    /// The first object of `s`'s `ns`+`local` property.
    pub fn target(&self, s: &Node, ns: &str, local: &str) -> Option<&Object> {
        self.targets(s, ns, local).next()
    }

    /// Whether some `ns`+`local` property points at `o` (`getSources` isn't empty).
    pub fn has_source(&self, o: &Node, ns: &str, local: &str) -> bool {
        self.incoming(o).any(|t| is(&t.predicate, ns, local))
    }

    /// `s`'s first `rdf:type`, when it is a resource: its IRI.
    pub fn type_of(&self, s: &Node) -> Option<String> {
        match self.target(s, RDF, "type")? {
            Object::Node(n) => Some(self.uri(n)),
            Object::Literal(_) => None,
        }
    }

    /// Zotero's `getResourceURI`: an IRI as it is; a blank node's first `rdf:value` when it has
    /// one, else `_:nN`.
    pub fn uri(&self, n: &Node) -> String {
        match n {
            Node::Iri(s) => s.clone(),
            Node::Blank(id) => match self.target(n, RDF, "value") {
                Some(Object::Literal(v)) => v.clone(),
                Some(Object::Node(Node::Iri(v))) => v.clone(),
                _ => format!("_:n{id}"),
            },
        }
    }

    /// An object as a string: a literal's text, a resource's [`Graph::uri`].
    pub fn text(&self, o: &Object) -> String {
        match o {
            Object::Literal(s) => s.clone(),
            Object::Node(n) => self.uri(n),
        }
    }

    /// The members of an `rdf:Seq`, `rdf:Bag` or `rdf:Alt` (`rdf:_1`, `rdf:_2`…), in number order.
    pub fn members(&self, s: &Node) -> Vec<&Object> {
        let mut m: Vec<(usize, &Object)> = self.out(s).filter_map(|t| Some((t.predicate.strip_prefix(RDF)?.strip_prefix('_')?.parse().ok()?, &t.object))).collect();
        m.sort_by_key(|(i, _)| *i);
        m.into_iter().map(|(_, o)| o).collect()
    }
}

/// Whether `predicate` is `ns` + `local`.
pub fn is(predicate: &str, ns: &str, local: &str) -> bool {
    predicate.strip_prefix(ns) == Some(local)
}

/// The text's encoding declaration, when it names one other than UTF-8 or UTF-16: the reason the
/// file is refused.
pub fn foreign_encoding(text: &str) -> Option<String> {
    let decl = text.trim_start().strip_prefix("<?xml")?.split_once("?>")?.0;
    let (_, after) = decl.split_once("encoding")?;
    let after = after.trim_start().strip_prefix('=')?.trim_start();
    let quote = after.chars().next().filter(|c| *c == '"' || *c == '\'')?;
    let name = after.get(1..)?.split(quote).next()?;
    let known = ["utf-8", "utf8", "utf-16", "utf-16le", "utf-16be"];
    (!known.contains(&name.to_ascii_lowercase().as_str())).then(|| format!("it declares the encoding {name}, and only UTF-8 and UTF-16 are read: save it as UTF-8 and add it again"))
}

/// The namespace of the document's root element, without parsing the document: the root's
/// prefix (or none) looked up in its own `xmlns` attributes. `None` when the text doesn't start
/// like XML or the root's namespace is declared further up than the root can (it can't).
pub fn root_namespace(text: &str) -> Option<&str> {
    let mut rest = text.trim_start();
    // Skip the declaration, comments, processing instructions and a DOCTYPE (which [`parse`]
    // then refuses, saying so).
    loop {
        if let Some(r) = rest.strip_prefix("<?") {
            rest = r.split_once("?>")?.1.trim_start();
        } else if let Some(r) = rest.strip_prefix("<!--") {
            rest = r.split_once("-->")?.1.trim_start();
        } else if let Some(r) = rest.strip_prefix("<!DOCTYPE") {
            let subset = r.find('[').filter(|&i| r.find('>').is_none_or(|j| i < j));
            rest = match subset {
                Some(_) => r.split_once(']')?.1.split_once('>')?.1,
                None => r.split_once('>')?.1,
            }
            .trim_start();
        } else {
            break;
        }
    }
    let tag = rest.strip_prefix('<')?;
    let end = tag.find('>')?;
    let tag = tag.get(..end)?;
    let name = tag.split(|c: char| c.is_whitespace() || c == '/').next()?;
    let attr = match name.split_once(':') {
        Some((prefix, _)) => format!("xmlns:{prefix}"),
        None => "xmlns".to_string(),
    };
    let mut s = tag.get(name.len()..)?;
    while let Some(i) = s.find(attr.as_str()) {
        let after = s.get(i + attr.len()..)?.trim_start();
        if let Some(v) = after.strip_prefix('=') {
            let v = v.trim_start();
            let quote = v.chars().next().filter(|c| *c == '"' || *c == '\'')?;
            return v.get(1..)?.split(quote).next();
        }
        s = s.get(i + attr.len()..)?;
    }
    None
}

/// The triples of an RDF/XML text, or why it can't be read.
pub fn parse(text: &str) -> Result<Graph, String> {
    if let Some(why) = foreign_encoding(text) {
        return Err(why);
    }
    let doc = roxmltree::Document::parse(text).map_err(|e| match e {
        roxmltree::Error::DtdDetected => "it has a DOCTYPE, which isn't read (nothing in it is expanded or fetched)".to_string(),
        e => format!("it isn't well-formed XML: {e}"),
    })?;
    let mut r = Reader { graph: Graph::default(), blanks: 0, named: HashMap::new() };
    let root = doc.root_element();
    let ctx = Ctx { base: String::new(), depth: 0 };
    if root.tag_name().namespace() == Some(RDF) && root.tag_name().name() == "RDF" {
        let ctx = ctx.enter(root)?;
        for child in root.children().filter(roxmltree::Node::is_element) {
            r.node_element(child, None, &ctx)?;
        }
    } else {
        r.node_element(root, None, &ctx)?;
    }
    Ok(r.graph)
}

/// What an element inherits: the base IRI (`xml:base`) and how deep it is.
#[derive(Clone)]
struct Ctx {
    base: String,
    depth: usize,
}

impl Ctx {
    fn enter(&self, el: roxmltree::Node) -> Result<Ctx, String> {
        if self.depth >= MAX_DEPTH {
            return Err(format!("its elements are nested more than {MAX_DEPTH} deep"));
        }
        let base = el.attribute((XML, "base")).map_or_else(|| self.base.clone(), |b| join(b, &self.base));
        Ok(Ctx { base, depth: self.depth + 1 })
    }
}

struct Reader<'a> {
    graph: Graph,
    blanks: usize,
    /// `rdf:nodeID`s, each one blank node.
    named: HashMap<&'a str, Node>,
}

/// An element's or attribute's IRI: namespace and local name.
fn iri(ns: Option<&str>, local: &str) -> Option<String> {
    ns.map(|ns| format!("{ns}{local}"))
}

/// Attributes the grammar uses itself, not properties.
fn is_syntax(a: &roxmltree::Attribute) -> bool {
    a.namespace() == Some(XML) || (a.namespace() == Some(RDF) && matches!(a.name(), "about" | "ID" | "nodeID" | "resource" | "parseType" | "datatype"))
}

impl<'a> Reader<'a> {
    fn blank(&mut self) -> Node {
        self.blanks += 1;
        Node::Blank(self.blanks)
    }

    fn named_blank(&mut self, id: &'a str) -> Node {
        if let Some(n) = self.named.get(id) {
            return n.clone();
        }
        let n = self.blank();
        self.named.insert(id, n.clone());
        n
    }

    /// A node element: its subject, linked first from `link` (the property it is the value of,
    /// as Zotero's parser adds that triple before the node's own), then its type, its property
    /// attributes and its property elements.
    fn node_element(&mut self, el: roxmltree::Node<'a, 'a>, link: Option<(&Node, &str)>, ctx: &Ctx) -> Result<Node, String> {
        let ctx = ctx.enter(el)?;
        let name = el.tag_name();
        let Some(type_iri) = iri(name.namespace(), name.name()) else {
            return Err(format!("its element <{}> has no namespace", name.name()));
        };
        let subject = if let Some(about) = el.attribute((RDF, "about")) {
            Node::Iri(join(about, &ctx.base))
        } else if let Some(id) = el.attribute((RDF, "ID")) {
            Node::Iri(join(&format!("#{id}"), &ctx.base))
        } else if let Some(id) = el.attribute((RDF, "nodeID")) {
            self.named_blank(id)
        } else {
            self.blank()
        };
        if let Some((s, p)) = link {
            self.graph.add(s.clone(), p.to_string(), Object::Node(subject.clone()));
        }
        let description = name.namespace() == Some(RDF) && name.name() == "Description";
        if !description {
            self.graph.add(subject.clone(), format!("{RDF}type"), Object::Node(Node::Iri(type_iri)));
        }
        // Property attributes, last first as Zotero's parser adds them.
        for a in el.attributes().rev() {
            if is_syntax(&a) {
                continue;
            }
            let Some(p) = iri(a.namespace(), a.name()) else { continue };
            let object = if is(&p, RDF, "type") { Object::Node(Node::Iri(join(a.value(), &ctx.base))) } else { Object::Literal(a.value().to_string()) };
            self.graph.add(subject.clone(), p, object);
        }
        let mut li = 0;
        let elements = el.children().filter(roxmltree::Node::is_element).count();
        if elements == 0 {
            // A node element with only text: its `rdf:value`, as Zotero's parser reads it.
            let mut kids = el.children().filter(|c| !c.is_comment() && !c.is_pi());
            if let (Some(t), None) = (kids.next(), kids.next())
                && let Some(text) = t.text()
            {
                self.graph.add(subject.clone(), format!("{RDF}value"), Object::Literal(text.to_string()));
            }
        }
        for child in el.children().filter(roxmltree::Node::is_element) {
            self.property_element(child, &subject, &mut li, &ctx)?;
        }
        Ok(subject)
    }

    fn property_element(&mut self, el: roxmltree::Node<'a, 'a>, subject: &Node, li: &mut usize, ctx: &Ctx) -> Result<(), String> {
        let ctx = ctx.enter(el)?;
        let name = el.tag_name();
        let Some(mut p) = iri(name.namespace(), name.name()) else {
            return Err(format!("its element <{}> has no namespace", name.name()));
        };
        if is(&p, RDF, "li") {
            *li += 1;
            p = format!("{RDF}_{li}");
        }
        match el.attribute((RDF, "parseType")) {
            Some("Resource") => {
                let b = self.blank();
                self.graph.add(subject.clone(), p, Object::Node(b.clone()));
                let mut inner = 0;
                for child in el.children().filter(roxmltree::Node::is_element) {
                    self.property_element(child, &b, &mut inner, &ctx)?;
                }
                return Ok(());
            }
            Some("Literal") => {
                // The element's content as written.
                let kids: Vec<_> = el.children().collect();
                let text = match (kids.first(), kids.last()) {
                    (Some(a), Some(b)) => el.document().input_text().get(a.range().start..b.range().end).unwrap_or_default(),
                    _ => "",
                };
                self.graph.add(subject.clone(), p, Object::Literal(text.to_string()));
                return Ok(());
            }
            Some("Collection") => {
                let b = self.blank();
                self.graph.add(subject.clone(), p, Object::Node(b));
                return Ok(());
            }
            _ => {}
        }
        let props: Vec<roxmltree::Attribute> = el.attributes().filter(|a| !is_syntax(a) && a.namespace().is_some()).collect();
        let resource = el.attribute((RDF, "resource"));
        let node_id = el.attribute((RDF, "nodeID"));
        if resource.is_some() || node_id.is_some() || !props.is_empty() {
            let o = match (resource, node_id) {
                (Some(r), _) => Node::Iri(join(r, &ctx.base)),
                (None, Some(id)) => self.named_blank(id),
                (None, None) => self.blank(),
            };
            self.graph.add(subject.clone(), p, Object::Node(o.clone()));
            for a in props.iter().rev() {
                let Some(ap) = iri(a.namespace(), a.name()) else { continue };
                let object = if is(&ap, RDF, "type") { Object::Node(Node::Iri(join(a.value(), &ctx.base))) } else { Object::Literal(a.value().to_string()) };
                self.graph.add(o.clone(), ap, object);
            }
            return Ok(());
        }
        let elements: Vec<_> = el.children().filter(roxmltree::Node::is_element).collect();
        if elements.is_empty() {
            let text: String = el.children().filter(roxmltree::Node::is_text).filter_map(|t| t.text()).collect();
            self.graph.add(subject.clone(), p, Object::Literal(text));
            return Ok(());
        }
        for child in elements {
            self.node_element(child, Some((subject, &p)), &ctx)?;
        }
        Ok(())
    }
}

/// A reference resolved against a base IRI (RFC 3986, section 5.2): an absolute one as it is, a
/// fragment on the base without its own, a path merged with the base's directory. With no base
/// (a file read without one) the reference stays as written, as in Zotero's parser.
fn join(given: &str, base: &str) -> String {
    let base = base.split_once('#').map_or(base, |(b, _)| b);
    let scheme_end = |s: &str| s.find(':').filter(|&i| s.get(..i).is_some_and(|sc| !sc.is_empty() && sc.chars().all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))));
    if scheme_end(given).is_some() || base.is_empty() {
        return given.to_string();
    }
    if given.is_empty() {
        return base.to_string();
    }
    if given.starts_with('#') {
        return format!("{base}{given}");
    }
    let Some(colon) = scheme_end(base) else { return given.to_string() };
    let (scheme, rest) = base.split_at(colon + 1);
    if given.starts_with("//") {
        return format!("{scheme}{given}");
    }
    // The authority (`//host`), then the path.
    let (authority, path) = match rest.strip_prefix("//") {
        Some(r) => {
            let i = r.find('/').unwrap_or(r.len());
            (format!("//{}", r.get(..i).unwrap_or_default()), r.get(i..).unwrap_or_default())
        }
        None => (String::new(), rest),
    };
    let path = path.split_once('?').map_or(path, |(p, _)| p);
    let merged = if given.starts_with('/') {
        given.to_string()
    } else {
        let dir = path.rfind('/').map_or("/", |i| path.get(..=i).unwrap_or("/"));
        format!("{dir}{given}")
    };
    // Dot segments removed.
    let mut out: Vec<&str> = Vec::new();
    let segments: Vec<&str> = merged.split('/').collect();
    for (i, seg) in segments.iter().enumerate() {
        match *seg {
            "." => {
                if i + 1 == segments.len() {
                    out.push("");
                }
            }
            ".." => {
                if out.len() > 1 {
                    out.pop();
                }
                if i + 1 == segments.len() {
                    out.push("");
                }
            }
            s => out.push(s),
        }
    }
    format!("{scheme}{authority}{}", out.join("/"))
}
