//! `lib add` and `lib fetch` end to end (spec 16): a temporary project, the real binary, and the
//! network replaced by the fake (`LANTI_NET_FAKE`): canned replies written inline into a folder,
//! and the fake's log of what was asked. No network, no waiting.

use super::library::{project, put, snapshot};
use lopdf::{Document, Object, Stream, dictionary};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

struct Env {
    /// The project.
    p: PathBuf,
    root: PathBuf,
    fake: PathBuf,
}

fn env(name: &str) -> Env {
    let (p, root) = project(&format!("ingest-{name}"));
    let fake = p.parent().unwrap().join("fake");
    std::fs::create_dir_all(&fake).unwrap();
    Env { p, root, fake }
}

impl Env {
    fn run(&self, args: &[&str], stdin: Option<&[u8]>) -> Output {
        use std::io::Write;
        let mut c = Command::new(crate::common::bin())
            .arg("lib")
            .args(args)
            .current_dir(&self.p)
            .env("RUNE_DIRS_ROOT", &self.root)
            .env("LANTI_NET_FAKE", &self.fake)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut input = c.stdin.take().unwrap();
        input.write_all(stdin.unwrap_or_default()).unwrap();
        drop(input);
        c.wait_with_output().unwrap()
    }

    /// `lib ARGS --json`: the report and the exit status.
    fn json(&self, args: &[&str], stdin: Option<&[u8]>) -> (Value, i32) {
        let o = self.run(&[args, &["--json"]].concat(), stdin);
        let v = serde_json::from_slice(&o.stdout).unwrap_or_else(|e| panic!("{args:?}: {e}: {} / {}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)));
        (v, o.status.code().unwrap())
    }

    /// `lib add ARGS --json`, which must succeed: its one result.
    fn added(&self, args: &[&str]) -> Value {
        let (v, code) = self.json(&[&["add"], args].concat(), None);
        assert_eq!(code, 0, "{v}");
        assert_eq!(v["results"].as_array().unwrap().len(), 1, "{v}");
        v["results"][0].clone()
    }

    /// `lib add ARGS --json`, which must fail: its one result and the exit status.
    fn refused(&self, args: &[&str]) -> (Value, i32) {
        let (v, code) = self.json(&[&["add"], args].concat(), None);
        assert_ne!(code, 0, "{v}");
        (v["results"][0].clone(), code)
    }

    /// A canned reply.
    fn can(&self, rel: &str, bytes: &[u8]) {
        let f = self.fake.join(rel);
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(f, bytes).unwrap();
    }

    /// The calls the fake answered, and forget them.
    fn calls(&self) -> Vec<Value> {
        let f = self.fake.join("log.jsonl");
        let text = std::fs::read_to_string(&f).unwrap_or_default();
        let _ = std::fs::remove_file(&f);
        text.lines().map(|l| serde_json::from_str(l).unwrap()).collect()
    }

    fn read(&self, rel: &str) -> String {
        std::fs::read_to_string(self.p.join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
    }

    /// The files of an item folder, by name.
    fn files(&self, rel: &str) -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(self.p.join(rel)).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
        v.sort();
        v
    }
}

/// A one-page PDF with these lines of text (each test's own, so their hashes differ).
pub fn paper(dir: &Path, name: &str, lines: &[&str]) -> PathBuf {
    stamped(dir, name, lines, None)
}

/// [`paper`], with arXiv's stamp set as arXiv sets it: 20 pt, turned to read up the left margin.
pub fn stamped(dir: &Path, name: &str, lines: &[&str], stamp: Option<&str>) -> PathBuf {
    let mut doc = Document::with_version("1.7");
    let pages = doc.new_object_id();
    let font = doc.add_object(dictionary! { "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica-Bold", "Encoding" => "WinAnsiEncoding" });
    let mut s = String::new();
    for (i, l) in lines.iter().enumerate() {
        s.push_str(&format!("BT /F1 {} Tf 72 {} Td ({l}) Tj ET\n", if i == 0 { 18 } else { 11 }, 700 - 30 * i));
    }
    if let Some(t) = stamp {
        s.push_str(&format!("BT /F1 20 Tf 0 1 -1 0 32 210 Tm ({t}) Tj ET\n"));
    }
    let content = doc.add_object(Stream::new(dictionary! {}, s.into_bytes()));
    let page = doc.add_object(dictionary! { "Type" => "Page", "Parent" => pages, "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()], "Contents" => content, "Resources" => dictionary! { "Font" => dictionary! { "F1" => font } } });
    doc.objects.insert(pages, Object::Dictionary(dictionary! { "Type" => "Pages", "Count" => 1, "Kids" => vec![page.into()] }));
    let catalog = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages });
    doc.trailer.set("Root", catalog);
    let path = dir.join(name);
    doc.save(&path).unwrap();
    path
}

fn hash(bytes: &[u8]) -> String {
    format!("blake3:{}", blake3::hash(bytes).to_hex())
}

const ATTENTION_BIB: &str = "@misc{vaswani_attention_2017,\n\ttitle = {Attention {Is} {All} {You} {Need}},\n\turl = {http://arxiv.org/abs/1706.03762},\n\tdoi = {10.48550/arXiv.1706.03762},\n\tauthor = {Vaswani, Ashish and Shazeer, Noam},\n\tyear = {2017},\n\tnote = {arXiv:1706.03762 [cs.CL]},\n}\n";
const LECUN_BIB: &str = "@article{lecun_deep_2015,\n\ttitle = {Deep learning},\n\tvolume = {521},\n\tdoi = {10.1038/nature14539},\n\tjournal = {Nature},\n\tauthor = {LeCun, Yann and Bengio, Yoshua and Hinton, Geoffrey},\n\tyear = {2015},\n}\n";
const VIT_BIB: &str = "@misc{dosovitskiy_image_2020,\n\ttitle = {An {Image} is {Worth} 16x16 {Words}},\n\tdoi = {10.48550/arXiv.2010.11929},\n\tauthor = {Dosovitskiy, Alexey and Beyer, Lucas},\n\tyear = {2020},\n}\n";

#[test]
fn add_a_pdf_recognised_and_resolved() {
    let e = env("pdf");
    let src = paper(e.p.parent().unwrap(), "paper.pdf", &["Attention Is All You Need", "Ashish Vaswani, Noam Shazeer"]);
    let original = std::fs::read(&src).unwrap();
    e.can("recognize/paper.pdf.json", br#"{"arxiv":"1706.03762","language":"en"}"#);
    e.can("resolve/arxiv/1706.03762.bib", ATTENTION_BIB.as_bytes());
    let r = e.added(&[src.to_str().unwrap(), "--collection", "nlp/transformers", "--tag", "nlp", "--tag", "attention"]);
    assert_eq!(r["status"], "added");
    assert_eq!(r["key"], "vaswani2017attention");
    assert_eq!(r["path"], "refs/nlp/transformers/vaswani2017attention");
    assert_eq!(r["resolved"], json!({"kind": "arxiv", "value": "1706.03762"}));
    assert!(r.get("incomplete").is_none(), "{r}");
    let dir = "refs/nlp/transformers/vaswani2017attention";
    assert_eq!(e.files(dir), ["lock.toml", "metadata.toml", "ref.bib", "vaswani2017attention.pdf"]);
    // The PDF copied byte for byte; the original where it was, unchanged.
    assert_eq!(std::fs::read(e.p.join(dir).join("vaswani2017attention.pdf")).unwrap(), original);
    assert_eq!(std::fs::read(&src).unwrap(), original);
    // ref.bib in the canonical form under the folder's name (the resolver's key dropped), the
    // recogniser's language filling what the source lacked.
    assert_eq!(
        e.read(&format!("{dir}/ref.bib")),
        "@misc{vaswani2017attention,\n  author = {Vaswani, Ashish and Shazeer, Noam},\n  title = {Attention {Is} {All} {You} {Need}},\n  year = {2017},\n  doi = {10.48550/arXiv.1706.03762},\n  url = {http://arxiv.org/abs/1706.03762},\n  language = {en},\n  note = {arXiv:1706.03762 [cs.CL]},\n}\n"
    );
    let meta = e.read(&format!("{dir}/metadata.toml"));
    assert!(meta.starts_with("tags = [\"attention\", \"nlp\"]\ntrack = []\nadded = 20"), "{meta}");
    assert!(!meta.contains("incomplete"), "{meta}");
    assert_eq!(e.read(&format!("{dir}/lock.toml")), format!("[[file]]\nname = \"vaswani2017attention.pdf\"\nhash = \"{}\"\n", hash(&original)));
    // What the recogniser was sent: the file name, the page count, the words by line.
    let calls = e.calls();
    assert_eq!(calls.iter().map(|c| c["call"].as_str().unwrap()).collect::<Vec<_>>(), ["recognize", "resolve"]);
    let req = &calls[0]["request"];
    assert_eq!((req["fileName"].as_str(), req["totalPages"].as_u64()), (Some("paper.pdf"), Some(1)));
    let page = &req["pages"][0];
    assert_eq!((page[0].as_u64(), page[1].as_u64()), (Some(612), Some(792)));
    let lines = page[2][0][0][0][4].as_array().unwrap();
    let words: Vec<&str> = lines[1][0].as_array().unwrap().iter().map(|w| w[13].as_str().unwrap()).collect();
    assert_eq!(words, ["Ashish", "Vaswani", ",", "Noam", "Shazeer"]);
    let w = &lines[0][0][0];
    assert_eq!((w[4].as_u64(), w[9].as_u64(), w[13].as_str()), (Some(18), Some(1), Some("Attention")), "{w}");
    assert_eq!(calls[1], json!({"call": "resolve", "kind": "arxiv", "id": "1706.03762"}));
    // The new item reads as any other.
    let (shown, _) = e.json(&["show", "vaswani2017attention"], None);
    assert_eq!(shown["incomplete"], false);
    assert_eq!(shown["tags"], json!(["attention", "nlp"]));
}

/// A book of one chapter, whose package has `meta` in it.
fn book(dir: &Path, name: &str, meta: &str, chapter: &str) -> PathBuf {
    use std::io::Write;
    let path = dir.join(name);
    let mut z = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
    let xhtml = |body: &str| format!("<html xmlns=\"http://www.w3.org/1999/xhtml\" xmlns:epub=\"http://www.idpf.org/2007/ops\"><head><title>t</title></head><body>{body}</body></html>");
    for (name, text) in [
        ("mimetype", "application/epub+zip".to_string()),
        ("META-INF/container.xml", "<container version=\"1.0\" xmlns=\"urn:oasis:names:tc:opendocument:xmlns:container\"><rootfiles><rootfile full-path=\"c.opf\" media-type=\"application/oebps-package+xml\"/></rootfiles></container>".to_string()),
        ("c.opf", format!("<package xmlns=\"http://www.idpf.org/2007/opf\" version=\"3.0\" unique-identifier=\"i\"><metadata xmlns:dc=\"http://purl.org/dc/elements/1.1/\">{meta}</metadata><manifest><item id=\"n\" href=\"n.xhtml\" media-type=\"application/xhtml+xml\" properties=\"nav\"/><item id=\"a\" href=\"a.xhtml\" media-type=\"application/xhtml+xml\"/></manifest><spine><itemref idref=\"a\"/></spine></package>")),
        ("n.xhtml", xhtml("<nav epub:type=\"toc\"><ol><li><a href=\"a.xhtml\">One</a></li></ol></nav>")),
        ("a.xhtml", xhtml(chapter)),
    ] {
        z.start_file(name, zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored)).unwrap();
        z.write_all(text.as_bytes()).unwrap();
    }
    z.finish().unwrap();
    path
}

/// A book says what it is: nobody is asked to recognise it, its ISBN is looked up, and one that no
/// catalogue has is complete as it is. It stands beside the PDF of the same work, which opens first.
#[test]
fn add_books() {
    let e = env("books");
    let at = e.p.parent().unwrap();
    e.can("resolve/isbn/9780262035613.bib", b"@book{x, title = {Deep learning}, author = {Goodfellow, Ian}, year = {2016}, isbn = {9780262035613}}");
    let known = book(at, "known.epub", "<dc:identifier id=\"i\">urn:uuid:1</dc:identifier><dc:title>Deep Learning</dc:title><dc:language>en</dc:language>", "<p>ISBN 978-3-030-12345-4 (hardcover)</p><p>ISBN 978-0-262-03561-3 (eBook)</p>");
    let r = e.added(&[known.to_str().unwrap()]);
    assert_eq!((r["key"].as_str(), &r["resolved"]), (Some("goodfellow2016deep"), &json!({"kind": "isbn", "value": "9780262035613"})), "{r}");
    assert_eq!(e.files("refs/goodfellow2016deep"), ["goodfellow2016deep.epub", "lock.toml", "metadata.toml", "ref.bib"]);
    assert_eq!(e.calls().len(), 1);
    let own = book(at, "own.epub", "<dc:identifier id=\"i\">urn:uuid:2</dc:identifier><dc:title>Measures &amp; Means</dc:title><dc:creator>Ada Example</dc:creator><dc:date>2021-03-04</dc:date>", "<p>One.</p>");
    let r = e.added(&[own.to_str().unwrap()]);
    assert!(r.get("incomplete").is_none(), "{r}");
    assert_eq!(e.read("refs/example2021measures/ref.bib"), "@book{example2021measures,\n  author = {Example, Ada},\n  title = {Measures \\& Means},\n  year = {2021},\n}\n");
    assert!(e.calls().is_empty());

    let pdf = paper(at, "deep.pdf", &["Deep Learning"]);
    e.added(&[pdf.to_str().unwrap(), "--to", "goodfellow2016deep"]);
    let (r, _) = e.refused(&[own.to_str().unwrap(), "--to", "goodfellow2016deep", "--force"]);
    assert_eq!(r["error"]["code"], "key_exists", "{r}");
    let (shown, _) = e.json(&["show", "goodfellow2016deep"], None);
    let files: Vec<_> = shown["attachments"].as_array().unwrap().iter().map(|a| (a["name"].as_str().unwrap(), a["primary"].as_bool().unwrap_or_default())).collect();
    assert_eq!(files, [("goodfellow2016deep.epub", false), ("goodfellow2016deep.pdf", true)], "{shown}");
}

#[test]
fn add_by_doi_and_by_arxiv_id() {
    let e = env("ids");
    e.can("resolve/doi/10.1038/nature14539.bib", LECUN_BIB.as_bytes());
    let r = e.added(&["https://doi.org/10.1038/NATURE14539"]);
    assert_eq!((r["key"].as_str(), r["path"].as_str()), (Some("lecun2015deep"), Some("refs/lecun2015deep")));
    // A DOI: no PDF hunted for, no attachment, no lock file.
    assert_eq!(e.files("refs/lecun2015deep"), ["metadata.toml", "ref.bib"]);
    assert!(e.read("refs/lecun2015deep/ref.bib").starts_with("@article{lecun2015deep,\n  author = {LeCun, Yann and Bengio, Yoshua and Hinton, Geoffrey},\n"));
    assert_eq!(e.calls().iter().map(|c| c["call"].as_str().unwrap()).collect::<Vec<_>>(), ["resolve"]);

    // arXiv: the PDF downloaded, its version (as the server names the file) pinned in the URL.
    let pdf = std::fs::read(paper(e.p.parent().unwrap(), "vit.pdf", &["An Image is Worth 16x16 Words"])).unwrap();
    e.can("resolve/arxiv/2010.11929.bib", VIT_BIB.as_bytes());
    e.can("download/arxiv.org/pdf/2010.11929", &pdf);
    e.can("download/arxiv.org/pdf/2010.11929.filename", b"2010.11929v2.pdf");
    let r = e.added(&["arXiv:2010.11929"]);
    assert_eq!(r["key"], "dosovitskiy2020image");
    assert_eq!(r["attachment"], json!({"name": "dosovitskiy2020image.pdf", "hash": hash(&pdf), "url": "https://arxiv.org/pdf/2010.11929v2"}));
    assert_eq!(std::fs::read(e.p.join("refs/dosovitskiy2020image/dosovitskiy2020image.pdf")).unwrap(), pdf);
    assert_eq!(e.read("refs/dosovitskiy2020image/lock.toml"), format!("[[file]]\nname = \"dosovitskiy2020image.pdf\"\nhash = \"{}\"\nurl = \"https://arxiv.org/pdf/2010.11929v2\"\n", hash(&pdf)));
    let calls = e.calls();
    assert_eq!(calls[1], json!({"call": "download", "url": "https://arxiv.org/pdf/2010.11929"}));
    // An old-style id: the served name has no slash, and still pins the version.
    let old = std::fs::read(paper(e.p.parent().unwrap(), "junctions.pdf", &["String Junctions"])).unwrap();
    e.can("resolve/arxiv/hep-th/9901001.bib", b"@article{x, author = {Imamura, Yosuke}, title = {String Junctions}, year = 1999}");
    e.can("download/arxiv.org/pdf/hep-th/9901001", &old);
    e.can("download/arxiv.org/pdf/hep-th/9901001.filename", b"hep-th9901001v1.pdf");
    assert_eq!(e.added(&["hep-th/9901001"])["attachment"]["url"], "https://arxiv.org/pdf/hep-th/9901001v1");
    e.calls();

    // An arXiv paper whose PDF can't be downloaded: the item, and its URL in the lock for `fetch`.
    e.can("resolve/arxiv/1706.03762.bib", ATTENTION_BIB.as_bytes());
    let r = e.added(&["https://arxiv.org/abs/1706.03762"]);
    assert!(r["download_failed"].as_str().unwrap().contains("404"), "{r}");
    assert_eq!(e.files("refs/vaswani2017attention"), ["lock.toml", "metadata.toml", "ref.bib"]);
    assert_eq!(e.read("refs/vaswani2017attention/lock.toml"), "[[file]]\nname = \"vaswani2017attention.pdf\"\nurl = \"https://arxiv.org/pdf/1706.03762\"\n");

    // A PDF's URL: downloaded, recognised under the server's file name, its URL in the lock.
    let preprint = std::fs::read(paper(e.p.parent().unwrap(), "x.pdf", &["A preprint from somewhere"])).unwrap();
    e.can("download/example.org/papers/x.pdf", &preprint);
    e.calls();
    let r = e.added(&["https://example.org/papers/x.pdf?download=1"]);
    assert_eq!((r["key"].as_str(), r["incomplete"]["reason"].as_str()), (Some("x"), Some("unrecognized")));
    assert_eq!(r["attachment"], json!({"name": "x.pdf", "hash": hash(&preprint), "url": "https://example.org/papers/x.pdf?download=1"}));
    assert_eq!(std::fs::read(e.p.join("refs/x/x.pdf")).unwrap(), preprint);
    assert_eq!(e.calls()[1]["request"]["fileName"], "x.pdf");

    // Not found, and nothing written.
    let before = snapshot(&e.p);
    let (r, code) = e.refused(&["10.9999/nothing"]);
    assert_eq!((r["status"].as_str(), r["error"]["code"].as_str(), code), (Some("failed"), Some("not_found"), 1));
    assert_eq!(snapshot(&e.p), before);
}

#[test]
fn a_pdf_given_to_an_item_without_one() {
    let e = env("to");
    e.can("resolve/doi/10.1038/nature14539.bib", LECUN_BIB.as_bytes());
    e.added(&["10.1038/nature14539"]);
    e.calls();
    let a = paper(e.p.parent().unwrap(), "deep.pdf", &["Deep learning"]);
    let r = e.added(&[a.to_str().unwrap(), "--to", "lecun2015deep"]);
    assert_eq!((r["status"].as_str(), r["key"].as_str()), (Some("attached"), Some("lecun2015deep")));
    // Copied under the key, its hash locked; the entry untouched, nothing asked of the network.
    let bytes = std::fs::read(&a).unwrap();
    assert_eq!(std::fs::read(e.p.join("refs/lecun2015deep/lecun2015deep.pdf")).unwrap(), bytes);
    assert_eq!(e.read("refs/lecun2015deep/lock.toml"), format!("[[file]]\nname = \"lecun2015deep.pdf\"\nhash = \"{}\"\n", hash(&bytes)));
    assert!(e.calls().is_empty());
    // It has one now: another is refused and nothing changes.
    let before = snapshot(&e.p);
    let b = paper(e.p.parent().unwrap(), "other.pdf", &["Something else"]);
    let (r, code) = e.refused(&[b.to_str().unwrap(), "--to", "lecun2015deep"]);
    assert_eq!((r["error"]["code"].as_str(), code), (Some("key_exists"), 2));
    assert_eq!(snapshot(&e.p), before);
    // Whatever it is called.
    let dir = e.p.join("refs/lecun2015deep");
    std::fs::rename(dir.join("lecun2015deep.pdf"), dir.join("paper.pdf")).unwrap();
    std::fs::remove_file(dir.join("lock.toml")).unwrap();
    let (r, _) = e.refused(&[b.to_str().unwrap(), "--to", "lecun2015deep"]);
    assert_eq!(r["error"]["code"], "key_exists");
    assert_eq!(e.files("refs/lecun2015deep"), ["metadata.toml", "paper.pdf", "ref.bib"]);
}

#[test]
fn add_bibtex_from_stdin() {
    let e = env("bib");
    let text = "@string{acl = {Proceedings of ACL}}\n@inproceedings{smith2020graphs,\n  author = {Smith, Jane},\n  title = {Graphs},\n  booktitle = acl,\n  year = 2020,\n}\n\n@book{Doe:2019,\n  author = {Doe, John},\n  title = {The Art of Things},\n  year = {2019},\n  isbn = {978-0-262-03561-3},\n}\n";
    let (v, code) = e.json(&["add", "-", "--tag", "imported"], Some(text.as_bytes()));
    assert_eq!(code, 0, "{v}");
    assert_eq!((v["added"].as_u64(), v["failed"].as_u64()), (Some(2), Some(0)));
    // A valid, free key the person gave stays (it may be cited already); one that isn't valid is made.
    let keys: Vec<&str> = v["results"].as_array().unwrap().iter().map(|r| r["key"].as_str().unwrap()).collect();
    assert_eq!(keys, ["smith2020graphs", "doe2019art"]);
    assert_eq!(e.read("refs/smith2020graphs/ref.bib"), "@inproceedings{smith2020graphs,\n  author = {Smith, Jane},\n  title = {Graphs},\n  booktitle = {Proceedings of ACL},\n  year = {2020},\n}\n");
    assert_eq!(e.files("refs/doe2019art"), ["metadata.toml", "ref.bib"]);
    assert!(e.read("refs/doe2019art/metadata.toml").starts_with("tags = [\"imported\"]\n"));
    // BibTeX needs no network.
    assert!(e.calls().is_empty());
}

/// `lib add FILE --json` for a reference file written beside the project: the report and the
/// exit status.
fn add_file(e: &Env, name: &str, bytes: &[u8], args: &[&str]) -> (Value, i32) {
    let f = e.p.parent().unwrap().join(name);
    std::fs::write(&f, bytes).unwrap();
    e.json(&[&["add", f.to_str().unwrap()], args].concat(), None)
}

/// The status of each result, in order.
fn statuses(v: &Value) -> Vec<&str> {
    v["results"].as_array().unwrap().iter().map(|r| r["status"].as_str().unwrap()).collect()
}

#[test]
fn add_ris_records() {
    let e = env("ris");
    // Read by its content (no `.ris`); a record with nothing in it fails alone.
    let ris = "TY  - JOUR\nAU  - Vaswani, Ashish\nAU  - Shazeer, Noam\nTI  - Attention is all you need\nT2  - Advances in Neural Information Processing Systems\nPY  - 2017\nSP  - 5998\nEP  - 6008\nDO  - 10.5555/3295222.3295349\nKW  - transformers\nN1  - Read section 3 first.\nAB  - The dominant models are\nrecurrent.\nER  - \n\nTY  - JOUR\nER  - \n";
    let (v, code) = add_file(&e, "export.txt", ris.as_bytes(), &["--collection", "imports", "--tag", "imported"]);
    assert_eq!((statuses(&v), code), (vec!["added", "failed"], 4), "{v}");
    assert_eq!(v["results"][1]["input"].as_str().map(|s| s.ends_with("export.txt#2")), Some(true));
    assert_eq!(
        e.read("refs/imports/vaswani2017attention/ref.bib"),
        "@article{vaswani2017attention,\n  author = {Vaswani, Ashish and Shazeer, Noam},\n  title = {Attention is all you need},\n  journal = {Advances in Neural Information Processing Systems},\n  pages = {5998--6008},\n  year = {2017},\n  doi = {10.5555/3295222.3295349},\n  keywords = {transformers},\n  abstract = {The dominant models are recurrent.},\n  annote = {Read section 3 first.},\n}\n"
    );
    assert!(e.read("refs/imports/vaswani2017attention/metadata.toml").starts_with("tags = [\"imported\"]\n"));
    // The same record again is a duplicate, as it is from a .bib.
    let (v, code) = add_file(&e, "again.ris", ris.as_bytes(), &[]);
    assert_eq!((statuses(&v)[0], v["results"][0]["existing"]["rule"].as_str(), code), ("duplicate", Some("doi"), 1), "{v}");
    assert!(e.calls().is_empty());
}

#[test]
fn add_endnote_tagged_chinese() {
    let e = env("refer");
    // As CNKI exports it: a byte-order mark, CRLF, one-field Chinese names.
    let enw = "\u{feff}%0 Journal Article\r\n%A 张三\r\n%A 李四\r\n%+ 北京大学信息管理系,北京,100871\r\n%T 基于深度学习的中文文献识别研究\r\n%J 情报学报\r\n%D 2020\r\n%V 39\r\n%N 05\r\n%K 深度学习;文献识别\r\n%P 512-520\r\n%W CNKI\r\n";
    let (v, code) = add_file(&e, "cnki.enw", enw.as_bytes(), &[]);
    assert_eq!((statuses(&v), code), (vec!["added"], 0), "{v}");
    assert_eq!(
        e.read("refs/zhang2020jiyu/ref.bib"),
        "@article{zhang2020jiyu,\n  author = {张三 and 李四},\n  title = {基于深度学习的中文文献识别研究},\n  journal = {情报学报},\n  volume = {39},\n  number = {05},\n  pages = {512--520},\n  year = {2020},\n  keywords = {深度学习;文献识别},\n}\n"
    );
    // Not UTF-8: refused with why, never read as mojibake.
    let gb: Vec<u8> = [&b"%0 Journal Article\n%A "[..], &[0xcd, 0xf5, 0xce, 0xe5], b"\n%D 2019\n"].concat();
    let (v, code) = add_file(&e, "gb.enw", &gb, &[]);
    assert_eq!((v["results"][0]["error"]["code"].as_str(), code), (Some("unparseable"), 4), "{v}");
    // Without an identifier the same title, authors and year only hint, as from a .bib.
    let (v, code) = e.json(&["add", "-", "--dry-run"], Some(enw.as_bytes()));
    assert_eq!((v["results"][0]["possible_duplicates"].clone(), code), (json!(["zhang2020jiyu"]), 0), "{v}");
}

#[test]
fn add_csl_json_items() {
    let e = env("csl");
    let csl = r#"[{"type":"article-journal","title":"A CSL paper","author":[{"family":"Doe","given":"Jane"}],"issued":{"date-parts":[[2021,5]]},"container-title":"Journal of Tests","DOI":"10.1000/csl.1","citation-key":"doe2021csl"},
        {"type":"book","title":"Another book","author":[{"literal":"World Health Organization"}],"issued":{"date-parts":[[2019]]}}]"#;
    let (v, code) = add_file(&e, "items.json", csl.as_bytes(), &[]);
    assert_eq!((statuses(&v), code), (vec!["added", "added"], 0), "{v}");
    // The item's own citation key is kept, as a .bib entry's is.
    assert_eq!(e.read("refs/doe2021csl/ref.bib"), "@article{doe2021csl,\n  author = {Doe, Jane},\n  title = {A {CSL} paper},\n  journal = {Journal of Tests},\n  year = {2021},\n  month = may,\n  doi = {10.1000/csl.1},\n}\n");
    assert_eq!(e.read("refs/worldhealthorganization2019another/ref.bib"), "@book{worldhealthorganization2019another,\n  author = {{World Health Organization}},\n  title = {Another book},\n  year = {2019},\n}\n");
    let (v, code) = add_file(&e, "again.json", csl.as_bytes(), &[]);
    assert_eq!((statuses(&v)[0], v["results"][1]["possible_duplicates"].clone(), code), ("duplicate", json!(["worldhealthorganization2019another"]), 1), "{v}");
    // Other JSON is refused, not taken for a PDF.
    let before = snapshot(&e.p);
    let (v, code) = add_file(&e, "package.json", br#"{"name":"x","version":"1.0.0"}"#, &[]);
    assert_eq!((v["results"][0]["error"]["code"].as_str(), code), (Some("unparseable"), 4), "{v}");
    assert_eq!(snapshot(&e.p), before);
}

#[test]
fn add_tagged_and_catalogue_records() {
    let e = env("tagged");
    // One record of each, read by its content alone (`.txt` says nothing).
    let files: [(&str, &[u8], &str, &[&str]); 5] = [
        (
            "pubmed.txt",
            b"PMID- 100\nTI  - A MEDLINE paper.\nFAU - Webb, Sarah\nAU  - Webb S\nJT  - Nature\nDP  - 2018 Feb\nPG  - 555-7\nAID - 10.1038/medline.1 [doi]\nPT  - Journal Article\n",
            "webb2018medline",
            &["author = {Webb, Sarah}", "journal = {Nature}", "pages = {555--557}", "doi = {10.1038/medline.1}", "pmid = {100}"],
        ),
        ("refworks.txt", b"RT Journal Article\nA1 Allan, Steven\nT1 A RefWorks paper\nJF Personality\nYR 2002\nFD Feb\nDO 10.1000/rw.1\n", "allan2002refworks", &["author = {Allan, Steven}", "journal = {Personality}", "month = feb", "doi = {10.1000/rw.1}"]),
        (
            "savedrecs.txt",
            b"FN Clarivate Analytics Web of Science\nVR 1.0\nPT J\nAU Zelle, RM\n   Pronk, JT\nTI A Web of Science\n   paper\nSO APPLIED MICROBIOLOGY\nPY 2011\nDI 10.1128/wos.1\nER\n\nEF\n",
            "zelle2011web",
            &["author = {Zelle, R. M. and Pronk, J. T.}", "title = {A {Web} of {Science} paper}", "journal = {APPLIED MICROBIOLOGY}", "doi = {10.1128/wos.1}"],
        ),
        ("ovid.txt", b"VN  - Ovid Technologies\nAU  - Ahmed, Mughees\nTI  - An Ovid paper. [Article]\nSO  - Journal of Political Studies. 12(2):7-14, 2007.\nPT  - Journal Article\n", "ahmed2007ovid", &["title = {An {Ovid} paper}", "volume = {12}", "number = {2}", "pages = {7--14}"]),
        (
            "catalogue.txt",
            b"00107nM2.01200061      h100001800000331001900018425000800037\x1e \x1fpGoethe, Johann\x1e \x1faMAB2 book title\x1ea\x1fa1774\x1e\x1d",
            "goethe1774mab2",
            &["@book{goethe1774mab2,", "author = {Goethe, Johann}", "year = {1774}"],
        ),
    ];
    for (name, bytes, key, fields) in files {
        let (v, code) = add_file(&e, name, bytes, &[]);
        assert_eq!((statuses(&v), code), (vec!["added"], 0), "{name}: {v}");
        let bib = e.read(&format!("refs/{key}/ref.bib"));
        for f in fields {
            assert!(bib.contains(f), "{name}: no {f} in\n{bib}");
        }
    }
}

/// One binary MARC record (ISO 2709): its fields, indicators first, with the directory and
/// leader around them; `coding` is leader position 9 (`a` UTF-8, blank MARC-8).
fn marc_record(coding: char, fields: &[(&str, &[u8])]) -> Vec<u8> {
    let (mut dir, mut data) = (Vec::new(), Vec::new());
    for (tag, f) in fields {
        dir.extend(format!("{tag}{:04}{:05}", f.len() + 1, data.len()).bytes());
        data.extend_from_slice(f);
        data.push(0x1e);
    }
    let base = 24 + dir.len() + 1;
    let mut r = format!("{:05}nam {coding}22{base:05}   4500", base + data.len() + 1).into_bytes();
    r.extend(dir);
    r.push(0x1e);
    r.extend(data);
    r.push(0x1d);
    r
}

#[test]
fn add_marc_and_marcxml_records() {
    let e = env("marc");
    // Binary MARC 21 in UTF-8 (the directory counts bytes, so `Č` and `á` must not shift the
    // fields), then a MARC-8 record, which fails alone instead of becoming garbage.
    let utf8 = marc_record('a', &[("100", "1 \u{1f}aNovák, Jan.".as_bytes()), ("245", "10\u{1f}aČeské dějiny :\u{1f}bstručný přehled /\u{1f}cJan Novák.".as_bytes()), ("260", "  \u{1f}aPraha :\u{1f}bAcademia,\u{1f}c2019.".as_bytes())]);
    let marc8 = marc_record(' ', &[("245", b"10\x1faCesk\xe2e d\xe9ejiny")]);
    let (v, code) = add_file(&e, "export.mrc", &[utf8, marc8].concat(), &[]);
    assert_eq!((statuses(&v), code), (vec!["added", "failed"], 4), "{v}");
    assert!(v["results"][1]["error"]["message"].as_str().unwrap().contains("MARC-8"), "{v}");
    assert_eq!(e.read("refs/novak2019ceske/ref.bib"), "@book{novak2019ceske,\n  author = {Novák, Jan},\n  title = {České dějiny: stručný přehled},\n  year = {2019},\n  publisher = {Academia},\n  address = {Praha},\n}\n");
    // MARCXML, a UNIMARC record as the BnF's: title in 200, authors in 700, publisher in 210.
    let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<collection xmlns="http://www.loc.gov/MARC21/slim"><record><leader>00000cam  2200000   4500</leader>
<datafield tag="010" ind1=" " ind2=" "><subfield code="a">978-2-07-036024-5</subfield></datafield>
<datafield tag="101" ind1="0" ind2=" "><subfield code="a">fre</subfield></datafield>
<datafield tag="200" ind1="1" ind2=" "><subfield code="a">L'étranger</subfield><subfield code="e">roman</subfield><subfield code="f">Albert Camus</subfield></datafield>
<datafield tag="210" ind1=" " ind2=" "><subfield code="a">Paris</subfield><subfield code="c">Gallimard</subfield><subfield code="d">1972</subfield></datafield>
<datafield tag="700" ind1=" " ind2="1"><subfield code="a">Camus</subfield><subfield code="b">Albert</subfield></datafield>
</record></collection>
"#;
    let (v, code) = add_file(&e, "records.xml", xml.as_bytes(), &[]);
    assert_eq!((statuses(&v), code), (vec!["added"], 0), "{v}");
    assert_eq!(e.read("refs/camus1972letranger/ref.bib"), "@book{camus1972letranger,\n  author = {Camus, Albert},\n  title = {L'étranger: roman},\n  year = {1972},\n  publisher = {Gallimard},\n  address = {Paris},\n  isbn = {978-2-07-036024-5},\n  language = {fre},\n}\n");
    assert!(e.calls().is_empty());
}

/// Text where a byte count lands inside a character (`Šť`, `中文`) once crashed every command
/// that read the item, and every later `lib add`.
#[test]
fn non_ascii_names_and_identifiers_never_crash() {
    let e = env("nonascii");
    put(&e.p, "refs/a", &[("ref.bib", "@article{a,\n  author = {Jan Šťastný and Ab Cd},\n  title = {X},\n  doi = {中文},\n}\n")]);
    for args in [&["list"][..], &["search", "stastny"], &["show", "a"]] {
        let (v, code) = e.json(args, None);
        assert_eq!(code, 0, "{args:?}: {v}");
    }
    assert_eq!(e.json(&["search", "stastny"], None).0["items"][0]["key"], "a");
    let (_, code) = e.json(&["add", "ab中文"], None);
    assert_ne!(code, 0);
    let (v, code) = e.json(&["add", "-"], Some("@misc{b,\n  title = {Y},\n  doi = {10.1/中文},\n}\n".as_bytes()));
    assert_eq!(code, 0, "{v}");

    // Identifier URLs as people paste them: a host in another case, a query or fragment, www.doi.org.
    e.can("resolve/arxiv/1706.03762.bib", ATTENTION_BIB.as_bytes());
    e.can("resolve/doi/10.1038/nature14539.bib", LECUN_BIB.as_bytes());
    for (url, key) in [("https://arXiv.org/abs/1706.03762", "vaswani2017attention"), ("https://arxiv.org/abs/1706.03762?context=cs#top", "vaswani2017attention"), ("https://www.doi.org/10.1038/nature14539", "lecun2015deep")] {
        let (v, code) = e.json(&["add", url, "--dry-run"], None);
        assert_eq!((code, v["results"][0]["key"].as_str()), (0, Some(key)), "{url}: {v}");
    }
    assert!(e.calls().iter().all(|c| c["call"] == "resolve"));
}

#[test]
fn unrecognised_or_offline_still_makes_an_item() {
    let e = env("incomplete");
    let a = paper(e.p.parent().unwrap(), "My Draft (v2).pdf", &["Some notes nobody published"]);
    let r = e.added(&[a.to_str().unwrap()]);
    assert_eq!((r["key"].as_str(), r["incomplete"]["reason"].as_str()), (Some("mydraftv2"), Some("unrecognized")));
    assert_eq!(e.files("refs/mydraftv2"), ["lock.toml", "metadata.toml", "mydraftv2.pdf", "ref.bib"]);
    assert_eq!(e.read("refs/mydraftv2/ref.bib"), "@misc{mydraftv2,\n}\n");
    assert!(e.read("refs/mydraftv2/metadata.toml").ends_with("incomplete = true\n"));
    assert_eq!(e.json(&["show", "mydraftv2"], None).0["incomplete"], true);

    // Recognised, but its identifier can't be resolved: what was found is kept for later.
    let b = paper(e.p.parent().unwrap(), "found.pdf", &["Found but unknown"]);
    e.can("recognize/found.pdf.json", br#"{"doi":"10.1234/unknown"}"#);
    let r = e.added(&[b.to_str().unwrap()]);
    assert_eq!((r["key"].as_str(), r["incomplete"]["reason"].as_str()), (Some("found"), Some("unresolved")));
    assert_eq!(e.read("refs/found/ref.bib"), "@article{found,\n  doi = {10.1234/unknown},\n}\n");

    // The network down: the same, and the item says why.
    e.can("offline", b"");
    let c = paper(e.p.parent().unwrap(), "later.pdf", &["Read me later"]);
    let r = e.added(&[c.to_str().unwrap()]);
    assert_eq!((r["key"].as_str(), r["incomplete"]["reason"].as_str()), (Some("later"), Some("offline")));
    assert!(e.read("refs/later/metadata.toml").ends_with("incomplete = true\n"));
    assert_eq!(std::fs::read(e.p.join("refs/later/later.pdf")).unwrap(), std::fs::read(&c).unwrap());
    // An identifier alone while offline has nothing to make an item of: an error, nothing written.
    let before = snapshot(&e.p);
    let (r, code) = e.refused(&["10.1038/nature14539"]);
    assert_eq!((r["error"]["code"].as_str(), code), (Some("network"), 8));
    assert_eq!(snapshot(&e.p), before);
    // What isn't recognised at all is refused, unless it is wanted as it is: its text the title,
    // or a file of another kind the attachment.
    assert_eq!(e.refused(&["a talk I heard about"]).1, 2);
    let r = e.added(&["--as-is", "a talk I heard about"]);
    assert_eq!(e.json(&["show", r["key"].as_str().unwrap()], None).0["title"], "a talk I heard about");
    // Every character of it, LaTeX's own too.
    let odd = r"Sets {a_i} and C:\temp ~ x^2, {";
    let r = e.added(&["--as-is", odd]);
    assert_eq!(e.json(&["show", r["key"].as_str().unwrap()], None).0["title"], odd);
    // An address's brace doesn't end the field it is written in.
    let (r, _) = e.json(&["add", "--as-is", "-"], Some(b"https://x.org/{a"));
    assert_eq!(e.json(&["show", r["results"][0]["key"].as_str().unwrap()], None).0["fields"]["url"], "https://x.org/%7Ba");
    let (r, code) = add_file(&e, "notes.txt", b"plain words", &["--as-is"]);
    assert_eq!((code, r["results"][0]["key"].as_str()), (0, Some("notes")), "{r}");
    assert_eq!(e.read("refs/notes/notes.txt"), "plain words");
    // No half-built folder anywhere.
    assert!(snapshot(&e.p).keys().all(|k| !k.contains("/.")), "{:?}", snapshot(&e.p).keys());
}

#[test]
fn duplicates_are_refused_and_force_adds() {
    let e = env("dup");
    let parent = e.p.parent().unwrap().to_path_buf();
    // Content hash: the same file twice, under another name.
    let a = paper(&parent, "a.pdf", &["Duplicate by hash"]);
    std::fs::copy(&a, parent.join("a-copy.pdf")).unwrap();
    assert_eq!(e.added(&[a.to_str().unwrap()])["key"], "a");
    let (r, code) = e.refused(&[parent.join("a-copy.pdf").to_str().unwrap()]);
    assert_eq!((r["status"].as_str(), code), (Some("duplicate"), 1));
    assert_eq!(r["existing"], json!({"key": "a", "path": "refs/a", "rule": "hash"}));
    // The duplicate was caught before anything was sent.
    assert!(e.calls().iter().all(|c| c["call"] != "recognize" || c["request"]["fileName"] != "a-copy.pdf"));
    assert_eq!(e.added(&[parent.join("a-copy.pdf").to_str().unwrap(), "--force"])["key"], "acopy");

    // DOI, compared without case and prefix.
    e.can("resolve/doi/10.1038/nature14539.bib", LECUN_BIB.as_bytes());
    e.added(&["10.1038/nature14539"]);
    let (r, _) = e.refused(&["doi:10.1038/Nature14539"]);
    assert_eq!(r["existing"], json!({"key": "lecun2015deep", "path": "refs/lecun2015deep", "rule": "doi"}));
    let (v, code) = e.json(&["add", "-"], Some(b"@article{x, title = {Deep learning}, doi = {https://doi.org/10.1038/NATURE14539}}"));
    assert_eq!((v["results"][0]["existing"]["rule"].as_str(), code), (Some("doi"), 1));
    // A PDF recognised as it: refused before resolving.
    let b = paper(&parent, "deep.pdf", &["Deep learning"]);
    e.can("recognize/deep.pdf.json", br#"{"doi":"10.1038/nature14539"}"#);
    e.calls();
    let (r, _) = e.refused(&[b.to_str().unwrap()]);
    assert_eq!(r["existing"]["key"], "lecun2015deep");
    assert!(e.calls().iter().all(|c| c["call"] != "resolve"));

    // arXiv id, whatever the version.
    e.can("resolve/arxiv/1706.03762.bib", ATTENTION_BIB.as_bytes());
    e.added(&["1706.03762"]);
    let (r, _) = e.refused(&["arXiv:1706.03762v3"]);
    assert_eq!(r["existing"], json!({"key": "vaswani2017attention", "path": "refs/vaswani2017attention", "rule": "arxiv"}));
    let (v, _) = e.json(&["add", "-"], Some(b"@misc{y, title = {Attention}, eprint = {1706.03762}, archiveprefix = {arXiv}}"));
    assert_eq!(v["results"][0]["existing"]["key"], "vaswani2017attention");

    // ISBN: an ISBN-10 is the same book as its ISBN-13.
    let (v, code) = e.json(&["add", "-"], Some(b"@book{doe2019art, author = {Doe, John}, title = {The Art of Things}, year = 2019, isbn = {978-0-262-03561-3}}"));
    assert_eq!(code, 0, "{v}");
    let (r, _) = e.refused(&["0262035618"]);
    assert_eq!(r["existing"], json!({"key": "doe2019art", "path": "refs/doe2019art", "rule": "isbn"}));

    // A paper of a proceedings carries the volume's ISBN, which names the volume: every paper of
    // it is added, beside the book itself.
    let volume = |n: u8, kind: &str| format!("@{kind}{{p{n}, title = {{Paper {n}}}, booktitle = {{ECCV}}, isbn = {{978-0-262-03561-3}}, doi = {{10.1007/x_{n}}}}}\n");
    let (v, code) = e.json(&["add", "-"], Some(format!("{}{}{}", volume(1, "inproceedings"), volume(2, "inproceedings"), volume(3, "incollection")).as_bytes()));
    assert_eq!((statuses(&v), code), (vec!["added"; 3], 0), "{v}");

    // Several inputs: each reported, one failure doesn't stop the rest, the exit says so.
    e.can("resolve/doi/10.5555/fresh.bib", b"@article{k, author = {Fresh, Fiona}, title = {Fresh results}, year = {2024}}");
    let (v, code) = e.json(&["add", "10.1038/nature14539", "10.5555/fresh", "not-an-identifier"], None);
    assert_eq!(code, 1);
    let st: Vec<&str> = v["results"].as_array().unwrap().iter().map(|r| r["status"].as_str().unwrap()).collect();
    assert_eq!(st, ["duplicate", "added", "failed"]);
    assert_eq!((v["added"].as_u64(), v["failed"].as_u64()), (Some(1), Some(2)));
    assert_eq!(v["results"][2]["error"]["code"], "invalid_argument");
}

#[test]
fn same_title_author_and_year_is_only_a_hint() {
    let e = env("hint");
    let (v, _) = e.json(&["add", "-"], Some(b"@article{a, author = {M\\\"uller, J.}, title = {On Graphs: A Study}, year = 2020}"));
    let first = v["results"][0]["key"].as_str().unwrap().to_string();
    let (v, code) = e.json(&["add", "-"], Some("@inproceedings{b, author = {Müller, Jörg}, title = {On graphs -- a study}, booktitle = {X}, year = {2020}}".as_bytes()));
    assert_eq!(code, 0);
    let r = &v["results"][0];
    assert_eq!(r["status"], "added");
    assert_eq!(r["possible_duplicates"], json!([first]));
    assert_ne!(r["key"].as_str().unwrap(), first);
    // Another year: no hint.
    let (v, _) = e.json(&["add", "-"], Some(b"@article{c, author = {Muller, J.}, title = {On Graphs: A Study}, year = 2021}"));
    assert!(v["results"][0].get("possible_duplicates").is_none());
}

#[test]
fn another_arxiv_version_asks_through_options() {
    let e = env("version");
    let parent = e.p.parent().unwrap().to_path_buf();
    let v1 = std::fs::read(paper(&parent, "v1.pdf", &["Version one"])).unwrap();
    let v2 = std::fs::read(paper(&parent, "v2.pdf", &["Version two"])).unwrap();
    let v3 = std::fs::read(paper(&parent, "v3.pdf", &["Version three"])).unwrap();
    e.can("resolve/arxiv/2010.11929.bib", VIT_BIB.as_bytes());
    e.can("download/arxiv.org/pdf/2010.11929v1", &v1);
    e.can("download/arxiv.org/pdf/2010.11929v2", &v2);
    e.can("download/arxiv.org/pdf/2010.11929v3", &v3);
    let r = e.added(&["2010.11929v1"]);
    assert_eq!(r["attachment"]["url"], "https://arxiv.org/pdf/2010.11929v1");
    let key = "dosovitskiy2020image";
    let dir = format!("refs/{key}");

    // v2: neither a duplicate nor a new item, but a question with two answers.
    let before = snapshot(&e.p);
    let (r, code) = e.refused(&["2010.11929v2"]);
    assert_eq!((r["status"].as_str(), r["error"]["code"].as_str(), code), (Some("other_version"), Some("other_version"), 1));
    assert_eq!(r["existing"], json!({"key": key, "path": dir, "rule": "arxiv", "have": 1, "new": 2}));
    let hint = r["error"]["hint"].as_str().unwrap();
    assert!(hint.contains("--new-version replace") && hint.contains("--new-version attach"), "{hint}");
    assert_eq!(snapshot(&e.p), before);

    // attach: beside the first, both in the lock.
    let r = e.added(&["2010.11929v2", "--new-version", "attach"]);
    assert_eq!((r["status"].as_str(), r["key"].as_str()), (Some("attached"), Some(key)));
    assert_eq!(std::fs::read(e.p.join(&dir).join(format!("{key}-v2.pdf"))).unwrap(), v2);
    assert_eq!(std::fs::read(e.p.join(&dir).join(format!("{key}.pdf"))).unwrap(), v1);
    let lock = e.read(&format!("{dir}/lock.toml"));
    assert!(lock.contains(&format!("name = \"{key}-v2.pdf\"\nhash = \"{}\"\nurl = \"https://arxiv.org/pdf/2010.11929v2\"", hash(&v2))), "{lock}");
    // v1 again, though v2 is the highest it has: the same paper and version, a duplicate. A
    // version whose bytes are another attachment's is one too.
    let before = snapshot(&e.p);
    for args in [&["2010.11929v1"][..], &["2010.11929v1", "--new-version", "attach"]] {
        let (r, _) = e.refused(args);
        assert_eq!((r["status"].as_str(), r["existing"]["rule"].as_str()), (Some("duplicate"), Some("arxiv")), "{r}");
    }
    e.can("download/arxiv.org/pdf/2010.11929v4", &v1);
    let (r, _) = e.refused(&["2010.11929v4", "--new-version", "attach"]);
    assert_eq!((r["status"].as_str(), r["existing"]["rule"].as_str()), (Some("duplicate"), Some("hash")), "{r}");
    assert_eq!(snapshot(&e.p), before);

    // replace: the main PDF and its lock entry become v3's; its annotations are looked for in
    // v3 (spec 5), and one whose text v3 lacks is marked unlocated.
    let o = Command::new(crate::common::bin()).args(["annotate", &format!("@{key}"), "--quote", "one"]).current_dir(&e.p).env("RUNE_DIRS_ROOT", &e.root).output().unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let r = e.added(&["2010.11929v3", "--new-version", "replace"]);
    assert_eq!(r["status"], "replaced");
    assert_eq!(r["relocated"], json!({"checked": 1, "moved": 0, "unlocated": 1}));
    assert!(e.read(&format!("{dir}/annotation.jsonc")).contains("\"unlocated\": true"));
    assert_eq!(std::fs::read(e.p.join(&dir).join(format!("{key}.pdf"))).unwrap(), v3);
    let lock = e.read(&format!("{dir}/lock.toml"));
    assert!(lock.contains(&format!("[[file]]\nname = \"{key}.pdf\"\nhash = \"{}\"\nurl = \"https://arxiv.org/pdf/2010.11929v3\"\n", hash(&v3))), "{lock}");
    assert_eq!(e.files(&dir), ["annotation.jsonc".into(), format!("{key}-v2.pdf"), format!("{key}.pdf"), "lock.toml".into(), "metadata.toml".into(), "ref.bib".into()]);
    let (check, code) = e.json(&["check"], None);
    assert_eq!(code, 0, "{check}");
}

/// A security finding: an address in a `lock.toml` someone else wrote had this computer's own
/// services, and its network's, asked for whatever it said.
#[test]
fn fetch_asks_nothing_of_this_computer_or_its_network() {
    let e = env("fetch-private");
    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    server.set_nonblocking(true).unwrap();
    let lock = format!("[[file]]\nname = \"k.pdf\"\nurl = \"https://localhost:{}/k.pdf\"\n", server.local_addr().unwrap().port());
    put(&e.p, "refs/k", &[("ref.bib", "@misc{k,\n  title = {T},\n}\n"), ("lock.toml", &lock)]);
    let mut c = Command::new(crate::common::bin());
    for proxy in ["HTTP_PROXY", "HTTPS_PROXY", "ALL_PROXY"] {
        c.env_remove(proxy).env_remove(proxy.to_lowercase());
    }
    let o = c.args(["lib", "fetch", "--json"]).current_dir(&e.p).env("RUNE_DIRS_ROOT", &e.root).env_remove("LANTI_NET_FAKE").output().unwrap();
    let v: Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(v["files"][0]["error"]["code"], "rejected", "{v}");
    assert_eq!(server.accept().unwrap_err().kind(), std::io::ErrorKind::WouldBlock);
}

#[test]
fn fetch_restores_missing_files_and_refuses_wrong_bytes() {
    let e = env("fetch");
    let pdf = std::fs::read(paper(e.p.parent().unwrap(), "vit.pdf", &["Fetched back"])).unwrap();
    e.can("resolve/arxiv/2010.11929.bib", VIT_BIB.as_bytes());
    e.can("download/arxiv.org/pdf/2010.11929v2", &pdf);
    e.added(&["2010.11929v2"]);
    let file = e.p.join("refs/dosovitskiy2020image/dosovitskiy2020image.pdf");
    let (v, code) = e.json(&["fetch"], None);
    assert_eq!((code, v["files"].as_array().unwrap().len()), (0, 0));

    std::fs::remove_file(&file).unwrap();
    let before = snapshot(&e.p);
    let (v, code) = e.json(&["fetch", "--dry-run"], None);
    assert_eq!((code, v["files"][0]["status"].as_str()), (0, Some("would_fetch")));
    assert_eq!(snapshot(&e.p), before);
    let (v, code) = e.json(&["fetch", "dosovitskiy2020image"], None);
    assert_eq!(code, 0, "{v}");
    assert_eq!(v["files"][0]["status"], "fetched");
    assert_eq!(std::fs::read(&file).unwrap(), pdf);

    // The server now gives other bytes: an error, and nothing kept.
    std::fs::remove_file(&file).unwrap();
    e.can("download/arxiv.org/pdf/2010.11929v2", b"%PDF-1.7 something else");
    let before = snapshot(&e.p);
    let (v, code) = e.json(&["fetch"], None);
    assert_eq!((code, v["files"][0]["error"]["code"].as_str()), (1, Some("hash_mismatch")));
    assert_eq!(snapshot(&e.p), before);

    // A file that failed to download at ingest: fetched later, its hash then written.
    e.can("resolve/arxiv/1706.03762.bib", ATTENTION_BIB.as_bytes());
    e.added(&["1706.03762"]);
    // A page to sign in at isn't the PDF: not kept, and its hash not taken for the paper's.
    e.can("download/arxiv.org/pdf/1706.03762", b"<html>Sign in</html>");
    let before = snapshot(&e.p);
    let (v, code) = e.json(&["fetch", "vaswani2017attention"], None);
    assert_eq!((code, v["files"][0]["error"]["code"].as_str()), (4, Some("not_a_pdf")), "{v}");
    assert_eq!(snapshot(&e.p), before);
    e.can("download/arxiv.org/pdf/1706.03762", &pdf);
    e.can("download/arxiv.org/pdf/1706.03762.filename", b"1706.03762v7.pdf");
    let (v, _) = e.json(&["fetch", "vaswani2017attention"], None);
    assert_eq!(v["files"][0]["hash_recorded"], true);
    // The version it is of, too: without it a newer one's bytes would be fetched another time.
    let lock = e.read("refs/vaswani2017attention/lock.toml");
    assert!(lock.contains(&format!("hash = \"{}\"", hash(&pdf))) && lock.contains("url = \"https://arxiv.org/pdf/1706.03762v7\""), "{lock}");
    assert_eq!(e.run(&["fetch", "nosuchkey"], None).status.code(), Some(2));
}

#[test]
fn dry_run_writes_nothing() {
    let e = env("dry");
    let src = paper(e.p.parent().unwrap(), "paper.pdf", &["Attention Is All You Need"]);
    e.can("recognize/paper.pdf.json", br#"{"arxiv":"1706.03762"}"#);
    e.can("resolve/arxiv/1706.03762.bib", ATTENTION_BIB.as_bytes());
    e.can("download/arxiv.org/pdf/1706.03762", &std::fs::read(&src).unwrap());
    put(&e.p, "refs/existing2020x", &[("ref.bib", "@article{existing2020x, title = {X}}\n")]);
    let before = snapshot(&e.p);
    let (v, code) = e.json(&["add", src.to_str().unwrap(), "1706.03762", "--dry-run", "--collection", "new/sub"], None);
    assert_eq!(code, 1, "{v}");
    assert_eq!(v["dry_run"], true);
    let r = &v["results"][0];
    assert_eq!((r["status"].as_str(), r["key"].as_str(), r["path"].as_str()), (Some("added"), Some("vaswani2017attention"), Some("refs/new/sub/vaswani2017attention")));
    // The second sees the first, as it would have been.
    assert_eq!(v["results"][1]["status"], "duplicate");
    assert_eq!(snapshot(&e.p), before);
    assert!(!e.p.join("refs/new").exists());
    // Looked up, but nothing downloaded.
    assert!(e.calls().iter().all(|c| c["call"] != "download"));
}

#[test]
fn an_incomplete_item_is_completed_later_and_keeps_its_key() {
    let e = env("complete");
    // `lib complete KEY --json` that fails: its error (on stderr) and the exit status.
    let refused = |key: &str| {
        let o = e.run(&["complete", key, "--json"], None);
        let v: Value = serde_json::from_slice(&o.stderr).unwrap_or_else(|err| panic!("{err}: {}", String::from_utf8_lossy(&o.stderr)));
        (v["error"]["code"].as_str().unwrap_or_default().to_string(), o.status.code().unwrap())
    };
    // Added while offline: left to be completed, named after its file.
    e.can("offline", b"");
    let a = paper(e.p.parent().unwrap(), "draft.pdf", &["Attention Is All You Need", "Ashish Vaswani"]);
    assert_eq!(e.added(&[a.to_str().unwrap()])["incomplete"]["reason"], "offline");
    // Still offline: nothing changes.
    let before = snapshot(&e.p);
    assert_eq!(refused("draft"), ("network".to_string(), 8));
    assert_eq!(snapshot(&e.p), before);
    // Back online: the PDF (its ref.bib names nothing to look up) recognised again and resolved.
    std::fs::remove_file(e.fake.join("offline")).unwrap();
    e.calls();
    e.can("recognize/draft.pdf.json", br#"{"arxiv":"1706.03762"}"#);
    e.can("resolve/arxiv/1706.03762.bib", ATTENTION_BIB.as_bytes());
    let (v, code) = e.json(&["complete", "draft"], None);
    assert_eq!(code, 0, "{v}");
    assert_eq!(v["schema"], "lanti.lib-complete/1");
    assert_eq!(v["resolved"], json!({"kind": "arxiv", "value": "1706.03762"}));
    // The key stays (it may be cited); the one the data would give is offered.
    assert_eq!((v["key"].as_str(), v["suggested_key"].as_str()), (Some("draft"), Some("vaswani2017attention")));
    assert!(e.read("refs/draft/ref.bib").starts_with("@misc{draft,\n  author = {Vaswani, Ashish and Shazeer, Noam},\n  title = {Attention {Is} {All} {You} {Need}},\n"));
    assert!(!e.read("refs/draft/metadata.toml").contains("incomplete"));
    assert_eq!(e.calls().iter().map(|c| c["call"].as_str().unwrap()).collect::<Vec<_>>(), ["recognize", "resolve"]);
    // Complete now: asking again is refused.
    assert_eq!(refused("draft"), ("not_incomplete".to_string(), 2));
    // The key was the file's, so the offer is kept on disk (the app shows it after a restart)
    // until the item is renamed: a rename is the person's choice of key.
    assert!(e.read("refs/draft/metadata.toml").ends_with("provisional-key = true\n"));
    assert_eq!(e.json(&["rename", "draft", "vaswani2017attention"], None).1, 0);
    assert!(!e.read("refs/vaswani2017attention/metadata.toml").contains("provisional-key"));
}

/// What the person writes in `ref.bib` while the paper is being looked up stays.
#[cfg(unix)]
#[test]
fn completing_keeps_what_was_written_meanwhile() {
    use std::io::Write;
    let e = env("complete-meanwhile");
    put(&e.p, "refs/draft", &[("ref.bib", "@misc{draft,\n  title = {Attention},\n  eprint = {1706.03762},\n  archiveprefix = {arXiv},\n}\n"), ("metadata.toml", "incomplete = true\n")]);
    // The reply is a pipe: opening it to write waits for the lookup to have begun.
    e.can("resolve/arxiv/x", b"");
    let reply = e.fake.join("resolve/arxiv/1706.03762.bib");
    let path = std::ffi::CString::new(reply.to_str().unwrap()).unwrap();
    assert_eq!(unsafe { libc::mkfifo(path.as_ptr(), 0o600) }, 0);
    std::thread::scope(|s| {
        let done = s.spawn(|| e.json(&["complete", "draft"], None));
        let mut reply = std::fs::OpenOptions::new().write(true).open(&reply).unwrap();
        put(&e.p, "refs/draft", &[("ref.bib", "@misc{draft,\n  title = {My own title},\n  note = {read this},\n  eprint = {1706.03762},\n  archiveprefix = {arXiv},\n}\n")]);
        reply.write_all(ATTENTION_BIB.as_bytes()).unwrap();
        drop(reply);
        assert_eq!(done.join().unwrap().1, 0);
    });
    let bib = e.read("refs/draft/ref.bib");
    for kept in ["title = {My own title}", "note = {read this}", "author = {Vaswani, Ashish and Shazeer, Noam}", "year = {2017}"] {
        assert!(bib.contains(kept), "{kept}: {bib}");
    }
}

#[test]
fn one_paper_added_by_several_at_once_is_one_item() {
    let e = env("at-once");
    e.can("resolve/doi/10.1038/nature14539.bib", LECUN_BIB.as_bytes());
    let all: Vec<Value> = std::thread::scope(|s| {
        let each: Vec<_> = (0..6).map(|_| s.spawn(|| e.json(&["add", "10.1038/nature14539"], None).0)).collect();
        each.into_iter().map(|t| t.join().unwrap()).collect()
    });
    let mut st: Vec<&str> = all.iter().flat_map(statuses).collect();
    st.sort_unstable();
    assert_eq!(st, ["added", "duplicate", "duplicate", "duplicate", "duplicate", "duplicate"]);
    assert_eq!(e.files("refs"), ["lecun2015deep"]);
}

#[test]
fn a_new_version_replaces_the_main_pdf_whatever_it_is_called() {
    let e = env("replace-name");
    let v2 = std::fs::read(paper(e.p.parent().unwrap(), "v2.pdf", &["Version two"])).unwrap();
    e.can("download/arxiv.org/pdf/2010.11929v2", &v2);
    put(&e.p, "refs/vit", &[("ref.bib", "@misc{vit, title = {ViT}, eprint = {2010.11929v1}, archiveprefix = {arXiv}}\n"), ("paper.pdf", "%PDF-1.4 one")]);
    // Where `lock.toml` can't be written the old one stays, and what was recognised on its pages.
    put(&e.p, "refs/vit", &[("lock.toml", ""), ("paper.pdf.ocr.json", "{}\n")]);
    let lock = e.p.join("refs/vit/lock.toml");
    let writable = std::fs::metadata(&lock).unwrap().permissions();
    let mut read_only = writable.clone();
    read_only.set_readonly(true);
    std::fs::set_permissions(&lock, read_only).unwrap();
    e.refused(&["2010.11929v2", "--new-version", "replace"]);
    assert_eq!((e.read("refs/vit/paper.pdf"), e.read("refs/vit/paper.pdf.ocr.json")), ("%PDF-1.4 one".into(), "{}\n".into()));
    std::fs::set_permissions(&lock, writable).unwrap();
    assert_eq!(e.added(&["2010.11929v2", "--new-version", "replace"])["status"], "replaced");
    assert_eq!(e.files("refs/vit"), ["lock.toml", "paper.pdf", "ref.bib"]);
    assert_eq!(std::fs::read(e.p.join("refs/vit/paper.pdf")).unwrap(), v2);
}

#[test]
fn an_arxiv_pdf_says_its_version_in_its_stamp() {
    let e = env("stamp");
    let parent = e.p.parent().unwrap().to_path_buf();
    e.can("resolve/arxiv/1706.03762.bib", ATTENTION_BIB.as_bytes());
    e.can("download/arxiv.org/pdf/1706.03762v5", &std::fs::read(paper(&parent, "v5.pdf", &["Attention, version five"])).unwrap());
    e.added(&["1706.03762v5"]);
    let key = "vaswani2017attention";
    let dir = format!("refs/{key}");
    e.calls();

    // v7's PDF from arXiv: the stamp says which version it is, so the question is asked, before
    // anything is sent to the recogniser or the resolver.
    let v7 = stamped(&parent, "attention.pdf", &["Attention Is All You Need", "found again here"], Some("arXiv:1706.03762v7  [cs.CL]  2 Aug 2023"));
    let before = snapshot(&e.p);
    let (r, code) = e.refused(&[v7.to_str().unwrap()]);
    assert_eq!((r["status"].as_str(), code), (Some("other_version"), 1));
    assert_eq!(r["existing"], json!({"key": key, "path": dir, "rule": "arxiv", "have": 5, "new": 7}));
    assert_eq!(snapshot(&e.p), before);
    assert!(e.calls().is_empty());

    // replace: v7's bytes in place of v5's, its arXiv URL (the version in it) in the lock, the
    // annotations looked for again.
    let o = Command::new(crate::common::bin()).args(["annotate", &format!("@{key}"), "--quote", "five"]).current_dir(&e.p).env("RUNE_DIRS_ROOT", &e.root).output().unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let before = snapshot(&e.p);
    let r = e.added(&[v7.to_str().unwrap(), "--new-version", "replace", "--dry-run"]);
    assert_eq!((r["status"].as_str(), &r["relocated"]), (Some("replaced"), &Value::Null));
    assert_eq!(snapshot(&e.p), before);
    let r = e.added(&[v7.to_str().unwrap(), "--new-version", "replace"]);
    assert_eq!((r["status"].as_str(), r["key"].as_str()), (Some("replaced"), Some(key)));
    assert_eq!(r["relocated"], json!({"checked": 1, "moved": 0, "unlocated": 1}));
    let bytes = std::fs::read(&v7).unwrap();
    assert_eq!(std::fs::read(e.p.join(&dir).join(format!("{key}.pdf"))).unwrap(), bytes);
    assert_eq!(e.read(&format!("{dir}/lock.toml")), format!("[[file]]\nname = \"{key}.pdf\"\nhash = \"{}\"\nurl = \"https://arxiv.org/pdf/1706.03762v7\"\n", hash(&bytes)));
    assert!(e.calls().is_empty());

    // Another copy of v7 (other bytes, the same stamp): the same paper and version, a duplicate.
    let again = stamped(&parent, "attention-copy.pdf", &["Attention Is All You Need", "printed again"], Some("arXiv:1706.03762v7 [cs.CL] 2 Aug 2023"));
    let (r, _) = e.refused(&[again.to_str().unwrap()]);
    assert_eq!((r["status"].as_str(), r["existing"]["rule"].as_str()), (Some("duplicate"), Some("arxiv")));

    // An arXiv id in the text, even in the stamp's very shape, isn't the stamp: no version is
    // read, the recogniser is asked, and the paper is an ordinary duplicate.
    let cites = stamped(&parent, "cites.pdf", &["A survey of attention", "arXiv:1706.03762v5 [cs.CL] 6 Dec 2017", "[1] Vaswani et al. Attention is all you need. arXiv:1706.03762, 2017."], None);
    e.can("recognize/cites.pdf.json", br#"{"arxiv":"1706.03762"}"#);
    e.calls();
    let (r, _) = e.refused(&[cites.to_str().unwrap()]);
    assert_eq!((r["status"].as_str(), r["existing"]["rule"].as_str()), (Some("duplicate"), Some("arxiv")));
    assert_eq!(e.calls().iter().map(|c| c["call"].as_str().unwrap()).collect::<Vec<_>>(), ["recognize"]);

    // A stamped PDF of a paper the project lacks: resolved by the stamp's id, no recogniser; the
    // version kept in the lock, so a later version given by id is asked about.
    e.can("resolve/arxiv/2010.11929.bib", VIT_BIB.as_bytes());
    let vit = stamped(&parent, "vit.pdf", &["An Image is Worth 16x16 Words"], Some("arXiv:2010.11929v2 [cs.CV] 3 Jun 2021"));
    let r = e.added(&[vit.to_str().unwrap()]);
    assert_eq!((r["key"].as_str(), r["resolved"].clone()), (Some("dosovitskiy2020image"), json!({"kind": "arxiv", "value": "2010.11929v2"})));
    assert_eq!(r["attachment"]["url"], "https://arxiv.org/pdf/2010.11929v2");
    assert_eq!(e.calls().iter().map(|c| c["call"].as_str().unwrap()).collect::<Vec<_>>(), ["resolve"]);
    let (r, _) = e.refused(&["2010.11929v1"]);
    assert_eq!((r["status"].as_str(), r["existing"]["have"].as_u64(), r["existing"]["new"].as_u64()), (Some("other_version"), Some(2), Some(1)));
}

/// A shared project can carry a symlink inside an item folder (`assets -> /elsewhere`) and a
/// lock entry under it, or a collection folder that is a symlink: neither `fetch` nor `add` may
/// write through it (a security finding: fetch planted a file outside the project).
#[cfg(unix)]
#[test]
fn nothing_is_written_through_a_symlink_in_the_project() {
    let e = env("symlink");
    let outside = e.p.parent().unwrap().join("outside");
    std::fs::create_dir_all(&outside).unwrap();
    let (v, code) = e.json(&["add", "-"], Some(b"@article{evil2020x, author = {Evil, Eve}, title = {X}, year = 2020}"));
    assert_eq!(code, 0, "{v}");
    let dir = e.p.join("refs/evil2020x");
    std::os::unix::fs::symlink(&outside, dir.join("assets")).unwrap();
    std::fs::write(dir.join("lock.toml"), "[[file]]\nname = \"assets/planted.sh\"\nurl = \"https://example.org/planted.sh\"\n").unwrap();
    e.can("download/example.org/planted.sh", b"echo planted\n");
    let (v, code) = e.json(&["fetch"], None);
    assert_eq!(std::fs::read_dir(&outside).unwrap().count(), 0, "fetch wrote through the symlink: {v}");
    assert_ne!(code, 0, "{v}");
    let err = &v["files"][0]["error"];
    assert!(err["code"] == "invalid_argument" && err["message"].as_str().unwrap().contains("symlink"), "{v}");

    std::os::unix::fs::symlink(&outside, e.p.join("refs/papers")).unwrap();
    let (v, code) = e.json(&["add", "-", "--collection", "papers"], Some(b"@article{smith2021y, author = {Smith, Ann}, title = {Y}, year = 2021}"));
    assert_eq!(std::fs::read_dir(&outside).unwrap().count(), 0, "add wrote through the symlink: {v}");
    let err = &v["results"][0]["error"];
    assert!(code == 2 && err["code"] == "invalid_argument" && err["message"].as_str().unwrap().contains("symlink"), "{v}");
}

#[test]
fn add_xml_reference_files() {
    let e = env("xml");
    // One tiny record of each XML format, every file called `.xml`: told apart by content.
    let files: &[(&str, &str, &str)] = &[
        ("crossref", r#"<doi_records><doi_record><crossref><journal><journal_metadata><full_title>Crossref Journal</full_title></journal_metadata><journal_article><titles><title>A Crossref paper</title></titles><contributors><person_name contributor_role="author"><given_name>Ann</given_name><surname>Cross</surname></person_name></contributors><publication_date><year>2011</year></publication_date><doi_data><doi>10.1000/xml.crossref</doi></doi_data></journal_article></journal></crossref></doi_record></doi_records>"#, "cross2011crossref"),
        ("endnote", r#"<xml><records><record><ref-type name="Journal Article">17</ref-type><contributors><authors><author>Endnote, Ben</author></authors></contributors><titles><title>An EndNote paper</title><secondary-title>EndNote Journal</secondary-title></titles><dates><year>2012</year></dates><electronic-resource-num>10.1000/xml.endnote</electronic-resource-num></record></records></xml>"#, "endnote2012endnote"),
        ("pubmed", r#"<PubmedArticleSet><PubmedArticle><MedlineCitation><PMID>123456</PMID><Article><Journal><Title>PubMed Journal</Title><JournalIssue><PubDate><Year>2013</Year></PubDate></JournalIssue></Journal><ArticleTitle>A PubMed paper.</ArticleTitle><AuthorList><Author><LastName>Med</LastName><ForeName>Cy</ForeName></Author></AuthorList></Article></MedlineCitation><PubmedData><ArticleIdList><ArticleId IdType="doi">10.1000/xml.pubmed</ArticleId></ArticleIdList></PubmedData></PubmedArticle></PubmedArticleSet>"#, "med2013pubmed"),
        ("mods", r#"<mods xmlns="http://www.loc.gov/mods/v3"><titleInfo><title>A MODS book</title></titleInfo><name type="personal"><namePart type="given">Di</namePart><namePart type="family">Mods</namePart></name><genre authority="marcgt">book</genre><originInfo><dateIssued>2014</dateIssued></originInfo><identifier type="doi">10.1000/xml.mods</identifier></mods>"#, "mods2014mods"),
        ("mets", r#"<mets xmlns="http://www.loc.gov/METS/"><dmdSec ID="d1"><mdWrap MDTYPE="MODS"><xmlData><mods xmlns="http://www.loc.gov/mods/v3"><titleInfo><title>A METS book</title></titleInfo><name type="personal"><namePart type="given">Ed</namePart><namePart type="family">Mets</namePart></name><genre authority="marcgt">book</genre><originInfo><dateIssued>2015</dateIssued></originInfo><identifier type="doi">10.1000/xml.mets</identifier></mods></xmlData></mdWrap></dmdSec></mets>"#, "mets2015mets"),
        ("citavi", r#"<CitaviExchangeData Version="5.7.0.0"><Persons><Person id="p1"><FirstName>Fay</FirstName><LastName>Citavi</LastName></Person></Persons><References><Reference id="r1"><ReferenceType>Book</ReferenceType><Title>A Citavi book</Title><Year>2016</Year><DOI>10.1000/xml.citavi</DOI></Reference></References><ReferenceAuthors><OnetoN>r1;p1</OnetoN></ReferenceAuthors></CitaviExchangeData>"#, "citavi2016citavi"),
        ("primo", r#"<record xmlns="http://www.exlibrisgroup.com/xsd/primo/primo_nm_bib"><display><type>book</type><title>A Primo book</title><creator>Primo, Gus</creator><creationdate>2017</creationdate></display><addata><doi>10.1000/xml.primo</doi></addata></record>"#, "primo2017primo"),
        ("dspace", r#"<dim:dim xmlns:dim="http://www.dspace.org/xmlns/dspace/dim"><dim:field element="title">A DSpace paper</dim:field><dim:field element="contributor" qualifier="author">Space, Hal</dim:field><dim:field element="date" qualifier="issued">2018</dim:field><dim:field element="identifier" qualifier="uri">https://hdl.handle.net/1/2</dim:field></dim:dim>"#, "space2018dspace"),
        ("openurl", r#"<ctx:context-objects xmlns:ctx="info:ofi/fmt:xml:xsd:ctx"><ctx:context-object><ctx:referent><ctx:metadata-by-val><ctx:format>info:ofi/fmt:xml:xsd:journal</ctx:format><ctx:metadata><rft:journal xmlns:rft="info:ofi/fmt:xml:xsd:journal"><rft:atitle>An OpenURL paper</rft:atitle><rft:jtitle>OpenURL Journal</rft:jtitle><rft:aulast>Url</rft:aulast><rft:aufirst>Ivy</rft:aufirst><rft:date>2019</rft:date></rft:journal></ctx:metadata></ctx:metadata-by-val></ctx:referent></ctx:context-object></ctx:context-objects>"#, "url2019openurl"),
    ];
    for (name, xml, key) in files {
        let (v, code) = add_file(&e, &format!("{name}.xml"), xml.as_bytes(), &[]);
        assert_eq!((statuses(&v), v["results"][0]["key"].as_str(), code), (vec!["added"], Some(*key), 0), "{name}: {v}");
        let bib = e.read(&format!("refs/{key}/ref.bib"));
        let id = if *name == "dspace" { "url = {https://hdl.handle.net/1/2}".to_string() } else if *name == "openurl" { "journal = {OpenURL Journal}".to_string() } else { format!("doi = {{10.1000/xml.{name}}}") };
        assert!(bib.contains(&id) && bib.contains("title = {A"), "{name}: {bib}");
    }
    // An entity declaration is refused, never expanded.
    let bomb = r#"<?xml version="1.0"?><!DOCTYPE d [<!ENTITY a "aaaaaaaaaa"><!ENTITY b "&a;&a;&a;&a;&a;&a;&a;&a;">]><mods xmlns="http://www.loc.gov/mods/v3"><titleInfo><title>&b;</title></titleInfo></mods>"#;
    let (v, code) = add_file(&e, "bomb.xml", bomb.as_bytes(), &[]);
    assert_eq!((v["results"][0]["error"]["code"].as_str(), code), (Some("unparseable"), 4), "{v}");
}

#[test]
fn add_rdf_json_and_bookmark_files() {
    let e = env("formats");
    // Zotero RDF as Zotero's export writes it: the journal a node of its own, a child note, a tag;
    // a standalone note is no reference, and a DOCTYPE is refused unread.
    let rdf = r##"<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#" xmlns:z="http://www.zotero.org/namespaces/export#" xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:dcterms="http://purl.org/dc/terms/" xmlns:bib="http://purl.org/net/biblio#" xmlns:foaf="http://xmlns.com/foaf/0.1/" xmlns:prism="http://prismstandard.org/namespaces/1.2/basic/">
<bib:Article rdf:about="#item_1"><z:itemType>journalArticle</z:itemType>
<dcterms:isPartOf><bib:Journal><dc:title>Journal of RDF</dc:title><prism:volume>7</prism:volume></bib:Journal></dcterms:isPartOf>
<bib:authors><rdf:Seq><rdf:li><foaf:Person><foaf:surname>Doe</foaf:surname><foaf:givenName>Jane</foaf:givenName></foaf:Person></rdf:li></rdf:Seq></bib:authors>
<dcterms:isReferencedBy rdf:resource="#item_2"/><dc:subject>triples</dc:subject>
<dc:title>Reading RDF</dc:title><dc:date>2019</dc:date></bib:Article>
<bib:Memo rdf:about="#item_2"><rdf:value>&lt;p&gt;Child note&lt;/p&gt;</rdf:value></bib:Memo>
<bib:Memo rdf:about="#item_3"><rdf:value>Standalone</rdf:value></bib:Memo></rdf:RDF>"##;
    let (v, code) = add_file(&e, "export.rdf", rdf.as_bytes(), &[]);
    assert_eq!((statuses(&v), code), (vec!["added"], 0), "{v}");
    assert_eq!(e.read("refs/doe2019reading/ref.bib"), "@article{doe2019reading,\n  author = {Doe, Jane},\n  title = {Reading {RDF}},\n  journal = {Journal of RDF},\n  volume = {7},\n  year = {2019},\n  keywords = {triples},\n  annote = {Child note},\n}\n");
    let (v, code) = add_file(&e, "dtd.rdf", format!("<!DOCTYPE r [<!ENTITY a \"aaaa\">]>{rdf}").as_bytes(), &[]);
    assert_eq!((v["results"][0]["error"]["code"].as_str(), code), (Some("unparseable"), 4), "{v}");
    // Bibliontology RDF: the issue and the journal hold the date and the journal's title.
    let bibo = r#"<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#" xmlns:bibo="http://purl.org/ontology/bibo/" xmlns:dcterms="http://purl.org/dc/terms/" xmlns:foaf="http://xmlns.com/foaf/0.1/">
<bibo:AcademicArticle rdf:about="http://example.org/a"><dcterms:title>Ontologies at work</dcterms:title><dcterms:creator><foaf:Person><foaf:surname>Kim</foaf:surname><foaf:givenName>Min</foaf:givenName></foaf:Person></dcterms:creator>
<dcterms:isPartOf><bibo:Issue><bibo:issue>29</bibo:issue><dcterms:date>2016</dcterms:date><dcterms:isPartOf><bibo:Journal><dcterms:title>Library Ideas</dcterms:title></bibo:Journal></dcterms:isPartOf></bibo:Issue></dcterms:isPartOf></bibo:AcademicArticle></rdf:RDF>"#;
    let (v, code) = add_file(&e, "bibo.rdf", bibo.as_bytes(), &[]);
    assert_eq!((statuses(&v), code), (vec!["added"], 0), "{v}");
    assert_eq!(e.read("refs/kim2016ontologies/ref.bib"), "@article{kim2016ontologies,\n  author = {Kim, Min},\n  title = {Ontologies at work},\n  journal = {Library Ideas},\n  number = {29},\n  year = {2016},\n}\n");
    // DataCite JSON, as a list: the other description is a note.
    let datacite = r#"[{"doi":"10.5281/zenodo.1","url":"https://zenodo.org/record/1","types":{"resourceTypeGeneral":"Dataset","citeproc":"dataset"},"creators":[{"nameType":"Personal","name":"Ng, Ada","givenName":"Ada","familyName":"Ng"}],"titles":[{"title":"Rainfall counts"}],"publisher":"Zenodo","publicationYear":2021,"dates":[{"date":"2021-03-04","dateType":"Issued"}],"descriptions":[{"description":"Daily counts.","descriptionType":"Abstract"},{"description":"Version 2","descriptionType":"Other"}],"schemaVersion":"http://datacite.org/schema/kernel-4"}]"#;
    let (v, code) = add_file(&e, "datacite.json", datacite.as_bytes(), &[]);
    assert_eq!((statuses(&v), code), (vec!["added"], 0), "{v}");
    assert_eq!(e.read("refs/ng2021rainfall/ref.bib"), "@dataset{ng2021rainfall,\n  author = {Ng, Ada},\n  title = {Rainfall counts},\n  year = {2021},\n  month = mar,\n  publisher = {Zenodo},\n  doi = {10.5281/zenodo.1},\n  url = {https://zenodo.org/record/1},\n  abstract = {Daily counts.},\n  annote = {Other Version 2},\n}\n");
    // OpenAlex JSON (a work has a CSL-looking type, and is still OpenAlex's): an all-capitals
    // title in title case, the journal from the source.
    let openalex = r#"{"id":"https://openalex.org/W1","doi":"https://doi.org/10.1000/oa.1","title":"THE STUDY OF WORKS","publication_date":"2020-02-01","ids":{"openalex":"https://openalex.org/W1"},"type":"article","primary_location":{"source":{"display_name":"Open Journal","issn":["1234-5679"],"type":"journal"}},"biblio":{"volume":"3","issue":"1","first_page":"10","last_page":"20"},"authorships":[{"author":{"display_name":"Lee Smith"}}],"keywords":[{"display_name":"bibliometrics"}]}"#;
    let (v, code) = add_file(&e, "work.json", openalex.as_bytes(), &[]);
    assert_eq!((statuses(&v), code), (vec!["added"], 0), "{v}");
    assert_eq!(e.read("refs/smith2020study/ref.bib"), "@article{smith2020study,\n  author = {Smith, Lee},\n  title = {The {Study} of {Works}},\n  journal = {Open Journal},\n  volume = {3},\n  number = {1},\n  pages = {10--20},\n  year = {2020},\n  month = feb,\n  issn = {1234-5679},\n  doi = {10.1000/oa.1},\n  keywords = {bibliometrics},\n  note = {OpenAlex: https://openalex.org/W1},\n}\n");
    // A browser's bookmarks: a web page per bookmark, a `place:` query left out.
    let bookmarks = "<!DOCTYPE NETSCAPE-Bookmark-file-1>\n<DL><p>\n<DT><A HREF=\"place:sort=8\">Most Visited</A>\n<DT><A HREF=\"https://example.org/notes\" ADD_DATE=\"1700000000\" TAGS=\"reading\">Field notes &amp; more</A>\n<DD>Notes from the field.\n</DL>\n";
    let (v, code) = add_file(&e, "bookmarks.html", bookmarks.as_bytes(), &[]);
    assert_eq!((statuses(&v), code), (vec!["added"], 0), "{v}");
    assert_eq!(e.read("refs/fieldnotes/ref.bib"), "@online{fieldnotes,\n  title = {Field notes \\& more},\n  url = {https://example.org/notes},\n  keywords = {reading},\n  abstract = {Notes from the field.},\n}\n");
}

/// A security finding: a title nested about 100,000 elements deep overflowed the stack and
/// aborted the process (the reader walked it by recursion), from a file and from a DOI's answer
/// alike. It is read now.
#[test]
fn deeply_nested_xml_is_read_without_overflowing_the_stack() {
    let e = env("deep-xml");
    let depth = 100_000;
    let xml = format!(
        "<doi_records><doi_record><crossref><journal><journal_metadata><full_title>J</full_title></journal_metadata><journal_article><titles><title>{}Deep{}</title></titles><publication_date><year>2011</year></publication_date><doi_data><doi>10.1000/deep</doi></doi_data></journal_article></journal></crossref></doi_record></doi_records>",
        "<i>".repeat(depth),
        "</i>".repeat(depth)
    );
    let (v, code) = add_file(&e, "deep.xml", xml.as_bytes(), &[]);
    assert_eq!((statuses(&v), code), (vec!["added"], 0), "{}", v["results"][0]["status"]);
}
