//! The app-state store (`lanti-state`) end to end through `lib state`: every command is its own
//! process, so each check of a value is a reopened store.

use crate::common::*;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const H: &str = "blake3:ea8f163db38682925e4491c5e58d4bb3506ef8c14eb78a86e908c5624a67200f";

/// A fresh folder: (store path, project folder). The store isn't made.
fn setup(name: &str) -> (PathBuf, PathBuf) {
    let d = tmp(&format!("state-{name}"));
    let proj = d.join("proj");
    std::fs::create_dir_all(&proj).unwrap();
    (d.join("state").join("state.db"), proj)
}

fn run(db: &Path, proj: &Path, args: &[&str]) -> Output {
    Command::new(bin()).args(["lib", "state", "--db"]).arg(db).args(args).arg("--json").current_dir(proj).env("RUNE_DIRS_ROOT", proj.join("root")).output().unwrap()
}

fn ok(db: &Path, proj: &Path, args: &[&str]) -> serde_json::Value {
    let o = run(db, proj, args);
    assert!(o.status.success(), "lib state {args:?} failed ({:?}): {}", o.status.code(), String::from_utf8_lossy(&o.stderr));
    serde_json::from_slice(&o.stdout).unwrap()
}

fn err(db: &Path, proj: &Path, args: &[&str]) -> (String, i32) {
    let o = run(db, proj, args);
    assert!(!o.status.success(), "lib state {args:?} should fail");
    let e: serde_json::Value = serde_json::from_str(String::from_utf8_lossy(&o.stderr).trim()).unwrap();
    (e["error"]["code"].as_str().unwrap().to_string(), o.status.code().unwrap())
}

/// A one-page SQLite-format database with no tables and `user_version` = `version`: made byte by
/// byte here, so the test doesn't depend on the engine to write what it must refuse.
fn empty_database(version: u32) -> Vec<u8> {
    let mut b = vec![0u8; 4096];
    b[..16].copy_from_slice(b"SQLite format 3\0");
    b[16..18].copy_from_slice(&4096u16.to_be_bytes());
    b[18] = 1; // write and read versions: rollback journal
    b[19] = 1;
    b[21] = 64; // payload fractions, fixed by the format
    b[22] = 32;
    b[23] = 32;
    b[24..28].copy_from_slice(&1u32.to_be_bytes()); // change counter
    b[28..32].copy_from_slice(&1u32.to_be_bytes()); // pages
    b[44..48].copy_from_slice(&4u32.to_be_bytes()); // schema format
    b[56..60].copy_from_slice(&1u32.to_be_bytes()); // UTF-8
    b[60..64].copy_from_slice(&version.to_be_bytes());
    b[92..96].copy_from_slice(&1u32.to_be_bytes()); // version-valid-for = change counter
    b[96..100].copy_from_slice(&3_045_000u32.to_be_bytes());
    // Page 1's b-tree header: an empty table leaf (the schema table), content area at the end.
    b[100] = 0x0d;
    b[105..107].copy_from_slice(&4096u16.to_be_bytes());
    b
}

#[test]
fn every_kind_survives_reopening() {
    let (db, p) = setup("reopen");
    assert_eq!(ok(&db, &p, &["version"])["version"], 1);

    // Attachments, by hash.
    ok(&db, &p, &["position", H, "12", "0.5"]);
    ok(&db, &p, &["zoom", H, "page", "1.25"]);
    ok(&db, &p, &["status", H, "read"]);
    ok(&db, &p, &["opened", H]);
    let a = &ok(&db, &p, &["get", H])["attachment"];
    assert_eq!(a["position"]["page"], 12);
    assert_eq!(a["position"]["offset"], 0.5);
    assert_eq!(a["zoom"]["fit"], "page");
    assert_eq!(a["zoom"]["factor"], 1.25);
    assert_eq!(a["status"], "read");
    assert!(a["opened_at"].as_i64().unwrap() > 0);
    let other = H.replace("ea8f", "0000");
    ok(&db, &p, &["opened", &other]);
    let recent: Vec<_> = ok(&db, &p, &["recent"])["attachments"].as_array().unwrap().iter().map(|a| a["hash"].as_str().unwrap().to_string()).collect();
    assert_eq!(recent, [other.as_str(), H]);
    assert!(ok(&db, &p, &["get", &H.replace("ea8f", "1111")])["attachment"].is_null());

    // Items: the last-fetched BibTeX, as it came.
    let bib = p.join("fetched.bib");
    std::fs::write(&bib, "@article{vaswani2017,\n  title = {Attention},\n}\n").unwrap();
    ok(&db, &p, &["fetched", "vaswani2017", bib.to_str().unwrap()]);
    let i = &ok(&db, &p, &["item", "vaswani2017"])["item"];
    assert_eq!(i["fetched"], "@article{vaswani2017,\n  title = {Attention},\n}\n");
    assert!(i["fetched_at"].as_i64().unwrap() > 0);

    // Tasks.
    ok(&db, &p, &["enqueue", "recognize", "/papers/a.pdf"]);
    let t = &ok(&db, &p, &["tasks"])["tasks"];
    assert_eq!(t.as_array().unwrap().len(), 1);
    assert_eq!(t[0]["payload"], "/papers/a.pdf");

    // Searches: per project, the latest first, once each, at most 20.
    for q in ["attention", "vision", "attention"] {
        ok(&db, &p, &["search", q]);
    }
    assert_eq!(ok(&db, &p, &["searches"])["searches"], serde_json::json!(["attention", "vision"]));
    let elsewhere = p.join("other");
    std::fs::create_dir_all(&elsewhere).unwrap();
    assert_eq!(ok(&db, &p, &["--project", elsewhere.to_str().unwrap(), "searches"])["searches"], serde_json::json!([]));
    for n in 0..22 {
        ok(&db, &p, &["search", &format!("q{n}")]);
    }
    let s = ok(&db, &p, &["searches"])["searches"].as_array().unwrap().clone();
    assert_eq!(s.len(), 20);
    assert_eq!(s[0], "q21");
    assert_eq!(s[19], "q2");
}

