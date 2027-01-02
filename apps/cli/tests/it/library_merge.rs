//! Items merged (spec 3.4): what the one is made of, that it can be taken back to the byte, and that
//! the originals reach the trash whole. Through the library, as only on Linux can the trash the
//! command uses be one of the test's own.

use crate::common::*;
use crate::library::{project, put, snapshot};
use lanti_library::combine::{self, How, What};
use lanti_library::tree::Move;
use lanti_library::{Error, ErrorKind, Project, delete, scan};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

/// A folder for a trash, which can be full.
struct Bin(PathBuf, bool);

impl delete::Trash for Bin {
    fn put(&self, dir: &Path) -> Result<(), Error> {
        if self.1 {
            return Err(Error::new(ErrorKind::Trash, "full"));
        }
        std::fs::create_dir_all(&self.0).unwrap();
        std::fs::rename(dir, self.0.join(dir.file_name().unwrap())).map_err(|e| Error::io(dir, e))
    }
}

fn open(dir: &Path) -> Project {
    let marker = std::fs::read_dir(dir).unwrap().flatten().map(|e| e.file_name().into_string().unwrap()).find(|n| n.ends_with(".toml")).unwrap();
    Project::open(dir, &marker).unwrap()
}

const MARK: &str = r##"{"id": "ID", "file": "FILE", "page": 1, "kind": "highlight", "quads": [[100, 712, 200, 712, 100, 700, 200, 700]], "color": "#ffd400", "quote": "WORDS", "comment": "BODY"}"##;

fn marks(file: &str, all: &[(&str, &str, &str)]) -> String {
    let lines: Vec<String> = all.iter().map(|(id, words, body)| MARK.replace("ID", id).replace("FILE", file).replace("WORDS", words).replace("BODY", body)).collect();
    format!("{{\n  \"version\": 1,\n  \"annotations\": [\n    {}\n  ]\n}}\n", lines.join(",\n    "))
}

fn lock(files: &[(&str, &str)]) -> String {
    files.iter().map(|(n, bytes)| format!("[[file]]\nname = \"{n}\"\nhash = \"blake3:{}\"\n\n", blake3::hash(bytes.as_bytes()).to_hex())).collect()
}

/// Which files aren't the same in both, with what each has: the whole of two projects says nothing.
fn differ(now: &BTreeMap<String, Vec<u8>>, before: &BTreeMap<String, Vec<u8>>) -> Vec<String> {
    let text = |m: &BTreeMap<String, Vec<u8>>, p: &String| m.get(p).map(|b| String::from_utf8_lossy(b).into_owned());
    let all: BTreeSet<&String> = now.keys().chain(before.keys()).collect();
    all.into_iter().filter(|p| now.get(*p) != before.get(*p)).map(|p| format!("{p}: {:?}, was {:?}", text(now, p), text(before, p))).collect()
}

fn read(p: impl AsRef<Path>) -> String {
    std::fs::read_to_string(p.as_ref()).unwrap_or_else(|e| panic!("{}: {e}", p.as_ref().display()))
}

