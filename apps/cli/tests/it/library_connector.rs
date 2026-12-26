//! `lib connector` end to end (spec 16): the real binary listening on a port of its own choosing,
//! and the requests Zotero's browser extension sends (recorded from 5.0.219), without a browser
//! or the network. What a page may not do is checked beside what the extension does.

use super::library::{project, snapshot};
use super::library_ingest::{paper, stamped};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

struct Env {
    p: PathBuf,
    root: PathBuf,
    port: u16,
    service: Child,
}

impl Drop for Env {
    fn drop(&mut self) {
        self.service.kill().unwrap();
        self.service.wait().unwrap();
    }
}

fn env(name: &str, args: &[&str]) -> Env {
    let (p, root) = project(&format!("connector-{name}"));
    let fake = p.parent().unwrap().join("fake");
    std::fs::create_dir_all(&fake).unwrap();
    std::fs::create_dir_all(p.join("refs/vision")).unwrap();
    let mut service = Command::new(crate::common::bin())
        .args(["lib", "connector", "--port", "0", "--json"])
        .args(args)
        .current_dir(&p)
        .env("RUNE_DIRS_ROOT", &root)
        .env("LANTI_NET_FAKE", &fake)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut out = BufReader::new(service.stdout.take().unwrap());
    let mut first = String::new();
    out.read_line(&mut first).unwrap();
    let v: Value = serde_json::from_str(&first).unwrap();
    assert_eq!((v["schema"].as_str(), v["event"].as_str()), (Some("lanti.lib-connector/1"), Some("listening")), "{v}");
    let port = v["address"].as_str().unwrap().trim_end_matches('/').rsplit(':').next().unwrap().parse().unwrap();
    // Kept read, so the service's reports never fill the pipe.
    std::thread::spawn(move || std::io::copy(&mut out, &mut std::io::sink()));
    Env { p, root, port, service }
}

impl Env {
    /// One request as written, and what came back: the status, and the body when it is JSON.
    fn send(&self, head: &str, body: &[u8]) -> (u16, Value) {
        let mut s = TcpStream::connect(("127.0.0.1", self.port)).unwrap();
        s.write_all(format!("{head}\r\nContent-Length: {}\r\n\r\n", body.len()).as_bytes()).unwrap();
        s.write_all(body).unwrap();
        let mut got = Vec::new();
        s.read_to_end(&mut got).unwrap();
        let text = String::from_utf8(got).unwrap();
        let (head, body) = text.split_once("\r\n\r\n").unwrap();
        assert!(!head.to_ascii_lowercase().contains("access-control-allow"), "{head}");
        assert!(head.contains("X-Zotero-Version: "), "{head}");
        (head.split(' ').nth(1).unwrap().parse().unwrap(), serde_json::from_str(body).unwrap_or_default())
    }

    fn head(&self, method: &str) -> String {
        format!("POST /connector/{method} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nX-Zotero-Version: 5.0.219\r\nX-Zotero-Connector-API-Version: 3", self.port)
    }

    fn post(&self, method: &str, body: &Value) -> (u16, Value) {
        self.send(&format!("{}\r\nContent-Type: application/json", self.head(method)), body.to_string().as_bytes())
    }

    fn save(&self, session: &str, item: &Value) -> Value {
        let (status, v) = self.post("saveItems", &json!({ "sessionID": session, "uri": item["url"], "items": [item] }));
        assert_eq!(status, 201, "{v}");
        v["items"][0].clone()
    }

    fn pdf(&self, method: &str, session: &str, id: &str, url: &str, bytes: &[u8]) -> (u16, Value) {
        let meta = json!({ "id": id, "url": url, "contentType": "application/pdf", "parentItemID": "item1", "title": "=?UTF-8?Q?Full_Text_=E2=80=93_PDF?=" });
        self.send(&format!("{}\r\nContent-Type: application/pdf\r\nX-Metadata: {meta}", self.head(&format!("{method}?sessionID={session}"))), bytes)
    }

