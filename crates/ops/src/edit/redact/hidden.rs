//! Hidden text, metadata and media discovery and removal for redaction: what outside the page
//! content holds redacted text, and the sweep that removes media annotations, embedded files and
//! metadata holding it.

use crate::edit::tree::resolve_array_once;
use crate::edit::{EditDoc, catalog_of, put_sub, sub_dict};
use crate::pdf::{Dict, Obj, Ref};
use reader_core::Result;
use reader_core::action::ActionOwner;
use std::collections::{BTreeMap, HashMap, HashSet};

use super::actions::sweep_actions;
use super::annots::{AnnotKinds, RemovedInline, purge_and_record, record_inline_family};
use super::{ALT, Hidden, RedactReport, address_holds, holds, norm};

/// The file name and declared size of a media annotation's clip, read from its dictionary alone.
pub(super) fn media_note(d: &EditDoc, ad: &Dict, subtype: String) -> (String, Option<String>, Option<u64>) {
    let mut file = None;
    let mut bytes = None;
    let spec = |d: &EditDoc, o: &Obj| -> (Option<String>, Option<u64>) {
        let x = d.resolve(o);
        let Some(fs) = x.as_dict() else { return (None, None) };
        let name = fs.get(b"UF").or_else(|| fs.get(b"F")).map(|v| d.resolve(v)).and_then(|v| if let Obj::Str(s) = v { Some(crate::util::decode_text(&s)) } else { None });
        let size = d
            .dget(fs, b"EF")
            .and_then(|ef| ef.as_dict().cloned())
            .and_then(|ef| ef.get(b"UF").or_else(|| ef.get(b"F")).cloned())
            .and_then(|s| match d.resolve(&s) {
                Obj::Stream(s) => Some(s),
                _ => None,
            })
            .and_then(|s| {
                d.dget(&s.dict, b"Params").and_then(|p| p.as_dict().cloned()).and_then(|p| d.dget(&p, b"Size")).and_then(|n| n.as_f64()).map(|n| n.max(0.0) as u64).or_else(|| d.dget(&s.dict, b"Length").and_then(|n| n.as_f64()).map(|n| n.max(0.0) as u64))
            });
        (name, size)
    };
    match subtype.as_str() {
        "Movie" => {
            if let Some(mv) = d.dget(ad, b"Movie").and_then(|m| m.as_dict().cloned())
                && let Some(f) = mv.get(b"F")
            {
                let (n, b) = spec(d, f);
                file = n;
                bytes = b;
            }
        }
        "Screen" => {
            if let Some(a) = d.dget(ad, b"A").and_then(|a| a.as_dict().cloned())
                && let Some(c) = rendition_clip_dict(d, &a)
                && let Some(target) = d.dget(&c, b"D")
            {
                if let Some(dd) = d.resolve(&target).as_dict().cloned() {
                    let (n, b) = spec(d, &Obj::Dict(dd));
                    file = n;
                    bytes = b;
                }
                if let Some(cname) = c.get(b"N").map(|v| d.resolve(v)).and_then(|v| if let Obj::Str(s) = v { Some(crate::util::decode_text(&s)) } else { None }) {
                    file = file.or(Some(cname));
                }
            }
        }
        "RichMedia" => {
            if let Some(rmc) = d.dget(ad, b"RichMediaContent").and_then(|o| o.as_dict().cloned())
                && let Some(inst) = d.dget(&rmc, b"Configurations").and_then(|c| c.as_array().cloned()).and_then(|c| c.first().cloned()).and_then(|c| d.resolve(&c).as_dict().cloned()).and_then(|c| d.dget(&c, b"Instances")).and_then(|i| i.as_array().cloned()).and_then(|i| i.first().cloned()).and_then(|i| d.resolve(&i).as_dict().cloned())
                && let Some(asset) = inst.get(b"Asset")
            {
                let (n, b) = spec(d, asset);
                file = n;
                bytes = b;
            }
        }
        _ => {}
    }
    (subtype, file, bytes)
}

/// A rendition action's first clip dictionary (`/R /S /MR /C`).
fn rendition_clip_dict(d: &EditDoc, a: &Dict) -> Option<Dict> {
    let r = d.dget(a, b"R")?.as_dict().cloned()?;
    match r.name(b"S") {
        Some(b"MR") => d.dget(&r, b"C").and_then(|c| c.as_dict().cloned()),
        _ => None,
    }
}

/// What a structure element says besides its content: its alternate text and its title.
const ELEMENT_TEXT: [&[u8]; 4] = [ALT[0], ALT[1], ALT[2], b"T"];

/// Structure elements whose content lost something (a marked-content id in `lost` for their page),
/// those around them, and those whose alternate text or title holds the redacted text: their
/// /ActualText, /Alt, /E and /T go.
pub(super) fn scrub_structure(d: &mut EditDoc, lost: &HashMap<Ref, Vec<i64>>, terms: &[String], report: &mut RedactReport) {
    let Some(root) = d.catalog().and_then(|c| c.get(b"StructTreeRoot").cloned()) else { return };
    /// The walk's state: what it looks for, where it's been, what it took.
    struct Walk<'a> {
        lost: &'a HashMap<Ref, Vec<i64>>,
        terms: &'a [String],
        seen: HashSet<Ref>,
        report: &'a mut RedactReport,
    }
    impl Walk<'_> {
        /// Whether `o` (under page `pg`) holds marked content that lost something; the elements in
        /// it that do, or whose text holds the redacted text, lose theirs. `changed` is set when `o`
        /// itself has to be written again (elements can be written inline).
        fn walk(&mut self, d: &mut EditDoc, o: &mut Obj, pg: Option<Ref>, depth: usize, changed: &mut bool) -> bool {
            if depth > 64 {
                return false;
            }
            let lost_at = |pg: Option<Ref>, m: i64| pg.and_then(|p| self.lost.get(&p)).is_some_and(|l| l.contains(&m));
            match o {
                Obj::Int(m) => lost_at(pg, *m),
                Obj::Array(a) => a.iter_mut().fold(false, |acc, x| self.walk(d, x, pg, depth + 1, changed) | acc),
                Obj::Dict(e) => {
                    let pg = e.get(b"Pg").and_then(|p| p.as_ref()).or(pg);
                    match e.name(b"Type") {
                        Some(b"MCR") => return e.get(b"MCID").and_then(|m| m.as_f64()).is_some_and(|m| lost_at(pg, m as i64)),
                        Some(b"OBJR") => return false,
                        _ => {}
                    }
                    let inner = e.get_mut(b"K").is_some_and(|k| self.walk(d, k, pg, depth + 1, changed));
                    if inner || ELEMENT_TEXT.iter().any(|k| annot_text(d, e, k).is_some_and(|t| holds(&t, self.terms))) {
                        let n = ELEMENT_TEXT.iter().filter(|k| e.remove(k).is_some()).count();
                        self.report.alt_texts_removed += n;
                        *changed |= n > 0;
                    }
                    inner
                }
                Obj::Ref(r) => {
                    let r = *r;
                    if !self.seen.insert(r) {
                        return false;
                    }
                    let Some(mut v @ (Obj::Dict(_) | Obj::Array(_))) = d.get(r) else { return false };
                    let mut changed = false;
                    let inner = self.walk(d, &mut v, pg, depth, &mut changed);
                    if changed {
                        d.set(r, v);
                    }
                    inner
                }
                _ => false,
            }
        }
    }
    let Some((holder, mut tree)) = d.resolve_ref(&root).and_then(|r| Some((Some(r), d.get_dict(r)?))).or_else(|| Some((None, root.as_dict()?.clone()))) else { return };
    let mut changed = false;
    if let Some(k) = tree.get_mut(b"K") {
        Walk { lost, terms, seen: HashSet::new(), report }.walk(d, k, None, 0, &mut changed);
    }
    if changed {
        match holder {
            Some(r) => d.set(r, Obj::Dict(tree)),
            None => {
                if let Ok((r, mut cat)) = catalog_of(d) {
                    cat.set("StructTreeRoot", Obj::Dict(tree));
                    d.set(r, Obj::Dict(cat));
                }
            }
        }
    }
}

