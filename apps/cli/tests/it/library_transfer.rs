//! `lib copy`, `lib move`, `lib link` and `lib unlink` end to end (spec 9, 3): items and collections between projects and
//! between collections, the files on disk and the JSON.

use crate::common::*;
use crate::library::{project, put, snapshot};
use std::path::Path;
use std::process::{Command, Output};

const HELLO_HASH: &str = "blake3:ea8f163db38682925e4491c5e58d4bb3506ef8c14eb78a86e908c5624a67200f";

fn lib(cwd: &Path, root: &Path, args: &[&str]) -> Output {
    Command::new(bin()).arg("lib").args(args).arg("--json").current_dir(cwd).env("RUNE_DIRS_ROOT", root).output().unwrap()
}

fn ok(cwd: &Path, root: &Path, args: &[&str]) -> serde_json::Value {
    let o = lib(cwd, root, args);
    assert!(o.status.success(), "lib {args:?} failed ({:?}): {}", o.status.code(), String::from_utf8_lossy(&o.stderr));
    serde_json::from_slice(&o.stdout).unwrap()
}

/// The error's code and the exit status.
fn err(cwd: &Path, root: &Path, args: &[&str]) -> (String, i32) {
    let o = lib(cwd, root, args);
    assert!(!o.status.success(), "lib {args:?} should fail");
    let e: serde_json::Value = serde_json::from_slice(&o.stderr).unwrap();
    (e["error"]["code"].as_str().unwrap().to_string(), o.status.code().unwrap())
}

/// An item with a PDF (`hello`), its lock entry, an annotation on it and a note in `assets/`.
fn paper(dir: &Path, rel: &str, key: &str, doi: &str) {
    let ann = format!("{{\n  \"version\": 1,\n  \"annotations\": [\n    {{\"id\": \"k3f9\", \"file\": \"{key}.pdf\", \"page\": 1, \"kind\": \"note\", \"color\": \"yellow\", \"rect\": [1, 2, 3, 4], \"comment\": \"x\"}}\n  ]\n}}\n");
    put(
        dir,
        &format!("{rel}/{key}"),
        &[
            ("ref.bib", &format!("@article{{{key},\n  title = {{A paper}},\n  doi = {{{doi}}},\n}}\n")),
            (&format!("{key}.pdf"), "hello"),
            ("lock.toml", &format!("[[file]]\nname = \"{key}.pdf\"\nhash = \"{HELLO_HASH}\"\n")),
            ("annotation.jsonc", &ann),
            ("assets/notes.md", "notes"),
        ],
    );
}

#[test]
fn copy_to_another_project_brings_every_file_and_leaves_the_source() {
    let (a, root) = project("copy-a");
    let (b, _) = project("copy-b");
    paper(&a, "refs/ml", "vaswani2017attention", "10.1234/x");
    // The key is taken in the other project by another paper: a suffix, and its files follow.
    put(&b, "refs/vaswani2017attention", &[("ref.bib", "@article{vaswani2017attention,\n  title = {Other},\n}\n")]);
    let before = snapshot(&a);
    let doc = ok(&a, &root, &["copy", "vaswani2017attention", "--to-project", b.to_str().unwrap(), "--collection", "in"]);
    assert_eq!(doc["schema"], "lanti.lib-copy/1");
    assert_eq!(doc["results"][0]["status"], "copied");
    assert_eq!(doc["results"][0]["new_key"], "vaswani2017attentiona");
    assert_eq!(snapshot(&a), before, "the source is untouched");
    let got = b.join("refs/in/vaswani2017attentiona");
    assert_eq!(std::fs::read_to_string(got.join("vaswani2017attentiona.pdf")).unwrap(), "hello");
    assert_eq!(std::fs::read_to_string(got.join("assets/notes.md")).unwrap(), "notes");
    assert!(std::fs::read_to_string(got.join("ref.bib")).unwrap().starts_with("@article{vaswani2017attentiona,"));
    assert!(std::fs::read_to_string(got.join("annotation.jsonc")).unwrap().contains("\"file\": \"vaswani2017attentiona.pdf\""));
    assert!(std::fs::read_to_string(got.join("lock.toml")).unwrap().contains("name = \"vaswani2017attentiona.pdf\""));
}

