//! Bibliontology RDF: RDF/XML in the Bibliographic Ontology (BIBO, `http://purl.org/ontology/bibo/`),
//! as Zotero's "Bibliontology RDF" export writes it and as some catalogues and linked-data
//! services publish.
//!
//! A port of the import half of Zotero's "Bibliontology RDF" translator (`Bibliontology RDF.js`)
//! by Simon Kornblith, part of Zotero, licensed under the GNU Affero General Public License,
//! version 3 or later. The triples come from [`crate::rdf_xml`].
//!
//! Each resource with a BIBO type is scored against every Zotero type's pattern (its own types,
//! the issue and journal it is part of), and the best match above zero becomes an item; its
//! fields and creators are read from the item, its issue, its container and their series as the
//! pattern places them. The translator's map of BIBO-only types (`bibo:Chapter`, `bibo:Manual`…)
//! is never consulted, because it builds their URIs with the namespace twice; ours leaves it out
//! to read the same. Left out besides: a creator's birthday and nickname (no Zotero field), notes
//! (the translator reads none).

use crate::item::{Creator, Item};
use crate::rdf::creators_for_type;
use crate::rdf_xml::{self, Graph, Node, Object, RDF};
use crate::{Format, Reader, Source};

const BIBO: &str = "http://purl.org/ontology/bibo/";
const CTAG: &str = "http://commontag.org/ns#";
const DCTERMS: &str = "http://purl.org/dc/terms/";
const DOAP: &str = "http://usefulinc.com/ns/doap#";
const FOAF: &str = "http://xmlns.com/foaf/0.1/";
const PO: &str = "http://purl.org/ontology/po/";
const REL: &str = "http://www.loc.gov/loc.terms/relators/";
const RES: &str = "http://purl.org/vocab/resourcelist/schema#";
const SC: &str = "http://umbel.org/umbel/sc/";
const SIOCT: &str = "http://rdfs.org/sioc/types#";
const Z: &str = "http://www.zotero.org/namespaces/export#";
const ADDRESS: &str = "http://schemas.talis.com/2005/address/schema#";

type P = (&'static str, &'static str);

pub const FORMAT: Format = Format { id: "bibliontology-rdf", name: "Bibliontology RDF", extensions: &["rdf", "xml"], detect, reader: Reader::Text(read) };

/// `detectImport`: some resource has a BIBO type. Ours claims, above [`crate::rdf`] (the
/// translator's priority is above the RDF translator's), only when such a resource makes an item
/// with a title: RDF that types its resources with BIBO but describes them in Dublin Core 1.1
/// (the German National Library's records) gets no title from this translator, and the RDF
/// translator reads it whole. Only RDF/XML that names BIBO's namespace is parsed to look.
fn detect(src: &Source) -> u8 {
    let Some(text) = src.text else { return 0 };
    if rdf_xml::root_namespace(text) != Some(RDF) || !text.contains(BIBO) {
        return 0;
    }
    if read(text).iter().any(|r| r.as_ref().is_ok_and(|i| i.has("title"))) { 92 } else { 0 }
}

// The nodes of an item, as the translator numbers them.
const USERITEM: usize = 1;
const ITEM: usize = 2;
const SUBCONTAINER: usize = 3;
const CONTAINER: usize = 4;
const ITEM_SERIES: usize = 5;
const CONTAINER_SERIES: usize = 7;

/// A relation to a container: always expected, its predicate, the container's own triples.
struct Rel {
    always: bool,
    predicate: P,
    pairs: &'static [(P, P)],
}

/// A Zotero type's pattern: the item's triples, its subcontainer (issue), its container.
struct Type {
    zotero: &'static str,
    item: &'static [(P, P)],
    sub: Option<Rel>,
    container: Option<Rel>,
}

const TYPE: P = (RDF, "type");
const PART: P = (DCTERMS, "isPartOf");

const fn t(zotero: &'static str, item: &'static [(P, P)], sub: Option<Rel>, container: Option<Rel>) -> Type {
    Type { zotero, item, sub, container }
}
const fn part(always: bool, pairs: &'static [(P, P)]) -> Option<Rel> {
    Some(Rel { always, predicate: PART, pairs })
}

