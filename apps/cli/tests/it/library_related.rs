//! `lib relate` and `lib unrelate` end to end (spec 3.3), and the project file they write: what is
//! wrong in it leaves the rest of it, and the project, usable (spec 2).

use crate::library::{project, put};
use crate::common::*;
use std::path::Path;
use std::process::{Command, Output};

fn lib(cwd: &Path, root: &Path, args: &[&str]) -> Output {
    Command::new(bin()).arg("lib").args(args).arg("--json").current_dir(cwd).env("RUNE_DIRS_ROOT", root).output().unwrap()
}

fn ok(cwd: &Path, root: &Path, args: &[&str]) -> serde_json::Value {
    let o = lib(cwd, root, args);
    assert!(o.status.success(), "lib {args:?} failed: {}", String::from_utf8_lossy(&o.stderr));
    serde_json::from_slice(&o.stdout).unwrap()
}

fn code(cwd: &Path, root: &Path, args: &[&str]) -> String {
    // After the warnings, if any.
    let said = String::from_utf8(lib(cwd, root, args).stderr).unwrap();
    let e: serde_json::Value = serde_json::from_str(&said[said.find('{').unwrap()..]).unwrap();
    e["error"]["code"].as_str().unwrap().to_string()
}

fn items(dir: &Path, keys: &[&str]) {
    for k in keys {
        put(dir, &format!("refs/{k}"), &[("ref.bib", &format!("@misc{{{k},\n  title = {{About {k}}},\n}}\n"))]);
    }
}

fn marker(dir: &Path) -> std::path::PathBuf {
    std::fs::read_dir(dir).unwrap().flatten().map(|e| e.path()).find(|p| p.extension().is_some_and(|x| x == "toml")).unwrap()
}

#[test]
fn relations_follow_the_items() {
    let (a, root) = project("related-a");
    let (b, _) = project("related-b");
    items(&a, &["a1", "b1", "c1", "d1"]);
    let file = marker(&a);
    std::fs::write(&file, "# mine\nrefs = [\"refs\"]\nother = 1\n").unwrap();
    let text = || std::fs::read_to_string(&file).unwrap();
    let head = "# mine\nrefs = [\"refs\"]\nother = 1\n";

    let doc = ok(&a, &root, &["relate", "c1", "B1", "--dry-run"]);
    assert_eq!((doc["related"].clone(), text()), (serde_json::json!([["b1", "c1"]]), head.to_string()));
    // Two at a time or all at once: the same bytes.
    ok(&a, &root, &["relate", "c1", "b1"]);
    ok(&a, &root, &["relate", "a1", "c1"]);
    ok(&a, &root, &["relate", "b1", "a1"]);
    ok(&a, &root, &["relate", "d1", "a1"]);
    assert_eq!(text(), format!("{head}related = [\n  [\"a1\", \"b1\", \"c1\"],\n  [\"a1\", \"d1\"],\n]\n"));
    assert_eq!(ok(&a, &root, &["show", "a1"])["related"], serde_json::json!(["b1", "c1", "d1"]));
    assert_eq!(code(&a, &root, &["relate", "a1", "nope"]), "no_such_item");

    // Two of a group apart: each stays related to the others.
    std::fs::write(&file, text().replace("  [\"a1\", \"d1\"],", "  # why\n  [\"a1\", \"d1\"], # so")).unwrap();
    let doc = ok(&a, &root, &["unrelate", "a1", "b1"]);
    assert_eq!(doc["unrelated"], serde_json::json!([["a1", "b1"]]));
    assert_eq!(text(), format!("{head}related = [\n  [\"a1\", \"c1\"],\n  # why\n  [\"a1\", \"d1\"], # so\n  [\"b1\", \"c1\"],\n]\n"));

    ok(&a, &root, &["rename", "c1", "z1"]);
    assert_eq!(ok(&a, &root, &["show", "b1"])["related"], serde_json::json!(["z1"]));
    // Those copied together stay related there, under their keys there; what moved is related to nothing here.
    items(&b, &["b1"]);
    std::fs::write(b.join("refs/b1/ref.bib"), "@misc{b1,\n  title = {Another},\n}\n").unwrap();
    ok(&a, &root, &["copy", "a1", "z1", "b1", "--to-project", b.to_str().unwrap()]);
    assert_eq!(ok(&b, &root, &["show", "z1"])["related"], serde_json::json!(["a1", "b1a"]));
    ok(&a, &root, &["move", "z1", "--to-project", b.to_str().unwrap()]);
    assert_eq!(text(), format!("{head}related = [\n  # why\n  [\"a1\", \"d1\"], # so\n]\n"));

    // One gone by hand is reported, and taken out by its key.
    std::fs::remove_dir_all(a.join("refs/d1")).unwrap();
    let doc = ok(&a, &root, &["check"]);
    assert_eq!((&doc["problems"][0]["code"], &doc["problems"][0]["key"]), (&"related_missing".into(), &"d1".into()), "{doc}");
    // With nothing related any more only what the person wrote stays, and what comes next is laid out as it is.
    ok(&a, &root, &["unrelate", "d1"]);
    assert_eq!(text(), format!("{head}related = [\n  # why\n]\n"));
    ok(&a, &root, &["relate", "a1", "b1"]);
    assert_eq!(text(), format!("{head}related = [\n  # why\n  [\"a1\", \"b1\"],\n]\n"));
    std::fs::write(&file, text().replace("  # why\n", "")).unwrap();
    ok(&a, &root, &["unrelate", "a1"]);
    assert_eq!(text(), head);
}