#[test]
fn two_items_become_one_and_two_again() {
    let (dir, root) = project("merge");
    put(&dir, "refs/nlp/pre2018", &[
        ("ref.bib", "@misc{pre2018,\n  author = {Devlin, Jacob},\n  title = {{BERT}},\n  year = {2018},\n  eprint = {1810.04805},\n  archiveprefix = {arXiv},\n  howpublished = {arXiv},\n  entrysubtype = {preprint},\n  abstract = {Long.},\n  note = {Mine},\n}\n"),
        ("metadata.toml", "tags = [\"nlp\"]\ntrack = [\"talk.mp4\"]\nadded = 2024-01-02T10:00:00Z\nzotero = \"zotero://select/library/items/AAAA\"\nzotero-left = { SUPP = \"assets/later.zip\" }\n"),
        ("lock.toml", &lock(&[("pre2018.pdf", "same"), ("extra.pdf", "only there")])),
        ("annotation.jsonc", &marks("pre2018.pdf", &[("aaaa", "under it", "both"), ("bbbb", "under it", "other words")])),
        ("pre2018.pdf", "same"),
        ("extra.pdf", "only there"),
        ("assets/notes.md", "![](fig.png)"),
        ("assets/fig.png", "a picture"),
    ]);
    put(&dir, "refs/reading/bert2019", &[
        ("ref.bib", "% kept\n@inproceedings{bert2019,\n  author = {Devlin, Jacob and Chang, Ming-Wei},\n  title = {BERT},\n  booktitle = {NAACL},\n  year = {2019},\n  pages = {4171--4186},\n  doi = {10.18653/v1/N19-1423},\n  month = jun,\n}\n"),
        ("metadata.toml", "tags = [\"read\"]\ntrack = []\nadded = 2025-01-02T10:00:00Z\nzotero = \"zotero://select/library/items/BBBB\"\nmine = 1\n"),
        ("lock.toml", &lock(&[("bert2019.pdf", "same")])),
        ("annotation.jsonc", &marks("bert2019.pdf", &[("aaaa", "under it", "both"), ("cccc", "under it", "third")])),
        ("bert2019.pdf", "same"),
        ("assets/notes.md", "mine"),
    ]);
    put(&dir, "refs/other2020", &[("ref.bib", "@misc{other2020,\n  title = {Other},\n}\n")]);
    let lib = |args: &[&str]| {
        let o = Command::new(bin()).arg("lib").args(args).arg("--json").current_dir(&dir).env("RUNE_DIRS_ROOT", &root).output().unwrap();
        assert!(o.status.success() || args == ["check"], "{args:?}: {}", String::from_utf8_lossy(&o.stderr));
        serde_json::from_slice::<serde_json::Value>(&o.stdout).unwrap()
    };
    lib(&["link", "bert2019", "--collection", "thesis"]);
    lib(&["link", "pre2018", "--collection", "thesis"]);
    lib(&["relate", "pre2018", "other2020"]);
    lib(&["relate", "pre2018", "bert2019"]);
    let before = snapshot(&dir);

    let doc = lib(&["merge", "pre2018", "bert2019", "--key", "pre2018", "--dry-run"]);
    assert_eq!((&doc["key"], &doc["path"]), (&"pre2018".into(), &"refs/reading/pre2018".into()), "{doc}");
    assert_eq!(doc["collections"], serde_json::json!(["reading", "nlp", "thesis"]));
    assert!(doc["left_out"].as_array().unwrap().iter().any(|l| l["field"] == "year" && l["value"] == "2018"), "{doc}");
    let none: Vec<String> = Vec::new();
    assert_eq!(differ(&snapshot(&dir), &before), none, "a dry run changes nothing");

    let p = open(&dir);
    let sources = combine::read(&p, &[dir.join("refs/nlp/pre2018"), dir.join("refs/reading/bert2019")]).unwrap();
    let rows = combine::rows(&sources);
    let how = |w: &str| rows.iter().find(|r| r.what == What::Field(w.into())).unwrap().how;
    assert_eq!((how("title"), how("year"), how("doi")), (How::Same, How::Differ, How::Lacking));
    // The published one, with what only the preprint says of the work and not of where it came out,
    // nor of what it is.
    let mut choice = combine::suggest(&sources);
    assert_eq!((choice.base, choice.key, choice.pdf), (1, 1, Some(1)));
    assert_eq!((choice.shown("eprint"), choice.shown("note"), choice.shown("howpublished")), ("1810.04805".into(), "Mine".into(), String::new()));
    assert_eq!(choice.shown("entrysubtype"), "");
    choice.key = 0;

    let merged = combine::plan(&p, &sources, &choice).unwrap().apply(&lanti_library_pdf::Engine).unwrap();
    assert!(merged.unlinked.is_empty(), "{:?}", merged.unlinked);
    let one = dir.join("refs/reading/pre2018");
    let bib = read(one.join("ref.bib"));
    for part in ["% kept", "@inproceedings{pre2018,", "month = jun", "ids = {bert2019}", "eprint = {1810.04805}", "booktitle = {NAACL}"] {
        assert!(bib.contains(part), "{part} in {bib}");
    }
    let meta = read(one.join("metadata.toml"));
    for part in ["tags = [\"nlp\", \"read\"]", "track = [\"pre2018/talk.mp4\"]", "added = 2024-01-02T10:00:00Z", "items/BBBB\", \"zotero://select/library/items/AAAA\"]", "SUPP = \"assets/pre2018/later.zip\"", "mine = 1"] {
        assert!(meta.contains(part), "{part} in {meta}");
    }
    let files: Vec<String> = snapshot(&one).into_keys().collect();
    assert_eq!(files, ["annotation.jsonc", "assets/notes.md", "assets/pre2018/fig.png", "assets/pre2018/notes.md", "extra.pdf", "lock.toml", "metadata.toml", "pre2018.pdf", "ref.bib"]);
    let notes = read(one.join("annotation.jsonc"));
    assert_eq!((notes.matches("\"file\": \"pre2018.pdf\"").count(), notes.matches("both").count()), (3, 1), "{notes}");
    assert_eq!(read(one.join("lock.toml")).matches("[[file]]").count(), 2);
    let check = lib(&["check"]);
    let left: Vec<&str> = check["problems"].as_array().unwrap().iter().filter(|p| p["severity"] == "error").map(|p| p["code"].as_str().unwrap()).collect();
    assert_eq!(left, ["left_half_way", "left_half_way"], "the originals, waiting: {check}");
    let show = lib(&["show", "pre2018"]);
    assert_eq!((&show["related"], &show["linked_in"]), (&serde_json::json!(["other2020"]), &serde_json::json!(["nlp", "thesis"])), "{show}");

    // Taken back, all is as it was.
    let bin = Bin(dir.parent().unwrap().join("bin"), false);
    assert!(merged.undo(&bin).unwrap().is_empty());
    assert_eq!(differ(&snapshot(&dir), &before), none);
    assert!(!bin.0.exists());

    // Also when it and what it is related to were renamed since.
    let mut merged = combine::plan(&p, &sources, &choice).unwrap().apply(&lanti_library_pdf::Engine).unwrap();
    // The app tells it of all that moves, of its own originals too.
    merged.follow(&merged.moved());
    for (from, to) in [("refs/other2020", "z1"), ("refs/reading/pre2018", "z2"), ("refs/z1", "other2020")] {
        let (from, old) = (dir.join(from), Path::new(from).file_name().unwrap().to_str().unwrap());
        lib(&["rename", old, to]);
        merged.follow(&[Move { to: from.with_file_name(to), from }]);
    }
    assert!(merged.undo(&bin).unwrap().is_empty());
    assert_eq!(differ(&snapshot(&dir), &before), none);
    std::fs::remove_dir_all(&bin.0).unwrap();

    // With a trash that takes nothing, nothing is merged.
    let again = || combine::plan(&p, &combine::read(&p, &[dir.join("refs/nlp/pre2018"), dir.join("refs/reading/bert2019")]).unwrap(), &choice).unwrap().apply(&lanti_library_pdf::Engine).unwrap();
    assert_eq!(again().finish(&Bin(bin.0.clone(), true)).unwrap_err().kind, ErrorKind::Trash);
    assert_eq!(differ(&snapshot(&dir), &before), none);

    let done = again().finish(&bin).unwrap();
    assert!(done.originals.iter().all(|o| o.went.is_ok()));
    let there = |key: &str, at: &str| {
        let was = before.iter().filter_map(|(p, b)| Some((p.strip_prefix(at)?.strip_prefix('/')?.to_string(), b.clone()))).collect();
        assert_eq!(differ(&snapshot(&bin.0.join(key)), &was), none, "{key} is in the trash as it was");
    };
    there("pre2018", "refs/nlp/pre2018");
    there("bert2019", "refs/reading/bert2019");
    assert_eq!(lib(&["check"])["errors"], 0);
    assert_eq!(scan::scan(&p).items.len(), 2);

    // What was chosen from has changed since: nothing is done.
    let sources = combine::read(&p, &[one.clone(), dir.join("refs/other2020")]).unwrap();
    let plan = combine::plan(&p, &sources, &combine::suggest(&sources)).unwrap();
    std::fs::write(one.join("ref.bib"), format!("{bib}% more\n")).unwrap();
    let now = snapshot(&dir);
    assert_eq!(plan.apply(&lanti_library_pdf::Engine).unwrap_err().kind, ErrorKind::Changed);
    assert_eq!(differ(&snapshot(&dir), &now), none);
}