/// Whether a value reachable from `o` holds a term: dictionaries, arrays, streams (their
/// dictionary and decoded data) and strings. The visited set and depth guard keep a malformed
/// file's cycle or deep tree from hanging the sweep.
fn value_holds(d: &EditDoc, o: &Obj, terms: &[String], seen: &mut HashSet<Ref>, depth: usize) -> bool {
    if depth > 32 {
        return false;
    }
    match o {
        Obj::Str(s) => holds(&crate::util::decode_text(s), terms),
        Obj::Array(a) => a.iter().any(|x| value_holds(d, x, terms, seen, depth + 1)),
        Obj::Dict(x) => x.iter().any(|(_, v)| value_holds(d, v, terms, seen, depth + 1)),
        Obj::Stream(s) => {
            s.dict.iter().any(|(_, v)| value_holds(d, v, terms, seen, depth + 1))
                || d.stream_decoded(s).is_some_and(|b| holds(&String::from_utf8_lossy(&b), terms))
        }
        Obj::Ref(r) => seen.insert(*r) && d.get(*r).is_some_and(|v| value_holds(d, &v, terms, seen, depth + 1)),
        _ => false,
    }
}

/// Whether a /PieceInfo (or what its entries reach) holds a term.
fn piece_holds(d: &EditDoc, o: &Obj, terms: &[String]) -> bool {
    value_holds(d, o, terms, &mut HashSet::new(), 0)
}

/// The strings in a layer order array: writers nest arrays, and an element can be an indirect
/// string (or array) a bypass would use. A reference to a dictionary names a group, whose /Name
/// the OCGs walk already reads, so it is not descended into here.
fn order_strings(d: &EditDoc, o: &Obj, out: &mut Vec<String>, seen: &mut HashSet<Ref>, depth: usize) {
    if depth > 32 {
        return;
    }
    match o {
        Obj::Str(s) => out.push(crate::util::decode_text(s)),
        Obj::Array(a) => a.iter().for_each(|x| order_strings(d, x, out, seen, depth + 1)),
        Obj::Ref(r) => {
            if !seen.insert(*r) {
                return;
            }
            match d.get(*r) {
                Some(v @ Obj::Str(_)) | Some(v @ Obj::Array(_)) => order_strings(d, &v, out, seen, depth + 1),
                _ => {}
            }
        }
        _ => {}
    }
}

/// The decoded bytes of attached files looked through for one document.
const MAX_ATTACHED: usize = 32 << 20;

/// What a file specification says of its file.
const SPEC_TEXT: [&[u8]; 6] = [b"UF", b"F", b"Desc", b"DOS", b"Mac", b"Unix"];

/// Attached files: the key in the document's list for those in it, and the file specification (the
/// list's, the document's /AF and the pages' paperclips), each once.
fn attached(d: &EditDoc) -> Vec<(Option<String>, Obj)> {
    let mut out: Vec<(Option<String>, Obj)> = embedded_files(d).into_iter().map(|(k, v)| (Some(String::from_utf8_lossy(&k).into_owned()), v)).collect();
    let af = d.catalog().and_then(|c| d.dget(&c, b"AF")).and_then(|a| a.as_array().cloned()).unwrap_or_default();
    out.extend(af.into_iter().map(|v| (None, v)));
    out.extend(annot_items(d).into_iter().filter(|(_, _, a)| d.dict_is_name(a, b"Subtype", b"FileAttachment")).filter_map(|(_, _, a)| Some((None, a.get(b"FS")?.clone()))));
    let mut seen = HashSet::new();
    out.retain(|(_, v)| v.as_ref().is_none_or(|r| seen.insert(r)));
    out
}

/// Attached files named or described with a term, and those whose text holds one.
fn hidden_attached(d: &EditDoc, terms: &[String], out: &mut Vec<Hidden>) {
    let mut budget = MAX_ATTACHED;
    for (key, spec) in attached(d) {
        let Some(fs) = d.resolve(&spec).as_dict().cloned() else { continue };
        let name = annot_text(d, &fs, b"UF").or_else(|| annot_text(d, &fs, b"F")).or_else(|| key.clone()).unwrap_or_default();
        if key.is_some_and(|k| holds(&k, terms)) || SPEC_TEXT.iter().any(|k| annot_text(d, &fs, k).is_some_and(|t| holds(&t, terms))) {
            out.push(Hidden { place: "attachment".into(), name: name.clone(), removed: false });
        }
        let Some(ef) = d.dget(&fs, b"EF").and_then(|e| e.as_dict().cloned()) else { continue };
        let Some(Obj::Stream(s)) = d.dget(&ef, b"UF").or_else(|| d.dget(&ef, b"F")) else { continue };
        let Some(bytes) = d.stream_decoded_bounded(&s, budget) else { continue };
        budget -= bytes.len().min(budget);
        if holds(&String::from_utf8_lossy(&bytes), terms) || holds(&crate::util::decode_text(&bytes), terms) {
            out.push(Hidden { place: "attached-text".into(), name, removed: false });
        }
    }
}

