//! An arXiv id through arXiv's API (one Atom query), and, when arXiv knows the paper's
//! published DOI, the journal's volume, issue, pages and date from doi.org (a second request).
//!
//! A port of the search part of Zotero's "arXiv.org" translator (`arXiv.org.js`), Copyright ©
//! 2019 Sean Takats and Michael Berkowitz. Licensed under the GNU Affero General Public License,
//! version 3 or later. Left out: the comment notes (not exported) and the attachments (the
//! library downloads the PDF itself).

use super::item::{Item, clean_author, str_to_iso, trim_internal};
use super::xml::{self, first, first_text};
use super::{Lookup, encode_uri_component};

/// arXiv's categories and archives by code, for the tags (`cs.CL` → `Computer Science -
/// Computation and Language`).
const CATEGORIES: &[(&str, &str)] = &[
    ("cs", "Computer Science"),
    ("econ", "Economics"),
    ("eess", "Electrical Engineering and Systems Science"),
    ("math", "Mathematics"),
    ("nlin", "Nonlinear Sciences"),
    ("physics", "Physics"),
    ("q-fin", "Quantitative Finance"),
    ("stat", "Statistics"),
    ("acc-phys", "Accelerator Physics"),
    ("adap-org", "Adaptation, Noise, and Self-Organizing Systems"),
    ("alg-geom", "Algebraic Geometry"),
    ("ao-sci", "Atmospheric-Oceanic Sciences"),
    ("astro-ph", "Astrophysics"),
    ("astro-ph.CO", "Cosmology and Nongalactic Astrophysics"),
    ("astro-ph.EP", "Earth and Planetary Astrophysics"),
    ("astro-ph.GA", "Astrophysics of Galaxies"),
    ("astro-ph.HE", "High Energy Astrophysical Phenomena"),
    ("astro-ph.IM", "Instrumentation and Methods for Astrophysics"),
    ("astro-ph.SR", "Solar and Stellar Astrophysics"),
    ("atom-ph", "Atomic, Molecular and Optical Physics"),
    ("bayes-an", "Bayesian Analysis"),
    ("chao-dyn", "Chaotic Dynamics"),
    ("chem-ph", "Chemical Physics"),
    ("cmp-lg", "Computation and Language"),
    ("comp-gas", "Cellular Automata and Lattice Gases"),
    ("cond-mat", "Condensed Matter"),
    ("cond-mat.dis-nn", "Disordered Systems and Neural Networks"),
    ("cond-mat.mes-hall", "Mesoscale and Nanoscale Physics"),
    ("cond-mat.mtrl-sci", "Materials Science"),
    ("cond-mat.other", "Other Condensed Matter"),
    ("cond-mat.quant-gas", "Quantum Gases"),
    ("cond-mat.soft", "Soft Condensed Matter"),
    ("cond-mat.stat-mech", "Statistical Mechanics"),
    ("cond-mat.str-el", "Strongly Correlated Electrons"),
    ("cond-mat.supr-con", "Superconductivity"),
    ("cs.AI", "Artificial Intelligence"),
    ("cs.AR", "Hardware Architecture"),
    ("cs.CC", "Computational Complexity"),
    ("cs.CE", "Computational Engineering, Finance, and Science"),
    ("cs.CG", "Computational Geometry"),
    ("cs.CL", "Computation and Language"),
    ("cs.CR", "Cryptography and Security"),
    ("cs.CV", "Computer Vision and Pattern Recognition"),
    ("cs.CY", "Computers and Society"),
    ("cs.DB", "Databases"),
    ("cs.DC", "Distributed, Parallel, and Cluster Computing"),
    ("cs.DL", "Digital Libraries"),
    ("cs.DM", "Discrete Mathematics"),
    ("cs.DS", "Data Structures and Algorithms"),
    ("cs.ET", "Emerging Technologies"),
    ("cs.FL", "Formal Languages and Automata Theory"),
    ("cs.GL", "General Literature"),
    ("cs.GR", "Graphics"),
    ("cs.GT", "Computer Science and Game Theory"),
    ("cs.HC", "Human-Computer Interaction"),
    ("cs.IR", "Information Retrieval"),
    ("cs.IT", "Information Theory"),
    ("cs.LG", "Machine Learning"),
    ("cs.LO", "Logic in Computer Science"),
    ("cs.MA", "Multiagent Systems"),
    ("cs.MM", "Multimedia"),
    ("cs.MS", "Mathematical Software"),
    ("cs.NA", "Numerical Analysis"),
    ("cs.NE", "Neural and Evolutionary Computing"),
    ("cs.NI", "Networking and Internet Architecture"),
    ("cs.OH", "Other Computer Science"),
    ("cs.OS", "Operating Systems"),
    ("cs.PF", "Performance"),
    ("cs.PL", "Programming Languages"),
    ("cs.RO", "Robotics"),
    ("cs.SC", "Symbolic Computation"),
    ("cs.SD", "Sound"),
    ("cs.SE", "Software Engineering"),
    ("cs.SI", "Social and Information Networks"),
    ("cs.SY", "Systems and Control"),
    ("dg-ga", "Differential Geometry"),
    ("econ.EM", "Econometrics"),
    ("econ.GN", "General Economics"),
    ("econ.TH", "Theoretical Economics"),
    ("eess.AS", "Audio and Speech Processing"),
    ("eess.IV", "Image and Video Processing"),
    ("eess.SP", "Signal Processing"),
    ("eess.SY", "Systems and Control"),
    ("funct-an", "Functional Analysis"),
    ("gr-qc", "General Relativity and Quantum Cosmology"),
    ("hep-ex", "High Energy Physics - Experiment"),
    ("hep-lat", "High Energy Physics - Lattice"),
    ("hep-ph", "High Energy Physics - Phenomenology"),
    ("hep-th", "High Energy Physics - Theory"),
    ("math-ph", "Mathematical Physics"),
    ("math.AC", "Commutative Algebra"),
    ("math.AG", "Algebraic Geometry"),
    ("math.AP", "Analysis of PDEs"),
    ("math.AT", "Algebraic Topology"),
    ("math.CA", "Classical Analysis and ODEs"),
    ("math.CO", "Combinatorics"),
    ("math.CT", "Category Theory"),
    ("math.CV", "Complex Variables"),
    ("math.DG", "Differential Geometry"),
    ("math.DS", "Dynamical Systems"),
    ("math.FA", "Functional Analysis"),
    ("math.GM", "General Mathematics"),
    ("math.GN", "General Topology"),
    ("math.GR", "Group Theory"),
    ("math.GT", "Geometric Topology"),
    ("math.HO", "History and Overview"),
    ("math.IT", "Information Theory"),
    ("math.KT", "K-Theory and Homology"),
    ("math.LO", "Logic"),
    ("math.MG", "Metric Geometry"),
    ("math.MP", "Mathematical Physics"),
    ("math.NA", "Numerical Analysis"),
    ("math.NT", "Number Theory"),
    ("math.OA", "Operator Algebras"),
    ("math.OC", "Optimization and Control"),
    ("math.PR", "Probability"),
    ("math.QA", "Quantum Algebra"),
    ("math.RA", "Rings and Algebras"),
    ("math.RT", "Representation Theory"),
    ("math.SG", "Symplectic Geometry"),
    ("math.SP", "Spectral Theory"),
    ("math.ST", "Statistics Theory"),
    ("mtrl-th", "Materials Theory"),
    ("nlin.AO", "Adaptation and Self-Organizing Systems"),
    ("nlin.CD", "Chaotic Dynamics"),
    ("nlin.CG", "Cellular Automata and Lattice Gases"),
    ("nlin.PS", "Pattern Formation and Solitons"),
    ("nlin.SI", "Exactly Solvable and Integrable Systems"),
    ("nucl-ex", "Nuclear Experiment"),
    ("nucl-th", "Nuclear Theory"),
    ("patt-sol", "Pattern Formation and Solitons"),
    ("physics.acc-ph", "Accelerator Physics"),
    ("physics.ao-ph", "Atmospheric and Oceanic Physics"),
    ("physics.app-ph", "Applied Physics"),
    ("physics.atm-clus", "Atomic and Molecular Clusters"),
    ("physics.atom-ph", "Atomic Physics"),
    ("physics.bio-ph", "Biological Physics"),
    ("physics.chem-ph", "Chemical Physics"),
    ("physics.class-ph", "Classical Physics"),
    ("physics.comp-ph", "Computational Physics"),
    ("physics.data-an", "Data Analysis, Statistics and Probability"),
    ("physics.ed-ph", "Physics Education"),
    ("physics.flu-dyn", "Fluid Dynamics"),
    ("physics.gen-ph", "General Physics"),
    ("physics.geo-ph", "Geophysics"),
    ("physics.hist-ph", "History and Philosophy of Physics"),
    ("physics.ins-det", "Instrumentation and Detectors"),
    ("physics.med-ph", "Medical Physics"),
    ("physics.optics", "Optics"),
    ("physics.plasm-ph", "Plasma Physics"),
    ("physics.pop-ph", "Popular Physics"),
    ("physics.soc-ph", "Physics and Society"),
    ("physics.space-ph", "Space Physics"),
    ("plasm-ph", "Plasma Physics"),
    ("q-alg", "Quantum Algebra and Topology"),
    ("q-bio", "Quantitative Biology"),
    ("q-bio.BM", "Biomolecules"),
    ("q-bio.CB", "Cell Behavior"),
    ("q-bio.GN", "Genomics"),
    ("q-bio.MN", "Molecular Networks"),
    ("q-bio.NC", "Neurons and Cognition"),
    ("q-bio.OT", "Other Quantitative Biology"),
    ("q-bio.PE", "Populations and Evolution"),
    ("q-bio.QM", "Quantitative Methods"),
    ("q-bio.SC", "Subcellular Processes"),
    ("q-bio.TO", "Tissues and Organs"),
    ("q-fin.CP", "Computational Finance"),
    ("q-fin.EC", "Economics"),
    ("q-fin.GN", "General Finance"),
    ("q-fin.MF", "Mathematical Finance"),
    ("q-fin.PM", "Portfolio Management"),
    ("q-fin.PR", "Pricing of Securities"),
    ("q-fin.RM", "Risk Management"),
    ("q-fin.ST", "Statistical Finance"),
    ("q-fin.TR", "Trading and Market Microstructure"),
    ("quant-ph", "Quantum Physics"),
    ("solv-int", "Exactly Solvable and Integrable Systems"),
    ("stat.AP", "Applications"),
    ("stat.CO", "Computation"),
    ("stat.ME", "Methodology"),
    ("stat.ML", "Machine Learning"),
    ("stat.OT", "Other Statistics"),
    ("stat.TH", "Statistics Theory"),
    ("supr-con", "Superconductivity"),
    ("test", "Test"),
    ("test.dis-nn", "Test Disruptive Networks"),
    ("test.mes-hall", "Test Hall"),
    ("test.mtrl-sci", "Test Mtrl-Sci"),
    ("test.soft", "Test Soft"),
    ("test.stat-mech", "Test Mechanics"),
    ("test.str-el", "Test Electrons"),
    ("test.supr-con", "Test Superconductivity"),
    ("bad-arch.bad-cat", "Invalid Category"),
];