#[test]
fn renaming_an_item_moves_its_row() {
    let (db, p) = setup("rename");
    let bib = p.join("f.bib");
    std::fs::write(&bib, "@misc{old,}\n").unwrap();
    ok(&db, &p, &["fetched", "old", bib.to_str().unwrap()]);
    // A stale row under the new key (an item since deleted) is replaced, not kept.
    std::fs::write(&bib, "@misc{stale,}\n").unwrap();
    ok(&db, &p, &["fetched", "new", bib.to_str().unwrap()]);
    assert_eq!(ok(&db, &p, &["rename", "old", "new"])["moved"], true);
    assert!(ok(&db, &p, &["item", "old"])["item"].is_null());
    assert_eq!(ok(&db, &p, &["item", "new"])["item"]["fetched"], "@misc{old,}\n");
    assert_eq!(ok(&db, &p, &["rename", "gone", "other"])["moved"], false);
}

#[test]
fn queue_order_and_attempts() {
    let (db, p) = setup("queue");
    let a = ok(&db, &p, &["enqueue", "recognize", "a.pdf"])["id"].as_i64().unwrap();
    let b = ok(&db, &p, &["enqueue", "metadata", "10.1/x"])["id"].as_i64().unwrap();
    // The same task waiting already is not queued twice.
    assert_eq!(ok(&db, &p, &["enqueue", "recognize", "a.pdf"])["id"].as_i64().unwrap(), a);

    let t = ok(&db, &p, &["take"])["task"].clone();
    assert_eq!((t["id"].as_i64().unwrap(), t["attempts"].as_i64().unwrap(), t["status"].as_str().unwrap()), (a, 1, "running"));
    ok(&db, &p, &["fail", &a.to_string(), "timed out"]);
    // Retried, it keeps its place at the front, and the attempt is counted.
    let t = ok(&db, &p, &["take"])["task"].clone();
    assert_eq!((t["id"].as_i64().unwrap(), t["attempts"].as_i64().unwrap(), t["last_error"].as_str().unwrap()), (a, 2, "timed out"));
    ok(&db, &p, &["fail", &a.to_string(), "no such paper", "--give-up"]);
    // Given up on: listed, never taken again.
    assert_eq!(ok(&db, &p, &["take"])["task"]["id"].as_i64().unwrap(), b);
    ok(&db, &p, &["done", &b.to_string()]);
    assert!(ok(&db, &p, &["take"])["task"].is_null());
    let tasks = ok(&db, &p, &["tasks"])["tasks"].as_array().unwrap().clone();
    assert_eq!(tasks.len(), 1);
    assert_eq!((tasks[0]["status"].as_str().unwrap(), tasks[0]["attempts"].as_i64().unwrap()), ("failed", 2));
    assert_eq!(err(&db, &p, &["done", &b.to_string()]), ("no_such_task".to_string(), 2));

    // Taken by a process that then ended: pending again when the store is next opened.
    ok(&db, &p, &["enqueue", "download", "https://example.org/x.pdf"]);
    let id = ok(&db, &p, &["take", "--kind", "download"])["task"]["id"].as_i64().unwrap();
    let t = ok(&db, &p, &["tasks"])["tasks"].as_array().unwrap().iter().find(|t| t["id"].as_i64() == Some(id)).unwrap().clone();
    assert_eq!((t["status"].as_str().unwrap(), t["attempts"].as_i64().unwrap()), ("pending", 1));
}