/// Blot the articles' information (`/Threads`' `/I`; their beads reach the pages). True when `cat`
/// has to be written again.
fn blot_threads(d: &mut EditDoc, cat: &mut Dict, terms: &[String]) -> bool {
    let Some(threads) = cat.get(b"Threads").cloned() else { return false };
    let Obj::Array(mut list) = d.resolve(&threads) else { return false };
    let (mut seen, mut changed) = (HashSet::new(), false);
    for t in &mut list {
        match t {
            Obj::Ref(r) => {
                if let Some(mut td) = d.get_dict(*r)
                    && td.get_mut(b"I").is_some_and(|i| blot_value(d, i, terms, &mut seen, 0))
                {
                    d.set(*r, Obj::Dict(td));
                }
            }
            Obj::Dict(td) => changed |= td.get_mut(b"I").is_some_and(|i| blot_value(d, i, terms, &mut seen, 0)),
            _ => {}
        }
    }
    match d.resolve_ref(&threads) {
        _ if !changed => return false,
        Some(r) => d.set(r, Obj::Array(list)),
        None => cat.set("Threads", Obj::Array(list)),
    }
    true
}

/// Outline titles, document properties, XMP metadata, /PieceInfo, layer names, annotations' text,
/// addresses, page labels, articles, attached files, scripts and destinations that hold the
/// redacted text.
pub fn hidden(d: &EditDoc, terms: &[String]) -> Vec<Hidden> {
    let terms: Vec<String> = terms.iter().map(|t| norm(t)).filter(|t| t.chars().filter(|c| !c.is_whitespace()).count() >= 3).collect();
    let mut out = Vec::new();
    if terms.is_empty() {
        return out;
    }
    for (_, title) in outline_items(d) {
        if holds(&title, &terms) {
            out.push(Hidden { place: "outline".into(), name: title, removed: false });
        }
    }
    if let Some(info) = d.info_ref().and_then(|r| d.get_dict(r)) {
        for (k, v) in info.iter() {
            if let Obj::Str(s) = d.resolve(v)
                && holds(&crate::util::decode_text(&s), &terms)
            {
                out.push(Hidden { place: "info".into(), name: String::from_utf8_lossy(k).into_owned(), removed: false });
            }
        }
    }
    if let Some(Obj::Stream(x)) = d.catalog().and_then(|c| c.get(b"Metadata").cloned()).map(|m| d.resolve(&m))
        && d.stream_decoded(&x).is_some_and(|b| holds(&String::from_utf8_lossy(&b), &terms))
    {
        out.push(Hidden { place: "xmp".into(), name: "XMP".into(), removed: false });
    }
    // Every reachable string that can hold page text must be swept (or listed): /PieceInfo, OCG
    // names and page /Metadata mirror what the pages say.
    if let Some(cat) = d.catalog()
        && cat.get(b"PieceInfo").is_some_and(|p| piece_holds(d, p, &terms))
    {
        out.push(Hidden { place: "pieceinfo".into(), name: "PieceInfo".into(), removed: false });
    }
    if let Some(cat) = d.catalog()
        && let Some(ocp) = d.dget(&cat, b"OCProperties").and_then(|o| o.as_dict().cloned())
    {
        if let Some(ocgs) = d.dget(&ocp, b"OCGs").and_then(|o| o.as_array().cloned()) {
            for o in ocgs {
                let Some(g) = d.resolve(&o).as_dict().cloned() else { continue };
                if let Some(Obj::Str(name)) = d.dget(&g, b"Name") {
                    let name = crate::util::decode_text(&name);
                    if holds(&name, &terms) {
                        out.push(Hidden { place: "ocg".into(), name, removed: false });
                    }
                }
            }
        }
        // A configuration's own name, and order strings when a writer put text there.
        if let Some(cfg) = d.dget(&ocp, b"D").and_then(|o| o.as_dict().cloned()) {
            if let Some(Obj::Str(name)) = d.dget(&cfg, b"Name") {
                let name = crate::util::decode_text(&name);
                if holds(&name, &terms) {
                    out.push(Hidden { place: "ocg".into(), name, removed: false });
                }
            }
            if let Some(order) = d.dget(&cfg, b"Order") {
                let mut names = Vec::new();
                order_strings(d, &order, &mut names, &mut HashSet::new(), 0);
                for name in names.into_iter().filter(|n| holds(n, &terms)) {
                    out.push(Hidden { place: "ocg".into(), name, removed: false });
                }
            }
        }
    }
    for (p, r) in d.pages().iter().enumerate() {
        let Some(pd) = d.get_dict(*r) else { continue };
        if pd.get(b"PieceInfo").is_some_and(|x| piece_holds(d, x, &terms)) {
            out.push(Hidden { place: "pieceinfo".into(), name: format!("PieceInfo on page {}", p + 1), removed: false });
        }
        if let Some(Obj::Stream(x)) = pd.get(b"Metadata").map(|m| d.resolve(m))
            && d.stream_decoded(&x).is_some_and(|b| holds(&String::from_utf8_lossy(&b), &terms))
        {
            out.push(Hidden { place: "page-xmp".into(), name: format!("XMP on page {}", p + 1), removed: false });
        }
        if let Some(Obj::Array(arr)) = pd.get(b"VP").map(|v| d.resolve(v)) {
            for entry in arr {
                let Some(vp) = d.resolve(&entry).as_dict().cloned() else { continue };
                let name_hit = value_text(d, &vp, b"Name").is_some_and(|t| holds(&t, &terms));
                let measure_hit = d
                    .dget(&vp, b"Measure")
                    .and_then(|o| o.as_dict().cloned())
                    .and_then(|m| value_text(d, &m, b"R"))
                    .is_some_and(|t| holds(&t, &terms));
                if name_hit || measure_hit {
                    out.push(Hidden { place: "viewport".into(), name: format!("Viewport on page {}", p + 1), removed: false });
                    break;
                }
            }
        }
    }
    let (shared_specs, shared_streams) = shared_media(d);
    for (p, _, a) in annot_items(d) {
        let in_measure = d.dget(&a, b"ReaderMeasure").and_then(|o| o.as_dict().cloned()).and_then(|rm| annot_text(d, &rm, b"Label")).is_some_and(|t| holds(&t, &terms))
            || d.dget(&a, b"Measure").and_then(|o| o.as_dict().cloned()).and_then(|m| value_text(d, &m, b"R")).is_some_and(|t| holds(&t, &terms));
        let subtype = d.dget(&a, b"Subtype").and_then(|o| o.as_name().map(|n| String::from_utf8_lossy(n).into_owned())).unwrap_or_else(|| "Annot".into());
        if in_measure || ANNOT_TEXT.iter().any(|k| annot_text(d, &a, k).is_some_and(|t| holds(&t, &terms))) {
            out.push(Hidden { place: "annotation".into(), name: format!("{subtype} on page {}", p + 1), removed: false });
        }
        // A clip's file name, title or /Alt names the person or the document as plainly as a
        // note does, and the same bytes may sit in the attachment list, where removing the
        // annotation leaves them.
        if reader_core::media::is_media_subtype(&subtype) {
            let (names, refs) = media_clip(d, &a);
            let also = refs.iter().any(|r| shared_specs.contains(r) || shared_streams.contains(r));
            let named = names.iter().find(|n| holds(n, &terms));
            if named.is_some() || also {
                let what = named.or_else(|| names.first()).cloned().unwrap_or_else(|| "a clip".into());
                let tail = if also { " (also an attachment)" } else { "" };
                out.push(Hidden { place: "media".into(), name: format!("{subtype} on page {}: {what}{tail}", p + 1), removed: false });
            }
        }
        // An id is mostly random letters and digits: three of them in a row say nothing.
        if annot_text(d, &a, b"NM").is_some_and(|t| terms.iter().any(|x| !x.chars().all(|c| c.is_ascii_hexdigit() || c == '-') && holds(&t, std::slice::from_ref(x)))) {
            out.push(Hidden { place: "annotation-id".into(), name: format!("{subtype} on page {}", p + 1), removed: false });
        }
    }
    if let Some(cat) = d.catalog() {
        if cat.get(b"PageLabels").is_some_and(|l| value_holds(d, l, &terms, &mut HashSet::new(), 0)) {
            out.push(Hidden { place: "label".into(), name: "Page labels".into(), removed: false });
        }
        for t in d.dget(&cat, b"Threads").and_then(|t| t.as_array().cloned()).unwrap_or_default() {
            if let Some(i) = d.resolve(&t).as_dict().and_then(|t| t.get(b"I").cloned())
                && value_holds(d, &i, &terms, &mut HashSet::new(), 0)
            {
                let title = d.resolve(&i).as_dict().and_then(|i| annot_text(d, i, b"Title")).unwrap_or_default();
                out.push(Hidden { place: "thread".into(), name: title, removed: false });
            }
        }
        let old = d.dget(&cat, b"Dests").and_then(|o| o.as_dict().cloned()).unwrap_or_default();
        let named = crate::edit::names_child(d, &cat, b"Dests").into_iter().map(|(k, _)| crate::util::decode_text(&k));
        // One entry for all of them: a paper names one for every reference and section.
        let found: Vec<String> = old.iter().map(|(k, _)| String::from_utf8_lossy(k).into_owned()).chain(named).filter(|n| holds(n, &terms)).collect();
        if !found.is_empty() {
            let more = if found.len() > 3 { format!(" and {} more", found.len() - 3) } else { String::new() };
            out.push(Hidden { place: "destination".into(), name: format!("{}{more}", found[..found.len().min(3)].join(", ")), removed: false });
        }
    }
    hidden_attached(d, &terms, &mut out);
    let actions = crate::action::document_actions(d);
    let uris: std::collections::BTreeSet<String> = actions.uris.into_iter().filter(|u| address_holds(u, &terms)).collect();
    for uri in uris {
        out.push(Hidden { place: "link".into(), name: uri, removed: false });
    }
    let named = actions.names.iter().filter(|(k, _)| holds(k, &terms)).map(|_| "the document".to_string());
    let mut scripts: Vec<String> = named
        .chain(actions.scripts.iter().filter(|s| holds(&s.source, &terms)).map(|s| match s.owner {
            ActionOwner::NameTree | ActionOwner::Catalog => "the document".into(),
            ActionOwner::Page(p) => format!("page {}", p + 1),
            ActionOwner::Annotation(_) => "an annotation".into(),
            ActionOwner::Field(_) => "a form field".into(),
            ActionOwner::Outline => "a bookmark".into(),
        }))
        .collect();
    scripts.sort();
    scripts.dedup();
    out.extend(scripts.into_iter().map(|name| Hidden { place: "script".into(), name, removed: false }));
    out
}

