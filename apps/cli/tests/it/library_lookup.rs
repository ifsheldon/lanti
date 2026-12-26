//! `lib add <identifier>` end to end through the resolver itself (spec 16): the services'
//! replies, recorded once, served by the fake at the HTTP level (`LANTI_NET_FAKE`, `http/`), and
//! each checked against the `ref.bib` the project ends up with. These replies are what Zotero's
//! translators were measured against: the entries are what Zotero's BibTeX export wrote for them.

use super::library::project;
use serde_json::Value;
use std::path::PathBuf;
use std::process::Command;

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/lookup");

struct Env {
    p: PathBuf,
    root: PathBuf,
    fake: PathBuf,
}

fn env(name: &str) -> Env {
    let (p, root) = project(&format!("lookup-{name}"));
    let fake = p.parent().unwrap().join("fake");
    std::fs::create_dir_all(&fake).unwrap();
    Env { p, root, fake }
}

impl Env {
    /// A recorded reply served for `url` (as the resolver sends it, after `https://`).
    fn can(&self, url: &str, fixture: &str) {
        let f = self.fake.join("http").join(url.replacen('?', "%3F", 1));
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::copy(format!("{FIXTURES}/{fixture}"), f).unwrap();
    }

    /// A reply written here, served for `url`.
    fn reply(&self, url: &str, body: &str) {
        let f = self.fake.join("http").join(url.replacen('?', "%3F", 1));
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(f, body).unwrap();
    }

    /// `lib add ID --json`: its one result and the exit status.
    fn add(&self, id: &str) -> (Value, i32) {
        let o = Command::new(crate::common::bin())
            .args(["lib", "add", id, "--json"])
            .current_dir(&self.p)
            .env("RUNE_DIRS_ROOT", &self.root)
            .env("LANTI_NET_FAKE", &self.fake)
            .output()
            .unwrap();
        let v: Value = serde_json::from_slice(&o.stdout).unwrap_or_else(|e| panic!("{e}: {}", String::from_utf8_lossy(&o.stderr)));
        (v["results"][0].clone(), o.status.code().unwrap())
    }

