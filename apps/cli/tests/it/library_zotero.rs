//! `lib import zotero` end to end (spec 7.4): a small Zotero database made here, the folders it
//! becomes, and that a database someone else wrote can't put a file outside them.

use crate::common::*;
use crate::library::{project, snapshot};
use rusqlite::Connection;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The tables and columns of Zotero's database the import reads.
const SCHEMA: &str = "
CREATE TABLE libraries (libraryID INTEGER PRIMARY KEY, type TEXT);
CREATE TABLE groups (groupID INTEGER PRIMARY KEY, libraryID INT, name TEXT);
CREATE TABLE itemTypesCombined (itemTypeID INT, typeName TEXT);
CREATE TABLE fieldsCombined (fieldID INT, fieldName TEXT);
CREATE TABLE items (itemID INTEGER PRIMARY KEY, itemTypeID INT, dateAdded TEXT, dateModified TEXT, libraryID INT, key TEXT);
CREATE TABLE itemData (itemID INT, fieldID INT, valueID INT);
CREATE TABLE itemDataValues (valueID INTEGER PRIMARY KEY, value);
CREATE TABLE creators (creatorID INTEGER PRIMARY KEY, firstName TEXT, lastName TEXT, fieldMode INT);
CREATE TABLE creatorTypes (creatorTypeID INTEGER PRIMARY KEY, creatorType TEXT);
CREATE TABLE itemCreators (itemID INT, creatorID INT, creatorTypeID INT, orderIndex INT);
CREATE TABLE itemNotes (itemID INTEGER PRIMARY KEY, parentItemID INT, note TEXT, title TEXT);
CREATE TABLE itemAttachments (itemID INTEGER PRIMARY KEY, parentItemID INT, linkMode INT, contentType TEXT, path TEXT);
CREATE TABLE itemAnnotations (itemID INTEGER PRIMARY KEY, parentItemID INT, type INT, authorName TEXT, text TEXT, comment TEXT, color TEXT, pageLabel TEXT, position TEXT, isExternal INT);
CREATE TABLE tags (tagID INTEGER PRIMARY KEY, name TEXT);
CREATE TABLE itemTags (itemID INT, tagID INT, type INT);
CREATE TABLE collections (collectionID INTEGER PRIMARY KEY, collectionName TEXT, parentCollectionID INT, libraryID INT);
CREATE TABLE collectionItems (collectionID INT, itemID INT);
CREATE TABLE deletedItems (itemID INTEGER PRIMARY KEY);
CREATE TABLE deletedCollections (collectionID INTEGER PRIMARY KEY);
CREATE TABLE relationPredicates (predicateID INTEGER PRIMARY KEY, predicate TEXT);
CREATE TABLE itemRelations (itemID INT, predicateID INT, object TEXT);
INSERT INTO libraries VALUES (1, 'user'), (2, 'feed');
INSERT INTO creatorTypes VALUES (1, 'author');
";

/// A Zotero data folder being filled.
struct Zotero {
    dir: PathBuf,
    db: Connection,
}

impl Zotero {
    fn new(dir: &Path) -> Zotero {
        let dir = dir.join("Zotero");
        std::fs::create_dir_all(dir.join("storage")).unwrap();
        let db = Connection::open(dir.join("zotero.sqlite")).unwrap();
        db.execute_batch(SCHEMA).unwrap();
        Zotero { dir, db }
    }

    fn sql(&self, q: &str) {
        self.db.execute_batch(q).unwrap();
    }

    /// Item `id` of type `kind`, with these fields and one author.
    fn item(&self, id: i64, kind: &str, fields: &[(&str, &str)], author: Option<(&str, &str)>) {
        self.db.execute("INSERT INTO itemTypesCombined SELECT count(*) + 1, ?1 FROM itemTypesCombined WHERE NOT EXISTS (SELECT 1 FROM itemTypesCombined WHERE typeName = ?1) HAVING count(*) >= 0 AND NOT EXISTS (SELECT 1 FROM itemTypesCombined WHERE typeName = ?1)", [kind]).unwrap();
        self.db.execute("INSERT INTO items SELECT ?1, itemTypeID, printf('2021-02-03 04:05:%02d', ?1), '2021-02-03 04:06:00', 1, printf('KEY%05d', ?1) FROM itemTypesCombined WHERE typeName = ?2", (id, kind)).unwrap();
        for (name, value) in fields {
            self.db.execute("INSERT INTO fieldsCombined SELECT count(*) + 1, ?1 FROM fieldsCombined HAVING NOT EXISTS (SELECT 1 FROM fieldsCombined WHERE fieldName = ?1)", [name]).unwrap();
            self.db.execute("INSERT INTO itemDataValues (value) VALUES (?1)", [value]).unwrap();
            self.db.execute("INSERT INTO itemData SELECT ?1, fieldID, ?2 FROM fieldsCombined WHERE fieldName = ?3", (id, self.db.last_insert_rowid(), name)).unwrap();
        }
        if let Some((first, last)) = author {
            self.db.execute("INSERT INTO creators (firstName, lastName, fieldMode) VALUES (?1, ?2, 0)", (first, last)).unwrap();
            self.db.execute("INSERT INTO itemCreators VALUES (?1, ?2, 1, 0)", (id, self.db.last_insert_rowid())).unwrap();
        }
    }