/// What an annotation says besides its look: the note, its author, its subject, its rich text,
/// and the words another editor's redaction mark carries.
const ANNOT_TEXT: [&[u8]; 5] = [b"Contents", b"T", b"Subj", b"RC", b"OverlayText"];

/// The file specifications and streams of `/Names /EmbeddedFiles` and `/AF`.
fn shared_media(d: &EditDoc) -> (HashSet<Ref>, HashSet<Ref>) {
    let mut specs = HashSet::new();
    let mut streams = HashSet::new();
    for (_, v) in embedded_files(d) {
        if let Some(r) = v.as_ref() {
            specs.insert(r);
        }
        if let Some(ef) = d.dget(&d.resolve(&v).as_dict().cloned().unwrap_or_default(), b"EF").and_then(|e| e.as_dict().cloned()) {
            for k in [b"UF".as_slice(), b"F", b"Unix", b"DOS", b"Mac"] {
                if let Some(r) = ef.get(k).and_then(|s| s.as_ref()) {
                    streams.insert(r);
                }
            }
        }
    }
    if let Some(cat) = d.catalog()
        && let Some(af) = d.dget(&cat, b"AF").and_then(|a| a.as_array().cloned())
    {
        specs.extend(af.iter().filter_map(|o| o.as_ref()));
    }
    (specs, streams)
}