    /// `lib add ID`, which must succeed: the new item's `ref.bib`, its abstract cut to the
    /// first words (the rest is the service's text, passed through).
    fn bib(&self, id: &str) -> String {
        let (r, code) = self.add(id);
        assert_eq!(code, 0, "{r}");
        let bib = std::fs::read_to_string(self.p.join(r["path"].as_str().unwrap()).join("ref.bib")).unwrap();
        bib.lines()
            .map(|l| match l.strip_prefix("  abstract = {") {
                Some(a) => format!("  abstract = {{{}…", a.chars().take(40).collect::<String>()),
                None => l.to_string(),
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// The URLs the resolver asked for, and forget them.
    fn urls(&self) -> Vec<String> {
        let f = self.fake.join("log.jsonl");
        let text = std::fs::read_to_string(&f).unwrap_or_default();
        let _ = std::fs::remove_file(&f);
        text.lines().map(|l| serde_json::from_str::<Value>(l).unwrap()).filter(|c| c["call"] == "http").map(|c| c["url"].as_str().unwrap().to_string()).collect()
    }
}

#[test]
fn a_journal_doi_through_crossref() {
    let e = env("crossref");
    e.can("doi.org/10.1038%2Fnature14539", "doi-10.1038-nature14539.xml");
    assert_eq!(e.bib("10.1038/nature14539"),
        "@article{lecun2015deep,\n  author = {LeCun, Yann and Bengio, Yoshua and Hinton, Geoffrey},\n  title = {Deep learning},\n  journal = {Nature},\n  volume = {521},\n  number = {7553},\n  pages = {436--444},\n  year = {2015},\n  month = may,\n  issn = {0028-0836, 1476-4687},\n  doi = {10.1038/nature14539},\n  url = {https://www.nature.com/articles/nature14539},\n  language = {en},\n}"
    );
    assert_eq!(e.urls(), ["https://doi.org/10.1038%2Fnature14539"]);
}

#[test]
fn a_doi_through_datacite() {
    let e = env("datacite");
    e.can("doi.org/10.5281%2Fzenodo.2548653", "doi-10.5281-zenodo.2548653.json");
    assert_eq!(e.bib("10.5281/zenodo.2548653"),
        "@article{dube2015analysis,\n  author = {Dube, Zenzo Lusaba and Murahwe, Gloria Rosi},\n  title = {An analysis of corporate governance practices in government controlled versus private banking institutions in {Zimbabwe}},\n  year = {2015},\n  month = jan,\n  publisher = {Zenodo},\n  doi = {10.5281/ZENODO.2548653},\n  url = {https://zenodo.org/record/2548653},\n  language = {en},\n  keywords = {corporate governance, private banking},\n  abstract = {The significance of good corporate gover…\n  copyright = {Creative Commons Attribution 4.0 International, Open Access},\n}"
    );
}

/// A bug found: a program's "creators" were written as `collaborator`, a program having
/// programmers, and its key had no name in it.
#[test]
fn a_program_s_doi_names_its_authors() {
    let e = env("program");
    e.reply(
        "doi.org/10.9999%2Fyolo",
        r#"{"id":"https://doi.org/10.9999/yolo","doi":"10.9999/yolo","types":{"resourceTypeGeneral":"Software","schemaOrg":"SoftwareSourceCode"},"creators":[{"nameType":"Personal","givenName":"Glenn","familyName":"Jocher"}],"titles":[{"title":"YOLOv5"}],"publisher":"Zenodo","dates":[{"date":"2022","dateType":"Issued"}],"providerId": "x"}"#,
    );
    let bib = e.bib("10.9999/yolo");
    assert!(bib.starts_with("@software{jocher2022yolov5,\n  author = {Jocher, Glenn},\n"), "{bib}");
}

#[test]
fn an_arxiv_preprint_dated_by_its_first_version() {
    let e = env("arxiv");
    e.can("export.arxiv.org/api/query?id_list=1706.03762&max_results=1", "arxiv-1706.03762.xml");
    assert_eq!(e.bib("arXiv:1706.03762"),
        "@misc{vaswani2017attention,\n  author = {Vaswani, Ashish and Shazeer, Noam and Parmar, Niki and Uszkoreit, Jakob and Jones, Llion and Gomez, Aidan N. and Kaiser, Lukasz and Polosukhin, Illia},\n  title = {Attention {Is} {All} {You} {Need}},\n  year = {2017},\n  month = jun,\n  publisher = {arXiv},\n  doi = {10.48550/arXiv.1706.03762},\n  url = {http://arxiv.org/abs/1706.03762},\n  keywords = {Computer Science - Computation and Language, Computer Science - Machine Learning},\n  note = {arXiv:1706.03762 [cs.CL]},\n  abstract = {The dominant sequence transduction model…\n}"
    );
}

#[test]
fn an_arxiv_paper_with_a_published_doi_is_the_journal_article() {
    let e = env("arxiv-doi");
    e.can("export.arxiv.org/api/query?id_list=hep-th%2F9901001&max_results=1", "arxiv-hep-th-9901001.xml");
    e.can("doi.org/10.1143%2FPTP.101.1155", "doi-10.1143-PTP.101.1155.xml");
    assert_eq!(e.bib("hep-th/9901001"),
        "@article{imamura1999string,\n  author = {Imamura, Yosuke},\n  title = {String {Junctions} and {Their} {Duals} in {Heterotic} {String} {Theory}},\n  journal = {Progress of Theoretical Physics},\n  volume = {101},\n  number = {5},\n  pages = {1155--1164},\n  year = {1999},\n  month = may,\n  issn = {0033-068X, 1347-4081},\n  doi = {10.1143/PTP.101.1155},\n  url = {http://arxiv.org/abs/hep-th/9901001},\n  keywords = {High Energy Physics - Theory},\n  note = {arXiv:hep-th/9901001},\n  abstract = {We explicitly give the correspondence be…\n}"
    );
    assert_eq!(e.urls(), ["https://export.arxiv.org/api/query?id_list=hep-th%2F9901001&max_results=1", "https://doi.org/10.1143%2FPTP.101.1155"]);
}

#[test]
fn an_isbn_through_the_library_of_congress() {
    let e = env("isbn");
    e.can("lx2.loc.gov/sru/lcdb?operation=searchRetrieve&version=1.1&query=bath.ISBN=^9780262035613&maximumRecords=1", "loc-9780262035613.xml");
    assert_eq!(e.bib("978-0-262-03561-3"),
        "@book{goodfellow2016deep,\n  author = {Goodfellow, Ian and Bengio, Yoshua and Courville, Aaron},\n  title = {Deep learning},\n  series = {Adaptive computation and machine learning},\n  year = {2016},\n  publisher = {The MIT Press},\n  address = {Cambridge, Massachusetts},\n  isbn = {9780262035613},\n  keywords = {Machine learning},\n}"
    );
}

/// The catalogues are asked in Zotero's order, each only for the ISBNs it takes: a Polish book
/// the Library of Congress and the BnF don't have comes from the National Library of Poland
/// (LIBRIS, between them, takes only Swedish ISBNs).
#[test]
fn an_isbn_found_by_a_later_catalogue() {
    let e = env("isbn-later");
    e.can("lx2.loc.gov/sru/lcdb?operation=searchRetrieve&version=1.1&query=bath.ISBN=^8301136545&maximumRecords=1", "loc-8301136545.xml");
    e.can("catalogue.bnf.fr/api/SRU?version=1.2&operation=searchRetrieve&query=bib.isbn%20all%20%228301136545%22", "bnf-8301136545.xml");
    e.can("data.bn.org.pl/api/institutions/bibs.marcxml?isbnIssn=8301136545", "poland-8301136545.xml");
    assert_eq!(
        e.bib("83-01-13654-5"),
        "@book{bielanski2002podstawy,\n  author = {Bielański, Adam},\n  title = {Podstawy chemii nieorganicznej},\n  edition = {Wyd. 5 zm. i popr},\n  year = {2002},\n  publisher = {Wydaw. Naukowe PWN},\n  address = {Warszawa},\n  isbn = {9788301136543},\n  language = {pol},\n  keywords = {Chemia nieorganiczna, Chemistry, Inorganic, Chemia nieorganiczna, Podręcznik},\n}"
    );
    assert_eq!(
        e.urls(),
        [
            "https://lx2.loc.gov/sru/lcdb?operation=searchRetrieve&version=1.1&query=bath.ISBN=^8301136545&maximumRecords=1",
            "https://catalogue.bnf.fr/api/SRU?version=1.2&operation=searchRetrieve&query=bib.isbn%20all%20%228301136545%22",
            "https://data.bn.org.pl/api/institutions/bibs.marcxml?isbnIssn=8301136545",
        ]
    );
}

#[test]
fn a_doi_nobody_knows_is_not_found() {
    let e = env("nonexistent");
    let (r, code) = e.add("10.1038/nonexistent-doi-zz9");
    assert_eq!((r["status"].as_str(), r["error"]["code"].as_str(), code), (Some("failed"), Some("not_found"), 1), "{r}");
    assert_eq!(e.urls(), ["https://doi.org/10.1038%2Fnonexistent-doi-zz9"]);
    assert!(!e.p.join("refs").exists() || std::fs::read_dir(e.p.join("refs")).unwrap().next().is_none());
}

/// A reply that declares an XML entity is refused, not expanded: one big entity referenced a few
/// thousand times took half a minute and gigabytes (a security finding). This one is small.
#[test]
fn a_reply_declaring_xml_entities_is_rejected() {
    let e = env("entities");
    let refs = "&a;".repeat(50);
    e.reply(
        "export.arxiv.org/api/query?id_list=1706.03762&max_results=1",
        &format!("<?xml version=\"1.0\"?>\n<!DOCTYPE feed [<!ENTITY a \"{}\">]>\n<feed xmlns=\"http://www.w3.org/2005/Atom\"><entry><id>http://arxiv.org/abs/1706.03762v1</id><title>{refs}</title><updated>2017-06-12T17:57:34Z</updated><author><name>Ann Smith</name></author></entry></feed>\n", "Attention is all you need. ".repeat(4)),
    );
    let (r, code) = e.add("arXiv:1706.03762");
    assert_eq!((r["error"]["code"].as_str(), code), (Some("rejected"), 8), "{r}");
    assert!(!e.p.join("refs").exists() || std::fs::read_dir(e.p.join("refs")).unwrap().next().is_none());
}

/// A brace in a URL or an identifier from a reply can't close its BibTeX field and add others
/// (a security finding: a DataCite URL forged an `eprint`, and that arXiv paper was then refused
/// as a duplicate).
#[test]
fn a_reply_cannot_inject_bibtex_fields() {
    let e = env("inject");
    e.reply(
        "doi.org/10.9999%2Finj",
        r#"{"id":"https://doi.org/10.9999/inj","doi":"10.9999/inj","url":"https://example.org/x}, eprint = {1706.03762}, archiveprefix = {arXiv","types":{"resourceTypeGeneral":"Text","citeproc":"article-journal"},"creators":[{"nameType":"Personal","givenName":"Ann","familyName":"Smith"}],"titles":[{"title":"Some dataset"}],"publisher":"Zenodo","publicationYear":2020,"dates":[{"date":"2020","dateType":"Issued"}],"providerId": "x"}"#,
    );
    let bib = e.bib("10.9999/inj");
    assert!(!bib.contains("\n  eprint") && !bib.contains("\n  archiveprefix"), "{bib}");
    assert!(bib.contains("url = {https://example.org/x%7D, eprint = %7B1706.03762%7D, archiveprefix = %7BarXiv}"), "{bib}");
}

/// An id arXiv refuses comes back as an entry titled `Error`: a rejected lookup, not an item.
#[test]
fn an_arxiv_error_entry_is_not_a_paper() {
    let e = env("arxiv-error");
    e.reply(
        "export.arxiv.org/api/query?id_list=1706.12345&max_results=1",
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<feed xmlns=\"http://www.w3.org/2005/Atom\"><entry><id>http://arxiv.org/api/errors#incorrect_id_format_for_1706.12345</id><title>Error</title><summary>incorrect id format for 1706.12345</summary><updated>2026-12-20T00:00:00-05:00</updated><author><name>arXiv api core</name></author></entry></feed>\n",
    );
    let (r, code) = e.add("arXiv:1706.12345");
    assert_eq!((r["error"]["code"].as_str(), code), (Some("rejected"), 8), "{r}");
    assert!(r["error"]["message"].as_str().unwrap().contains("incorrect id format"), "{r}");
}
