//! RDF/XML files: Zotero RDF (what Zotero's "Zotero RDF" export writes, notes and tags with the
//! items), and the other vocabularies the same translator reads from RDF/XML: Dublin Core (1.0,
//! 1.1, terms), PRISM, FOAF, vCard, BIBO, ePrints, OpenGraph, schema.org, CodeMeta.
//!
//! A port of Zotero's "RDF" import translator (`RDF.js`), Copyright © 2011 Center for History
//! and New Media, George Mason University, Fairfax, Virginia, USA. Licensed under the GNU Affero
//! General Public License, version 3 or later. The triples come from [`crate::rdf_xml`].
//!
//! What a file holds and what comes through:
//!
//! - Items, with their creators, fields, tags (automatic ones included) and child notes (Zotero's
//!   `bib:Memo`s, linked by `dcterms:isReferencedBy`), as the translator reads them.
//! - Child attachments are links: their path (relative to the exported file, `files/3/x.pdf`)
//!   or URL, title and type. No file is read or fetched.
//! - Collections are left out: an item has nowhere to say it belongs to one. Standalone notes and
//!   standalone attachments are left out too: they aren't references. Relations (`dc:relation`,
//!   "related") are left out.
//!
//! Where the translator would loop for ever (a resource part of itself through `isPartOf`) or
//! fail, ours stops or reads on; where it has a slip that only drops data (PRISM's types, which
//! it compares as lists to strings and so never matches), ours keeps the slip, so a file gives
//! the item Zotero gives.

use crate::item::{Attachment, Creator, Item, clean_author, clean_doi, clean_isbn, item_type};
use crate::rdf_xml::{self, Graph, Node, Object, RDF};
use crate::utilities::clean_issn;
use crate::{Format, Reader, Source};

const BIB: &str = "http://purl.org/net/biblio#";
const BIBO: &str = "http://purl.org/ontology/bibo/";
const DC1_0: &str = "http://purl.org/dc/elements/1.0/";
const DC: &str = "http://purl.org/dc/elements/1.1/";
const DCTERMS: &str = "http://purl.org/dc/terms/";
const PRISM: &str = "http://prismstandard.org/namespaces/1.2/basic/";
const PRISM2_0: &str = "http://prismstandard.org/namespaces/basic/2.0/";
const PRISM2_1: &str = "http://prismstandard.org/namespaces/basic/2.1/";
const FOAF: &str = "http://xmlns.com/foaf/0.1/";
const VCARD: &str = "http://nwalsh.com/rdf/vCard#";
const VCARD2: &str = "http://www.w3.org/2006/vcard/ns#";
const LINK: &str = "http://purl.org/rss/1.0/modules/link/";
const Z: &str = "http://www.zotero.org/namespaces/export#";
const EPRINTS: &str = "http://purl.org/eprint/terms/";
const OG: &str = "http://ogp.me/ns#";
const ARTICLE: &str = "http://ogp.me/ns/article#";
const BOOK: &str = "http://ogp.me/ns/book#";
const MUSIC: &str = "http://ogp.me/ns/music#";
const VIDEO: &str = "http://ogp.me/ns/video#";
const SO: &str = "http://schema.org/";
const CODEMETA: &str = "https://codemeta.github.io/terms/";

/// A property: namespace and local name.
type P = (&'static str, &'static str);

pub const FORMAT: Format = Format { id: "rdf", name: "RDF", extensions: &["rdf", "xml"], detect, reader: Reader::Text(read) };

/// `detectImport`: the file parses as RDF/XML and has a resource. Ours claims a document whose
/// root is in the RDF namespace (`rdf:RDF`, `rdf:Description`); Zotero's parser also reads any
/// other namespaced XML as RDF (its root a typed node), which would take other XML formats'
/// files, so that is left to them. The triples aren't made here: the namespace says enough.
fn detect(src: &Source) -> u8 {
    let Some(text) = src.text else { return 0 };
    if rdf_xml::root_namespace(text) == Some(RDF) { 90 } else { 0 }
}

/// Every item of an RDF/XML file (`doImport`), or why the file can't be read.
pub fn read(text: &str) -> Vec<Result<Item, String>> {
    let g = match rdf_xml::parse(text) {
        Ok(g) => g,
        Err(why) => return vec![Err(why)],
    };
    let r = Rdf { g: &g };
    let mut out = Vec::new();
    for node in r.nodes() {
        // Collections come after the items in the translator; we leave them out.
        if matches!(g.type_of(node).as_deref(), Some(t) if t == format!("{BIB}Collection") || t == format!("{Z}Collection")) {
            continue;
        }
        let mut item = Item::default();
        if !r.import_item(&mut item, node) {
            continue;
        }
        // A standalone note or attachment isn't a reference.
        if item.item_type == "note" || item.item_type == "attachment" {
            continue;
        }
        item.source = g.literals(node);
        out.push(Ok(item));
    }
    out
}

/// What `detectType` finds besides the type: the containers an item's fields are read from.
#[derive(Default)]
struct Found {
    container: Option<Node>,
    periodical: Option<Node>,
    volume: Option<Node>,
    is_part_of: Vec<Node>,
}

/// The type the translator's `t` object collects from each vocabulary, surest first.
#[derive(Default)]
struct Types {
    zotero: Option<String>,
    bib: Option<String>,
    eprints: Option<String>,
    og: Option<String>,
    dc: Option<String>,
    so: Option<String>,
    og_guess: Option<String>,
    dc_guess: Option<String>,
    so_guess: Option<String>,
}