/// Every `/Names /EmbeddedFiles` entry as (key, file specification), name trees walked.
fn embedded_files(d: &EditDoc) -> Vec<(Vec<u8>, Obj)> {
    let mut out = Vec::new();
    let Some(cat) = d.catalog() else { return out };
    let Some(tree) = d.dget(&cat, b"Names").and_then(|n| n.as_dict().cloned()).and_then(|n| n.get(b"EmbeddedFiles").cloned()) else { return out };
    let mut stack = vec![(tree, 0)];
    let mut seen = HashSet::new();
    while let Some((node, depth)) = stack.pop() {
        if depth > 32 {
            continue;
        }
        if let Some(r) = node.as_ref()
            && !seen.insert(r)
        {
            continue;
        }
        let Some(nd) = d.resolve(&node).as_dict().cloned() else { continue };
        if let Some(arr) = nd.get(b"Names").and_then(|a| d.resolve(a).as_array().cloned()) {
            for pair in arr.chunks(2) {
                if let [k, v] = pair
                    && let Some(key) = match d.resolve(k) {
                        Obj::Str(s) => Some(crate::util::decode_text(&s)),
                        _ => None,
                    }
                {
                    out.push((key.into_bytes(), v.clone()));
                }
            }
        }
        // Once for an array, as `trees::read_names` does.
        let kids = resolve_array_once(d, nd.get(b"Kids"), &mut seen);
        stack.extend(kids.into_iter().rev().map(|k| (k, depth + 1)));
    }
    out
}

/// A media annotation's clip names (file, `/N`, `/Alt`) and references (its file specification
/// and embedded stream), read from dictionaries alone.
fn media_clip(d: &EditDoc, ad: &Dict) -> (Vec<String>, Vec<Ref>) {
    let mut names = Vec::new();
    let mut refs = Vec::new();
    let subtype = d.dget(ad, b"Subtype");
    match subtype.as_ref().and_then(Obj::as_name) {
        Some(b"Movie") => {
            if let Some(mv) = d.dget(ad, b"Movie").and_then(|m| m.as_dict().cloned())
                && let Some(f) = mv.get(b"F")
            {
                spec_names(d, f, &mut names, &mut refs);
            }
        }
        Some(b"Screen") => {
            if let Some(a) = d.dget(ad, b"A").and_then(|a| a.as_dict().cloned())
                && let Some(c) = rendition_clip_dict(d, &a)
            {
                clip_names(d, &c, &mut names, &mut refs);
            }
        }
        Some(b"RichMedia") => {
            if let Some(rmc) = d.dget(ad, b"RichMediaContent").and_then(|o| o.as_dict().cloned()) {
                let first = d.dget(&rmc, b"Configurations").and_then(|c| c.as_array().cloned()).and_then(|c| c.first().cloned()).and_then(|c| d.resolve(&c).as_dict().cloned()).and_then(|c| d.dget(&c, b"Instances")).and_then(|i| i.as_array().cloned()).and_then(|i| i.first().cloned()).and_then(|i| d.resolve(&i).as_dict().cloned());
                if let Some(inst) = first
                    && let Some(asset) = inst.get(b"Asset")
                {
                    spec_names(d, asset, &mut names, &mut refs);
                }
            }
        }
        _ => {}
    }
    (names, refs)
}

/// A file specification's names and the references a shared clip may be known by.
fn spec_names(d: &EditDoc, o: &Obj, names: &mut Vec<String>, refs: &mut Vec<Ref>) {
    if let Some(r) = o.as_ref() {
        refs.push(r);
    }
    let x = d.resolve(o);
    let Some(fs) = x.as_dict() else { return };
    for k in [b"UF".as_slice(), b"F"] {
        if let Some(v) = fs.get(k)
            && let Obj::Str(s) = d.resolve(v)
        {
            names.push(crate::util::decode_text(&s));
        }
    }
    if let Some(ef) = d.dget(fs, b"EF").and_then(|e| e.as_dict().cloned()) {
        for k in [b"UF".as_slice(), b"F", b"Unix", b"DOS", b"Mac"] {
            if let Some(r) = ef.get(k).and_then(|s| s.as_ref()) {
                refs.push(r);
            }
        }
    }
}

/// A media clip dictionary's names and references.
fn clip_names(d: &EditDoc, c: &Dict, names: &mut Vec<String>, refs: &mut Vec<Ref>) {
    for k in [b"N".as_slice(), b"CT"] {
        if let Some(Obj::Str(s)) = c.get(k).map(|v| d.resolve(v)) {
            names.push(crate::util::decode_text(&s));
        }
    }
    if let Some(alt) = c.get(b"Alt").and_then(|a| d.resolve(a).as_array().cloned()).and_then(|a| a.first().cloned())
        && let Obj::Str(s) = d.resolve(&alt)
    {
        names.push(crate::util::decode_text(&s));
    }
    if let Some(data) = c.get(b"D") {
        match d.resolve(data) {
            Obj::Dict(_) => spec_names(d, data, names, refs),
            Obj::Str(s) => names.push(crate::util::decode_text(&s)),
            Obj::Stream(_) => {
                if let Some(r) = data.as_ref() {
                    refs.push(r);
                }
            }
            _ => {}
        }
    }
}

fn annot_text(d: &EditDoc, a: &Dict, key: &[u8]) -> Option<String> {
    match a.get(key).map(|v| d.resolve(v)) {
        Some(Obj::Str(s)) => Some(crate::util::decode_text(&s)),
        _ => None,
    }
}

fn value_text(d: &EditDoc, a: &Dict, key: &[u8]) -> Option<String> {
    match a.get(key).map(|v| d.resolve(v)) {
        Some(Obj::Str(s)) => Some(crate::util::decode_text(&s)),
        Some(Obj::Name(n)) => Some(String::from_utf8_lossy(&n).into_owned()),
        _ => None,
    }
}

/// Where a page annotation lives: its own indirect object, or inline at `index` of its page's
/// `/Annots` array.
enum AnnotLoc {
    Indirect(Ref),
    Inline { page: usize, index: usize },
}

/// The pages' annotations (page, location, dictionary), each once. Widgets aside: their text is
/// the form's (`scrub_form`).
fn annot_items(d: &EditDoc) -> Vec<(usize, AnnotLoc, Dict)> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    let mut seen_arrays = HashSet::new();
    for p in 0..d.page_count() {
        let Ok(pr) = d.page(p) else { continue };
        let (holder, list) = crate::edit::annots::annots_on(d, pr);
        if list.is_empty() || !seen_arrays.insert(holder.unwrap_or(pr)) {
            continue;
        }
        for (index, item) in list.iter().enumerate() {
            match item {
                Obj::Ref(r) => {
                    if let Some(a) = d.get_dict(*r).filter(|a| !d.dict_is_name(a, b"Subtype", b"Widget"))
                        && seen.insert(*r)
                    {
                        out.push((p, AnnotLoc::Indirect(*r), a));
                    }
                }
                Obj::Dict(a) if !d.dict_is_name(a, b"Subtype", b"Widget") => {
                    out.push((p, AnnotLoc::Inline { page: p, index }, a.clone()));
                }
                _ => {}
            }
        }
    }
    out
}