#[test]
fn a_dry_copy_says_what_the_copy_does() {
    let (a, root) = project("copy-dry");
    paper(&a, "refs", "good2020", "10.1234/good");
    paper(&a, "refs", "bad2020", "10.1234/bad");
    std::fs::write(a.join("refs/bad2020/lock.toml"), "[[file]\n").unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink("notes.md", a.join("refs/good2020/assets/link.md")).unwrap();
    let run = |args: &[&str]| {
        let o = lib(&a, &root, &[&["copy", "bad2020", "good2020", "--collection", "c"], args].concat());
        serde_json::from_slice::<serde_json::Value>(&o.stdout).unwrap()["results"].clone()
    };
    let planned = run(&["--dry-run"]);
    assert_eq!(planned[0]["error"]["code"], "unparseable", "{planned}");
    assert_eq!(run(&[]), planned);
}

#[test]
fn the_same_paper_already_there_is_refused() {
    let (a, root) = project("dup-a");
    let (b, _) = project("dup-b");
    paper(&a, "refs", "one2020paper", "10.1234/same");
    put(&b, "refs/other2020paper", &[("ref.bib", "@article{other2020paper,\n  doi = {10.1234/SAME},\n}\n")]);
    let before = snapshot(&b);
    let o = lib(&a, &root, &["copy", "one2020paper", "--to-project", b.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(1));
    let doc: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(doc["results"][0]["status"], "duplicate");
    assert_eq!(doc["results"][0]["existing"]["key"], "other2020paper");
    assert_eq!(doc["results"][0]["existing"]["rule"], "doi");
    assert_eq!(snapshot(&b), before);
}

#[test]
fn move_within_a_project_keeps_the_key() {
    let (a, root) = project("move-in");
    paper(&a, "refs/old", "smith2020deep", "10.1234/a");
    let doc = ok(&a, &root, &["move", "SMITH2020DEEP", "--collection", "new/sub"]);
    assert_eq!(doc["results"][0]["status"], "moved");
    assert_eq!(doc["results"][0]["to"], "refs/new/sub/smith2020deep");
    assert!(!a.join("refs/old/smith2020deep").exists());
    let d = a.join("refs/new/sub/smith2020deep");
    assert_eq!(std::fs::read_to_string(d.join("smith2020deep.pdf")).unwrap(), "hello");
    assert!(std::fs::read_to_string(d.join("ref.bib")).unwrap().starts_with("@article{smith2020deep,"));
}

#[test]
fn moving_a_collection_merges_into_one_of_the_same_name() {
    let (a, root) = project("move-merge");
    paper(&a, "refs/ml/vision", "one2020a", "10.1234/1");
    paper(&a, "refs/ml", "two2020b", "10.1234/2");
    put(&a, "refs/ml/empty", &[]);
    paper(&a, "refs/archive/ml", "three2020c", "10.1234/3");
    let doc = ok(&a, &root, &["move", "ml/", "--collection", "archive"]);
    assert_eq!(doc["schema"], "lanti.lib-move/1");
    assert_eq!(doc["done"], 2);
    for p in ["refs/archive/ml/vision/one2020a/ref.bib", "refs/archive/ml/two2020b/ref.bib", "refs/archive/ml/three2020c/ref.bib"] {
        assert!(a.join(p).is_file(), "{p}");
    }
    assert!(a.join("refs/archive/ml/empty").is_dir());
    assert!(!a.join("refs/ml").exists());
}

#[test]
fn copying_within_a_project_makes_an_item_of_its_own() {
    let (a, root) = project("copy-in");
    paper(&a, "refs/ml", "smith2020deep", "10.1234/a");
    let doc = ok(&a, &root, &["copy", "smith2020deep", "--collection", "other"]);
    assert_eq!(doc["results"][0]["new_key"], "smith2020deepa");
    let d = a.join("refs/other/smith2020deepa");
    assert_eq!(std::fs::read_to_string(d.join("smith2020deepa.pdf")).unwrap(), "hello");
    // A collection with a link in it, copied beside itself: the copies are linked to each other.
    ok(&a, &root, &["link", "smith2020deep", "--collection", "ml/read"]);
    ok(&a, &root, &["copy", "ml/"]);
    assert_eq!(std::fs::read_to_string(a.join("refs/ml 2/read/smith2020deepb/link.toml")).unwrap(), "item = \"smith2020deepb\"\npath = \"../../smith2020deepb\"\n");
    assert_eq!(ok(&a, &root, &["check", "--no-hash"])["problems"], serde_json::json!([]));
}

fn collections(cwd: &Path, root: &Path, key: &str) -> (String, serde_json::Value) {
    let d = ok(cwd, root, &["show", key]);
    (d["collection"].as_str().unwrap().to_string(), d["linked_in"].clone())
}

#[test]
fn a_linked_item_is_one_item_and_its_links_follow_it() {
    let (a, root) = project("link");
    paper(&a, "refs/ml/nlp", "smith2020deep", "10.1234/a");
    ok(&a, &root, &["link", "SMITH2020DEEP", "--collection", "read"]);
    ok(&a, &root, &["link", "smith2020deep", "--collection", "ml/vision"]);
    assert_eq!(std::fs::read_to_string(a.join("refs/read/smith2020deep/link.toml")).unwrap(), "item = \"smith2020deep\"\npath = \"../../ml/nlp/smith2020deep\"\n");
    // One item, in each collection's list, once in the one above two of them and in the .bib.
    for (args, n) in [(&["list"][..], 1), (&["list", "--collection", "read"], 1), (&["list", "--collection", "ml"], 1)] {
        assert_eq!(ok(&a, &root, args)["count"], n, "{args:?}");
    }
    assert_eq!(ok(&a, &root, &["bib"])["entries"], 1);
    // Renamed, and its collections moved: the links lead to it still.
    ok(&a, &root, &["rename", "smith2020deep", "smith2020new"]);
    ok(&a, &root, &["move", "ml/", "--collection", "archive"]);
    ok(&a, &root, &["move", "read/", "--collection", "archive"]);
    assert_eq!(collections(&a, &root, "smith2020new"), ("archive/ml/nlp".into(), serde_json::json!(["archive/ml/vision", "archive/read"])));
    // Taken where it shows by a link, the link moves; where it is itself, the item does.
    ok(&a, &root, &["move", "smith2020new", "--from", "archive/read", "--collection", "done"]);
    assert_eq!(collections(&a, &root, "smith2020new"), ("archive/ml/nlp".into(), serde_json::json!(["archive/ml/vision", "done"])));
    // From where it isn't, nothing moves.
    let o = lib(&a, &root, &["move", "smith2020new", "--from", "archive/read", "--collection", "x"]);
    let doc: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!((&doc["results"][0]["error"]["code"], o.status.code()), (&"not_in_collection".into(), Some(2)));
    assert_eq!(err(&a, &root, &["move", "smith2020new", "--from", "gone", "--collection", "x"]).0, "no_such_collection");
    ok(&a, &root, &["move", "smith2020new", "--collection", "done"]);
    assert_eq!(collections(&a, &root, "smith2020new"), ("done".into(), serde_json::json!(["archive/ml/vision"])));
    // Out of the collection it is in itself: it goes where its link was, and nothing is lost.
    let out = ok(&a, &root, &["unlink", "smith2020new", "SMITH2020NEW", "--collection", "done"]);
    assert_eq!(out["results"].as_array().unwrap().len(), 1, "named twice, taken out once");
    assert_eq!(collections(&a, &root, "smith2020new"), ("archive/ml/vision".into(), serde_json::Value::Null));
    assert_eq!(std::fs::read_to_string(a.join("refs/archive/ml/vision/smith2020new/smith2020new.pdf")).unwrap(), "hello");
    ok(&a, &root, &["unlink", "smith2020new", "--collection", "archive/ml/vision"]);
    assert_eq!(collections(&a, &root, "smith2020new"), (String::new(), serde_json::Value::Null));
    assert_eq!(ok(&a, &root, &["check", "--no-hash"])["problems"], serde_json::json!([]));
}

#[test]
fn a_link_broken_by_hand_is_said_and_never_guessed() {
    let (a, root) = project("link-broken");
    paper(&a, "refs/ml", "smith2020deep", "10.1234/a");
    ok(&a, &root, &["link", "smith2020deep", "--collection", "read"]);
    std::fs::rename(a.join("refs/ml"), a.join("refs/moved")).unwrap();
    // A link back up, and one to a link, lead nowhere and go round nothing.
    put(&a, "refs/up", &[("link.toml", "item = \"x\"\npath = \"..\"\n")]);
    put(&a, "refs/twice", &[("link.toml", "item = \"x\"\npath = \"../read/smith2020deep\"\n")]);
    let before = snapshot(&a);
    let doc = ok(&a, &root, &["check", "--no-hash"]);
    let codes: Vec<&str> = doc["problems"].as_array().unwrap().iter().map(|p| p["code"].as_str().unwrap()).collect();
    assert_eq!(codes, ["link_broken"; 3]);
    assert_eq!(ok(&a, &root, &["list", "--collection", "read"])["count"], 0);
    assert_eq!(ok(&a, &root, &["bib"])["skipped"], serde_json::json!([]));
    assert_eq!(snapshot(&a), before);
}

#[test]
fn a_link_into_another_project_is_warned_of_and_never_moves_its_item() {
    let (a, root) = project("link-out-a");
    let (b, _) = project("link-out-b");
    paper(&b, "refs/ml", "smith2020deep", "10.1234/a");
    let theirs = snapshot(&b);
    let doc = ok(&b, &root, &["link", "smith2020deep", "--to-project", a.to_str().unwrap()]);
    assert_eq!(doc["results"][0]["outside"], true);
    assert_eq!(ok(&a, &root, &["bib"])["entries"], 1);
    assert_eq!(ok(&a, &root, &["check"])["problems"][0]["code"], "link_outside");
    // Moved here, the link moves; renamed here, refused.
    ok(&a, &root, &["move", "smith2020deep", "--collection", "in"]);
    assert!(a.join("refs/in/smith2020deep/link.toml").is_file() && !a.join("refs/smith2020deep").exists());
    assert_eq!(err(&a, &root, &["rename", "smith2020deep", "other"]), ("outside_project".into(), 2));
    assert_eq!(snapshot(&b), theirs);
    // Their project gone: said, and named as missing from the .bib.
    std::fs::rename(b.join("refs/ml"), b.join("refs/gone")).unwrap();
    assert_eq!(ok(&a, &root, &["bib"])["skipped"], serde_json::json!(["smith2020deep"]));
}

/// `lib tag`: given, renamed into one that is there, taken off everywhere; a comment stays, and an
/// item linked here from another project is left as it is there.
#[test]
fn tags_change_on_many_items_but_not_in_another_project() {
    let (a, root) = project("tags-a");
    let (b, _) = project("tags-b");
    let item = |key: &str, meta: &str| {
        put(&a, &format!("refs/{key}"), &[("ref.bib", &format!("@misc{{{key},\n  title = {{T}},\n}}\n")), ("metadata.toml", meta)]);
    };
    item("one2020", "# mine\ntags = [\"nlp\", \"survey\"]\n");
    item("two2020", "tags = [\"NLP\"]\n");
    item("three2020", "");
    paper(&b, "refs", "smith2020deep", "10.1234/a");
    put(&b, "refs/smith2020deep", &[("metadata.toml", "tags = [\"nlp\"]\n")]);
    ok(&b, &root, &["link", "smith2020deep", "--to-project", a.to_str().unwrap()]);
    let theirs = snapshot(&b);
    let tags = |key: &str| std::fs::read_to_string(a.join("refs").join(key).join("metadata.toml")).unwrap();
    let changed = |doc: &serde_json::Value| -> Vec<String> { doc["items"].as_array().unwrap().iter().map(|i| i["key"].as_str().unwrap().to_string()).collect() };

    let before = snapshot(&a);
    let doc = ok(&a, &root, &["tag", "add", " nlp ", "one2020", "THREE2020", "--dry-run"]);
    assert_eq!((changed(&doc), snapshot(&a) == before), (vec!["three2020".to_string()], true));
    let doc = ok(&a, &root, &["tag", "add", "nlp", "one2020", "three2020"]);
    assert_eq!((doc["schema"].as_str(), changed(&doc)), (Some("lanti.lib-tag/1"), vec!["three2020".to_string()]));
    assert!(tags("three2020").contains("tags = [\"nlp\"]"));

    // Into one that is there: an item with both has it once.
    let doc = ok(&a, &root, &["tag", "rename", "nlp", "survey"]);
    assert_eq!((changed(&doc), doc["outside"].clone()), (vec!["one2020".to_string(), "three2020".to_string()], serde_json::json!(["smith2020deep"])));
    assert_eq!(tags("one2020"), "# mine\ntags = [\"survey\"]\n");
    assert!(tags("two2020").contains("\"NLP\""), "another tag by its case");

    ok(&a, &root, &["tag", "remove", "survey", "three2020"]);
    assert_eq!(changed(&ok(&a, &root, &["tag", "remove", "survey", "--all"])), ["one2020"]);
    assert_eq!(err(&a, &root, &["tag", "remove", "survey", "--all"]), ("no_such_tag".into(), 2));
    assert_eq!(err(&a, &root, &["tag", "add", "  ", "one2020"]), ("invalid_argument".into(), 2));
    assert_eq!(snapshot(&b), theirs);
}

#[test]
fn a_collection_taken_to_another_project_brings_what_it_shows() {
    let (a, root) = project("link-coll-a");
    let (b, _) = project("link-coll-b");
    paper(&a, "refs/ml", "smith2020deep", "10.1234/a");
    put(&a, "refs/read/own2020x", &[("ref.bib", "@article{own2020x,\n  title = {Own},\n}\n")]);
    ok(&a, &root, &["link", "smith2020deep", "--collection", "read"]);
    ok(&a, &root, &["link", "own2020x", "--collection", "ml"]);
    let doc = ok(&a, &root, &["move", "read/", "--to-project", b.to_str().unwrap()]);
    // The linked paper is copied there and stays here; the one that moved is linked from here.
    assert_eq!(std::fs::read_to_string(b.join("refs/read/smith2020deep/smith2020deep.pdf")).unwrap(), "hello");
    assert!(a.join("refs/ml/smith2020deep/smith2020deep.pdf").is_file() && !a.join("refs/read").exists());
    assert_eq!(doc["now_outside"], serde_json::json!(["refs/ml/own2020x"]));
    assert_eq!(ok(&a, &root, &["show", "own2020x"])["collection"], "ml");
}

#[test]
fn a_collection_isnt_moved_into_itself() {
    let (a, root) = project("into-itself");
    paper(&a, "refs/ml/vision", "one2020a", "10.1234/1");
    let before = snapshot(&a);
    assert_eq!(err(&a, &root, &["move", "ml", "--collection", "ml/vision"]), ("into_itself".into(), 2));
    assert_eq!(snapshot(&a), before);
}

#[test]
fn a_collection_is_one_folder_on_every_system() {
    let (a, root) = project("coll-names");
    paper(&a, "refs", "one2020a", "10.1234/1");
    paper(&a, "refs", "two2020b", "10.1234/2");
    // Names one of the three systems can't have.
    for name in ["CON", "q?", "x ", "end.", "ok/aux", "nl\ny"] {
        assert_eq!(err(&a, &root, &["move", "one2020a", "--collection", name]).0, "invalid_argument", "{name:?}");
    }
    // Another case, or the accent as a character of its own: the collection that is there.
    ok(&a, &root, &["move", "one2020a", "--collection", "Caf\u{e9}"]);
    let doc = ok(&a, &root, &["move", "two2020b", "--collection", "cafe\u{301}/New"]);
    assert_eq!(doc["collection"], "Caf\u{e9}/New");
    assert!(a.join("refs/Caf\u{e9}/New/two2020b/ref.bib").is_file());
    assert_eq!(std::fs::read_dir(a.join("refs")).unwrap().count(), 1);
    // Named so it is that one too: an item in it that is in another collection stays, there, and
    // the links to what moves follow.
    ok(&a, &root, &["link", "one2020a", "--collection", "keep"]);
    let doc = ok(&a, &root, &["delete", "CAFE\u{301}/", "--dry-run"]);
    let said: Vec<_> = doc["results"].as_array().unwrap().iter().map(|r| (r["path"].as_str().unwrap(), r["status"].as_str().unwrap())).collect();
    assert_eq!(said, [("refs/Caf\u{e9}", "deleted"), ("refs/Caf\u{e9}/New/two2020b", "deleted"), ("refs/Caf\u{e9}/one2020a", "kept")]);
    ok(&a, &root, &["move", "CAFE\u{301}/", "--collection", "in"]);
    let link = std::fs::read_to_string(a.join("refs/keep/one2020a/link.toml")).unwrap();
    assert!(link.contains("../../in/Caf\u{e9}/one2020a"), "{link}");
}

#[test]
fn copies_made_at_once_have_keys_of_their_own() {
    let (a, root) = project("copy-many");
    let (b, _) = project("copy-many-to");
    paper(&a, "refs", "one2020a", "10.1234/1");
    std::thread::scope(|s| {
        for n in 0..8 {
            let (a, b, root) = (&a, &b, &root);
            s.spawn(move || ok(a, root, &["copy", "one2020a", "--collection", &format!("c{n}")]));
            // The same paper into another project: one of them brings it, the rest are told so.
            s.spawn(move || lib(a, root, &["copy", "one2020a", "--to-project", b.to_str().unwrap(), "--collection", &format!("c{n}")]));
        }
    });
    let keys = |p: &Path| {
        let mut k: Vec<String> = ok(p, &root, &["list"])["items"].as_array().unwrap().iter().map(|i| i["key"].as_str().unwrap().to_string()).collect();
        k.sort();
        k.dedup();
        k.len()
    };
    assert_eq!((keys(&a), keys(&b)), (9, 1));
    ok(&a, &root, &["bib"]);
}

#[test]
fn a_copy_of_a_read_only_item_is_the_persons_own() {
    let (a, root) = project("copy-readonly");
    paper(&a, "refs", "one2020a", "10.1234/1");
    let writable = |f: &str, yes: Option<bool>| {
        let f = a.join(f);
        let mut p = std::fs::metadata(&f).unwrap().permissions();
        if let Some(yes) = yes {
            p.set_readonly(!yes);
            std::fs::set_permissions(&f, p.clone()).unwrap();
        }
        !p.readonly()
    };
    for f in ["ref.bib", "lock.toml", "annotation.jsonc", "one2020a.pdf"] {
        writable(&format!("refs/one2020a/{f}"), Some(false));
    }
    // Its key changes, which rewrites its files.
    ok(&a, &root, &["copy", "one2020a", "--collection", "mine"]);
    for (f, yes) in [("ref.bib", true), ("lock.toml", true), ("annotation.jsonc", true), ("one2020aa.pdf", false)] {
        assert_eq!(writable(&format!("refs/mine/one2020aa/{f}"), None), yes, "{f}");
    }
}

#[test]
fn a_move_that_fails_leaves_the_link_there() {
    let (a, root) = project("move-link");
    paper(&a, "refs", "one2020a", "10.1234/1");
    ok(&a, &root, &["link", "one2020a", "--collection", "y"]);
    // The person's own file beside the link: the folder can't become the item's.
    put(&a, "refs/y/one2020a", &[("note.txt", "mine")]);
    let before = snapshot(&a);
    let o = lib(&a, &root, &["move", "one2020a", "--collection", "y"]);
    assert_eq!(serde_json::from_slice::<serde_json::Value>(&o.stdout).unwrap()["results"][0]["error"]["code"], "key_exists");
    assert_eq!(snapshot(&a), before);
}

/// Each of these lost something, or said something else than was done.
#[test]
fn collections_moved_together_keep_their_links_and_go_into_no_item() {
    let (a, root) = project("move-two");
    paper(&a, "refs/a", "one2020a", "10.1234/1");
    paper(&a, "refs/b", "two2020b", "10.1234/2");
    ok(&a, &root, &["link", "one2020a", "--collection", "b"]);
    // There already, so what is in it goes one by one, and the other whole.
    put(&a, "refs/new/b", &[]);
    ok(&a, &root, &["move", "a/", "b/", "--collection", "new"]);
    assert_eq!(collections(&a, &root, "one2020a"), ("new/a".into(), serde_json::json!(["new/b"])));
    // A collection called as an item that goes there first would be inside it, and in no list.
    paper(&a, "refs", "x", "10.1234/3");
    paper(&a, "refs/c/x", "four2020d", "10.1234/4");
    let run = |args: &[&str]| serde_json::from_slice::<serde_json::Value>(&lib(&a, &root, args).stdout).unwrap();
    let dry = run(&["move", "x", "c/x/", "--collection", "t", "--dry-run"]);
    let done = run(&["move", "x", "c/x/", "--collection", "t"]);
    assert_eq!((&done["results"], &done["failed"]), (&dry["results"], &serde_json::json!(1)));
    assert!(a.join("refs/c/x/four2020d/ref.bib").is_file());
    assert_eq!(ok(&a, &root, &["check", "--no-hash"])["problems"], serde_json::json!([]));
}

#[test]
fn an_item_that_leaves_links_behind_gets_a_key_free_in_both_projects() {
    let (a, root) = project("behind-a");
    let (b, _) = project("behind-b");
    paper(&a, "refs", "x", "10.1234/1");
    put(&a, "refs/xa", &[("ref.bib", "@article{xa,\n  title = {Other},\n}\n")]);
    put(&b, "refs/x", &[("ref.bib", "@article{x,\n  title = {Another},\n}\n")]);
    ok(&a, &root, &["link", "x", "--collection", "read"]);
    let doc = ok(&a, &root, &["move", "x", "--to-project", b.to_str().unwrap()]);
    assert_eq!(doc["results"][0]["new_key"], "xb");
    assert_eq!(ok(&a, &root, &["show", "xa"])["title"], "Other");
}

/// Deleted goes to the system's trash, here one of the test's own (Linux says where it is by a variable).
#[cfg(target_os = "linux")]
#[test]
fn delete_puts_items_and_collections_in_the_trash_and_keeps_what_is_elsewhere_too() {
    let (p, root) = project("delete");
    paper(&p, "refs/ml", "a2020one", "10.1234/a");
    paper(&p, "refs/ml", "b2020two", "10.1234/b");
    paper(&p, "refs", "c2020three", "10.1234/c");
    ok(&p, &root, &["link", "b2020two", "--collection", "keep"]);
    ok(&p, &root, &["link", "c2020three", "--collection", "keep"]);
    // In two collections that both go: it goes.
    paper(&p, "refs/ml", "d2020four", "10.1234/d");
    ok(&p, &root, &["link", "d2020four", "--collection", "gone"]);
    let trash = p.parent().unwrap().join("trash-home");
    let run = |args: &[&str]| Command::new(bin()).arg("lib").args(args).arg("--json").current_dir(&p).env("RUNE_DIRS_ROOT", &root).env("XDG_DATA_HOME", &trash).output().unwrap();
    let before = snapshot(&p);
    // A name that isn't there fails alone, and the others go.
    let named = ["delete", "nothere", "c2020three", "ml", "gone"];
    let planned: serde_json::Value = serde_json::from_slice(&run(&[&named[..], &["--dry-run"]].concat()).stdout).unwrap();
    assert_eq!(snapshot(&p), before);

    let o = run(&named);
    assert_eq!(o.status.code(), Some(2), "{}", String::from_utf8_lossy(&o.stderr));
    let doc: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(doc["schema"], "lanti.lib-delete/1");
    let of = |key: &str| doc["results"].as_array().unwrap().iter().find(|r| r["key"] == key).unwrap()["status"].clone();
    assert_eq!(doc["results"], planned["results"], "the dry run said so");
    assert_eq!((of("a2020one"), of("b2020two"), of("c2020three"), of("d2020four"), of("nothere")), ("deleted".into(), "kept".into(), "deleted".into(), "deleted".into(), "failed".into()));
    assert!(!p.join("refs/ml").exists() && !p.join("refs/c2020three").exists() && !p.join("refs/keep/c2020three").exists());
    assert_eq!(std::fs::read_to_string(p.join("refs/keep/b2020two/b2020two.pdf")).unwrap(), "hello");
    assert_eq!(std::fs::read_to_string(trash.join("Trash/files/ml/a2020one/a2020one.pdf")).unwrap(), "hello");
    assert!(trash.join("Trash/files/c2020three/ref.bib").is_file());
}