    fn read(&self, rel: &str) -> String {
        std::fs::read_to_string(self.p.join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
    }

    /// The id of a project or a collection, by its name.
    fn target(&self, name: &str) -> String {
        let (_, v) = self.post("getSelectedCollection", &json!({}));
        v["targets"].as_array().unwrap().iter().find(|t| t["name"] == name).unwrap_or_else(|| panic!("no {name}: {v}"))["id"].as_str().unwrap().to_string()
    }

    fn checks(&self) {
        let o = Command::new(crate::common::bin()).args(["lib", "check"]).current_dir(&self.p).env("RUNE_DIRS_ROOT", &self.root).output().unwrap();
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stdout));
    }
}

/// What the arXiv translator makes of 1706.03762's page (its abstract cut).
fn attention() -> Value {
    json!({
        "id": "item1", "itemType": "preprint", "title": "Attention Is All You Need", "date": "2023-08-02",
        "creators": [{ "firstName": "Ashish", "lastName": "Vaswani", "creatorType": "author" }, { "firstName": "Noam", "lastName": "Shazeer", "creatorType": "author" }],
        "abstractNote": "The dominant sequence…", "publisher": "arXiv", "number": "arXiv:1706.03762", "archiveID": "arXiv:1706.03762", "DOI": "10.48550/arXiv.1706.03762",
        "url": "http://arxiv.org/abs/1706.03762", "accessDate": "2026-12-22T01:00:00Z", "libraryCatalog": "arXiv.org", "extra": "arXiv:1706.03762 [cs.CL]\nversion: 7",
        "tags": [{ "tag": "Computer Science - Computation and Language", "type": 1 }], "notes": [], "attachments": [], "seeAlso": [],
    })
}

fn bytes(p: &Path) -> Vec<u8> {
    std::fs::read(p).unwrap()
}

#[test]
fn a_paper_its_pdf_a_collection_and_tags() {
    let e = env("paper", &[]);
    assert_eq!(e.post("ping", &json!({})).1["prefs"]["supportsAttachmentUpload"], json!(true));
    let v = e.save("s1", &attention());
    assert_eq!((v["status"].as_str(), v["key"].as_str()), (Some("created"), Some("vaswani2023attention")), "{v}");
    assert_eq!(
        e.read("refs/vaswani2023attention/ref.bib"),
        "@misc{vaswani2023attention,\n  author = {Vaswani, Ashish and Shazeer, Noam},\n  title = {Attention {Is} {All} {You} {Need}},\n  year = {2023},\n  month = aug,\n  publisher = {arXiv},\n  doi = {10.48550/arXiv.1706.03762},\n  url = {http://arxiv.org/abs/1706.03762},\n  keywords = {Computer Science - Computation and Language},\n  note = {arXiv:1706.03762 [cs.CL]},\n  abstract = {The dominant sequence…},\n}\n"
    );
    // The popup's collection, while the PDF is still on its way.
    let vision = e.target("vision");
    assert_eq!(e.post("updateSession", &json!({ "sessionID": "s1", "target": vision, "tags": ["to read", "nlp"], "note": "" })).0, 200);
    let dir = e.p.parent().unwrap().to_path_buf();
    let pdf = bytes(&stamped(&dir, "a.pdf", &["Attention Is All You Need"], Some("arXiv:1706.03762v7 [cs.CL] 2 Aug 2023")));
    // A sign-in page in the PDF's place is refused, and the PDF can still come.
    let (status, v) = e.pdf("saveAttachment", "s1", "a1", "https://arxiv.org/pdf/1706.03762", b"<html>Sign in</html>");
    assert_eq!((status, v["error"].as_str()), (400, Some("not_a_pdf")), "{v}");
    for _ in 0..2 {
        // Sent twice, it is the same PDF: the same answer.
        let (status, v) = e.pdf("saveAttachment", "s1", "a1", "https://arxiv.org/pdf/1706.03762", &pdf);
        assert_eq!((status, v["hasPDF"].as_bool()), (201, Some(true)), "{v}");
    }
    assert!(e.read("refs/vision/vaswani2023attention/lock.toml").contains("url = \"https://arxiv.org/pdf/1706.03762v7\""));
    assert!(e.read("refs/vision/vaswani2023attention/metadata.toml").contains("tags = [\"nlp\", \"to read\"]"));
    assert_eq!(bytes(&e.p.join("refs/vision/vaswani2023attention/vaswani2023attention.pdf")), pdf);
    // A tag taken off again in the popup.
    assert_eq!(e.post("updateSession", &json!({ "sessionID": "s1", "target": vision, "tags": ["nlp"], "note": "" })).0, 200);
    assert!(e.read("refs/vision/vaswani2023attention/metadata.toml").contains("tags = [\"nlp\"]"));
    // A list the person laid out keeps its lines and comments (a bug found: any change to a tag
    // wrote it on one line without them).
    let meta = e.read("refs/vision/vaswani2023attention/metadata.toml");
    std::fs::write(e.p.join("refs/vision/vaswani2023attention/metadata.toml"), meta.replace("[\"nlp\"]", "[\n  \"nlp\", # chapter 2\n  # ask Li\n  \"zoo\",\n]")).unwrap();
    assert_eq!(e.post("updateSession", &json!({ "sessionID": "s1", "target": vision, "tags": ["nlp", "read"], "note": "" })).0, 200);
    assert_eq!(e.read("refs/vision/vaswani2023attention/metadata.toml"), meta.replace("[\"nlp\"]", "[\n  \"nlp\", # chapter 2\n  \"read\",\n  # ask Li\n  \"zoo\",\n]"));
    e.checks();
}