/// `text` with each match of a term as written (case aside) made "█"; a match with other spacing
/// takes the whole text.
pub(super) fn blot(text: &str, terms: &[String]) -> String {
    let mut t = text.to_string();
    for term in terms {
        // Lower case can be longer or shorter than what was written ("İ"): each byte of it keeps the
        // place in `t` of the character it came from.
        let low = t.to_lowercase();
        let at: Vec<(usize, usize)> = t
            .char_indices()
            .flat_map(|(i, c)| std::iter::repeat_n((i, i + c.len_utf8()), c.to_lowercase().map(char::len_utf8).sum()))
            .collect();
        let (mut out, mut done) = (String::new(), 0);
        for (i, m) in low.match_indices(term.as_str()).filter(|(_, m)| !m.is_empty()) {
            let (Some(&(start, _)), Some(&(_, end))) = (at.get(i), at.get(i + m.len() - 1)) else { break };
            // Two matches can share a character, which is gone with the first.
            if start >= done {
                out.push_str(&t[done..start]);
                out.push('█');
            }
            done = end;
        }
        out.push_str(&t[done..]);
        t = out;
    }
    if holds(&t, terms) {
        t = "█".into();
    }
    t
}

/// The outline's items (reference, title), depth first.
fn outline_items(d: &EditDoc) -> Vec<(Ref, String)> {
    let mut out = Vec::new();
    let Some(first) = d.catalog().and_then(|c| c.get(b"Outlines").cloned()).and_then(|o| d.resolve(&o).as_dict().cloned()).and_then(|o| o.get(b"First").and_then(|f| f.as_ref())) else { return out };
    let mut stack = vec![first];
    let mut seen = HashSet::new();
    while let Some(r) = stack.pop() {
        if !seen.insert(r) || seen.len() > 100_000 {
            continue;
        }
        let Some(item) = d.get_dict(r) else { continue };
        if let Some(Obj::Str(t)) = item.get(b"Title").map(|t| d.resolve(t)) {
            out.push((r, crate::util::decode_text(&t)));
        }
        stack.extend(item.get(b"Next").and_then(|n| n.as_ref()));
        stack.extend(item.get(b"First").and_then(|n| n.as_ref()));
    }
    out
}

/// Blot every string reachable from `o` that holds a term, following references (whose objects
/// are written back) through dictionaries, arrays and streams; guarded like `value_holds`.
/// Returns whether anything changed.
fn blot_value(d: &mut EditDoc, o: &mut Obj, terms: &[String], seen: &mut HashSet<Ref>, depth: usize) -> bool {
    if depth > 32 {
        return false;
    }
    match o {
        Obj::Str(s) => {
            let text = crate::util::decode_text(s);
            if holds(&text, terms) {
                *s = crate::util::encode_text(&blot(&text, terms));
                true
            } else {
                false
            }
        }
        Obj::Array(a) => a.iter_mut().fold(false, |changed, x| blot_value(d, x, terms, seen, depth + 1) | changed),
        Obj::Dict(x) => {
            let keys: Vec<Vec<u8>> = x.iter().map(|(k, _)| k.clone()).collect();
            keys.into_iter().fold(false, |changed, k| x.get_mut(&k).is_some_and(|v| blot_value(d, v, terms, seen, depth + 1)) | changed)
        }
        Obj::Stream(s) => {
            let keys: Vec<Vec<u8>> = s.dict.iter().map(|(k, _)| k.clone()).collect();
            keys.into_iter().fold(false, |changed, k| s.dict.get_mut(&k).is_some_and(|v| blot_value(d, v, terms, seen, depth + 1)) | changed)
        }
        Obj::Ref(r) => {
            let r = *r;
            if !seen.insert(r) {
                return false;
            }
            let Some(mut v) = d.get(r) else { return false };
            if blot_value(d, &mut v, terms, seen, depth + 1) {
                d.set(r, v);
                true
            } else {
                false
            }
        }
        _ => false,
    }
}

/// Drop a catalog or page /PieceInfo that holds a term: the application's private data (and any
/// stream it reaches) is gone, not blotched, since it is optional.
fn remove_piece_info(d: &mut EditDoc, terms: &[String]) -> Result<()> {
    if let Ok((root, mut cat)) = catalog_of(d)
        && cat.get(b"PieceInfo").is_some_and(|p| piece_holds(d, p, terms))
    {
        cat.remove(b"PieceInfo");
        d.set(root, Obj::Dict(cat));
    }
    for p in d.pages() {
        let Some(mut pd) = d.get_dict(p) else { continue };
        if pd.get(b"PieceInfo").is_some_and(|x| piece_holds(d, x, terms)) {
            pd.remove(b"PieceInfo");
            d.set(p, Obj::Dict(pd));
        }
    }
    Ok(())
}

/// Drop a page's own /Metadata stream when it holds a term (the document's is handled with the
/// other XMP).
fn remove_page_metadata(d: &mut EditDoc, terms: &[String]) -> Result<()> {
    for p in d.pages() {
        let Some(mut pd) = d.get_dict(p) else { continue };
        let holds_text = match pd.get(b"Metadata").map(|m| d.resolve(m)) {
            Some(Obj::Stream(x)) => d.stream_decoded(&x).is_some_and(|b| holds(&String::from_utf8_lossy(&b), terms)),
            _ => false,
        };
        if holds_text {
            pd.remove(b"Metadata");
            d.set(p, Obj::Dict(pd));
        }
    }
    Ok(())
}

/// Blot the layer names (and any strings in the default configuration's order) holding a term.
fn remove_ocg_names(d: &mut EditDoc, terms: &[String]) -> Result<()> {
    let Ok((root, mut cat)) = catalog_of(d) else { return Ok(()) };
    let (ocp_ref, mut ocp) = sub_dict(d, &cat, b"OCProperties");
    if ocp.0.is_empty() {
        return Ok(());
    }
    let mut value = Obj::Dict(ocp);
    let changed = blot_value(d, &mut value, terms, &mut HashSet::new(), 0);
    if changed && let Obj::Dict(new) = value {
        ocp = new;
        put_sub(d, &mut cat, b"OCProperties", ocp_ref, ocp);
        d.set(root, Obj::Dict(cat));
    }
    Ok(())
}