const TYPES: &[Type] = &[
    t("artwork", &[(TYPE, (BIBO, "Image"))], None, None),
    t("attachment", &[(TYPE, (Z, "Attachment"))], None, None),
    t("audioRecording", &[(TYPE, (BIBO, "AudioDocument"))], None, None),
    t("bill", &[(TYPE, (BIBO, "Bill"))], None, part(false, &[(TYPE, (BIBO, "Code"))])),
    t("blogPost", &[(TYPE, (SIOCT, "BlogPost")), (TYPE, (BIBO, "Article"))], None, part(false, &[(TYPE, (SIOCT, "Weblog")), (TYPE, (BIBO, "Website"))])),
    t("book", &[(TYPE, (BIBO, "Book"))], None, None),
    t("bookSection", &[(TYPE, (BIBO, "BookSection"))], None, part(false, &[(TYPE, (BIBO, "EditedBook"))])),
    t("case", &[(TYPE, (BIBO, "LegalCaseDocument"))], None, part(false, &[(TYPE, (BIBO, "CourtReporter"))])),
    t("computerProgram", &[(TYPE, (SC, "ComputerProgram_CW")), (TYPE, (BIBO, "Document"))], None, None),
    t("conferencePaper", &[(TYPE, (BIBO, "Article"))], None, part(true, &[(TYPE, (BIBO, "Proceedings"))])),
    t("dictionaryEntry", &[(TYPE, (BIBO, "Article"))], None, part(true, &[(TYPE, (SC, "Dictionary")), (TYPE, (BIBO, "ReferenceSource"))])),
    t("document", &[(TYPE, (BIBO, "Document"))], None, None),
    t("email", &[(TYPE, (BIBO, "Email"))], None, None),
    t("encyclopediaArticle", &[(TYPE, (BIBO, "Article"))], None, part(true, &[(TYPE, (SC, "Encyclopedia")), (TYPE, (BIBO, "ReferenceSource"))])),
    t("forumPost", &[(TYPE, (SIOCT, "BoardPost")), (TYPE, (BIBO, "Article"))], None, part(false, &[(TYPE, (SIOCT, "MessageBoard")), (TYPE, (BIBO, "Website"))])),
    t("film", &[(TYPE, (BIBO, "Film"))], None, None),
    t("hearing", &[(TYPE, (BIBO, "Hearing"))], None, None),
    t("instantMessage", &[(TYPE, (SIOCT, "InstantMessage")), (TYPE, (BIBO, "PersonalCommunication"))], None, None),
    t("interview", &[(TYPE, (BIBO, "Interview"))], None, None),
    t("journalArticle", &[(TYPE, (BIBO, "AcademicArticle"))], part(true, &[(TYPE, (BIBO, "Issue"))]), part(true, &[(TYPE, (BIBO, "Journal"))])),
    t("letter", &[(TYPE, (BIBO, "Letter"))], None, None),
    t("magazineArticle", &[(TYPE, (BIBO, "Article"))], part(true, &[(TYPE, (BIBO, "Issue"))]), part(true, &[(TYPE, (BIBO, "Magazine"))])),
    t("manuscript", &[(TYPE, (BIBO, "Manuscript"))], None, None),
    t("map", &[(TYPE, (BIBO, "Map"))], None, None),
    t("newspaperArticle", &[(TYPE, (BIBO, "Article"))], part(true, &[(TYPE, (BIBO, "Issue"))]), part(true, &[(TYPE, (BIBO, "Newspaper"))])),
    t("note", &[(TYPE, (BIBO, "Note"))], None, None),
    t("patent", &[(TYPE, (BIBO, "Patent"))], None, None),
    t("podcast", &[(TYPE, (Z, "Podcast")), (TYPE, (BIBO, "AudioDocument"))], None, None),
    t("presentation", &[(TYPE, (BIBO, "Slideshow"))], None, None),
    t("radioBroadcast", &[(TYPE, (PO, "AudioDocument")), (TYPE, (PO, "Episode")), ((PO, "broadcast_on"), (PO, "Radio"))], None, part(false, &[(TYPE, (PO, "Programme"))])),
    t("report", &[(TYPE, (BIBO, "Report"))], None, None),
    t("statute", &[(TYPE, (BIBO, "Statute"))], None, part(false, &[(TYPE, (BIBO, "Code"))])),
    t("thesis", &[(TYPE, (BIBO, "Thesis"))], None, None),
    t("tvBroadcast", &[(TYPE, (BIBO, "AudioVisualDocument")), (TYPE, (PO, "Episode")), ((PO, "broadcast_on"), (PO, "TV"))], None, part(false, &[(TYPE, (PO, "Programme"))])),
    t("videoRecording", &[(TYPE, (BIBO, "AudioVisualDocument"))], None, None),
    t("webpage", &[(TYPE, (BIBO, "Webpage"))], None, part(false, &[(TYPE, (BIBO, "Website"))])),
];