/// A bug found: Zenodo's page and DataCite give a program "authors", a role Zotero's programs
/// haven't. They were written as `collaborator`, and the key had no name in it.
#[test]
fn a_programs_authors_are_its_authors() {
    let e = env("program", &[]);
    let who = json!([{ "firstName": "Glenn", "lastName": "Jocher", "creatorType": "author" }]);
    let v = e.save("s1", &json!({ "id": "item1", "itemType": "computerProgram", "title": "YOLOv5", "date": "2022-11-22", "creators": who, "url": "https://zenodo.org/records/7347926" }));
    assert_eq!(v["key"], "jocher2022yolov5", "{v}");
    assert!(e.read("refs/jocher2022yolov5/ref.bib").contains("  author = {Jocher, Glenn},\n"));
}

/// A bug found: a work with no author nor editor had nobody in the list and no name in its key,
/// though the page named its director or who took part. A video's director comes from a schema
/// older than Zotero 11's, where it stood for the author.
#[test]
fn a_work_without_authors_is_known_by_who_made_it() {
    let e = env("makers", &[]);
    let who = |last: &str, kind: &str| json!({ "firstName": "Ana", "lastName": last, "creatorType": kind });
    let v = e.save("s1", &json!({ "id": "item1", "itemType": "videoRecording", "title": "Deepfake Challenge", "date": "2021", "creators": [who("Delgado", "director")], "url": "https://zenodo.org/records/4835108" }));
    assert_eq!(v["key"], "delgado2021deepfake", "{v}");
    assert!(e.read("refs/delgado2021deepfake/ref.bib").contains("  author = {Delgado, Ana},\n"));
    let v = e.save("s2", &json!({ "id": "item2", "itemType": "manuscript", "title": "Letters Home", "date": "1901", "creators": [who("Okafor", "contributor")], "url": "https://example.org/ms/1" }));
    assert_eq!(v["key"], "okafor1901letters", "{v}");
    let o = Command::new(crate::common::bin()).args(["lib", "list", "--author", "okafor"]).current_dir(&e.p).env("RUNE_DIRS_ROOT", &e.root).output().unwrap();
    let list = String::from_utf8(o.stdout).unwrap();
    assert!(list.contains("okafor1901letters") && list.contains("Okafor "), "{list}");
}