/// One mistake in the project file made the whole project unusable.
#[test]
fn a_mistake_in_the_project_file_leaves_the_rest() {
    let (p, root) = project("project-file");
    items(&p, &["a1", "b1", "c1"]);
    let file = marker(&p);
    let problems = |text: &str| -> Vec<String> {
        std::fs::write(&file, text).unwrap();
        let doc: serde_json::Value = serde_json::from_slice(&lib(&p, &root, &["check"]).stdout).unwrap();
        doc["problems"].as_array().unwrap().iter().map(|p| format!("{} {}", p["code"].as_str().unwrap(), p["message"].as_str().unwrap().split(": ").next().unwrap())).collect()
    };
    assert_eq!(problems("name = 5\nrefs = \"papers\"\nrelated = [[\"a1\", \"b1\"], 3]\n"), ["invalid_project line 1", "invalid_project line 2", "invalid_project line 3"]);
    assert_eq!(ok(&p, &root, &["list"])["items"].as_array().unwrap().len(), 3, "the usual folder");
    assert_eq!(ok(&p, &root, &["show", "a1"])["related"], serde_json::json!(["b1"]));

    // Where papers go, and what all of them are, can't be told: none are added or exported.
    let more = p.join("more.bib");
    std::fs::write(&more, "@misc{more,\n  title = {More},\n}\n").unwrap();
    let (add, bib) = (["add", more.to_str().unwrap()], ["bib", "-o", "all.bib"]);
    for text in ["refs = \"papers\"\n", "refs = [\"refs\", \"books]\n", "refs = [\"refs\", \"../x\"]\n"] {
        std::fs::write(&file, text).unwrap();
        let added: serde_json::Value = serde_json::from_slice(&lib(&p, &root, &add).stdout).unwrap();
        assert_eq!((added["results"][0]["error"]["code"].as_str(), code(&p, &root, &bib).as_str()), (Some("invalid_project"), "invalid_project"), "{text}");
    }
    // Elsewhere in the file, a mistake hides none.
    for text in ["refs = [\"refs\"]\nname = \"x\n", "related = [[\"a1\", \"b1\"]\n"] {
        std::fs::write(&file, text).unwrap();
        ok(&p, &root, &bib);
    }

    // Git's markers: both sides are read, and the file isn't written.
    let merge = "refs = [\"refs\"]\nrelated = [\n<<<<<<< HEAD\n  [\"a1\", \"b1\"],\n=======\n  [\"a1\", \"c1\"],\n>>>>>>> other\n]\n";
    assert_eq!(problems(merge), ["invalid_project line 3"]);
    assert_eq!(ok(&p, &root, &["show", "a1"])["related"], serde_json::json!(["b1", "c1"]));
    assert_eq!(code(&p, &root, &["relate", "b1", "c1"]), "invalid_project");
    // What needs it changed is done all the same, and says so.
    let o = lib(&p, &root, &["rename", "a1", "z1"]);
    assert_eq!(o.status.code(), Some(1), "{}", String::from_utf8_lossy(&o.stderr));
    assert!(p.join("refs/z1/ref.bib").is_file());
    assert_eq!(std::fs::read_to_string(&file).unwrap(), merge);
}