/// Where a value is: a property of the node, or a property of a blank node it points to that
/// has these triples (`dcterms:publisher` → a `foaf:Organization` → `foaf:name`).
#[derive(Clone, Copy)]
enum Def {
    Simple(P),
    Via(P, &'static [(P, P)], P),
}

impl Def {
    fn predicate(self) -> P {
        match self {
            Def::Simple(p) | Def::Via(p, _, _) => p,
        }
    }
}

const ORG: &[(P, P)] = &[(TYPE, (FOAF, "Organization"))];
const CONFERENCE: &[(P, P)] = &[(TYPE, (BIBO, "Conference"))];

/// `FIELDS`, the ones read from a node: field, the node it is on, where on it.
const FIELDS: &[(&str, usize, Def)] = &[
    ("url", ITEM, Def::Simple((BIBO, "uri"))),
    ("rights", USERITEM, Def::Simple((DCTERMS, "rights"))),
    ("series", CONTAINER_SERIES, Def::Simple((DCTERMS, "title"))),
    ("volume", SUBCONTAINER, Def::Simple((BIBO, "volume"))),
    ("issue", SUBCONTAINER, Def::Simple((BIBO, "issue"))),
    ("edition", SUBCONTAINER, Def::Simple((BIBO, "edition"))),
    ("place", CONTAINER, Def::Via((DCTERMS, "publisher"), ORG, (ADDRESS, "localityName"))),
    ("country", CONTAINER, Def::Via((DCTERMS, "publisher"), ORG, (ADDRESS, "countryName"))),
    ("publisher", CONTAINER, Def::Via((DCTERMS, "publisher"), ORG, (FOAF, "name"))),
    ("pages", ITEM, Def::Simple((BIBO, "pages"))),
    ("firstPage", ITEM, Def::Simple((BIBO, "pageStart"))),
    ("publicationTitle", CONTAINER, Def::Simple((DCTERMS, "title"))),
    ("ISSN", CONTAINER, Def::Simple((BIBO, "issn"))),
    ("date", SUBCONTAINER, Def::Simple((DCTERMS, "date"))),
    ("section", ITEM, Def::Simple((BIBO, "section"))),
    ("callNumber", SUBCONTAINER, Def::Simple((BIBO, "lccn"))),
    ("archiveLocation", ITEM, Def::Simple((DCTERMS, "source"))),
    ("distributor", SUBCONTAINER, Def::Simple((BIBO, "distributor"))),
    ("extra", ITEM, Def::Simple((Z, "extra"))),
    ("journalAbbreviation", CONTAINER, Def::Simple((BIBO, "shortTitle"))),
    ("DOI", ITEM, Def::Simple((BIBO, "doi"))),
    ("accessDate", USERITEM, Def::Simple((Z, "accessDate"))),
    ("seriesTitle", ITEM_SERIES, Def::Simple((DCTERMS, "title"))),
    ("seriesText", ITEM_SERIES, Def::Simple((DCTERMS, "description"))),
    ("seriesNumber", CONTAINER_SERIES, Def::Simple((BIBO, "number"))),
    ("code", CONTAINER, Def::Simple((DCTERMS, "title"))),
    ("session", ITEM, Def::Via((BIBO, "presentedAt"), CONFERENCE, (DCTERMS, "title"))),
    ("legislativeBody", ITEM, Def::Via((BIBO, "organizer"), &[(TYPE, (SC, "LegalGovernmentOrganization")), (TYPE, (FOAF, "Organization"))], (FOAF, "name"))),
    ("history", ITEM, Def::Simple((Z, "history"))),
    ("reporter", CONTAINER, Def::Simple((DCTERMS, "title"))),
    ("court", CONTAINER, Def::Simple((BIBO, "court"))),
    ("numberOfVolumes", CONTAINER_SERIES, Def::Simple((BIBO, "numberOfVolumes"))),
    ("committee", ITEM, Def::Via((BIBO, "organizer"), &[(TYPE, (SC, "Committee_Organization")), (TYPE, (FOAF, "Organization"))], (FOAF, "name"))),
    ("assignee", ITEM, Def::Simple((Z, "assignee"))),
    ("references", ITEM, Def::Simple((Z, "references"))),
    ("legalStatus", ITEM, Def::Simple((BIBO, "status"))),
    ("codeNumber", CONTAINER, Def::Simple((BIBO, "number"))),
    ("number", ITEM, Def::Simple((BIBO, "number"))),
    ("artworkSize", ITEM, Def::Simple((DCTERMS, "extent"))),
    ("libraryCatalog", USERITEM, Def::Simple((Z, "repository"))),
    ("archive", ITEM, Def::Simple((Z, "repository"))),
    ("scale", ITEM, Def::Simple((Z, "scale"))),
    ("meetingName", ITEM, Def::Via((BIBO, "presentedAt"), CONFERENCE, (DCTERMS, "title"))),
    ("runningTime", ITEM, Def::Simple((PO, "duration"))),
    ("version", ITEM, Def::Simple((DOAP, "revision"))),
    ("system", ITEM, Def::Simple((DOAP, "os"))),
    ("conferenceName", ITEM, Def::Via((BIBO, "presentedAt"), CONFERENCE, (DCTERMS, "title"))),
    ("language", ITEM, Def::Simple((DCTERMS, "language"))),
    ("programmingLanguage", ITEM, Def::Simple((DOAP, "programming-language"))),
    ("abstractNote", ITEM, Def::Simple((DCTERMS, "abstract"))),
    ("type", ITEM, Def::Simple((DCTERMS, "type"))),
    ("medium", ITEM, Def::Simple((DCTERMS, "medium"))),
    ("title", ITEM, Def::Simple((DCTERMS, "title"))),
    ("shortTitle", ITEM, Def::Simple((BIBO, "shortTitle"))),
    ("numPages", ITEM, Def::Simple((BIBO, "numPages"))),
    ("applicationNumber", ITEM, Def::Simple((Z, "applicationNumber"))),
    ("issuingAuthority", ITEM, Def::Via((BIBO, "issuer"), ORG, (FOAF, "name"))),
    ("filingDate", ITEM, Def::Simple((DCTERMS, "dateSubmitted"))),
];

/// `CREATORS`: creator type, the node it is on, where on it.
const CREATORS: &[(&str, usize, Def)] = &[
    ("author", ITEM, Def::Simple((DCTERMS, "creator"))),
    ("attorneyAgent", ITEM, Def::Simple((Z, "attorneyAgent"))),
    ("bookAuthor", CONTAINER, Def::Simple((DCTERMS, "creator"))),
    ("castMember", ITEM, Def::Simple((REL, "ACT"))),
    ("commenter", ITEM, Def::Via((SIOCT, "has_reply"), &[(TYPE, (SIOCT, "Comment"))], (DCTERMS, "creator"))),
    ("composer", ITEM, Def::Simple((REL, "CMP"))),
    ("contributor", ITEM, Def::Simple((DCTERMS, "contributor"))),
    ("cosponsor", ITEM, Def::Simple((REL, "SPN"))),
    ("counsel", ITEM, Def::Simple((Z, "counsel"))),
    ("director", ITEM, Def::Simple((BIBO, "director"))),
    ("editor", SUBCONTAINER, Def::Simple((BIBO, "editor"))),
    ("guest", ITEM, Def::Simple((PO, "participant"))),
    ("interviewer", ITEM, Def::Simple((BIBO, "interviewer"))),
    ("interviewee", ITEM, Def::Simple((BIBO, "interviewee"))),
    ("performer", ITEM, Def::Simple((BIBO, "performer"))),
    ("producer", ITEM, Def::Simple((BIBO, "producer"))),
    ("recipient", ITEM, Def::Simple((BIBO, "recipient"))),
    ("reviewedAuthor", ITEM, Def::Via((BIBO, "reviewOf"), &[], (DCTERMS, "creator"))),
    ("scriptwriter", ITEM, Def::Simple((REL, "AUS"))),
    ("seriesEditor", CONTAINER_SERIES, Def::Simple((BIBO, "editor"))),
    ("translator", SUBCONTAINER, Def::Simple((BIBO, "translator"))),
    ("wordsBy", ITEM, Def::Simple((REL, "LYR"))),
];

/// The creator lists and the creator type of a member no property names.
const CREATOR_LISTS: &[(P, &str)] = &[((BIBO, "authorList"), "author"), ((BIBO, "editorList"), "editor"), ((BIBO, "contributorList"), "contributor")];

/// Relations that make a resource part of another item rather than an item of its own.
const SAME_ITEM_RELATIONS: &[P] = &[(DCTERMS, "isPartOf"), (DCTERMS, "isVersionOf"), (BIBO, "affirmedBy"), (BIBO, "presentedAt"), (BIBO, "presents"), (BIBO, "reproducedIn"), (BIBO, "reviewOf"), (BIBO, "translationOf"), (BIBO, "transcriptOf")];

const SERIES: Rel = Rel { always: true, predicate: PART, pairs: &[(TYPE, (BIBO, "Series"))] };

/// An object as a node to look things up on. A literal becomes the IRI of its text, as the
/// translator's lookups make a resource of any string they are given.
fn as_node(o: &Object) -> Node {
    match o {
        Object::Node(n) => n.clone(),
        Object::Literal(s) => Node::Iri(s.clone()),
    }
}

struct Bibo<'g> {
    g: &'g Graph,
}