/// `isNaN(parseInt(s))`: no digit after optional white space and a sign.
fn not_a_number(s: &str) -> bool {
    !s.trim_start().trim_start_matches(['+', '-']).starts_with(|c: char| c.is_ascii_digit())
}

/// `ZU.itemTypeExists` for a name (ids are refused by the callers' `isNaN` check).
fn type_exists(t: &str) -> bool {
    t == "note" || t == "attachment" || item_type(t).is_some()
}

/// `Zotero.Utilities.getCreatorsForType`: the primary creator type, then the others by their
/// English names (Zotero sorts by the localised name; "Series Editor" after "Editor").
pub(crate) fn creators_for_type(ty: &str) -> Vec<&'static str> {
    let Some(t) = item_type(ty) else { return Vec::new() };
    let mut kinds: Vec<&'static str> = t.2.split(' ').filter(|k| !k.is_empty()).collect();
    if kinds.len() > 1 {
        let label = |k: &str| -> String {
            match k {
                "interviewee" => "interview with".to_string(),
                _ => k.chars().flat_map(|c| if c.is_ascii_uppercase() { vec![' ', c.to_ascii_lowercase()] } else { vec![c] }).collect(),
            }
        };
        if let Some(rest) = kinds.get_mut(1..) {
            rest.sort_by_cached_key(|k| label(k));
        }
    }
    kinds
}

struct Rdf<'g> {
    g: &'g Graph,
}