/// Blot what a file specification says of its file; what is in the file stays. True when `o` itself,
/// written inline, changed.
fn blot_spec(d: &mut EditDoc, o: &mut Obj, terms: &[String]) -> bool {
    let holder = d.resolve_ref(o);
    let Some(mut fs) = (match holder {
        Some(r) => d.get_dict(r),
        None => o.as_dict().cloned(),
    }) else { return false };
    let mut changed = false;
    for k in SPEC_TEXT {
        if let Some(t) = annot_text(d, &fs, k).filter(|t| holds(t, terms)) {
            fs.set(k, Obj::Str(crate::util::encode_text(&blot(&t, terms))));
            changed = true;
        }
    }
    match holder {
        _ if !changed => false,
        Some(r) => {
            d.set(r, Obj::Dict(fs));
            false
        }
        None => {
            *o = Obj::Dict(fs);
            true
        }
    }
}

/// Take the redacted text out of what `hidden` found: out of outline titles, annotations' text, page
/// labels, articles' titles and what is said of attached files (each match becomes "█"), the
/// properties holding it, the XMP metadata, /PieceInfo, layer names and page metadata, and the
/// actions that open an address holding it.
pub(super) fn remove_hidden_text(d: &mut EditDoc, terms: &[String], found: &[Hidden]) -> Result<()> {
    for (r, title) in outline_items(d) {
        if !holds(&title, terms) {
            continue;
        }
        if let Some(mut item) = d.get_dict(r) {
            item.set("Title", Obj::Str(crate::util::encode_text(&blot(&title, terms))));
            d.set(r, Obj::Dict(item));
        }
    }
    let mut inline_updates: BTreeMap<usize, Vec<(usize, Dict)>> = BTreeMap::new();
    for (_, loc, mut a) in annot_items(d) {
        let mut changed = false;
        if d.dict_is_name(&a, b"Subtype", b"FileAttachment") {
            changed |= a.get_mut(b"FS").is_some_and(|fs| blot_spec(d, fs, terms));
        }
        for k in ANNOT_TEXT {
            if let Some(t) = annot_text(d, &a, k).filter(|t| holds(t, terms)) {
                a.set(k, Obj::Str(crate::util::encode_text(&blot(&t, terms))));
                changed = true;
            }
        }
        if let Some(mut rm) = d.dget(&a, b"ReaderMeasure").and_then(|o| o.as_dict().cloned())
            && let Some(t) = annot_text(d, &rm, b"Label").filter(|t| holds(t, terms))
        {
            rm.set("Label", Obj::Str(crate::util::encode_text(&blot(&t, terms))));
            a.set("ReaderMeasure", Obj::Dict(rm));
            changed = true;
        }
        if let Some(mut m) = d.dget(&a, b"Measure").and_then(|o| o.as_dict().cloned())
            && let Some(t) = value_text(d, &m, b"R").filter(|t| holds(t, terms))
        {
            m.set("R", Obj::Str(crate::util::encode_text(&blot(&t, terms))));
            a.set("Measure", Obj::Dict(m));
            changed = true;
        }
        // A text box or measurement appearance draws its text/caption: drop it so readers redraw
        // from what's left instead of keeping the redacted words inside /AP.
        let dimension = matches!(
            a.get(b"IT").map(|o| d.resolve(o)),
            Some(Obj::Name(n)) if matches!(n.as_slice(), b"LineDimension" | b"PolyLineDimension" | b"PolygonDimension" | b"CountDimension")
        );
        let capped = matches!(a.get(b"Cap").map(|o| d.resolve(o)), Some(Obj::Bool(true)));
        if changed && (a.name(b"Subtype") == Some(b"FreeText") || d.dget(&a, b"ReaderMeasure").is_some() || capped || dimension) {
            a.remove(b"AP");
        }
        if changed {
            match loc {
                AnnotLoc::Indirect(r) => d.set(r, Obj::Dict(a)),
                AnnotLoc::Inline { page, index } => inline_updates.entry(page).or_default().push((index, a)),
            }
        }
    }
    for (page, updates) in inline_updates {
        let Ok(pr) = d.page(page) else { continue };
        let (holder, mut list) = crate::edit::annots::annots_on(d, pr);
        for (index, dict) in updates {
            if let Some(slot) = list.get_mut(index) {
                *slot = Obj::Dict(dict);
            }
        }
        crate::edit::annots::set_annots_on(d, pr, holder, list)?;
    }
    for p in 0..d.page_count() {
        let Ok(pr) = d.page(p) else { continue };
        let Some(mut pd) = d.get_dict(pr) else { continue };
        let (vp_ref, mut arr) = match pd.get(b"VP") {
            Some(Obj::Ref(r)) => match d.get(*r) {
                Some(Obj::Array(a)) => (Some(*r), a),
                _ => continue,
            },
            Some(Obj::Array(a)) => (None, a.clone()),
            _ => continue,
        };
        let mut array_changed = false;
        for entry in &mut arr {
            let (entry_ref, mut vp) = match entry {
                Obj::Ref(r) => match d.get_dict(*r) {
                    Some(vp) => (Some(*r), vp),
                    None => continue,
                },
                Obj::Dict(vp) => (None, vp.clone()),
                _ => continue,
            };
            let mut vp_changed = false;
            if let Some(t) = value_text(d, &vp, b"Name").filter(|t| holds(t, terms)) {
                vp.set("Name", Obj::Str(crate::util::encode_text(&blot(&t, terms))));
                vp_changed = true;
            }
            if let Some(mut m) = d.dget(&vp, b"Measure").and_then(|o| o.as_dict().cloned())
                && let Some(t) = value_text(d, &m, b"R").filter(|t| holds(t, terms))
            {
                m.set("R", Obj::Str(crate::util::encode_text(&blot(&t, terms))));
                vp.set("Measure", Obj::Dict(m));
                vp_changed = true;
            }
            if vp_changed {
                match entry_ref {
                    Some(r) => d.set(r, Obj::Dict(vp)),
                    None => {
                        *entry = Obj::Dict(vp);
                        array_changed = true;
                    }
                }
            }
        }
        if array_changed {
            match vp_ref {
                Some(r) => d.set(r, Obj::Array(arr)),
                None => {
                    pd.set("VP", Obj::Array(arr));
                    d.set(pr, Obj::Dict(pd));
                }
            }
        }
    }
    if let Ok((root, mut cat)) = catalog_of(d) {
        let mut changed = blot_threads(d, &mut cat, terms);
        changed |= cat.get_mut(b"PageLabels").is_some_and(|l| blot_value(d, l, terms, &mut HashSet::new(), 0));
        if let Some(mut af) = cat.get(b"AF").and_then(|a| d.resolve(a).as_array().cloned())
            && af.iter_mut().fold(false, |c, fs| blot_spec(d, fs, terms) | c)
        {
            cat.set("AF", Obj::Array(af));
            changed = true;
        }
        if changed {
            d.set(root, Obj::Dict(cat));
        }
    }
    let mut files = embedded_files(d);
    if files.iter_mut().fold(false, |c, (_, fs)| blot_spec(d, fs, terms) | c) {
        set_embedded_files(d, &files)?;
    }
    if found.iter().any(|h| h.place == "link") {
        sweep_actions(d, &HashSet::new(), &RemovedInline::default(), terms);
    }
    if found.iter().any(|h| h.place == "pieceinfo") {
        remove_piece_info(d, terms)?;
    }
    if found.iter().any(|h| h.place == "page-xmp") {
        remove_page_metadata(d, terms)?;
    }
    if found.iter().any(|h| h.place == "ocg") {
        remove_ocg_names(d, terms)?;
    }
    let keys: Vec<(String, Option<String>)> = found.iter().filter(|h| h.place == "info").map(|h| (h.name.clone(), None)).collect();
    let xmp = found.iter().any(|h| h.place == "xmp");
    if !keys.is_empty() || xmp {
        crate::edit::pages::set_metadata(d, &keys, false, xmp)?;
    }
    Ok(())
}