#[test]
fn a_newer_schema_is_refused() {
    let (db, p) = setup("newer");
    std::fs::create_dir_all(db.parent().unwrap()).unwrap();
    std::fs::write(&db, empty_database(99)).unwrap();
    assert_eq!(err(&db, &p, &["version"]), ("newer_schema".to_string(), 4));
    // Never reset: the newer build's file stays as it was.
    assert_eq!(err(&db, &p, &["reset"]), ("newer_schema".to_string(), 4));
    assert!(std::fs::read(&db).unwrap() == empty_database(99), "the newer store was changed");
    // An empty database of version 0 is a new store.
    std::fs::write(&db, empty_database(0)).unwrap();
    assert_eq!(ok(&db, &p, &["version"])["version"], 1);
}

#[test]
fn a_corrupt_file_is_moved_aside() {
    let (db, p) = setup("corrupt");
    std::fs::create_dir_all(db.parent().unwrap()).unwrap();
    std::fs::write(&db, "this is not a database, it is a sentence that is long enough to fill a header\n").unwrap();
    assert_eq!(err(&db, &p, &["get", H]), ("corrupt".to_string(), 4));
    let r = ok(&db, &p, &["reset"]);
    let moved = PathBuf::from(r["moved_to"].as_str().unwrap());
    assert!(std::fs::read_to_string(&moved).unwrap().starts_with("this is not a database"));
    // A new store in its place.
    ok(&db, &p, &["position", H, "2", "0"]);
    assert_eq!(ok(&db, &p, &["get", H])["attachment"]["position"]["page"], 2);
    // A healthy store is left alone.
    assert!(ok(&db, &p, &["reset"])["moved_to"].is_null());
}

/// A bug found: damage past the first pages didn't show when the store was opened, so it was never
/// replaced, and every start of the app was without its reading places. What still reads is kept.
#[test]
fn damage_further_in_is_found_and_the_rest_kept() {
    let (db, p) = setup("damage");
    ok(&db, &p, &["position", H, "7", "0"]);
    std::fs::write(p.join("long.bib"), "x".repeat(60_000)).unwrap();
    ok(&db, &p, &["fetched", "k", "long.bib"]);
    let mut b = std::fs::read(&db).unwrap();
    let from = b.len() - 30_000;
    b[from..from + 8192].fill(0xaa);
    std::fs::write(&db, b).unwrap();
    assert_eq!(err(&db, &p, &["item", "k"]), ("corrupt".to_string(), 4));
    assert!(ok(&db, &p, &["reset"])["moved_to"].is_string());
    assert!(ok(&db, &p, &["item", "k"])["item"].is_null());
    assert_eq!(ok(&db, &p, &["get", H])["attachment"]["position"]["page"], 7);
}

/// What the library's commands keep in the store (spec 8): the BibTeX `lib add` fetched, under
/// the item's key, moved by `lib rename`; a dry run keeps nothing. The app's store, under
/// `RUNE_DIRS_ROOT` as the app finds it; the network is the fake's canned reply.
#[test]
fn lib_add_keeps_the_fetched_bibtex_and_rename_moves_it() {
    let d = tmp("state-lib-commands");
    let (proj, root, fake) = (d.join("proj"), d.join("root"), d.join("fake"));
    std::fs::create_dir_all(fake.join("resolve/doi/10.1234")).unwrap();
    let fetched = "@article{whatever,\n  author = {Doe, Jane},\n  title = {A Kept Record},\n  year = {2020},\n  doi = {10.1234/kept},\n}\n";
    std::fs::write(fake.join("resolve/doi/10.1234/kept.bib"), fetched).unwrap();
    let lib = |args: &[&str]| {
        let o = Command::new(bin()).arg("lib").args(args).arg("--json").current_dir(&proj).env("RUNE_DIRS_ROOT", &root).env("LANTI_NET_FAKE", &fake).output().unwrap();
        assert!(o.status.success(), "lib {args:?} failed: {}", String::from_utf8_lossy(&o.stderr));
        serde_json::from_slice::<serde_json::Value>(&o.stdout).unwrap()
    };
    std::fs::create_dir_all(&proj).unwrap();
    lib(&["init", proj.to_str().unwrap()]);
    let item = |key: &str| lib(&["state", "item", key])["item"].clone();

    let key = lib(&["add", "10.1234/kept", "--dry-run"])["results"][0]["key"].as_str().unwrap().to_string();
    assert!(item(&key).is_null(), "a dry run keeps nothing");
    assert_eq!(lib(&["add", "10.1234/kept"])["results"][0]["key"], key.as_str());
    assert_eq!(item(&key)["fetched"], fetched);

    lib(&["rename", &key, "kept2020"]);
    assert!(item(&key).is_null());
    assert_eq!(item("kept2020")["fetched"], fetched);
}