/// What a merge lost: the address of a second PDF not downloaded yet, a pattern written with `^`, and what
/// another item has by its `crossref`.
#[test]
fn a_merge_keeps_what_was_only_pointed_at() {
    let (dir, root) = project("merge-kept");
    let far = "[[file]]\nname = \"proc1.pdf\"\nhash = \"HASH\"\n\n[[file]]\nname = \"supplement.pdf\"\nurl = \"https://example.org/s.pdf\"\n".replace("HASH", &format!("blake3:{}", blake3::hash(b"one").to_hex()));
    put(&dir, "refs/proc1", &[("ref.bib", "@proceedings{proc1,\n  title = {The Proceedings},\n  year = {2020},\n}\n"), ("proc1.pdf", "one"), ("lock.toml", &far), ("assets/notes.md", "one")]);
    put(&dir, "refs/proc2", &[("ref.bib", "@proceedings{proc2,\n  title = {The Proceedings},\n  year = {2020},\n  url = {https://example.org/~a/b--c.html},\n}\n"), ("metadata.toml", "track = [\"^data/.*\\\\.csv\"]\n"), ("assets/notes.md", "two")]);
    put(&dir, "refs/paper", &[("ref.bib", "@inproceedings{paper,\n  title = {A Paper},\n  crossref = {proc2},\n}\n")]);
    let lib = |args: &[&str]| {
        let o = Command::new(bin()).arg("lib").args(args).current_dir(&dir).env("RUNE_DIRS_ROOT", &root).output().unwrap();
        assert!(o.status.success(), "{args:?}: {}", String::from_utf8_lossy(&o.stderr));
        String::from_utf8(o.stdout).unwrap()
    };
    let p = open(&dir);
    let sources = combine::read(&p, &[dir.join("refs/proc1"), dir.join("refs/proc2")]).unwrap();
    let mut choice = combine::suggest(&sources);
    (choice.base, choice.key) = (0, 0);
    let _merged = combine::plan(&p, &sources, &choice).unwrap().apply(&lanti_library_pdf::Engine).unwrap();
    let one = dir.join("refs/proc1");
    let lock = read(one.join("lock.toml"));
    assert!(lock.contains("name = \"supplement.pdf\"\nurl = \"https://example.org/s.pdf\""), "{lock}");
    let meta = read(one.join("metadata.toml"));
    assert!(meta.contains("proc2/(?:data/"), "{meta}");
    let whole = |what: &str| assert!(what.contains("The Proceedings") && what.contains("2020"), "{what}");
    whole(&lib(&["bib", "paper", "--to", "ris"]));
    whole(&lib(&["bib", "paper"]));
    assert!(lib(&["show", "proc1", "--json"]).contains("\"web_page\":\"https://example.org/~a/b--c.html\""));

    // Renamed, it is named by its new key.
    lib(&["rename", "proc1", "proc9"]);
    whole(&lib(&["bib", "paper"]));
    let paper = "% mine\r\n@inproceedings{paper,\r\n  crossref={proc9},   title = {A Paper},\r\n}\r\n";
    std::fs::write(dir.join("refs/paper/ref.bib"), paper).unwrap();
    // Said beforehand and after; nothing else of the file changes.
    for how in [&["--dry-run"][..], &[]] {
        assert_eq!(read(dir.join("refs/paper/ref.bib")), paper);
        let done: serde_json::Value = serde_json::from_str(&lib(&[&["rename", "proc9", "proc3", "--json"], how].concat())).unwrap();
        assert_eq!(done["crossrefs"], serde_json::json!(["refs/paper/ref.bib"]));
    }
    assert_eq!(read(dir.join("refs/paper/ref.bib")), paper.replace("proc9", "proc3"));
}

