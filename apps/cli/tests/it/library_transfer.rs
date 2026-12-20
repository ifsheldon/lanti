//! `lib copy` and `lib move` end to end (spec 9, 3): items and collections between projects and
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
fn copying_within_a_project_is_refused() {
    let (a, root) = project("copy-in");
    paper(&a, "refs", "smith2020deep", "10.1234/a");
    let before = snapshot(&a);
    assert_eq!(err(&a, &root, &["copy", "smith2020deep", "--collection", "other"]), ("copy_within_project".into(), 2));
    assert_eq!(snapshot(&a), before);
}

#[test]
fn a_collection_isnt_moved_into_itself() {
    let (a, root) = project("into-itself");
    paper(&a, "refs/ml/vision", "one2020a", "10.1234/1");
    let before = snapshot(&a);
    assert_eq!(err(&a, &root, &["move", "ml", "--collection", "ml/vision"]), ("into_itself".into(), 2));
    assert_eq!(snapshot(&a), before);
}