/// Media annotations named by the text that went, and the attachment entries that are the same
/// clips: taken out whole (a name can't be blotted safely), so `--remove-hidden` leaves neither.
pub(super) fn remove_hidden_media(d: &mut EditDoc, terms: &[String], report: &mut RedactReport) -> Result<()> {
    let mut rm = HashSet::new();
    let mut kinds = AnnotKinds::default();
    let mut rm_inline: BTreeMap<usize, HashSet<usize>> = BTreeMap::new();
    let mut rm_inline_meta = RemovedInline::default();
    for (_, loc, a) in annot_items(d) {
        let subtype = d.dget(&a, b"Subtype").and_then(|o| o.as_name().map(|n| String::from_utf8_lossy(n).into_owned())).unwrap_or_default();
        if reader_core::media::is_media_subtype(&subtype) {
            let (names, _) = media_clip(d, &a);
            if names.iter().any(|n| holds(n, terms)) {
                match loc {
                    AnnotLoc::Indirect(r) => {
                        rm.insert(r);
                    }
                    AnnotLoc::Inline { page, index } => {
                        record_inline_family(d, &a, &mut kinds, &mut rm);
                        rm_inline_meta.record(d, &a);
                        rm_inline.entry(page).or_default().insert(index);
                    }
                }
            }
        }
    }
    for (page, drop_indices) in rm_inline {
        let Ok(pr) = d.page(page) else { continue };
        let (holder, list) = crate::edit::annots::annots_on(d, pr);
        let kept: Vec<Obj> = list.into_iter().enumerate().filter(|(i, _)| !drop_indices.contains(i)).map(|(_, o)| o).collect();
        crate::edit::annots::set_annots_on(d, pr, holder, kept)?;
    }
    if !rm.is_empty() || !rm_inline_meta.is_empty() {
        if !rm.is_empty() {
            purge_and_record(d, &mut rm, &mut rm_inline_meta)?;
        }
        let extra_gone: HashSet<Ref> = rm.iter().copied().filter(|&r| d.key_is_name(r, b"Subtype", b"Widget")).collect();
        if !extra_gone.is_empty() || !rm_inline_meta.gone_parents.is_empty() || !rm_inline_meta.widgets.is_empty() {
            super::forms::scrub_form(d, &extra_gone, &rm_inline_meta, terms, report);
        }
        report.actions_removed += sweep_actions(d, &rm, &rm_inline_meta, &[]);
    }
    let files = embedded_files(d);
    let total = files.len();
    let kept: Vec<(Vec<u8>, Obj)> = files.into_iter().filter(|(k, v)| {
        if holds(&String::from_utf8_lossy(k), terms) {
            return false;
        }
        let mut names = Vec::new();
        let mut refs = Vec::new();
        spec_names(d, v, &mut names, &mut refs);
        !names.iter().any(|n| holds(n, terms))
    }).collect();
    if kept.len() != total {
        set_embedded_files(d, &kept)?;
    }
    if let Some(root) = d.root()
        && let Some(mut cat) = d.get_dict(root)
        && let Some(af) = cat.get(b"AF").cloned().and_then(|a| d.resolve(&a).as_array().cloned())
    {
        let kept: Vec<Obj> = af.into_iter().filter(|v| {
            let mut names = Vec::new();
            let mut refs = Vec::new();
            spec_names(d, v, &mut names, &mut refs);
            !names.iter().any(|n| holds(n, terms))
        }).collect();
        cat.set("AF", Obj::Array(kept));
        d.set(root, Obj::Dict(cat));
    }
    Ok(())
}

/// Rebuild `/Names /EmbeddedFiles` flat from `entries` (its other name trees stay).
fn set_embedded_files(d: &mut EditDoc, entries: &[(Vec<u8>, Obj)]) -> Result<()> {
    let Some(root) = d.root() else { return Ok(()) };
    let Some(mut cat) = d.get_dict(root) else { return Ok(()) };
    let Some(names_obj) = cat.get(b"Names").cloned() else { return Ok(()) };
    let mut names = d.resolve(&names_obj).as_dict().cloned().unwrap_or_default();
    let mut arr = Vec::new();
    for (k, v) in entries {
        arr.push(Obj::Str(crate::util::encode_text(&String::from_utf8_lossy(k))));
        arr.push(v.clone());
    }
    let mut tree = Dict::new();
    tree.set("Names", Obj::Array(arr));
    match names.get(b"EmbeddedFiles").cloned() {
        Some(Obj::Ref(r)) => d.set(r, Obj::Dict(tree)),
        _ => {
            names.set("EmbeddedFiles", Obj::Dict(tree));
            match names_obj {
                Obj::Ref(r) => d.set(r, Obj::Dict(names)),
                _ => {
                    cat.set("Names", Obj::Dict(names));
                    d.set(root, Obj::Dict(cat));
                }
            }
        }
    }
    Ok(())
}