/// What a merge left unreadable: an item that has one PDF twice, merged with another that has it too.
/// The three are one file then, and `lock.toml` and `annotation.jsonc` each named it twice.
#[test]
fn copies_of_one_pdf_are_one_after_a_merge() {
    let (dir, _root) = project("merge-copies");
    let hidden = |notes: &str, files: &str| notes.replacen("\"annotations\"", &format!("\"hidden\": {{{files}}},\n  \"annotations\""), 1);
    let twice = lock(&[("one.pdf", "same"), ("copy.pdf", "same")]).replacen("\n\n[[file]]\nname = \"copy.pdf\"\n", "\n\n[[file]]\nname = \"copy.pdf\"\nurl = \"https://example.org/one.pdf\"\n", 1);
    put(&dir, "refs/one", &[
        ("ref.bib", "@misc{one,\n  title = {One},\n}\n"),
        ("lock.toml", &twice),
        ("annotation.jsonc", &hidden(&marks("copy.pdf", &[("aaaa", "words", "mine")]), "\"copy.pdf\": [\"b\"], \"one.pdf\": [\"a\"]")),
        ("one.pdf", "same"),
        ("copy.pdf", "same"),
    ]);
    put(&dir, "refs/two", &[("ref.bib", "@misc{two,\n  title = {One},\n}\n"), ("lock.toml", &lock(&[("two.pdf", "same")])), ("two.pdf", "same")]);
    let p = open(&dir);
    let sources = combine::read(&p, &[dir.join("refs/one"), dir.join("refs/two")]).unwrap();
    let mut choice = combine::suggest(&sources);
    (choice.base, choice.key, choice.pdf) = (0, 0, Some(1));
    let _merged = combine::plan(&p, &sources, &choice).unwrap().apply(&lanti_library_pdf::Engine).unwrap();
    let one = dir.join("refs/one");
    assert_eq!(snapshot(&one).into_keys().collect::<Vec<_>>(), ["annotation.jsonc", "lock.toml", "metadata.toml", "one.pdf", "ref.bib"]);
    let listed = read(one.join("lock.toml"));
    assert_eq!((listed.matches("[[file]]").count(), listed.matches("url = \"https://example.org/one.pdf\"").count()), (1, 1), "{listed}");
    let notes = read(one.join("annotation.jsonc"));
    assert!(notes.contains("{\"one.pdf\": [\"a\", \"b\"]}") && notes.contains("\"file\": \"one.pdf\""), "{notes}");
}