#[test]
fn a_paper_that_is_there_already_changes_only_as_asked() {
    let e = env("again", &[]);
    let dir = e.p.parent().unwrap().to_path_buf();
    let v7 = bytes(&stamped(&dir, "v7.pdf", &["Attention Is All You Need"], Some("arXiv:1706.03762v7 [cs.CL] 2 Aug 2023")));
    let other = bytes(&paper(&dir, "other.pdf", &["Attention Is All You Need", "the publisher's"]));
    e.save("s1", &attention());
    assert_eq!(e.pdf("saveAttachment", "s1", "a1", "https://arxiv.org/pdf/1706.03762v7", &v7).0, 201);
    let before = snapshot(&e.p);

    let v = e.save("s2", &attention());
    assert_eq!((v["status"].as_str(), v["key"].as_str(), &v["choices"]), (Some("duplicate"), Some("vaswani2023attention"), &json!(["replace", "new", "cancel"])), "{v}");
    // Unasked, neither its PDF, its place nor its tags change: Zotero's extension sends all three.
    assert_eq!(e.pdf("saveAttachment", "s2", "a1", "https://arxiv.org/pdf/1706.03762v7", &other).0, 409);
    assert_eq!(e.post("updateSession", &json!({ "sessionID": "s2", "target": e.target("vision"), "tags": ["x"] })).0, 409);
    assert_eq!(snapshot(&e.p), before);

    // Replaced: the PDF alone.
    assert_eq!(e.post("choose", &json!({ "sessionID": "s2", "itemID": "item1", "choice": "replace" })).0, 200);
    assert_eq!(snapshot(&e.p), before);
    assert_eq!(e.pdf("saveAttachment", "s2", "a1", "https://example.org/paper.pdf?token=secret", &other).0, 201);
    assert_eq!(bytes(&e.p.join("refs/vaswani2023attention/vaswani2023attention.pdf")), other);
    // An address that carries a credential isn't written down.
    assert!(!e.read("refs/vaswani2023attention/lock.toml").contains("example.org"));

    // A second item of it, beside the first.
    e.save("s3", &attention());
    let (_, v) = e.post("choose", &json!({ "sessionID": "s3", "itemID": "item1", "choice": "new" }));
    assert_eq!(v["items"][0]["key"], json!("vaswani2023attentiona"), "{v}");
    assert_eq!(e.pdf("saveAttachment", "s3", "a1", "https://arxiv.org/pdf/1706.03762v7", &v7).0, 201);
    e.checks();
}