    /// Attachment `id`: `path` as Zotero writes it, and the bytes in its storage folder.
    fn file(&self, id: i64, parent: Option<i64>, mime: &str, path: &str, bytes: Option<&[u8]>) {
        self.item(id, "attachment", &[], None);
        self.db.execute("INSERT INTO itemAttachments VALUES (?1, ?2, 0, ?3, ?4)", (id, parent, mime, path)).unwrap();
        if let Some(b) = bytes {
            let d = self.dir.join(format!("storage/KEY{id:05}"));
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join(path.trim_start_matches("storage:")), b).unwrap();
        }
    }

    fn mark(&self, id: i64, on: i64, kind: i64, [text, comment, color]: [&str; 3], position: &str) {
        self.item(id, "annotation", &[], None);
        self.db.execute("INSERT INTO itemAnnotations VALUES (?1, ?2, ?3, '', ?4, ?5, ?6, '1', ?7, 0)", (id, on, kind, text, comment, color, position)).unwrap();
    }
}

fn import(at: &Path, root: &Path, z: &Zotero, more: &[&str]) -> serde_json::Value {
    let o = Command::new(bin()).args(["lib", "import", "zotero", "--json", "--from"]).arg(&z.dir).args(more).current_dir(at).env("RUNE_DIRS_ROOT", root).env("HOME", root).output().unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    serde_json::from_slice(&o.stdout).unwrap()
}