/// A book two items have keeps one of a mark that both have on the same words, as a PDF does, and both of
/// those that say something else or are elsewhere.
#[test]
fn a_mark_both_have_in_a_book_is_there_once() {
    let (dir, _root) = project("merge-books");
    for (key, comment, at) in [("one", "mine", "[20, 24]"), ("two", "theirs", "[30, 34]")] {
        let mark = |id: &str, at: &str, comment: &str| format!("{{\"id\": \"{id}\", \"file\": \"{key}.epub\", \"chapter\": 2, \"at\": {at}, \"kind\": \"highlight\", \"color\": \"#ffd400\", \"quote\": \"words\", \"comment\": \"{comment}\", \"created\": \"{key}\"}}");
        let notes = format!("{{\n  \"version\": 1,\n  \"annotations\": [\n    {},\n    {},\n    {}\n  ]\n}}\n", mark("aaaa", "[3, 8]", "both"), mark("bbbb", "[10, 15]", comment), mark("cccc", at, "both"));
        put(&dir, &format!("refs/{key}"), &[("ref.bib", &format!("@book{{{key},\n  title = {{One}},\n}}\n")), ("lock.toml", &lock(&[(&format!("{key}.epub"), "same")])), ("annotation.jsonc", &notes), (&format!("{key}.epub"), "same")]);
    }
    let p = open(&dir);
    let sources = combine::read(&p, &[dir.join("refs/one"), dir.join("refs/two")]).unwrap();
    let choice = combine::suggest(&sources);
    let _merged = combine::plan(&p, &sources, &choice).unwrap().apply(&lanti_library_pdf::Engine).unwrap();
    let notes = read(dir.join("refs/one/annotation.jsonc"));
    assert_eq!(["[3, 8]", "[10, 15]", "[20, 24]", "[30, 34]"].map(|at| notes.matches(at).count()), [1, 2, 1, 1], "{notes}");
}

/// What opens of a book and its PDF made one is the PDF, whichever item's file was chosen: how far either
/// was read is kept by it. And a file still to come from Zotero isn't the other item's of the same name.
#[test]
fn a_merge_goes_by_the_pdf_and_waits_for_the_right_file() {
    let (dir, _root) = project("merge-kinds");
    let (added, files) = ("added = \"2026-01-01T00:00:00Z\"\nzotero = [\"zotero://select/library/items/", ["book.epub", "paper.pdf"]);
    put(&dir, "refs/book", &[("ref.bib", "@book{book,\n  title = {One},\n}\n"), ("metadata.toml", &format!("{added}AAAA1111\"]\n")), ("lock.toml", &lock(&[(files[0], "a book"), ("supplement.epub", "its own")])), (files[0], "a book"), ("supplement.epub", "its own")]);
    put(&dir, "refs/paper", &[("ref.bib", "@book{paper,\n  title = {One},\n}\n"), ("metadata.toml", &format!("{added}BBBB2222\"]\nzotero-left = {{ CCCC3333 = \"supplement.epub\" }}\n")), ("lock.toml", &lock(&[(files[1], "a paper")])), (files[1], "a paper")]);
    let p = open(&dir);
    let sources = combine::read(&p, &[dir.join("refs/book"), dir.join("refs/paper")]).unwrap();
    let mut choice = combine::suggest(&sources);
    (choice.base, choice.key, choice.pdf) = (0, 0, Some(0));
    let plan = combine::plan(&p, &sources, &choice).unwrap();
    assert_eq!(plan.pdf, Some(format!("blake3:{}", blake3::hash(b"a paper").to_hex())));
    let _merged = plan.apply(&lanti_library_pdf::Engine).unwrap();
    let about = read(dir.join("refs/book/metadata.toml"));
    assert!(about.contains("CCCC3333 = \"supplement-2.epub\""), "{about}");
}