impl Bibo<'_> {
    fn has(&self, n: &Node, (p, o): (P, P)) -> bool {
        self.g.targets(n, p.0, p.1).any(|x| matches!(x, Object::Node(Node::Iri(i)) if rdf_xml::is(i, o.0, o.1)))
    }

    /// `+3` for each of the pattern's triples the node has, `-1` for each.
    fn score_pairs(&self, n: &Node, pairs: &[(P, P)]) -> i64 {
        let len = i64::try_from(pairs.len()).unwrap_or(i64::MAX);
        -len + 3 * i64::try_from(pairs.iter().filter(|p| self.has(n, **p)).count()).unwrap_or(0)
    }

    /// `_scoreNodeRelationship`: the best-matching container `node` points to by the relation,
    /// and the score with it added.
    fn score_rel(&self, node: &Node, rel: Option<&Rel>, score: i64) -> (i64, Option<Node>) {
        let Some(rel) = rel else { return (score, None) };
        let objects: Vec<&Object> = self.g.targets(node, rel.predicate.0, rel.predicate.1).collect();
        if objects.is_empty() {
            let len = i64::try_from(rel.pairs.len()).unwrap_or(0);
            return (if rel.always { score - len } else { score }, None);
        }
        let mut best: Option<(i64, Node)> = None;
        for o in objects {
            let n = as_node(o);
            let s = self.score_pairs(&n, rel.pairs);
            if best.as_ref().is_none_or(|(b, _)| s > *b) {
                best = Some((s, n));
            }
        }
        match best {
            Some((s, n)) => (score + s, Some(n)),
            None => (score, None),
        }
    }

    /// `getMatchScore`: the type's score for `node`, and the item's nodes.
    fn match_score(&self, ty: &Type, node: &Node) -> (i64, [Option<Node>; 8]) {
        let score = self.score_pairs(node, ty.item);
        let (score, sub) = self.score_rel(node, ty.sub.as_ref(), score);
        let (score, container) = self.score_rel(sub.as_ref().unwrap_or(node), ty.container.as_ref(), score);
        let container = container.unwrap_or_else(|| node.clone());
        let sub = sub.unwrap_or_else(|| container.clone());
        let mut nodes: [Option<Node>; 8] = Default::default();
        nodes[ITEM] = Some(node.clone());
        nodes[SUBCONTAINER] = Some(sub);
        nodes[CONTAINER] = Some(container);
        (score, nodes)
    }

    /// `getItemSeriesNodes`: the user item (what points to the item by `res:resource`) and the
    /// series of the item and of its container.
    fn series_nodes(&self, nodes: &mut [Option<Node>; 8]) {
        let item = nodes[ITEM].clone();
        nodes[USERITEM] = item.as_ref().and_then(|i| self.g.incoming(i).find(|t| rdf_xml::is(&t.predicate, RES, "resource")).map(|t| t.subject.clone())).or_else(|| item.clone());
        for (from, to) in [(ITEM, ITEM_SERIES), (SUBCONTAINER, CONTAINER_SERIES), (CONTAINER, CONTAINER_SERIES)] {
            if let Some(n) = nodes[from].clone()
                && let (s, Some(series)) = self.score_rel(&n, Some(&SERIES), 0)
                && s >= 1
            {
                nodes[to] = Some(series);
            }
        }
    }

    /// `getBlankNode` without creating: the first node `node` points to by `p` that has all of
    /// `pairs`.
    fn via(&self, node: &Node, p: P, pairs: &[(P, P)]) -> Option<Node> {
        self.g.targets(node, p.0, p.1).map(as_node).find(|n| pairs.iter().all(|pair| self.has(n, *pair)))
    }

    /// `getStatementsByDefinition`: the objects the definition reaches from `node`.
    fn values(&self, node: &Node, def: Def) -> Vec<&Object> {
        match def {
            Def::Simple(p) => self.g.targets(node, p.0, p.1).collect(),
            Def::Via(p, pairs, last) => self.via(node, p, pairs).map_or_default(|b| self.g.targets(&b, last.0, last.1).collect()),
        }
    }

    /// `mapToCreator`: a person with a surname, else an organisation with a name.
    fn creator(&self, n: &Node, kind: &str, ty: &str) -> Option<Creator> {
        let text = |p: &str| self.g.target(n, FOAF, p).map(|o| self.g.text(o));
        let kind = if kind == "author" {
            let kinds = creators_for_type(ty);
            if kinds.contains(&"author") { "author" } else { kinds.first().copied().unwrap_or("author") }
        } else {
            kind
        };
        if let Some(last) = text("surname") {
            Some(Creator::person(text("givenname").or_else(|| text("givenName")), Some(last), kind))
        } else {
            text("name").map(|name| Creator::institution(Some(name), kind))
        }
    }

    fn import(&self, node: &Node) -> Option<Item> {
        if self.g.incoming(node).any(|t| SAME_ITEM_RELATIONS.iter().any(|(ns, l)| rdf_xml::is(&t.predicate, ns, l))) {
            return None;
        }
        // Score every type the node's types could be; the best above zero wins.
        let mut best: Option<(i64, &Type, [Option<Node>; 8])> = None;
        for o in self.g.targets(node, RDF, "type") {
            let Object::Node(tn) = o else { continue };
            let uri = self.g.uri(tn);
            for ty in TYPES.iter().filter(|ty| ty.item.iter().any(|(_, obj)| rdf_xml::is(&uri, obj.0, obj.1))) {
                let (score, nodes) = self.match_score(ty, node);
                if best.as_ref().is_none_or(|(b, _, _)| score > *b) {
                    best = Some((score, ty, nodes));
                }
            }
        }
        let (score, ty, mut nodes) = best?;
        if score < 1 {
            return None;
        }
        self.series_nodes(&mut nodes);
        let zotero = ty.zotero;
        let mut item = Item::new(zotero);

        // Fields and the creators properties name, node by node.
        let mut by_node: Vec<(String, Creator)> = Vec::new();
        for (i, n) in nodes.iter().enumerate() {
            let Some(n) = n else { continue };
            let mut done: Vec<&str> = Vec::new();
            for t in self.g.out(n) {
                if done.contains(&t.predicate.as_str()) {
                    continue;
                }
                done.push(&t.predicate);
                let named = |d: Def| rdf_xml::is(&t.predicate, d.predicate().0, d.predicate().1);
                for (kind, _, def) in CREATORS.iter().filter(|(_, dom, d)| *dom == i && named(*d)) {
                    for o in self.values(n, *def) {
                        let cn = as_node(o);
                        if let Some(c) = self.creator(&cn, kind, zotero) {
                            let key = self.g.uri(&cn);
                            if !by_node.iter().any(|(k, _)| *k == key) {
                                by_node.push((key, c));
                            }
                        }
                    }
                }
                for (field, dom, def) in FIELDS.iter().filter(|(_, dom, d)| *dom == i && named(*d)) {
                    let Some(on) = nodes.get(*dom).and_then(Option::as_ref) else { continue };
                    let v = self.values(on, *def);
                    if !v.is_empty() {
                        item.set(field, Some(v.iter().map(|o| self.g.text(o)).collect::<Vec<_>>().join(",")));
                    }
                }
            }
        }
        // ISBNs on the container, priority numbers on the item.
        if let Some(c) = &nodes[CONTAINER] {
            let isbns: Vec<String> = ["isbn13", "isbn10"].iter().flat_map(|p| self.g.targets(c, BIBO, p).map(|o| self.g.text(o))).collect();
            if !isbns.is_empty() {
                item.set("ISBN", Some(isbns.join(", ")));
            }
        }
        if let Some(n) = &nodes[ITEM] {
            let numbers: Vec<String> = self.g.targets(n, Z, "priorityNumber").map(|o| self.g.text(o)).collect();
            if !numbers.is_empty() {
                item.set("priorityNumbers", Some(numbers.join(", ")));
            }
        }

        // Tags (dcterms:subject, Common Tag labels), and the creators in their lists' order.
        let mut lists_seen: Vec<String> = Vec::new();
        let mut added: Vec<String> = Vec::new();
        for n in nodes.iter().flatten() {
            for o in self.g.targets(n, DCTERMS, "subject") {
                item.tags.push(self.g.text(o));
            }
            for o in self.g.targets(n, CTAG, "tagged") {
                if let Some(label) = self.g.target(&as_node(o), CTAG, "label") {
                    item.tags.push(self.g.text(label));
                }
            }
            for ((ns, l), kind) in CREATOR_LISTS {
                for list in self.g.targets(n, ns, l) {
                    let list = as_node(list);
                    let uri = self.g.uri(&list);
                    if lists_seen.contains(&uri) {
                        continue;
                    }
                    lists_seen.push(uri);
                    for m in self.g.members(&list) {
                        let m = as_node(m);
                        let key = self.g.uri(&m);
                        if added.contains(&key) {
                            continue;
                        }
                        match by_node.iter().find(|(k, _)| *k == key) {
                            Some((_, c)) => item.creators.push(c.clone()),
                            None => item.creators.extend(self.creator(&m, kind, zotero)),
                        }
                        added.push(key);
                    }
                }
            }
        }
        for (key, c) in by_node {
            if !added.contains(&key) {
                item.creators.push(c);
            }
        }
        // A tag on several of the item's nodes (one node standing for item and container) is
        // one tag, as Zotero keeps it.
        let mut seen: Vec<String> = Vec::new();
        item.tags.retain(|t| if seen.contains(t) { false } else {
            seen.push(t.clone());
            true
        });
        Some(item)
    }
}

/// Every item of a Bibliontology RDF file (`doImport`), or why the file can't be read.
pub fn read(text: &str) -> Vec<Result<Item, String>> {
    let g = match rdf_xml::parse(text) {
        Ok(g) => g,
        Err(why) => return vec![Err(why)],
    };
    let b = Bibo { g: &g };
    // Every resource with a type that is a resource, in the order of those statements.
    let mut candidates: Vec<&Node> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for t in &g.triples {
        if rdf_xml::is(&t.predicate, RDF, "type") && matches!(t.object, Object::Node(_)) && seen.insert(&t.subject) {
            candidates.push(&t.subject);
        }
    }
    let import = |n: &Node| {
        let mut item = b.import(n)?;
        item.source = g.literals(n);
        Some(item)
    };
    candidates.into_iter().filter_map(import).filter(|i| i.item_type != "note" && i.item_type != "attachment").map(Ok).collect()
}