/// Our extension asks first and sends the answer with the save: it goes straight there, and what was
/// asked meanwhile writes nothing.
#[test]
fn a_save_goes_where_the_person_said() {
    let e = env("chosen", &[]);
    let before = snapshot(&e.p);
    let vision = e.target("vision");
    assert_eq!(snapshot(&e.p), before);
    // A place that isn't there any more: nothing is saved elsewhere instead.
    let (status, v) = e.post("saveItems", &json!({ "sessionID": "s1", "items": [attention()], "target": "C1", "tags": [] }));
    assert_eq!((status, v["error"].as_str()), (400, Some("COLLECTION_NOT_FOUND")), "{v}");
    assert_eq!(snapshot(&e.p), before);
    let (status, v) = e.post("saveItems", &json!({ "sessionID": "s2", "items": [attention()], "target": vision, "tags": ["to read", "中文"] }));
    assert_eq!((status, &v["target"]), (201, &json!(vision)), "{v}");
    assert!(e.read("refs/vision/vaswani2023attention/metadata.toml").contains("tags = [\"to read\", \"中文\"]"));
    // A PDF on its own has them in its header, which is ASCII.
    let pdf = bytes(&paper(e.p.parent().unwrap(), "p.pdf", &["Something nobody knows"]));
    let meta = format!(r#"{{"id":"a1","url":"https://example.org/report.pdf","title":"report","target":"{vision}","tags":["\u4e2d\u6587"]}}"#);
    let (status, v) = e.send(&format!("{}\r\nContent-Type: application/pdf\r\nX-Metadata: {meta}", e.head("saveStandaloneAttachment?sessionID=s3")), &pdf);
    assert_eq!(status, 201, "{v}");
    assert!(e.read("refs/vision/report/metadata.toml").contains("tags = [\"中文\"]"));
    e.checks();
    // The collection deleted since it was offered: a save doesn't make it again.
    std::fs::remove_dir_all(e.p.join("refs/vision")).unwrap();
    let before = snapshot(&e.p);
    let (status, v) = e.post("saveItems", &json!({ "sessionID": "s4", "items": [attention()], "target": vision, "tags": [] }));
    assert_eq!((status, v["error"].as_str()), (400, Some("COLLECTION_NOT_FOUND")), "{v}");
    assert_eq!(snapshot(&e.p), before);
}

/// Several from a page of results: one there already, one that fails, one new; then the failed one
/// again, alone.
#[cfg(unix)]
#[test]
fn several_at_once() {
    let e = env("several", &[]);
    e.save("s1", &attention());
    let before = e.read("refs/vaswani2023attention/ref.bib");
    let links = ["https://arxiv.org/abs/1706.03762v5", "https://dl.acm.org/doi/10.48550/arXiv.1706.03762", "https://arxiv.org/abs/2010.11929"];
    let (_, v) = e.post("known", &json!({ "items": links }));
    assert_eq!(v["items"], json!({ links[0]: "vaswani2023attention", links[1]: "vaswani2023attention" }), "{v}");

    let mut again = attention();
    again["id"] = json!("there");
    let vit = json!({ "id": "new", "itemType": "preprint", "title": "An Image is Worth 16x16 Words", "date": "2021-06-03", "creators": [{ "firstName": "Alexey", "lastName": "Dosovitskiy", "creatorType": "author" }], "DOI": "10.48550/arXiv.2010.11929" });
    let gpt = json!({ "id": "bad", "itemType": "preprint", "title": "Language Models are Few-Shot Learners", "date": "2020-07-22", "creators": [{ "firstName": "Tom", "lastName": "Brown", "creatorType": "author" }], "DOI": "10.48550/arXiv.2005.14165" });
    // A link to nowhere, where its folder would go.
    let blocked = e.p.join("refs/brown2020language");
    std::os::unix::fs::symlink("nowhere", &blocked).unwrap();
    let (status, v) = e.post("saveItems", &json!({ "sessionID": "s2", "uri": "https://arxiv.org/list", "items": [again, vit, gpt] }));
    let went = |v: &Value| v["items"].as_array().unwrap().iter().map(|i| i["status"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    assert_eq!((status, went(&v)), (201, ["duplicate", "created", "failed"].map(String::from).to_vec()), "{v}");
    assert_eq!(e.read("refs/vaswani2023attention/ref.bib"), before);
    std::fs::remove_file(&blocked).unwrap();
    let after = snapshot(&e.p);
    assert_eq!(e.post("retry", &json!({ "sessionID": "s2", "itemID": "new" })).0, 409);
    assert_eq!(snapshot(&e.p), after);
    let (status, v) = e.post("retry", &json!({ "sessionID": "s2", "itemID": "bad" }));
    assert_eq!((status, went(&v)), (200, ["duplicate", "created", "created"].map(String::from).to_vec()), "{v}");

    // When none could be saved, each can still be tried again.
    let bert = json!({ "id": "only", "itemType": "preprint", "title": "BERT: Pre-training of Deep Bidirectional Transformers", "date": "2019-05-24", "creators": [{ "firstName": "Jacob", "lastName": "Devlin", "creatorType": "author" }], "DOI": "10.48550/arXiv.1810.04805" });
    let blocked = e.p.join("refs/devlin2019bert");
    std::os::unix::fs::symlink("nowhere", &blocked).unwrap();
    let (status, v) = e.post("saveItems", &json!({ "sessionID": "s3", "uri": "https://arxiv.org/list", "items": [bert] }));
    assert_eq!((status, went(&v)), (500, vec!["failed".to_string()]), "{v}");
    std::fs::remove_file(&blocked).unwrap();
    let (status, v) = e.post("retry", &json!({ "sessionID": "s3", "itemID": "only" }));
    assert_eq!((status, went(&v)), (200, vec!["created".to_string()]), "{v}");
    e.checks();
}

#[test]
fn a_pdf_on_its_own_and_a_plain_page() {
    let e = env("alone", &[]);
    let dir = e.p.parent().unwrap().to_path_buf();
    let pdf = bytes(&paper(&dir, "p.pdf", &["Something nobody knows"]));
    let (status, v) = e.pdf("saveStandaloneAttachment", "s1", "a1", "https://example.org/files/report.pdf", &pdf);
    assert_eq!((status, v["items"][0]["key"].as_str()), (201, Some("report")), "{v}");
    assert_eq!(e.post("getRecognizedItem", &json!({ "sessionID": "s1" })).0, 200);
    // The same file again is there already.
    let (_, v) = e.pdf("saveStandaloneAttachment", "s2", "a1", "https://example.org/files/report.pdf", &pdf);
    assert_eq!(v["items"][0]["status"], json!("duplicate"), "{v}");

    let (status, v) = e.post("saveSnapshot", &json!({ "sessionID": "s3", "url": "https://me:pw@example.org/blog/post?id=3#top", "referrer": "", "title": "A post" }));
    assert_eq!(status, 201, "{v}");
    let bib = e.read(&format!("refs/{}/ref.bib", v["items"][0]["key"].as_str().unwrap()));
    assert!(bib.starts_with("@online{") && bib.contains("url = {https://example.org/blog/post?id=3}") && bib.contains("urldate = {20"), "{bib}");
    assert_eq!(e.post("saveSingleFile", &json!({ "sessionID": "s3" })).0, 501);
    e.checks();
}

/// The service is reachable from every page a browser shows: none may read or write through it.
#[test]
fn a_web_page_is_let_do_nothing() {
    let e = env("page", &[]);
    let before = snapshot(&e.p);
    let (port, body) = (e.port, json!({ "sessionID": "s1", "items": [attention()] }).to_string());
    let api = "X-Zotero-Connector-API-Version: 3\r\nContent-Type: application/json";
    for head in [
        // What a form or a plain `fetch` can send.
        format!("POST /connector/saveItems HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: text/plain"),
        // The headers it would need the browser's leave for, and the question the browser asks.
        format!("POST /connector/saveItems HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: https://example.org\r\n{api}"),
        format!("OPTIONS /connector/saveItems HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: https://example.org"),
        // A name made to point at this machine.
        format!("POST /connector/saveItems HTTP/1.1\r\nHost: example.org:{port}\r\n{api}"),
        format!("POST /connector/getSelectedCollection HTTP/1.1\r\nHost: 127.0.0.1.example.org:{port}\r\n{api}"),
    ] {
        assert_eq!(e.send(&head, body.as_bytes()).0, 403, "{head}");
    }
    // A target is one the service named, never a path.
    e.save("s2", &attention());
    assert_eq!(e.post("updateSession", &json!({ "sessionID": "s2", "target": "C../../..", "tags": [] })).0, 400);
    std::fs::remove_dir_all(e.p.join("refs/vaswani2023attention")).unwrap();
    assert_eq!(snapshot(&e.p), before);
}

#[test]
fn a_dry_run_writes_nothing() {
    let e = env("dry", &["--dry-run"]);
    let before = snapshot(&e.p);
    assert_eq!(e.save("s1", &attention())["key"], json!("vaswani2023attention"));
    let pdf = bytes(&paper(e.p.parent().unwrap(), "p.pdf", &["Attention"]));
    assert_eq!(e.pdf("saveAttachment", "s1", "a1", "https://arxiv.org/pdf/1706.03762", &pdf).0, 201);
    assert_eq!(e.post("updateSession", &json!({ "sessionID": "s1", "target": e.target("vision"), "tags": ["x"] })).0, 200);
    assert_eq!(snapshot(&e.p), before);
}