impl<'g> Rdf<'g> {
    /// `getFirstResults` without `onlyOneString`: the objects of the first property, of the
    /// first node, that has any.
    fn first(&self, nodes: &[Option<&Node>], props: &[P]) -> Option<Vec<&'g Object>> {
        for node in nodes.iter().flatten() {
            for (ns, local) in props {
                let v: Vec<&Object> = self.g.targets(node, ns, local).collect();
                if !v.is_empty() {
                    return Some(v);
                }
            }
        }
        None
    }

    /// `getFirstResults` with `onlyOneString`: the first of those, as text.
    fn first_str(&self, nodes: &[Option<&Node>], props: &[P]) -> Option<String> {
        self.first(nodes, props).and_then(|v| v.first().map(|o| self.g.text(o)))
    }

    fn str_of(&self, node: &Node, props: &[P]) -> Option<String> {
        self.first_str(&[Some(node)], props)
    }

    /// `getFirstResults` without `onlyOneString` assigned to a field: the array as JavaScript
    /// writes it, `,` between.
    fn joined(&self, node: &Node, props: &[P]) -> Option<String> {
        self.first(&[Some(node)], props).map(|v| v.iter().map(|o| self.g.text(o)).collect::<Vec<_>>().join(","))
    }

    fn type_is(&self, node: &Node, types: &[String]) -> bool {
        self.g.type_of(node).is_some_and(|t| types.contains(&t))
    }

    /// `getNodeByType`: the first node whose first `rdf:type` is one of `types`.
    fn node_by_type(&self, nodes: &[Node], types: &[(&str, &str)]) -> Option<Node> {
        let types: Vec<String> = types.iter().map(|(ns, l)| format!("{ns}{l}")).collect();
        nodes.iter().find(|n| self.type_is(n, &types)).cloned()
    }

    /// `isPart`: some property other than a relation or `dcterms:hasPart` points at it.
    fn is_part(&self, node: &Node) -> bool {
        self.g.incoming(node).any(|t| ![(DC, "relation"), (DC1_0, "relation"), (DCTERMS, "relation"), (DCTERMS, "hasPart")].iter().any(|(ns, l)| rdf_xml::is(&t.predicate, ns, l)))
    }

    /// `getNodes`: every resource that isn't part of another, a creator, a child attachment or
    /// a child note.
    fn nodes(&self) -> Vec<&'g Node> {
        let mut out = Vec::new();
        for node in self.g.subjects() {
            if self.g.has_source(node, DCTERMS, "isPartOf") || self.g.has_source(node, BIB, "presentedAt") || self.g.has_source(node, LINK, "link") || self.g.has_source(node, DCTERMS, "creator") {
                continue;
            }
            let t = self.g.type_of(node);
            if matches!(t.as_deref(), Some(t) if t == format!("{Z}Attachment") || t == format!("{BIB}Memo")) && self.is_part(node) {
                continue;
            }
            out.push(node);
        }
        out
    }

    /// `detectType`.
    fn detect_type(&self, item: &mut Item, node: &Node, found: &mut Found) -> Option<String> {
        // Parts of parts: sections of wholes. Each node once, so a cycle ends.
        let mut parts: Vec<Node> = self.first(&[Some(node)], &[(DCTERMS, "isPartOf"), (SO, "isPartOf")]).map_or_default(|v| v.into_iter().filter_map(|o| if let Object::Node(n) = o { Some(n.clone()) } else { None }).collect());
        let mut i = 0;
        while let Some(p) = parts.get(i).cloned() {
            if let Some(sub) = self.first(&[Some(&p)], &[(DCTERMS, "isPartOf"), (SO, "isPartOf")]) {
                for o in sub {
                    if let Object::Node(n) = o
                        && !parts.contains(n)
                    {
                        parts.push(n.clone());
                    }
                }
            }
            i += 1;
        }
        let me = self.g.uri(node);
        parts.retain(|p| self.g.uri(p) != me);

        let mut container = None;
        let (mut periodical, mut volume) = (None, None);
        let mut t = Types::default();
        if let Some(full) = self.str_of(node, &[(RDF, "type")]) {
            let (pref, rest) = if let Some(r) = full.strip_prefix(BIB) {
                (BIB, r)
            } else if let Some(r) = full.strip_prefix(BIBO) {
                (BIBO, r)
            } else if let Some(r) = full.strip_prefix(SO) {
                (SO, r)
            } else if full == format!("{Z}Attachment") {
                (Z, "Attachment")
            } else {
                ("", full.as_str())
            };
            let ty = rest.to_lowercase();
            let bib = pref == BIB || pref == BIBO;
            let so = pref == SO;
            let set = |slot: &mut Option<String>, v: &str| *slot = Some(v.to_string());
            match ty.as_str() {
                "book" | "thesis" | "letter" | "manuscript" | "interview" | "report" | "patent" | "map" => {
                    if bib {
                        set(&mut t.bib, &ty);
                    }
                    if so {
                        set(&mut t.so, &ty);
                    }
                }
                "booksection" => {
                    set(&mut t.bib, "bookSection");
                    container = self.node_by_type(&parts, &[(BIB, "Book")]);
                }
                "motionpicture" => set(&mut t.bib, "film"),
                "image" | "illustration" => set(&mut t.bib, "artwork"),
                "legislation" => set(&mut t.bib, "statute"),
                "recording" => set(&mut t.bib, "audioRecording"),
                "memo" => set(&mut t.bib, "note"),
                "document" => {
                    container = self.node_by_type(&parts, &[(BIB, "CourtReporter"), (BIBO, "CourtReporter")]);
                    if container.is_some() {
                        set(&mut t.bib, "case");
                    } else if self.str_of(node, &[(BIBO, "isbn10"), (BIBO, "isbn13")]).is_some() {
                        set(&mut t.bib, "book");
                    } else {
                        set(&mut t.bib, "webpage");
                    }
                }
                // schema.org (`opinionNewsarticle` never matches a lowercased type: kept so).
                "newsarticle" | "analysisnewsarticle" | "backgroundnewsarticle" | "reportagenewsarticle" | "reviewnewsarticle" => set(&mut t.so, "newspaperArticle"),
                "scholarlyarticle" | "medicalscholarlyarticle" => {
                    set(&mut t.so, "journalArticle");
                    volume = self.node_by_type(&parts, &[(SO, "PublicationVolume")]);
                    periodical = self.node_by_type(&parts, &[(SO, "Periodical")]);
                    container = self.node_by_type(&parts, &[(SO, "PublicationIssue"), (SO, "PublicationVolume"), (SO, "Periodical")]);
                }
                "chapter" => {
                    set(&mut t.so, "bookSection");
                    container = self.node_by_type(&parts, &[(SO, "Book")]);
                }
                "socialmediaposting" | "blogposting" | "liveblogposting" => set(&mut t.so, "blogPost"),
                "discussionforumposting" => set(&mut t.so, "forumPost"),
                "techarticle" | "apireference" => set(&mut t.so_guess, "report"),
                "clip" | "movieclip" | "videogameclip" => set(&mut t.so_guess, "videoRecording"),
                "tvclip" | "tvepisode" => set(&mut t.so, "tvBroadcast"),
                "tvseries" | "episode" => set(&mut t.so_guess, "tvBroadcast"),
                "radioclip" | "radioepisode" => set(&mut t.so, "radioBroadcast"),
                "radioseries" => set(&mut t.so_guess, "radioBroadcast"),
                "presentationdigitaldocument" => set(&mut t.so_guess, "presentation"),
                "message" | "emailmessage" => set(&mut t.so, "email"),
                "movie" => set(&mut t.so, "film"),
                "musicrecording" | "musicalbum" | "audiobook" | "audioobject" => set(&mut t.so, "audioRecording"),
                "softwareapplication" | "mobileapplication" | "videogame" | "webapplication" | "softwaresourcecode" => set(&mut t.so, "computerProgram"),
                "painting" | "photograph" | "visualartwork" | "sculpture" => set(&mut t.so, "artwork"),
                "datacatalog" | "dataset" => set(&mut t.so, "dataset"),
                "article" => {
                    // A journal, magazine or newspaper article, by what it is part of.
                    if let Some(c) = self.node_by_type(&parts, &[(BIB, "Journal"), (BIBO, "Journal")]) {
                        container = Some(c);
                        set(&mut t.bib, "journalArticle");
                    } else if let Some(c) = self.node_by_type(&parts, &[(BIB, "Periodical"), (BIBO, "Periodical")]) {
                        container = Some(c);
                        set(&mut t.bib, "magazineArticle");
                    } else if let Some(c) = self.node_by_type(&parts, &[(BIB, "Newspaper"), (BIBO, "Newspaper")]) {
                        container = Some(c);
                        set(&mut t.bib, "newspaperArticle");
                    } else if so {
                        container = self.node_by_type(&parts, &[(SO, "PublicationIssue"), (SO, "PublicationVolume")]);
                        if container.is_some() {
                            set(&mut t.so, "journalArticle");
                        } else {
                            set(&mut t.so_guess, "magazineArticle");
                        }
                    }
                }
                "attachment" => {
                    set(&mut t.zotero, "attachment");
                    if let Some(p) = self.first(&[Some(node)], &[(Z, "path"), (RDF, "resource")]).and_then(|v| v.first().map(|o| self.g.text(o))) {
                        item.attachments.push(Attachment { title: String::new(), path: p, mime_type: self.str_of(node, &[(LINK, "type")]) });
                    }
                }
                _ => {}
            }
        }

        // z:itemType, z:type
        if let Some(ty) = self.str_of(node, &[(Z, "itemType"), (Z, "type")])
            && not_a_number(&ty)
            && type_exists(&ty)
        {
            if ty == "encyclopediaArticle" || ty == "dictionaryEntry" {
                container = self.node_by_type(&parts, &[(BIB, "Book")]);
            } else if ty == "conferencePaper" {
                container = self.node_by_type(&parts, &[(BIB, "Journal")]);
            }
            t.zotero = Some(ty);
        }

        // dc:type, dcterms:type
        if let Some(ty) = self.str_of(node, &[(DC, "type"), (DC1_0, "type"), (DCTERMS, "type")]) {
            if not_a_number(&ty) && type_exists(&ty) {
                t.dc = Some(ty);
            } else {
                let ty: String = ty.to_lowercase().chars().filter(|c| !c.is_whitespace()).collect();
                let (dc, guess) = match ty.as_str() {
                    "book" | "patent" | "report" | "thesis" => (Some(ty.as_str()), None),
                    "bookitem" | "bookchapter" => (Some("bookSection"), None),
                    "conferenceitem" | "conferencepaper" | "conferenceposter" => (Some("conferencePaper"), None),
                    "dataset" => (Some("dataset"), None),
                    "article" | "journalitem" | "journalarticle" | "submittedjournalarticle" | "text.serial.journal" | "scholarlytext" => (Some("journalArticle"), None),
                    "newsitem" => (Some("newspaperArticle"), None),
                    "workingpaper" => (Some("report"), None),
                    "musicitem" => (None, Some("audioRecording")),
                    // The translator writes "artwork`", a type that doesn't exist.
                    "artdesignitem" => (None, Some("artwork")),
                    "authoredbook" | "electronicbook" => (Some("book"), None),
                    "bachelorthesis" | "masterthesis" | "doctoralthesis" => (Some("thesis"), None),
                    "homepage" | "webpage" => (Some("webpage"), None),
                    "illustration" => (Some("artwork"), None),
                    "map" => (Some("map"), None),
                    "event" => (None, Some("presentation")),
                    "image" | "stillimage" => (None, Some("artwork")),
                    "movingimage" => (None, Some("videoRecording")),
                    "software" => (None, Some("computerProgram")),
                    "sound" => (None, Some("audioRecording")),
                    "text" => (None, Some("journalArticle")),
                    _ => (None, None),
                };
                if let Some(d) = dc {
                    t.dc = Some(d.to_string());
                }
                if let Some(g) = guess {
                    t.dc_guess = Some(g.to_string());
                }
            }
        }

        if let Some(ty) = self.str_of(node, &[(EPRINTS, "type")]) {
            let e = match ty.as_str() {
                "book" | "patent" | "report" | "thesis" => Some(ty.as_str()),
                "bookitem" | "book_section" => Some("bookSection"),
                "conferenceitem" | "conferencepaper" | "conferenceposter" => Some("conferencePaper"),
                "dataset" => Some("dataset"),
                "journalitem" | "journalarticle" | "submittedjournalarticle" | "article" | "scholarlytext" => Some("journalArticle"),
                "newsitem" => Some("newspaperArticle"),
                "workingpaper" | "techreport" => Some("report"),
                "bookedit" | "proceedings" => Some("book"),
                "ad_item" => Some("artwork"),
                "mu_item" => Some("audioRecording"),
                "confpaper" | "conference_item" => Some(if self.str_of(node, &[(EPRINTS, "ispublished")]).as_deref() == Some("unpub") { "presentation" } else { "conferencePaper" }),
                _ => None,
            };
            if let Some(e) = e {
                t.eprints = Some(e.to_string());
            }
        }

        match self.str_of(node, &[(OG, "type")]).as_deref() {
            Some("video.movie" | "video.episode" | "video.tv_show" | "video.other") => t.og = Some("videoRecording".into()),
            Some("article") => t.og_guess = Some("journalArticle".into()),
            Some("book") => t.og = Some("book".into()),
            Some("music.song" | "music.album") => t.og = Some("audioRecording".into()),
            Some("website") => t.og = Some("webpage".into()),
            _ => {}
        }
        // PRISM's aggregationType, genre and platform: the translator compares the list of
        // values to strings, which never matches, so they set nothing.

        let item_type = t.zotero.or(t.bib).or(t.eprints).or(t.og).or(t.dc).or(t.so).or(t.og_guess).or(t.dc_guess).or(t.so_guess);

        if container.is_none() {
            container = match item_type.as_deref() {
                Some("blogPost") => self.node_by_type(&parts, &[(Z, "Blog")]),
                Some("forumPost") => self.node_by_type(&parts, &[(Z, "Forum")]),
                Some("webpage") => self.node_by_type(&parts, &[(Z, "Website")]),
                Some("bookSection") => self.node_by_type(&parts, &[(BIB, "Book")]),
                Some("case") => self.node_by_type(&parts, &[(BIB, "CourtReporter"), (BIBO, "CourtReporter")]),
                Some("journalArticle") => self.node_by_type(&parts, &[(BIB, "Journal"), (BIBO, "Journal")]),
                Some("magazineArticle") => self.node_by_type(&parts, &[(BIB, "Periodical"), (BIBO, "Periodical"), (SO, "Periodical")]),
                Some("newspaperArticle") => self.node_by_type(&parts, &[(BIB, "Newspaper"), (BIBO, "Newspaper")]),
                _ => None,
            };
        }
        *found = Found { container, periodical, volume, is_part_of: parts };
        item_type
    }

    /// `handleCreators`: names as text, or people and organisations (FOAF, schema.org), in an
    /// `rdf:Seq` or not.
    fn add_creators(&self, item: &mut Item, creators: Vec<&'g Object>, kind: &str) {
        let creators = match creators.first() {
            Some(Object::Node(n)) => {
                let members = self.g.members(n);
                if members.is_empty() { creators } else { members }
            }
            _ => creators,
        };
        for c in creators {
            match c {
                Object::Literal(s) => item.creators.push(clean_author(s, kind, s.contains(','))),
                Object::Node(n) => {
                    let last = self.str_of(n, &[(FOAF, "familyName"), (FOAF, "lastName"), (FOAF, "surname"), (FOAF, "family_name"), (SO, "familyName")]);
                    let first = self.str_of(n, &[(FOAF, "givenName"), (FOAF, "firstName"), (FOAF, "givenname"), (SO, "givenName")]).filter(|s| !s.is_empty());
                    if first.is_some() || last.as_deref().is_some_and(|s| !s.is_empty()) {
                        item.creators.push(match first {
                            Some(f) => Creator::person(Some(f), last, kind),
                            None => Creator::institution(last, kind),
                        });
                    } else if let Some(name) = self.str_of(n, &[(SO, "name")]).filter(|s| !s.is_empty()) {
                        item.creators.push(clean_author(&name, kind, name.contains(',')));
                    }
                }
            }
        }
    }

    /// `importItem`: the item at `node`; `false` when it isn't one (no type and no title).
    fn import_item(&self, item: &mut Item, node: &Node) -> bool {
        let n = Some(node);
        let mut found = Found::default();
        let detected = self.detect_type(item, node, &mut found);
        let zotero_type = self.str_of(node, &[(Z, "itemType"), (Z, "type")]).filter(|s| !s.is_empty());
        let is_zotero_rdf = zotero_type.is_some();
        // A type this version doesn't have (Juris-M's legal types): a document, its type kept
        // in Extra.
        let unknown_type = zotero_type.filter(|t| not_a_number(t) && !type_exists(t));
        let (container, periodical, volume, parts) = (found.container.as_ref(), found.periodical.as_ref(), found.volume.as_ref(), &found.is_part_of);

        let mut title = self.str_of(node, &[(DC, "title"), (DC1_0, "title"), (DCTERMS, "title"), (EPRINTS, "title"), (VCARD2, "fn"), (OG, "title"), (SO, "headline")]).filter(|s| !s.is_empty());
        item.item_type = match detected {
            Some(t) => {
                if title.is_none() {
                    title = self.str_of(node, &[(SO, "name")]);
                }
                t
            }
            None if unknown_type.is_some() => "document".into(),
            None if title.is_none() => return false,
            None => "journalArticle".into(),
        };
        let ty = item.item_type.clone();
        item.set("title", title);

        for kind in creators_for_type(&ty) {
            let editor_like = format!("{kind}s");
            let props: Vec<P> = match kind {
                "author" => vec![(BIB, "authors"), (SO, "author"), (SO, "creator"), (DC, "creator"), (DC, "creator.PersonalName"), (DC1_0, "creator"), (DCTERMS, "creator"), (EPRINTS, "creators_name"), (DC, "contributor"), (DC1_0, "contributor"), (DCTERMS, "contributor")],
                "editor" => vec![(BIB, "editors"), (EPRINTS, "editors_name"), (SO, "editor")],
                "contributor" => vec![(BIB, "contributors"), (EPRINTS, "contributors_name"), (SO, "contributor")],
                "presenter" => vec![(Z, "presenters"), (EPRINTS, "creators_name")],
                "castMember" => vec![(VIDEO, "actor")],
                "scriptwriter" => vec![(VIDEO, "writer")],
                "producer" => vec![(SO, "producer")],
                "programmer" => vec![(Z, "programmers"), (SO, "author"), (CODEMETA, "maintainer")],
                _ => Vec::new(),
            };
            let found = if props.is_empty() {
                // `z:` + the creator type + `s` (`z:translators`, `z:seriesEditors`).
                let v: Vec<&Object> = self.g.targets(node, Z, &editor_like).collect();
                (!v.is_empty()).then_some(v)
            } else {
                self.first(&[n], &props)
            };
            if let Some(c) = found {
                self.add_creators(item, c, kind);
            }
        }

        item.set("publicationTitle", self.str_of(node, &[(PRISM, "publicationName"), (PRISM2_0, "publicationName"), (PRISM2_1, "publicationName"), (EPRINTS, "publication"), (EPRINTS, "book_title"), (DC, "source"), (DC1_0, "source"), (DCTERMS, "source")]));
        if let Some(c) = container {
            item.set("publicationTitle", self.str_of(c, &[(DC, "title"), (DC1_0, "title"), (DCTERMS, "title"), (SO, "name")]));
            item.set("reporter", item.get("publicationTitle").map(str::to_string));
        }
        if periodical.is_some() {
            item.set("publicationTitle", self.first_str(&[periodical, volume], &[(SO, "name")]));
        }
        if let Some(site) = self.str_of(node, &[(OG, "site_name")])
            && !site.is_empty()
            && !item.has("publicationTitle")
            && matches!(ty.as_str(), "blogPost" | "webpage" | "newspaperArticle")
        {
            item.set("publicationTitle", Some(site));
        }
        item.set("rights", self.str_of(node, &[(PRISM, "copyright"), (PRISM2_0, "copyright"), (PRISM2_1, "copyright"), (DC, "rights"), (DC1_0, "rights"), (DCTERMS, "rights"), (SO, "license")]));

        let title_props: &[P] = &[(DC, "title"), (DC1_0, "title"), (DCTERMS, "title")];
        match self.node_by_type(parts, &[(BIB, "Part")]) {
            Some(section) => item.set("section", self.str_of(&section, title_props)),
            None => item.set("section", self.str_of(node, &[(ARTICLE, "section"), (SO, "genre")])),
        }
        if let Some(series) = self.node_by_type(parts, &[(BIB, "Series")]) {
            item.set("series", self.str_of(&series, title_props));
            item.set("seriesTitle", self.str_of(&series, &[(DCTERMS, "alternative")]));
            item.set("seriesText", self.str_of(&series, &[(DC, "description"), (DC1_0, "description"), (DCTERMS, "description")]));
            item.set("seriesNumber", self.str_of(&series, &[(DC, "identifier"), (DC1_0, "identifier"), (DCTERMS, "description")]));
        }

        item.set("volume", self.first_str(&[container, n, volume, periodical], &[(PRISM, "volume"), (PRISM2_0, "volume"), (PRISM2_1, "volume"), (EPRINTS, "volume"), (BIBO, "volume"), (DC, "source.Volume"), (DCTERMS, "citation.volume"), (SO, "volumeNumber")]));
        let issue = self.first_str(&[container, n], &[(PRISM, "number"), (PRISM2_0, "number"), (PRISM2_1, "number"), (EPRINTS, "number"), (BIBO, "issue"), (DC, "source.Issue"), (DCTERMS, "citation.issue"), (SO, "issueNumber")]);
        // Not a field of the type: the number (which stands for a patent's or report's own).
        if crate::item::field_valid("issue", &ty) {
            item.set("issue", issue);
        } else {
            item.set("number", issue);
        }

        let edition = self.str_of(node, &[(PRISM, "edition"), (PRISM2_0, "edition"), (PRISM2_1, "edition"), (BIBO, "edition"), (SO, "bookEdition"), (SO, "version")]);
        item.set("edition", edition.clone());
        item.set("versionNumber", edition);

        let pages = self.str_of(node, &[(BIB, "pages"), (EPRINTS, "pagerange"), (PRISM2_0, "pageRange"), (PRISM2_1, "pageRange"), (BIBO, "pages"), (DC, "identifier.pageNumber"), (SO, "pagination")]).filter(|s| !s.is_empty());
        item.set("pages", pages.clone());
        if pages.is_none() {
            let start = self.str_of(node, &[(PRISM, "startingPage"), (PRISM2_0, "startingPage"), (PRISM2_1, "startingPage"), (BIBO, "pageStart"), (DCTERMS, "relation.spage"), (SO, "pageStart")]).filter(|s| !s.is_empty());
            let end = self.str_of(node, &[(PRISM, "endingPage"), (PRISM2_0, "endingPage"), (PRISM2_1, "endingPage"), (BIBO, "pageEnd"), (DCTERMS, "relation.epage"), (SO, "pageEnd")]).filter(|s| !s.is_empty());
            let p: Vec<String> = start.into_iter().chain(end).collect();
            if !p.is_empty() {
                item.set("pages", Some(p.join("-")));
            }
        }
        item.set("numPages", self.str_of(node, &[(BIBO, "numPages"), (EPRINTS, "pages"), (SO, "numberOfPages")]));
        item.set("numberOfVolumes", self.str_of(node, &[(BIBO, "numVolumes")]));
        item.set("shortTitle", self.str_of(node, &[(BIBO, "shortTitle")]));
        let medium = self.str_of(node, &[(DCTERMS, "medium")]);
        item.set("interviewMedium", medium.clone());
        item.set("artworkMedium", medium);
        item.set("programmingLanguage", self.str_of(node, &[(SO, "programmingLanguage")]));
        item.set("system", self.str_of(node, &[(SO, "operatingSystem")]));

        if let Some(publisher) = self.first(&[n, periodical, volume], &[(DC, "publisher"), (DC1_0, "publisher"), (DCTERMS, "publisher"), (VCARD2, "org"), (EPRINTS, "institution"), (SO, "publisher"), (SO, "publishedBy")]) {
            match publisher.first() {
                Some(Object::Literal(s)) => item.set("publisher", Some(s.clone())),
                Some(Object::Node(p)) => {
                    if let Some(t) = self.g.type_of(p) {
                        if t == format!("{FOAF}Organization") || t == format!("{FOAF}Agent") {
                            item.set("publisher", self.str_of(p, &[(FOAF, "name")]));
                            if let Some(Object::Node(adr)) = self.first(&[Some(p)], &[(VCARD, "adr")]).and_then(|v| v.first().copied()) {
                                item.set("place", self.joined(adr, &[(VCARD, "locality")]));
                            }
                        } else if t == format!("{VCARD2}Organization") {
                            item.set("publisher", self.str_of(p, &[(VCARD2, "organization-name")]));
                        } else {
                            item.set("publisher", self.str_of(p, &[(SO, "name")]));
                            item.set("place", self.str_of(p, &[(SO, "location")]));
                        }
                    }
                }
                None => {}
            }
        }
        if !item.has("place") {
            item.set("place", self.str_of(node, &[(EPRINTS, "place_of_pub"), (EPRINTS, "event_location")]));
        }
        let publisher = item.get("publisher").map(str::to_string);
        for f in ["institution", "company", "label", "distributor"] {
            item.set(f, publisher.clone());
        }

        item.set("date", self.str_of(node, &[(EPRINTS, "date"), (PRISM, "publicationDate"), (PRISM2_0, "publicationDate"), (PRISM2_1, "publicationDate"), (OG, "published_time"), (ARTICLE, "published_time"), (BOOK, "release_date"), (MUSIC, "release_date"), (VIDEO, "release_date"), (DC, "date.issued"), (DCTERMS, "date.issued"), (DCTERMS, "issued"), (DC, "date"), (DC1_0, "date"), (DCTERMS, "date"), (DCTERMS, "dateSubmitted"), (EPRINTS, "datestamp"), (SO, "datePublished")]));
        item.set("accessDate", self.str_of(node, &[(DCTERMS, "dateSubmitted")]));
        item.set("lastModified", self.str_of(node, &[(DCTERMS, "modified"), (SO, "dateModified")]));

        let id_props: &[P] = &[(DC, "identifier"), (DC1_0, "identifier"), (DCTERMS, "identifier")];
        let mut ids = self.first(&[n], id_props).unwrap_or_default();
        if let Some(c) = container {
            ids.extend(self.first(&[Some(c)], id_props).unwrap_or_default());
        }
        for id in ids {
            match id {
                Object::Literal(s) => {
                    let before_space = s.split_once(' ').map_or("", |(b, _)| b).to_uppercase();
                    let after = |n: usize| s.chars().skip(n).collect::<String>();
                    if before_space == "ISBN" {
                        item.set("ISBN", Some(after(5).to_uppercase()));
                    } else if before_space == "ISSN" {
                        item.set("ISSN", Some(after(5).to_uppercase()));
                    } else if before_space == "DOI" {
                        item.set("DOI", Some(after(4)));
                    } else if let Some(isbn) = clean_isbn(s, false) {
                        item.set("ISBN", Some(isbn));
                    } else if let Some(issn) = clean_issn(s) {
                        item.set("ISSN", Some(issn));
                    } else if let Some(doi) = clean_doi(s) {
                        item.set("DOI", Some(doi));
                    }
                }
                Object::Node(id) => {
                    if self.g.type_of(id).is_some_and(|t| t == format!("{DCTERMS}URI")) {
                        item.set("url", self.str_of(id, &[(RDF, "value")]));
                    }
                }
            }
        }

        let issn = self.first_str(&[container, n, periodical, volume], &[(PRISM, "issn"), (PRISM2_0, "issn"), (PRISM2_1, "issn"), (EPRINTS, "issn"), (BIBO, "issn"), (DC, "source.ISSN"), (PRISM, "eIssn"), (PRISM2_0, "eIssn"), (PRISM2_1, "eIssn"), (BIBO, "eissn"), (SO, "issn")]).filter(|s| !s.is_empty());
        let issn = issn.or_else(|| item.get("ISSN").map(str::to_string));
        item.set("ISSN", issn);
        let isbn = self.first_str(&[Some(container.unwrap_or(node))], &[(PRISM2_1, "isbn"), (BIBO, "isbn"), (BIBO, "isbn13"), (BIBO, "isbn10"), (BOOK, "isbn"), (SO, "isbn")]).filter(|s| !s.is_empty());
        let isbn = self.str_of(node, &[(EPRINTS, "isbn")]).filter(|s| !s.is_empty()).or(isbn).or_else(|| item.get("ISBN").map(str::to_string));
        item.set("ISBN", isbn);
        let doi = self.str_of(node, &[(DC, "identifier.DOI"), (PRISM2_0, "doi"), (PRISM2_1, "doi"), (BIBO, "doi")]).filter(|s| !s.is_empty()).or_else(|| item.get("DOI").map(str::to_string));
        item.set("DOI", doi);

        if !item.has("url")
            && let Some(u) = self.first(&[n], &[(EPRINTS, "official_url"), (VCARD2, "url"), (OG, "url"), (PRISM2_0, "url"), (PRISM2_1, "url"), (BIBO, "uri"), (SO, "url"), (SO, "sameAs")])
        {
            item.set("url", u.first().map(|o| self.g.text(o)));
        }
        item.set("archiveLocation", self.str_of(node, &[(DC, "coverage"), (DC1_0, "coverage"), (DCTERMS, "coverage")]));
        item.set("abstractNote", self.str_of(node, &[(EPRINTS, "abstract"), (PRISM, "teaser"), (PRISM2_0, "teaser"), (PRISM2_1, "teaser"), (OG, "description"), (BIBO, "abstract"), (DCTERMS, "abstract"), (DC, "description.abstract"), (DCTERMS, "description.abstract"), (DC1_0, "description"), (SO, "description")]));

        // dc:type stands for every type-specific "type" field.
        let kind = self.str_of(node, &[(DC, "type"), (DC1_0, "type"), (DCTERMS, "type")]);
        for f in ["reportType", "letterType", "manuscriptType", "mapType", "thesisType", "websiteType", "presentationType", "postType", "audioFileType"] {
            item.set(f, kind.clone());
        }
        if ty == "thesis"
            && let Some(t) = self.str_of(node, &[(EPRINTS, "thesis_type")]).filter(|s| !s.is_empty())
        {
            item.set("thesisType", Some(t));
        }
        if ty == "presentation"
            && let Some(t) = self.str_of(node, &[(EPRINTS, "event_type")]).filter(|s| !s.is_empty())
        {
            item.set("presentationType", Some(t));
        }

        if let Some(conference) = self.first(&[n], &[(BIB, "presentedAt")]).and_then(|v| v.first().copied()) {
            match conference {
                Object::Literal(s) => item.set("conferenceName", Some(s.clone())),
                Object::Node(c) => item.set("conferenceName", self.str_of(c, title_props)),
            }
        }
        if !item.has("conferenceName") {
            item.set("conferenceName", self.joined(node, &[(EPRINTS, "event_title")]));
        }
        item.set("meetingName", item.get("conferenceName").map(str::to_string));
        item.set("journalAbbreviation", self.str_of(container.unwrap_or(node), &[(DCTERMS, "alternative")]));
        item.set("runningTime", self.str_of(node, &[(VIDEO, "duration"), (SO, "duration")]));
        if let Some(Object::Node(adr)) = self.first(&[n], &[(VCARD2, "adr")]).and_then(|v| v.first().copied()) {
            item.set("address", self.str_of(adr, &[(VCARD2, "label")]));
        }
        item.set("telephone", self.str_of(node, &[(VCARD2, "tel")]));
        item.set("email", self.str_of(node, &[(VCARD2, "email")]));
        item.set("accepted", self.str_of(node, &[(DCTERMS, "dateAccepted")]));
        item.set("language", self.str_of(node, &[(DC, "language"), (DC1_0, "language"), (DCTERMS, "language"), (SO, "inLanguage")]));

        // A child attachment's description would be its note; ours keeps only the link.
        if ty != "attachment" {
            if is_zotero_rdf {
                let mut extra = self.str_of(node, &[(DC, "description")]).filter(|s| !s.is_empty());
                if let Some(u) = &unknown_type {
                    extra = Some(match extra {
                        Some(e) => format!("{e}\nType: {u}"),
                        None => format!("Type: {u}"),
                    });
                }
                item.set("extra", extra);
            } else if !item.has("abstractNote") {
                item.set("abstractNote", self.str_of(node, &[(DC, "description"), (DCTERMS, "description")]));
            }
        }

        // Child notes.
        let memo = format!("{BIB}Memo");
        for o in self.g.targets(node, DCTERMS, "isReferencedBy") {
            if let Object::Node(r) = o
                && self.g.type_of(r).as_deref() == Some(memo.as_str())
                && let Some(note) = self.str_of(r, &[(RDF, "value"), (DC, "description"), (DC1_0, "description"), (DCTERMS, "description")])
            {
                item.notes.push(note);
            }
        }
        if ty == "note" {
            // A standalone note: left out by the caller.
            return true;
        }

        // Tags, and a call number given as a subject of an LCC, DDC or UDC type.
        let subjects = self.first(&[n], &[(DC, "subject"), (DC1_0, "subject"), (DCTERMS, "subject"), (ARTICLE, "tag"), (PRISM2_0, "keyword"), (PRISM2_1, "keyword"), (PRISM2_0, "object"), (PRISM2_1, "object"), (PRISM2_0, "organization"), (PRISM2_1, "organization"), (PRISM2_0, "person"), (PRISM2_1, "person"), (SO, "keywords"), (SO, "about")]);
        for s in subjects.unwrap_or_default() {
            match s {
                Object::Literal(t) => item.tags.push(t.clone()),
                Object::Node(sn) => {
                    let Some(t) = self.g.type_of(sn) else { continue };
                    if [format!("{DCTERMS}LCC"), format!("{DCTERMS}DDC"), format!("{DCTERMS}UDC")].contains(&t) {
                        item.set("callNumber", self.str_of(sn, &[(RDF, "value")]));
                    } else if t == format!("{Z}AutomaticTag")
                        && let Some(tag) = self.str_of(sn, &[(RDF, "value")])
                    {
                        item.tags.push(tag);
                    }
                }
            }
        }

        // Child attachments: links only.
        let attachment = format!("{Z}Attachment");
        for o in self.g.targets(node, LINK, "link") {
            if let Object::Node(a) = o
                && self.g.type_of(a).as_deref() == Some(attachment.as_str())
            {
                let mut child = Item::default();
                self.import_item(&mut child, a);
                let title = child.get("title").unwrap_or_default().to_string();
                for mut at in child.attachments {
                    at.title.clone_from(&title);
                    item.attachments.push(at);
                }
            }
        }
        if let Some(pdf) = self.first(&[n], &[(EPRINTS, "document_url")]).and_then(|v| v.first().map(|o| self.g.text(o))) {
            item.attachments.push(Attachment { title: "Full Text PDF".into(), path: pdf, mime_type: Some("application/pdf".into()) });
        }

        // Every other `z:` property is the field of its name (Zotero RDF's own fields).
        for t in self.g.out(node) {
            if let Some(prop) = t.predicate.strip_prefix(Z)
                && !matches!(prop, "path" | "itemType" | "creators")
                && let Some(Object::Literal(v)) = self.g.target(node, Z, prop)
            {
                item.set(prop, Some(v.clone()));
            }
        }
        true
    }
}