fn category(code: &str) -> Option<&'static str> {
    CATEGORIES.iter().find(|(k, _)| *k == code).map(|(_, v)| *v)
}

/// The tag for a category: `Archive - Field` for a sub-category whose archive is known.
fn tag(term: &str) -> Option<String> {
    let main = term.split('.').next().unwrap_or(term);
    match (main != term).then(|| category(main)).flatten() {
        // JavaScript writes `undefined` for an unknown sub-category of a known archive.
        Some(m) => Some(format!("{m} - {}", category(term).unwrap_or("undefined"))),
        None => category(term).map(str::to_string),
    }
}

/// The item for an arXiv id (with or without its version), after the search translator's
/// clean-up; `None` when arXiv has no such paper.
pub fn search(l: &mut Lookup, id: &str) -> Option<Item> {
    let body = l.get(&format!("https://export.arxiv.org/api/query?id_list={}&max_results=1", encode_uri_component(id)), "application/atom+xml")?;
    let doc = match xml::parse(&body) {
        Ok(d) => d,
        Err(e) => {
            l.note_rejected(format!("arXiv: {e}"));
            return None;
        }
    };
    let feed = doc.root_element();
    let entry = feed.children().find(|n| n.is_element() && n.tag_name().name() == "entry")?;
    let versioned = first_text(entry, "id");
    // An id arXiv refuses comes back as an entry too, `…/api/errors#…` titled `Error`: not a
    // paper (Zotero's translator throws there).
    if !versioned.contains("/abs/") {
        l.note_rejected(format!("arXiv refused {id}: {}", trim_internal(&first_text(entry, "summary"))));
        return None;
    }
    let mut item = Item::new("preprint");
    item.set("title", Some(trim_internal(&first_text(entry, "title"))));
    item.set("date", str_to_iso(&first_text(entry, "updated")));
    for author in entry.children().filter(|n| n.is_element() && n.tag_name().name() == "author") {
        for name in author.children().filter(|n| n.is_element() && n.tag_name().name() == "name") {
            item.creators.push(clean_author(&xml::text(name), "author", false));
        }
    }
    item.set("abstractNote", Some(trim_internal(&first_text(entry, "summary"))));
    for c in entry.descendants().filter(|n| n.is_element() && n.tag_name().name() == "category") {
        if let Some(t) = c.attribute("term").and_then(tag) {
            item.tags.push(t);
        }
    }
    // The first `vN` in the URL goes (`…/abs/1706.03762v7` → `…/abs/1706.03762`).
    let url = remove_first_version(&versioned);
    let doi = first_text(entry, "doi");
    if !doi.is_empty() {
        item.set("DOI", Some(doi.clone()));
    }
    item.set("url", Some(url.clone()));
    let article = url.split_once("/abs/").map(|(_, a)| a.to_string()).unwrap_or_default();
    let field = first(entry, "primary_category").and_then(|n| n.attribute("term")).filter(|t| !t.is_empty());
    let extra = if article.contains('/') {
        format!("arXiv:{article}")
    } else if let Some(f) = field {
        format!("arXiv:{article} [{f}]")
    } else {
        format!("arXiv:{article}")
    };
    item.set("extra", Some(extra));
    if !doi.is_empty() {
        // The published version: its type and where it appeared (DOI Content Negotiation as a
        // child translator). If that fails the preprint is kept as it is.
        if let Some(p) = super::doi::search(l, &doi, true) {
            item.item_type.clone_from(&p.item_type);
            for f in ["volume", "issue", "pages", "date", "ISSN"] {
                item.set(f, p.get(f));
            }
            if p.has("publicationTitle") {
                item.set("publicationTitle", p.get("publicationTitle"));
                item.set("journalAbbreviation", p.get("journalAbbreviation"));
            }
        }
    } else {
        item.set("publisher", Some("arXiv"));
        item.set("number", Some(format!("arXiv:{article}")));
        // arXiv gives every paper a DOI of its own (since 2022, retroactively).
        item.set("DOI", Some(format!("10.48550/arXiv.{article}")));
        item.set("archiveID", Some(format!("arXiv:{article}")));
    }
    item.search_done();
    Some(item)
}

fn remove_first_version(s: &str) -> String {
    for (i, _) in s.match_indices('v') {
        let Some((head, tail)) = s.split_at_checked(i) else { continue };
        let after = tail.strip_prefix('v').unwrap_or(tail);
        let rest = after.trim_start_matches(|c: char| c.is_ascii_digit());
        if rest.len() < after.len() {
            return format!("{head}{rest}");
        }
    }
    s.to_string()
}