#[test]
fn a_library_comes_in_whole_and_once() {
    let (dir, root) = project("zotero");
    let src = tmp("zotero-src");
    let z = Zotero::new(&src);
    let pdf = std::fs::read(fixture(&src)).unwrap();
    let video: Vec<u8> = (0..70_000u32).map(|i| (i % 251) as u8).collect();
    z.item(1, "journalArticle", &[("title", "Deep <i>nets</i>"), ("date", "2020-03-15 March 15, 2020"), ("DOI", "10.1234/x"), ("citationKey", "mykey"), ("callNumber", "QA 1")], Some(("Ada", "Lovelace")));
    z.file(2, Some(1), "application/pdf", "storage:Lovelace 2020.pdf", Some(&pdf));
    z.file(3, Some(1), "video/mp4", "storage:talk.mp4", Some(&video));
    z.file(4, Some(1), "audio/mpeg", "storage:讲座.mp3", Some(b"ID3 sound"));
    z.file(5, Some(1), "application/pdf", "storage:gone.pdf", None);
    z.item(6, "note", &[], None);
    z.sql("INSERT INTO itemNotes VALUES (6, 1, '<div data-schema-version=\"9\"><h1>Idea</h1><p>It is <strong>new</strong></p></div>', 'Idea')");
    // In two collections, the deeper one is its folder and the other has a link; one more item, and one in the trash.
    z.sql("INSERT INTO collections VALUES (1, 'ML', NULL, 1), (2, 'Vision: 1', 1, 1), (3, 'To read', NULL, 1); INSERT INTO collectionItems VALUES (1, 1), (2, 1), (3, 1)");
    z.sql("INSERT INTO tags VALUES (1, 'mine'), (2, 'publisher word'); INSERT INTO itemTags VALUES (1, 1, 0), (1, 2, 1)");
    z.mark(7, 2, 1, ["Hello World", "why <b>this</b>", "#2ea8e5"], r#"{"pageIndex":0,"rects":[[72,695,210,722]]}"#);
    z.mark(8, 2, 3, ["", "", "#ffd400"], r#"{"pageIndex":1,"rects":[[100,200,300,400]]}"#);
    // Neither has a place here: one says none, the other is on a page the PDF hasn't got.
    z.mark(10, 2, 1, ["nowhere", "", "#ffd400"], r#"{"pageIndex":0}"#);
    z.mark(11, 2, 1, ["too far", "", "#ffd400"], r#"{"pageIndex":900,"rects":[[72,695,210,722]]}"#);
    z.item(9, "book", &[("title", "Trashed")], None);
    // Zotero may be running, its database locked and the last changes in its log only: neither
    // stops the import, and not a file of its folder changes or is added.
    z.sql("PRAGMA locking_mode = EXCLUSIVE; PRAGMA journal_mode = WAL; INSERT INTO deletedItems VALUES (9)");
    let before = snapshot(&z.dir);

    // The dry run counts what the import then brings.
    let mut dry = import(&dir, &root, &z, &["--dry-run"]);
    let doc = import(&dir, &root, &z, &[]);
    dry["dry_run"] = false.into();
    assert_eq!(dry, doc);
    assert_eq!(doc["schema"], "lanti.lib-import/1");
    assert_eq!((&doc["imported"], &doc["files"], &doc["annotations"], &doc["notes"]), (&1.into(), &3.into(), &2.into(), &1.into()), "{doc}");
    assert_eq!((&doc["problems"]["missing_file"], &doc["problems"]["annotation_skipped"]), (&1.into(), &2.into()));
    let item = dir.join("refs/ML/Vision - 1/mykey");
    let read = |n: &str| std::fs::read_to_string(item.join(n)).unwrap();
    assert_eq!(std::fs::read(item.join("mykey.pdf")).unwrap(), pdf);
    assert_eq!(std::fs::read(item.join("assets/talk.mp4")).unwrap(), video);
    assert_eq!(std::fs::read(item.join("assets/讲座.mp3")).unwrap(), b"ID3 sound");
    assert_eq!(read("assets/notes.md"), "# Idea\n\nIt is **new**\n");
    assert_eq!(std::fs::read_to_string(dir.join("refs/To read/mykey/link.toml")).unwrap(), "item = \"mykey\"\npath = \"../../ML/Vision - 1/mykey\"\n");
    let bib = read("ref.bib");
    for part in ["@article{mykey,", "author = {Lovelace, Ada}", "\\textit{nets}", "year = {2020}", "day = {15}", "doi = {10.1234/x}", "callnumber = {QA 1}", "keywords = {publisher word}"] {
        assert!(bib.contains(part), "{part} in {bib}");
    }
    let meta = read("metadata.toml");
    assert!(meta.contains(r#"tags = ["mine"]"#) && meta.contains("added = 2021-02-03T04:05:01Z"), "{meta}");
    let marks = read("annotation.jsonc");
    assert!(marks.contains(r##""kind": "highlight", "color": "#2ea8e5", "quads": [[72.0, 695.0, 210.0, 695.0, 72.0, 722.0, 210.0, 722.0]], "quote": "Hello World""##), "{marks}");
    assert!(marks.contains(r#""comment": "why this""#) && marks.contains(r#""page": 2, "kind": "square""#), "{marks}");
    assert_eq!(snapshot(&z.dir), before, "Zotero's data is as it was");

    // Again: nothing new, nothing changed.
    let made = snapshot(&dir);
    let doc = import(&dir, &root, &z, &[]);
    assert_eq!((&doc["imported"], &doc["already"]), (&0.into(), &1.into()));
    assert_eq!(snapshot(&dir), made);

    // Nor when it was merged with another since (spec 3.4), whose folder is another and which is
    // both of the items there.
    let merged = dir.join("refs/other");
    std::fs::rename(&item, &merged).unwrap();
    std::fs::write(merged.join("metadata.toml"), meta.replace("zotero = \"", "zotero = [\"zotero://select/library/items/GONE\", \"").replace("KEY00001\"", "KEY00001\"]")).unwrap();
    std::fs::write(merged.join("ref.bib"), "@misc{other,\n  title = {Other},\n}\n").unwrap();
    let doc = import(&dir, &root, &z, &[]);
    assert_eq!((&doc["imported"], &doc["already"]), (&0.into(), &1.into()), "{doc}");
}

/// What an import couldn't bring it says, and the next one brings that, once, when it can be had: a
/// file linked from a folder that wasn't known, a page and a file that weren't on this computer.
/// The marks and notes on them come in without them, and a copy of the item gets them too.
#[test]
fn what_an_import_missed_comes_with_the_next() {
    let (dir, root) = project("zotero-again");
    let src = tmp("zotero-again-src");
    let z = Zotero::new(&src);
    let pdf = std::fs::read(fixture(&src)).unwrap();
    z.item(1, "book", &[("title", "A book"), ("citationKey", "book")], None);
    z.file(2, Some(1), "application/pdf", "attachments:sub/linked.pdf", None);
    z.mark(3, 2, 1, ["Hello World", "mine", "#ffd400"], r#"{"pageIndex":0,"rects":[[72,695,210,722]]}"#);
    z.file(4, Some(1), "text/html", "", None);
    z.sql("UPDATE itemAttachments SET linkMode = 2 WHERE itemID = 2; UPDATE itemAttachments SET linkMode = 3, path = NULL WHERE itemID = 4; INSERT INTO itemNotes VALUES (4, NULL, '<p>on a link</p>', '')");
    for (id, words) in [(5, "one page"), (7, "other page")] {
        z.file(id, Some(1), "text/html", "storage:index.html", Some(b"<p>x</p>"));
        std::fs::write(z.dir.join(format!("storage/KEY{id:05}/s.css")), "p {}").unwrap();
        z.mark(id + 1, id, 1, [words, "", "#ffd400"], r#"{"type":"CssSelector","value":"p"}"#);
    }
    z.file(9, Some(1), "text/plain", "storage:data.csv", None);
    z.file(10, Some(1), "text/html", "storage:late.html", None);
    z.mark(11, 10, 1, ["late words", "", "#ffd400"], r#"{"type":"CssSelector","value":"p"}"#);
    let item = dir.join("refs/book");
    let read = |n: &str| std::fs::read_to_string(item.join(n)).unwrap();

    let doc = import(&dir, &root, &z, &[]);
    assert_eq!((&doc["annotations"], &doc["notes"], &doc["problems"]["missing_file"]), (&4.into(), &1.into(), &3.into()), "{doc}");
    assert!(read("annotation.jsonc").contains(r#""file": "book.pdf""#));
    assert_eq!(read("assets/notes.md"), "on a link\n");
    assert!(read("assets/index annotations.md").contains("one page") && read("assets/index 2 annotations.md").contains("other page"));

    // Still not there: said again, and nothing changes.
    let made = snapshot(&dir);
    let doc = import(&dir, &root, &z, &[]);
    assert_eq!((&doc["already"], &doc["problems"]["missing_file"]), (&1.into(), &3.into()), "{doc}");
    assert_eq!(snapshot(&dir), made);

    // All can be had now. What the person wrote meanwhile stays.
    std::fs::create_dir_all(src.join("files/sub")).unwrap();
    std::fs::write(src.join("files/sub/linked.pdf"), &pdf).unwrap();
    std::fs::create_dir_all(z.dir.join("storage/KEY00009")).unwrap();
    std::fs::write(z.dir.join("storage/KEY00009/data.csv"), "1,2").unwrap();
    std::fs::write(item.join("assets/notes.md"), "changed").unwrap();
    std::fs::remove_file(item.join("assets/index annotations.md")).unwrap();
    std::fs::create_dir_all(z.dir.join("storage/KEY00010/img")).unwrap();
    std::fs::write(z.dir.join("storage/KEY00010/late.html"), "<p>x</p>").unwrap();
    std::fs::write(z.dir.join("storage/KEY00010/img/a.png"), "png").unwrap();
    let copied = Command::new(bin()).args(["lib", "copy", "book", "--collection", "Other"]).current_dir(&dir).env("RUNE_DIRS_ROOT", &root).output().unwrap();
    assert!(copied.status.success(), "{}", String::from_utf8_lossy(&copied.stderr));
    let base = src.join("files").to_str().unwrap().to_string();
    let doc = import(&dir, &root, &z, &["--linked-files", &base]);
    assert_eq!((&doc["completed"], &doc["files"], &doc["annotations"]), (&2.into(), &8.into(), &0.into()), "{doc}");
    assert_eq!(std::fs::read(dir.join("refs/Other/booka/booka.pdf")).unwrap(), pdf);
    assert_eq!((read("assets/late/late.html"), read("assets/late/img/a.png")), ("<p>x</p>".into(), "png".into()));
    assert_eq!(std::fs::read(item.join("book.pdf")).unwrap(), pdf);
    assert_eq!((read("data.csv"), read("assets/notes.md")), ("1,2".into(), "changed".into()));
    let marks = read("annotation.jsonc");
    assert!(marks.contains(r#""quote": "Hello World""#) && marks.contains(r#""before""#) && marks.contains(r#""comment": "mine""#), "{marks}");
    assert!(!item.join("assets/index annotations.md").exists(), "deleted here, it doesn't come back");

    // It has everything now, and what is deleted here stays so.
    std::fs::remove_file(item.join("book.pdf")).unwrap();
    std::fs::remove_dir_all(item.join("assets/late")).unwrap();
    let made = snapshot(&dir);
    let doc = import(&dir, &root, &z, &["--linked-files", &base]);
    assert_eq!((&doc["already"], &doc["problems"]), (&1.into(), &serde_json::json!({})), "{doc}");
    assert_eq!(snapshot(&dir), made);
}

/// Marks in a book (EPUB) are marks here, whose places Zotero has as steps through a chapter; where it
/// was left comes too. Of a book that isn't on this computer they wait for it.
#[test]
fn marks_in_a_book_come_in_as_marks() {
    let (dir, root) = project("zotero-book");
    let src = tmp("zotero-book-src");
    let z = Zotero::new(&src);
    // A script and an entity of XHTML's, a list's numbers and the white space between: all in the way.
    let chapter = "\n<h1>One</h1>\n<script>var x = 'not text';</script><p>A caf&#233; &amp; a <i>small</i> tree, a tree.</p>\n<ol><li>First</li><li>Second tree</li></ol>";
    let bytes = std::fs::read(book(&src, "b.epub", "<dc:title>A book</dc:title>", chapter)).unwrap();
    let cfi = |path: &str| format!(r#"{{"type":"FragmentSelector","conformsTo":"http://www.idpf.org/epub/linking/cfi/epub-cfi.html","value":"epubcfi(/6/2[a]!{path})"}}"#);
    for (id, key, had) in [(1, "here", true), (11, "later", false)] {
        z.item(id, "book", &[("title", key), ("citationKey", key)], None);
        z.file(id + 1, Some(id), "application/epub+zip", "storage:b.epub", had.then_some(&bytes));
        // From within the italics to the second of two same words; a note; an underline in the list.
        z.mark(id + 2, id + 1, 1, ["all tree, a tree", "why", "#2ea8e5"], &cfi("/4/6,/2/1:2,/3:13"));
        z.mark(id + 3, id + 1, 2, ["", "beside", "#ffd400"], &cfi("/4/8/4/1:0"));
        z.mark(id + 4, id + 1, 5, ["Second", "", "#5fb236"], &cfi("/4/8/4,/1:0,/1:6"));
    }
    z.sql("CREATE TABLE syncedSettings (setting TEXT, libraryID INT, value TEXT); INSERT INTO syncedSettings VALUES ('lastPageIndex_u_KEY00002', 1, '\"/6/2!/4/8/4/1:0\"')");

    let doc = import(&dir, &root, &z, &[]);
    assert_eq!((&doc["imported"], &doc["annotations"], &doc["problems"]), (&2.into(), &6.into(), &serde_json::json!({ "missing_file": 1 })), "{doc}");
    let marks = |key: &str| std::fs::read_to_string(dir.join("refs").join(key).join("annotation.jsonc")).unwrap();
    let placed = marks("here");
    for part in [r##""at": [12, 25], "kind": "highlight", "color": "#2ea8e5", "quote": "all tree, a tree""##, r##""comment": "why""##, r##""kind": "underline", "color": "#5fb236", "quote": "Second""##, r##""kind": "note", "color": "#ffd400""##] {
        assert!(placed.contains(part), "{part} in {placed}");
    }
    assert!(!placed.contains("unlocated") && !placed.contains("cfi"), "{placed}");
    let waits = marks("later");
    assert!(waits.matches(r#""unlocated": true"#).count() == 3 && waits.contains(r#""file": "later.epub""#) && waits.contains(r#""quote": "all tree, a tree""#), "{waits}");
    // Left at the list's second line, which the layout has as a block of its own.
    let lock = std::fs::read_to_string(dir.join("refs/here/lock.toml")).unwrap();
    let hash = lock.split('"').find(|s| s.starts_with("blake3:")).unwrap();
    let state = Command::new(bin()).args(["lib", "state", "get", hash, "--json"]).current_dir(&dir).env("RUNE_DIRS_ROOT", &root).output().unwrap();
    let state: serde_json::Value = serde_json::from_slice(&state.stdout).unwrap();
    assert_eq!((&state["attachment"]["book"]["block"], &state["attachment"]["book"]["pages"]), (&4.into(), &1.into()), "{state}");

    std::fs::create_dir_all(z.dir.join("storage/KEY00012")).unwrap();
    std::fs::write(z.dir.join("storage/KEY00012/b.epub"), &bytes).unwrap();
    let doc = import(&dir, &root, &z, &[]);
    assert_eq!((&doc["completed"], &doc["files"]), (&1.into(), &1.into()), "{doc}");
    let without_ids = |s: &str| s.lines().map(|l| l.split_once(r#""chapter""#).map_or("", |(_, l)| l.split(r#", "created""#).next().unwrap_or(l)).to_string()).collect::<Vec<_>>();
    assert_eq!(without_ids(&marks("later")), without_ids(&placed));
}

/// What marks in a book wait for can come otherwise than by an import: given by the person, it has them at
/// their places at once; put there by hand, with the next import. Until then nothing says that they were
/// found. Two books waited for both come once their items are one.
#[test]
fn a_book_marks_wait_for_can_come_from_the_person() {
    let (dir, root) = project("zotero-book-given");
    let src = tmp("zotero-book-given-src");
    let z = Zotero::new(&src);
    // The words are there twice, so that they alone don't say where the mark was.
    let given = book(&src, "b.epub", "<dc:title>A book</dc:title>", "<p>Some words here. Some words here.</p>");
    let at = |path: &str| format!(r#"{{"type":"FragmentSelector","value":"epubcfi(/6/2!{path})"}}"#);
    for (id, key) in [(1, "given"), (11, "put"), (21, "one"), (31, "two")] {
        z.item(id, "book", &[("title", key), ("citationKey", key)], None);
        z.file(id + 1, Some(id), "application/epub+zip", "storage:b.epub", None);
        z.mark(id + 2, id + 1, 1, ["Some words", "", "#2ea8e5"], &at("/4/2,/1:17,/1:27"));
        z.mark(id + 3, id + 1, 2, ["", "a note", "#ffd400"], &at("/4/2/1:5"));
    }
    import(&dir, &root, &z, &[]);
    let run = |args: &[&str]| {
        let o = Command::new(bin()).args(args).current_dir(&dir).env("RUNE_DIRS_ROOT", &root).output().unwrap();
        assert!(o.status.success(), "{args:?}: {}", String::from_utf8_lossy(&o.stderr));
        String::from_utf8(o.stdout).unwrap()
    };
    let marks = |key: &str| std::fs::read_to_string(dir.join("refs").join(key).join("annotation.jsonc")).unwrap();
    let placed = |key: &str| {
        let m = marks(key);
        assert!(m.contains(r#""at": [14, 23]"#) && m.contains(r#""at": [4, 4]"#) && !m.contains("unlocated") && !m.contains("cfi"), "{m}");
    };

    run(&["lib", "add", given.to_str().unwrap(), "--to", "given"]);
    placed("given");

    std::fs::copy(&given, dir.join("refs/put/put.epub")).unwrap();
    import(&dir, &root, &z, &[]);
    placed("put");

    run(&["lib", "merge", "one", "two"]);
    for id in [22, 32] {
        let there = z.dir.join(format!("storage/KEY{id:05}"));
        std::fs::create_dir_all(&there).unwrap();
        book(&there, "b.epub", &format!("<dc:title>{id}</dc:title>"), "<p>Some words here. Some words here.</p>");
    }
    import(&dir, &root, &z, &[]);
    let books = std::fs::read_dir(dir.join("refs/one")).unwrap().filter(|f| f.as_ref().unwrap().path().extension().is_some_and(|e| e == "epub")).count();
    assert_eq!(books, 2);
    assert_eq!(marks("one").matches(r#""at": [14, 23]"#).count(), 2, "{}", marks("one"));
}

/// A mark whose place isn't in the book says so, and isn't one on no words that nobody sees; one without
/// Zotero's words is on those at its place; one after something hidden has its first letters.
#[test]
fn a_mark_in_a_book_is_on_its_words_or_says_it_is_lost() {
    let (dir, root) = project("zotero-book-odd");
    let src = tmp("zotero-book-odd-src");
    let z = Zotero::new(&src);
    let chapter = "<p>Alpha beta gamma.</p><p style=\"display:none\">the hidden one</p><p>the shown words, and more of them</p>";
    let bytes = std::fs::read(book(&src, "b.epub", "<dc:title>A book</dc:title>", chapter)).unwrap();
    z.item(1, "book", &[("title", "odd"), ("citationKey", "odd")], None);
    z.file(2, Some(1), "application/epub+zip", "storage:b.epub", Some(&bytes));
    for (id, words, path) in [(3, "of another edition", "/4/2,/1:400,/1:420"), (4, "", "/4/2,/1:0,/1:5"), (5, "the shown", "/4/6,/1:0,/1:9")] {
        z.mark(id, 2, 1, [words, "", "#2ea8e5"], &format!(r#"{{"type":"FragmentSelector","value":"epubcfi(/6/2!{path})"}}"#));
    }
    import(&dir, &root, &z, &[]);
    let marks = std::fs::read_to_string(dir.join("refs/odd/annotation.jsonc")).unwrap();
    let of = |part: &str| marks.lines().find(|l| l.contains(part)).unwrap_or_else(|| panic!("{part} in {marks}"));
    assert!(of(r#""quote": "of another edition""#).contains(r#""unlocated": true"#), "{marks}");
    assert!(of(r#""quote": "Alpha""#).contains(r#""at": [0, 5]"#) && of(r#""quote": "the shown""#).contains(r#""at": [15, 23]"#), "{marks}");
}

/// A book from anyone can name a long text and then say that name a thousand times: read so, one of
/// 100 KB took all the memory there was.
#[test]
fn a_book_that_grows_as_it_is_read_is_not_read() {
    let (dir, root) = project("zotero-book-grows");
    let src = tmp("zotero-book-grows-src");
    let z = Zotero::new(&src);
    let path = book_from(&src, "b.epub", "<dc:title>A book</dc:title>", &format!("<!DOCTYPE html [<!ENTITY a \"{}\">]>", "x".repeat(1000)), &format!("<p>Some words.</p><p>{}</p>", "&a;".repeat(1000)));
    z.item(1, "book", &[("title", "grows"), ("citationKey", "grows")], None);
    z.file(2, Some(1), "application/epub+zip", "storage:b.epub", Some(&std::fs::read(path).unwrap()));
    // Without its words, which would find it too.
    z.mark(3, 2, 1, ["", "", "#2ea8e5"], r#"{"type":"FragmentSelector","value":"epubcfi(/6/2!/4/2,/1:0,/1:4)"}"#);
    import(&dir, &root, &z, &[]);
    let marks = std::fs::read_to_string(dir.join("refs/grows/annotation.jsonc")).unwrap();
    assert!(marks.contains(r#""unlocated": true"#), "{marks}");
}

/// An identifier in its field and again in Extra, where Zotero's own plugins and older versions
/// put it: the item comes in whole, and a second, different one stays with the remarks.
#[test]
fn what_is_related_there_is_related_here() {
    let (dir, root) = project("zotero-related");
    let z = Zotero::new(&tmp("zotero-related-src"));
    for (id, key) in [(1, "one"), (2, "two"), (3, "three")] {
        z.item(id, "book", &[("title", key), ("citationKey", key)], None);
    }
    z.item(4, "book", &[("title", "Trashed"), ("citationKey", "gone")], None);
    z.sql("INSERT INTO deletedItems VALUES (4); INSERT INTO relationPredicates VALUES (1, 'dc:relation'), (2, 'dc:replaces')");
    for (from, to) in [(1, 2), (2, 1), (1, 3), (3, 1), (2, 3), (3, 2), (1, 4)] {
        z.sql(&format!("INSERT INTO itemRelations VALUES ({from}, 1, 'http://zotero.org/users/local/abc/items/KEY{to:05}')"));
    }
    import(&dir, &root, &z, &[]);
    let file = snapshot(&dir).into_iter().find(|(p, _)| !format!("{p:?}").contains("refs") && format!("{p:?}").contains(".toml")).unwrap();
    assert!(String::from_utf8_lossy(&file.1).contains("  [\"one\", \"three\", \"two\"],\n]"), "{file:?}");
}

#[test]
fn an_identifier_given_twice_loses_nothing() {
    let (dir, root) = project("zotero-twice");
    let z = Zotero::new(&tmp("zotero-twice-src"));
    z.item(1, "journalArticle", &[("title", "Doubled"), ("date", "2020-03-15 March 15, 2020"), ("DOI", "10.1234/x"), ("citationKey", "one"), ("extra", "DOI: https://doi.org/10.1234/X\nPMID: 123\nPMID: 456\nmy own remark")], Some(("Ada", "Lovelace")));
    let doc = import(&dir, &root, &z, &[]);
    assert_eq!(doc["imported"], 1, "{doc}");
    let bib = std::fs::read_to_string(dir.join("refs/one/ref.bib")).unwrap();
    for part in ["@article{one,", "author = {Lovelace, Ada}", "year = {2020}", "doi = {10.1234/x}", "pmid = {123}", "note = {PMID: 456\nmy own remark}"] {
        assert!(bib.contains(part), "{part} in {bib}");
    }
}

/// A tag never closed made a `ref.bib` that couldn't be read, and nothing said so; a remark under a date
/// in `Extra` became a part of the date.
#[test]
fn what_is_odd_in_zotero_is_read_here() {
    let (dir, root) = project("zotero-odd");
    let z = Zotero::new(&tmp("zotero-odd-src"));
    z.item(1, "book", &[("title", "On <span class=\"nocase\">mRNA and <i>e. coli</i>"), ("date", "2020"), ("citationKey", "one"), ("extra", "Original Date: 1927\nread again in 1999")], Some(("Ada", "Lovelace")));
    z.item(2, "book", &[("title", "On <span class=\"nocase\"><i>e. coli</i> now</span>"), ("date", "2020"), ("citationKey", "two")], Some(("Martin and Luther, Jr.", "King")));
    import(&dir, &root, &z, &[]);
    let cite = |key: &str| String::from_utf8(Command::new(bin()).args(["lib", "cite", "--bibliography", key, "--style", "apa"]).current_dir(&dir).env("RUNE_DIRS_ROOT", &root).output().unwrap().stdout).unwrap();
    let (one, two) = (cite("one"), cite("two"));
    assert!(one.contains("Lovelace, A. (2020)") && one.contains("1927") && !one.contains("1999"), "{one}");
    assert!(two.contains("King, M. and L., Jr. (2020)") && two.contains("e. coli now"), "{two}");
}

/// A database can come from someone else (a shared folder, a copy sent along): a name in it with a
/// path must neither read a file outside its attachment's folder nor write one outside the item's.
#[test]
fn every_date_comes_into_a_new_collection() {
    let (dir, root) = project("zotero-dates");
    let z = Zotero::new(&tmp("zotero-dates-src"));
    z.item(1, "patent", &[("title", "Lamp"), ("issueDate", "2010-03-04 2010-03-04")], Some(("Ada", "Smith")));
    z.item(2, "book", &[("title", "Uncertain"), ("date", "0000-00-00 19--")], Some(("Ada", "Smith")));
    // In no collection, so straight into the one asked for, which isn't there yet.
    let doc = import(&dir, &root, &z, &["--collection", "from/zotero"]);
    assert_eq!((&doc["imported"], &doc["failed"]), (&2.into(), &0.into()), "{doc}");
    let bib = |key: &str| std::fs::read_to_string(dir.join("refs/from/zotero").join(key).join("ref.bib")).unwrap();
    assert!(bib("smith2010lamp").contains("year = {2010}"));
    assert!(bib("smithuncertain").contains("datetext = {19--}"));
}

#[test]
fn a_name_with_a_path_stays_inside() {
    let (dir, root) = project("zotero-paths");
    let src = tmp("zotero-paths-src");
    let z = Zotero::new(&src);
    std::fs::write(z.dir.join("secret.txt"), "secret").unwrap();
    z.item(1, "book", &[("title", "A book"), ("citationKey", "../../../out")], None);
    z.file(2, Some(1), "text/plain", "storage:../../secret.txt", None);
    z.file(3, Some(1), "text/plain", "storage:..", None);
    z.file(4, Some(1), "text/plain", "storage:a.txt", Some(b"a"));
    z.sql("UPDATE items SET key = '../storage/KEY00004' WHERE itemID = 4");
    z.sql("INSERT INTO collections VALUES (1, '../../up', NULL, 1), (2, '..', 1, 1); INSERT INTO collectionItems VALUES (2, 1)");
    z.item(5, "note", &[], None);
    z.sql("INSERT INTO itemNotes VALUES (5, NULL, '<p>x</p>', '../../note')");
    let doc = import(&dir, &root, &z, &[]);
    assert_eq!((&doc["imported"], &doc["files"], &doc["problems"]["missing_file"]), (&1.into(), &0.into(), &3.into()), "{doc}");
    let made: Vec<String> = snapshot(&dir).into_keys().filter(|n| n.starts_with("refs/")).collect();
    assert_eq!(made, ["refs/-..-note.md", "refs/-..-up/Untitled/book/metadata.toml", "refs/-..-up/Untitled/book/ref.bib"]);
    for up in ["up", "out", "note.md", "refs/up", "refs/out", "refs/note.md"] {
        assert!(!dir.join("..").join(up).exists() && !dir.join(up).exists(), "{up} was written outside");
    }
}

/// The same for what is in its notes and fields: a note that made the parser look through all of
/// it at each `&` or `<` never ended, and an access date was written into `ref.bib` as it was.
#[test]
fn a_hostile_note_and_field_come_in() {
    let (dir, root) = project("zotero-hostile");
    let z = Zotero::new(&tmp("zotero-hostile-src"));
    z.item(1, "book", &[("title", "A book"), ("citationKey", "book"), ("url", "https://example.com"), ("accessDate", "2020}, evil = {{")], None);
    for (id, html) in [(2, "<p>".to_string() + &"&".repeat(1_000_000)), (3, "<b ".repeat(300_000)), (4, "<style></style>".repeat(60_000) + "end"), (5, "<a \">\"".repeat(150_000))] {
        z.item(id, "note", &[], None);
        z.db.execute("INSERT INTO itemNotes VALUES (?1, 1, ?2, ?3)", (id, html, format!("n{id}"))).unwrap();
    }
    let doc = import(&dir, &root, &z, &[]);
    assert_eq!((&doc["imported"], &doc["notes"]), (&1.into(), &4.into()), "{doc}");
    let check = Command::new(bin()).args(["lib", "check"]).current_dir(&dir).env("RUNE_DIRS_ROOT", &root).output().unwrap();
    assert!(check.status.success(), "{}", String::from_utf8_lossy(&check.stdout));
}

/// An import that couldn't write says why in its report, on stdout with `--json` like the rest: it
/// said `stopped` and nothing more.
#[test]
fn an_import_that_fails_says_why() {
    let (dir, root) = project("zotero-fails");
    let z = Zotero::new(&tmp("zotero-fails-src"));
    z.item(1, "note", &[], None);
    z.sql("INSERT INTO itemNotes VALUES (1, NULL, '<p>x</p>', 'Loose')");
    z.sql("INSERT INTO collections VALUES (1, 'ML', NULL, 1); INSERT INTO collectionItems VALUES (1, 1)");
    // A file where the references' folder goes.
    std::fs::remove_dir(dir.join("refs")).unwrap();
    std::fs::write(dir.join("refs"), "").unwrap();
    let o = Command::new(bin()).args(["lib", "import", "zotero", "--json", "--from"]).arg(&z.dir).current_dir(&dir).env("RUNE_DIRS_ROOT", &root).env("HOME", &root).output().unwrap();
    let doc: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(o.status.code(), Some(3), "{doc}");
    assert!(doc["stopped"] == true && doc["error"]["message"].is_string(), "{doc}");
}
