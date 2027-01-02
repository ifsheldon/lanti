//! `lib`: the reference library's commands end to end (spec 16): a temporary project per test,
//! the real binary, then the files on disk and the JSON. The registry goes under the test's
//! folder (`RUNE_DIRS_ROOT`), never the user's.

use crate::common::*;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// A name of brand.rs, the one place where the product's names are spelled.
fn brand(constant: &str) -> String {
    let brand = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../desktop/src/brand.rs")).unwrap();
    let line = brand.lines().find(|l| l.starts_with(&format!("pub const {constant}:"))).unwrap_or_else(|| panic!("no {constant} in brand.rs"));
    line.split('"').nth(1).unwrap().to_string()
}

/// The project marker's name.
fn marker() -> String {
    brand("PROJECT_FILE")
}

/// `HELLO_HASH` is the BLAKE3 of the five bytes `hello`.
const HELLO_HASH: &str = "blake3:ea8f163db38682925e4491c5e58d4bb3506ef8c14eb78a86e908c5624a67200f";

/// `lib ARGS` run in `cwd`, the registry under `root`.
fn lib_in(cwd: &Path, root: &Path, args: &[&str]) -> Output {
    Command::new(bin()).arg("lib").args(args).current_dir(cwd).env("RUNE_DIRS_ROOT", root).output().unwrap()
}

fn ok_in(cwd: &Path, root: &Path, args: &[&str]) -> String {
    let o = lib_in(cwd, root, args);
    assert!(o.status.success(), "lib {args:?} failed ({:?}): {}", o.status.code(), String::from_utf8_lossy(&o.stderr));
    String::from_utf8(o.stdout).unwrap()
}

fn json_in(cwd: &Path, root: &Path, args: &[&str]) -> serde_json::Value {
    let mut a = args.to_vec();
    a.push("--json");
    serde_json::from_str(ok_in(cwd, root, &a).trim()).unwrap()
}

/// The error's code from `--json` output on stderr, and the exit status.
fn err_in(cwd: &Path, root: &Path, args: &[&str]) -> (String, i32) {
    let mut a = args.to_vec();
    a.push("--json");
    let o = lib_in(cwd, root, &a);
    assert!(!o.status.success(), "lib {args:?} should fail");
    let e: serde_json::Value = serde_json::from_str(String::from_utf8_lossy(&o.stderr).trim()).unwrap();
    (e["error"]["code"].as_str().unwrap().to_string(), o.status.code().unwrap())
}

/// A fresh folder for a test: (project dir, registry root). The project isn't made.
pub(crate) fn dirs(name: &str) -> (PathBuf, PathBuf) {
    let d = tmp(&format!("lib-{name}"));
    (d.join("proj"), d.join("root"))
}

/// A project made by `lib init`.
pub(crate) fn project(name: &str) -> (PathBuf, PathBuf) {
    let (p, root) = dirs(name);
    let parent = p.parent().unwrap().to_path_buf();
    ok_in(&parent, &root, &["init", p.to_str().unwrap()]);
    (p, root)
}

/// A path as TOML writes it: one with backslashes goes in single quotes.
fn quoted(p: &Path) -> String {
    let p = p.to_str().unwrap();
    if p.contains('\\') { format!("'{p}'") } else { format!("\"{p}\"") }
}

/// Write `files` (name, text) into `rel` under `dir`, making folders.
pub(crate) fn put(dir: &Path, rel: &str, files: &[(&str, &str)]) -> PathBuf {
    let d = rel.split('/').fold(dir.to_path_buf(), |d, part| d.join(part));
    std::fs::create_dir_all(&d).unwrap();
    for (name, text) in files {
        let f = d.join(name);
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(f, text).unwrap();
    }
    d
}

fn bib(key: &str, fields: &str) -> String {
    format!("@article{{{key},\n{fields}}}\n")
}

/// Every file under `dir` with its bytes.
pub(crate) fn snapshot(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(base: &Path, d: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
        for e in std::fs::read_dir(d).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(base, &p, out);
            } else {
                out.insert(p.strip_prefix(base).unwrap().to_string_lossy().replace('\\', "/"), std::fs::read(&p).unwrap());
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(dir, dir, &mut out);
    out
}

fn keys(v: &serde_json::Value) -> Vec<String> {
    v["items"].as_array().unwrap().iter().map(|i| i["key"].as_str().unwrap().to_string()).collect()
}

#[test]
fn init_makes_a_project_and_registers_it() {
    let (p, root) = dirs("init");
    let parent = p.parent().unwrap().to_path_buf();
    std::fs::create_dir_all(&p).unwrap();
    // Dry run: nothing written.
    let dry = json_in(&parent, &root, &["init", p.to_str().unwrap(), "--dry-run", "--gitignore"]);
    assert_eq!(dry["dry_run"], true);
    assert!(snapshot(&p).is_empty() && !p.join("refs").exists() && !root.exists());

    // Without --gitignore, .gitignore is untouched.
    std::fs::write(p.join(".gitignore"), "target/").unwrap();
    let doc = json_in(&p, &root, &["init", "--name", "Thesis"]);
    assert_eq!(doc["schema"], "lanti.lib-init/1");
    assert_eq!(std::fs::read_to_string(p.join(marker())).unwrap(), "name = \"Thesis\"\nrefs = [\"refs\"]\n");
    assert!(p.join("refs").is_dir());
    assert_eq!(std::fs::read_to_string(p.join(".gitignore")).unwrap(), "target/");
    let reg = std::fs::read_to_string(doc["registry"].as_str().unwrap()).unwrap();
    assert!(reg.contains(&format!("path = {}", quoted(&p))) && reg.contains("name = \"Thesis\""), "{reg}");

    // Again: an error that changes nothing.
    let before = (snapshot(&p), reg.clone());
    assert_eq!(err_in(&p, &root, &["init", "--gitignore"]), ("project_exists".into(), 2));
    assert_eq!((snapshot(&p), std::fs::read_to_string(doc["registry"].as_str().unwrap()).unwrap()), before);

    // --gitignore: its rules, appended once; --set-global makes `--global` find it from anywhere.
    let (q, _) = dirs("init-gitignore");
    std::fs::create_dir_all(&q).unwrap();
    std::fs::write(q.join(".gitignore"), "target/").unwrap();
    let d2 = json_in(&q, &root, &["init", "--gitignore", "--set-global"]);
    assert_eq!(d2["gitignore"]["added"], true);
    assert_eq!(std::fs::read_to_string(q.join(".gitignore")).unwrap(), "target/\n/refs/**/*.pdf\n/refs/**/*.epub\n");
    put(&q, "refs/a2020x", &[("ref.bib", &bib("a2020x", "  title = {X},\n"))]);
    let listed = json_in(&parent, &root, &["list", "--global"]);
    assert_eq!(keys(&listed), ["a2020x"]);
    assert_eq!(listed["project"]["root"], q.to_str().unwrap());
    // Both projects are known, in the order they came.
    let reg = std::fs::read_to_string(d2["registry"].as_str().unwrap()).unwrap();
    let at = |d: &Path| reg.find(&format!("path = {}", quoted(d))).unwrap();
    assert!(at(&p) < at(&q), "{reg}");
    assert!(reg.starts_with(&format!("global = {}", quoted(&q))), "{reg}");

    // Inside a project's reference directory: refused.
    let inner = q.join("refs/sub");
    assert_eq!(err_in(&q, &root, &["init", inner.to_str().unwrap()]).0, "inside_project");
    // Outside any project, and without a global one: clear errors.
    let (_, empty_root) = dirs("init-none");
    assert_eq!(err_in(&parent, &empty_root, &["list"]), ("not_a_project".into(), 2));
    assert_eq!(err_in(&parent, &empty_root, &["list", "--global"]), ("no_global_project".into(), 2));
}

#[test]
fn projects_made_at_once_are_all_registered() {
    let (p, root) = dirs("init-many");
    let parent = p.parent().unwrap();
    std::fs::create_dir_all(parent).unwrap();
    let made: Vec<PathBuf> = (0..8).map(|n| p.join(n.to_string())).collect();
    std::thread::scope(|s| {
        for m in &made {
            s.spawn(|| ok_in(parent, &root, &["init", m.to_str().unwrap()]));
        }
    });
    let doc = json_in(parent, &root, &["init", p.join("last").to_str().unwrap()]);
    let reg = std::fs::read_to_string(doc["registry"].as_str().unwrap()).unwrap();
    for m in &made {
        assert!(reg.contains(&format!("path = {}", quoted(m))), "{reg}");
    }
}

/// Three items: in collections, with tags, LaTeX, a von particle and diacritics.
fn three(p: &Path) {
    put(p, "refs/nlp/transformers/vaswani2017attention", &[
        ("ref.bib", &bib("vaswani2017attention", "  author = {Vaswani, Ashish and Shazeer, Noam},\n  title = {Attention Is All You Need},\n  journal = {NeurIPS},\n  year = {2017},\n")),
        ("metadata.toml", "tags = [\"attention\", \"nlp\"]\ntrack = []\nadded = 2026-12-20T10:00:00Z\n"),
    ]);
    put(p, "refs/nlp/muller2019uber", &[
        ("ref.bib", &bib("muller2019uber", "  author = {M{\\\"u}ller, J{\\\"o}rg and van der Berg, Jan},\n  title = {{\\\"U}ber {BERT} -- a study},\n  booktitle = {ACL},\n  year = 2019,\n")),
        ("metadata.toml", "tags = [\"nlp\"]\n"),
    ]);
    put(p, "refs/vision/zhang2020shendu", &[("ref.bib", &bib("zhang2020shendu", "  author = {张三},\n  title = {深度学习综述},\n  journal = {计算机学报},\n  year = {2020},\n"))]);
}

#[test]
fn list_filters_and_fields() {
    let (p, root) = project("list");
    three(&p);
    let all = json_in(&p, &root, &["list"]);
    assert_eq!(all["schema"], "lanti.lib-list/1");
    assert_eq!(keys(&all), ["muller2019uber", "vaswani2017attention", "zhang2020shendu"]);
    let m = &all["items"][0];
    assert_eq!(m["title"], "Über BERT – a study");
    assert_eq!(m["authors"][0], serde_json::json!({"family": "Müller", "given": "Jörg"}));
    assert_eq!(m["authors"][1], serde_json::json!({"family": "Berg", "given": "Jan", "von": "van der"}));
    assert_eq!((m["year"].as_str(), m["venue"].as_str(), m["type"].as_str()), (Some("2019"), Some("ACL"), Some("article")));
    assert_eq!((m["collection"].as_str(), m["path"].as_str()), (Some("nlp"), Some("refs/nlp/muller2019uber")));
    let v = &all["items"][1];
    assert_eq!((v["collection"].as_str(), v["added"].as_str()), (Some("nlp/transformers"), Some("2026-12-20T10:00:00Z")));
    assert_eq!(v["tags"], serde_json::json!(["attention", "nlp"]));
    assert_eq!(all["items"][2]["authors"][0], serde_json::json!({"family": "张", "given": "三"}));

    let list = |args: &[&str]| keys(&json_in(&p, &root, &[&["list"], args].concat()));
    assert_eq!(list(&["--collection", "nlp"]), ["muller2019uber", "vaswani2017attention"]);
    assert_eq!(list(&["--collection", "nlp/transformers"]), ["vaswani2017attention"]);
    assert_eq!(err_in(&p, &root, &["list", "--collection", "nl"]), ("no_such_collection".into(), 2));
    assert_eq!(list(&["--tag", "nlp"]), ["muller2019uber", "vaswani2017attention"]);
    assert_eq!(list(&["--tag", "nlp", "--tag", "attention"]), ["vaswani2017attention"]);
    assert_eq!(list(&["--author", "muller"]), ["muller2019uber"]);
    assert_eq!(list(&["--author", "BERG"]), ["muller2019uber"]);
    assert_eq!(list(&["--author", "张"]), ["zhang2020shendu"]);
    assert_eq!(list(&["--author", "zs"]), ["zhang2020shendu"]);
    // An option given twice is either, two options are both; whole values in any case.
    assert_eq!(list(&["--author", "zs", "--author", "jorg muller"]), ["muller2019uber", "zhang2020shendu"]);
    assert_eq!(list(&["--any-tag", "ATTENTION", "--any-tag", "none"]), ["vaswani2017attention"]);
    assert_eq!(list(&["--venue", "jisuanji", "--type", "Article"]), ["zhang2020shendu"]);
    assert_eq!(list(&["--without", "tags"]), ["zhang2020shendu"]);
    assert_eq!(list(&["--without", "author", "--without", "journal", "--tag", "nlp", "--annotations", "no"]), ["muller2019uber"]);
    assert_eq!(err_in(&p, &root, &["list", "--pdf", "maybe"]).1, 2);
    assert_eq!(list(&["--year", "2019-2020"]), ["muller2019uber", "zhang2020shendu"]);
    assert_eq!(list(&["--year", "-2018"]), ["vaswani2017attention"]);
    assert_eq!(list(&["--year", "2020"]), ["zhang2020shendu"]);
    // By date: an item known only by its year is in any range that touches it.
    assert_eq!(list(&["--date", "2017-06..2019-02"]), ["muller2019uber", "vaswani2017attention"]);
    assert_eq!(list(&["--date", "..2018"]), ["vaswani2017attention"]);
    assert_eq!(list(&["--added", "2026-12-20"]), ["vaswani2017attention"]);
    assert_eq!(err_in(&p, &root, &["list", "--date", "soon"]).1, 2);
    // By its type as Zotero has it too, which tells apart what BibTeX calls `misc`.
    let (typed, typed_root) = project("list-types");
    for (key, bib) in [
        ("arxiv", "@misc{arxiv,\n  title = {A},\n  eprint = {1706.03762},\n  archiveprefix = {arXiv},\n}\n"),
        ("site", "@online{site,\n  title = {B},\n}\n"),
        ("talk", "@misc{talk,\n  title = {C},\n  entrysubtype = {presentation},\n}\n"),
        ("thesis", "@mastersthesis{thesis,\n  title = {D},\n}\n"),
    ] {
        put(&typed, &format!("refs/{key}"), &[("ref.bib", bib)]);
    }
    json_in(&typed, &typed_root, &["add", "--new", "preprint"]);
    let of = |args: &[&str]| json_in(&typed, &typed_root, &[&["list"], args].concat())["items"].as_array().unwrap().iter().map(|i| [i["type"].as_str().unwrap().to_string(), i["item_type"].as_str().unwrap().to_string()]).collect::<Vec<_>>();
    assert_eq!(of(&["--type", "Preprint"]), [["misc", "preprint"], ["misc", "preprint"]]);
    assert_eq!(of(&["--type", "misc", "--without", "tags"]).len(), 3);
    assert_eq!(of(&["--type", "webpage", "--type", "thesis"]), [["online", "webpage"], ["mastersthesis", "thesis"]]);
    // Found from a folder inside the project, as git finds a repository.
    assert_eq!(keys(&json_in(&p.join("refs/nlp"), &root, &["list"])).len(), 3);
    assert_eq!(keys(&json_in(p.parent().unwrap(), &root, &["list", "--project", p.to_str().unwrap()])).len(), 3);
    // Human output: one line an item, by key.
    let text = ok_in(&p, &root, &["list"]);
    assert_eq!(text.lines().count(), 3);
    assert!(text.lines().next().unwrap().starts_with("muller2019uber"));
}

#[test]
fn show_reports_one_item() {
    let (p, root) = project("show");
    let d = put(&p, "refs/smith2020deep", &[
        ("ref.bib", &bib("smith2020deep", "  author = {Smith, Jane},\n  title = {Deep {RL} \\& Planning},\n  year = {2020},\n  doi = {10.1/x},\n")),
        ("metadata.toml", "tags = [\"rl\"]\ntrack = [\"notes.md\"]\n"),
        ("smith2020deep.pdf", "hello"),
        ("lock.toml", &format!("[[file]]\nname = \"smith2020deep.pdf\"\nhash = \"{HELLO_HASH}\"\nurl = \"https://example.org/a.pdf\"\n\n[[file]]\nname = \"supplement.pdf\"\nhash = \"{HELLO_HASH}\"\n")),
        ("annotation.jsonc", "{\n  \"version\": 1,\n  \"annotations\": [\n    {\"id\": \"a\", \"file\": \"smith2020deep.pdf\", \"page\": 1},\n    {\"id\": \"b\", \"file\": \"smith2020deep.pdf\", \"page\": 2, \"unlocated\": true}\n  ]\n}\n"),
        ("assets/notes.md", "---\ntags: rl\n---\n\n# Reading *notes*\n\nWhy?\n"),
        ("assets/talk.mp4", "v"),
    ]);
    let s = json_in(&p, &root, &["show", "smith2020deep"]);
    assert_eq!(s["schema"], "lanti.lib-show/1");
    assert_eq!(s["title"], "Deep RL & Planning");
    assert_eq!(s["fields"]["doi"], "10.1/x");
    assert_eq!(s["fields"]["title"], "Deep RL & Planning");
    assert_eq!(s["tags"], serde_json::json!(["rl"]));
    assert_eq!(s["annotations"], serde_json::json!({"count": 2, "unlocated": 1}));
    let att = s["attachments"].as_array().unwrap();
    assert_eq!(att.len(), 2);
    assert_eq!((att[0]["name"].as_str(), att[0]["on_disk"].as_bool(), att[0]["primary"].as_bool()), (Some("smith2020deep.pdf"), Some(true), Some(true)));
    assert_eq!(att[0]["url"], "https://example.org/a.pdf");
    assert_eq!((att[1]["name"].as_str(), att[1]["on_disk"].as_bool()), (Some("supplement.pdf"), Some(false)));
    assert_eq!(s["assets"], serde_json::json!([{"name": "notes.md", "title": "Reading notes", "tracked": true, "locked": false}, {"name": "talk.mp4", "tracked": false, "locked": false}]));
    assert_eq!(s["files"]["bib"], d.join("ref.bib").to_str().unwrap());
    assert_eq!(s["files"]["annotations"], d.join("annotation.jsonc").to_str().unwrap());
    assert_eq!(s["files"]["lock"], d.join("lock.toml").to_str().unwrap());
    assert_eq!(err_in(&p, &root, &["show", "nobody2000"]), ("no_such_item".into(), 2));
}

#[test]
fn search_matches_every_word_without_case_or_accents() {
    let (p, root) = project("search");
    three(&p);
    let s = |args: &[&str]| keys(&json_in(&p, &root, &[&["search"], args].concat()));
    assert_eq!(s(&["muller"]), ["muller2019uber"]);
    assert_eq!(s(&["UBER", "acl"]), ["muller2019uber"]);
    assert_eq!(s(&["über", "2019"]), ["muller2019uber"]);
    assert!(s(&["uber", "2017"]).is_empty());
    assert_eq!(s(&["深度"]), ["zhang2020shendu"]);
    // Chinese by its pinyin (the key spells `shendu` and `zhang` already): whole syllables,
    // the last cut short, initials; never from inside a syllable, nor two initials inside a title.
    assert_eq!(s(&["xuexi", "zongs"]), ["zhang2020shendu"]);
    assert_eq!(s(&["shenduxuexi"]), ["zhang2020shendu"]);
    assert_eq!(s(&["sdxx"]), ["zhang2020shendu"]);
    // Any reading of a character that has several.
    put(&p, "refs/yh", &[("ref.bib", &bib("yh", "  title = {银行},\n"))]);
    assert_eq!((s(&["yinhang"]), s(&["yinxing"])), (vec!["yh".to_string()], vec!["yh".to_string()]));
    assert!(s(&["uexi"]).is_empty());
    assert!(s(&["sd"]).is_empty());
    assert_eq!(s(&["attention"]), ["vaswani2017attention"]);
    assert_eq!(s(&["nlp"]), ["muller2019uber", "vaswani2017attention"]);
    assert_eq!(s(&["neurips"]), ["vaswani2017attention"]);
    // A publisher's quotes and dashes are the keyboard's, whichever of the two has them.
    put(&p, "refs/signs", &[("ref.bib", &bib("signs", "  author = {O’Brien, Tim and O'Neill, Eve},\n  title = {Pre‐training on “tiny” sets},\n"))]);
    for typed in ["o'brien", "o’neill", "pre-training", "\"tiny\""] {
        assert_eq!(s(&[typed]), ["signs"], "{typed}");
    }
    // Every project the registry knows: both `project()`s share one root.
    let q = tmp("lib-search-2").join("proj");
    std::fs::create_dir_all(&q).unwrap();
    ok_in(&q, &root, &["init"]);
    put(&q, "refs/mullerb2021", &[("ref.bib", &bib("mullerb2021", "  author = {Müller, Anna},\n  title = {Other},\n  year = {2021},\n"))]);
    let all = json_in(&p, &root, &["search", "muller", "--all-projects"]);
    assert_eq!(keys(&all), ["muller2019uber", "mullerb2021"]);
    assert_eq!(all["items"][1]["project"], q.to_str().unwrap());
    assert_eq!(all["projects"].as_array().unwrap().len(), 2);
}

#[test]
fn check_reports_each_problem() {
    let (p, root) = project("check");
    // A sound item: no problem.
    put(&p, "refs/good2020a", &[("ref.bib", &bib("good2020a", "  title = {A},\n")), ("good2020a.pdf", "hello"), ("lock.toml", &format!("[[file]]\nname = \"good2020a.pdf\"\nhash = \"{HELLO_HASH}\"\n"))]);
    let clean = json_in(&p, &root, &["check"]);
    assert_eq!((clean["errors"].as_u64(), clean["warnings"].as_u64()), (Some(0), Some(0)), "{clean}");

    // A second reference directory: keys are unique across the whole project.
    let refs = "refs = [\"refs\", \"more\", \"gone\"]\n";
    std::fs::write(p.join(marker()), format!("{refs}style = \"nonesuch\"\n")).unwrap();
    put(&p, "refs/broken", &[("ref.bib", "@article{broken, title = {never closed}\n")]);
    put(&p, "refs/mismatch2020", &[("ref.bib", &bib("other2020", "  title = {M},\n"))]);
    put(&p, "refs/bad!key", &[("ref.bib", &bib("bad!key", "  title = {B},\n"))]);
    put(&p, "refs/dup2020", &[("ref.bib", &bib("dup2020", "  title = {D},\n"))]);
    put(&p, "more/coll/dup2020", &[("ref.bib", &bib("dup2020", "  title = {D2},\n"))]);
    put(&p, "refs/hash2020", &[("ref.bib", &bib("hash2020", "")), ("hash2020.pdf", "changed"), ("lock.toml", &format!("[[file]]\nname = \"hash2020.pdf\"\nhash = \"{HELLO_HASH}\"\n"))]);
    put(&p, "refs/missing2020", &[("ref.bib", &bib("missing2020", "")), ("lock.toml", &format!("[[file]]\nname = \"missing2020.pdf\"\nhash = \"{HELLO_HASH}\"\nurl = \"https://example.org/m.pdf\"\n"))]);
    put(&p, "refs/ann2020", &[
        ("ref.bib", &bib("ann2020", "")),
        ("ann2020.pdf", "hello"),
        ("lock.toml", &format!("[[file]]\nname = \"ann2020.pdf\"\nhash = \"{HELLO_HASH}\"\n")),
        ("annotation.jsonc", "{\n  \"version\": 1,\n  \"annotations\": [\n    {\"id\": \"u\", \"file\": \"ann2020.pdf\", \"page\": 1, \"unlocated\": true},\n    {\"id\": \"f\", \"file\": \"nothere.pdf\", \"page\": 1},\n    {\"id\": \"i\", \"file\": \"ann2020.pdf\"}\n  ]\n}\n"),
    ]);
    put(&p, "refs/asset2020", &[("ref.bib", &bib("asset2020", "")), ("metadata.toml", "track = [\"talk-.*\\\\.mp4\"]\n"), ("assets/talk-1.mp4", "v"), ("assets/other.txt", "o")]);
    put(&p, "refs/loose2020", &[("ref.bib", &bib("loose2020", "")), ("loose2020.pdf", "x")]);
    put(&p, "refs/badmeta2020", &[("ref.bib", &bib("badmeta2020", "")), ("metadata.toml", "tags = \"not a list\"\n")]);
    // Nested past any stack: an error, where it once aborted every command that read it.
    let deep = format!("{{\"version\": 1, \"annotations\": [{{\"x\": {}{}}}]}}\n", "[".repeat(100_000), "]".repeat(100_000));
    put(&p, "refs/deep2020", &[("ref.bib", &bib("deep2020", "")), ("annotation.jsonc", &deep)]);

    // Keys, each compared with all before it: with 100,000 every list took half a minute.
    let wide: String = (0..2_000).map(|n| format!(", \"k{n}\": 1")).collect();
    put(&p, "refs/wide2020", &[("ref.bib", &bib("wide2020", "")), ("annotation.jsonc", &format!("{{\"version\": 1, \"annotations\": []{wide}}}\n"))]);
    // An expression that compiles to megabytes: a file could list hundreds.
    put(&p, "refs/heavy2020", &[("ref.bib", &bib("heavy2020", "")), ("metadata.toml", "track = ['\\w{60}']\n")]);

    // What a rename and a move cut off leave: hidden, and perhaps the only copy.
    put(&p, "refs/.Coll.renaming/in2020", &[("ref.bib", &bib("in2020", ""))]);
    put(&p, "more/coll/.moving-out2020-7-0.tmp", &[("ref.bib", &bib("out2020", ""))]);

    let o = lib_in(&p, &root, &["check", "--json"]);
    assert_eq!(o.status.code(), Some(1), "errors exit 1");
    let doc: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(doc["schema"], "lanti.lib-check/1");
    let got: Vec<(String, String, String)> = doc["problems"].as_array().unwrap().iter().map(|p| (p["code"].as_str().unwrap().into(), p["severity"].as_str().unwrap().into(), p["path"].as_str().unwrap().into())).collect();
    let want = [
        ("refs_missing", "warning", "gone"),
        ("style_unusable", "error", &marker()),
        ("left_half_way", "error", "more/coll/.moving-out2020-7-0.tmp"),
        ("left_half_way", "error", "refs/.Coll.renaming"),
        ("annotation_invalid", "error", "refs/ann2020/annotation.jsonc"),
        ("annotation_unknown_file", "error", "refs/ann2020/annotation.jsonc"),
        ("annotation_unlocated", "warning", "refs/ann2020/annotation.jsonc"),
        ("asset_not_locked", "warning", "refs/asset2020/assets/talk-1.mp4"),
        ("invalid_key", "error", "refs/bad!key"),
        ("unparseable", "error", "refs/badmeta2020/metadata.toml"),
        ("unparseable", "error", "refs/broken/ref.bib"),
        ("unparseable", "error", "refs/deep2020/annotation.jsonc"),
        ("duplicate_key", "error", "refs/dup2020"),
        ("hash_mismatch", "error", "refs/hash2020/hash2020.pdf"),
        ("unparseable", "error", "refs/heavy2020/metadata.toml"),
        ("attachment_not_locked", "warning", "refs/loose2020/loose2020.pdf"),
        ("key_mismatch", "error", "refs/mismatch2020/ref.bib"),
        ("file_missing", "warning", "refs/missing2020/missing2020.pdf"),
        ("unparseable", "error", "refs/wide2020/annotation.jsonc"),
    ];
    let want: Vec<(String, String, String)> = want.iter().map(|(a, b, c)| (a.to_string(), b.to_string(), c.to_string())).collect();
    assert_eq!(got, want, "{doc:#}");
    assert_eq!((doc["errors"].as_u64(), doc["warnings"].as_u64()), (Some(14), Some(5)));
    // --no-hash leaves the bytes unread.
    let quick = lib_in(&p, &root, &["check", "--no-hash", "--json"]);
    let quick: serde_json::Value = serde_json::from_slice(&quick.stdout).unwrap();
    assert!(!quick["problems"].as_array().unwrap().iter().any(|p| p["code"] == "hash_mismatch"));
    // A style that is only this person's: whoever has the project gets another.
    std::fs::write(root.join("mine.csl"), "<style xmlns=\"http://purl.org/net/xbiblio/csl\" version=\"1.0\" class=\"in-text\"><info><id>mine</id><title>Mine</title></info><citation><layout><text variable=\"title\"/></layout></citation></style>").unwrap();
    ok_in(&p, &root, &["style", "add", root.join("mine.csl").to_str().unwrap()]);
    std::fs::write(p.join(marker()), format!("{refs}style = \"mine\"\n")).unwrap();
    let mine: serde_json::Value = serde_json::from_slice(&lib_in(&p, &root, &["check", "--no-hash", "--json"]).stdout).unwrap();
    let of_style: Vec<_> = mine["problems"].as_array().unwrap().iter().filter(|p| p["path"] == marker()).map(|p| (p["code"].as_str(), p["severity"].as_str())).collect();
    assert_eq!(of_style, [(Some("style_not_shared"), Some("warning"))]);
}

#[test]
fn bib_is_sorted_canonical_and_stable() {
    let (p, root) = project("bib");
    // Not canonical: quotes, a bare number, odd spacing, escapes, BibLaTeX's journaltitle, out of order.
    put(&p, "refs/b/zeta2019", &[("ref.bib", "@Article{zeta2019,\n    Year = 2019, title = \"A   {Title}\n  here\",\n  journaltitle = {J. of {\\\"U}ber},\n  Author = {Zeta, Z{\\'e}lie},\n  note = jan # \" 1\"\n}\n")]);
    let canonical = "@book{alpha2020,\n  author = {Alpha, Ann},\n  title = {Book},\n  year = {2020},\n  publisher = {Pub},\n  abstract = {Text \\& more},\n}\n";
    put(&p, "refs/alpha2020", &[("ref.bib", canonical)]);
    let out = ok_in(&p, &root, &["bib"]);
    let want = format!("{canonical}\n@article{{zeta2019,\n  author = {{Zeta, Zélie}},\n  title = {{A {{Title}} here}},\n  journal = {{J. of Über}},\n  year = {{2019}},\n  note = jan # {{ 1}},\n}}\n");
    assert_eq!(out, want);
    // The same bytes every time, and through -o.
    assert_eq!(ok_in(&p, &root, &["bib"]), out);
    let f = p.join("all.bib");
    ok_in(&p, &root, &["bib", "-o", f.to_str().unwrap()]);
    assert_eq!(std::fs::read_to_string(&f).unwrap(), out);
    let j = json_in(&p, &root, &["bib"]);
    assert_eq!((j["entries"].as_u64(), j["bib"].as_str()), (Some(2), Some(out.as_str())));
    // A key held twice can't go into one .bib.
    put(&p, "refs/c/alpha2020", &[("ref.bib", canonical)]);
    assert_eq!(err_in(&p, &root, &["bib"]), ("duplicate_key".into(), 4));
}

/// Some items by their keys, a collection with what is below it and linked into it, and other
/// formats: what they can't hold is said, and with --strict nothing is written.
#[test]
fn bib_of_some_items_and_in_other_formats() {
    let (p, root) = project("bib-some");
    put(&p, "refs/ml/old/paper2017", &[("ref.bib", "@inproceedings{paper2017,\n  author = {Paper, Pat},\n  title = {Paper},\n  crossref = {proc2017},\n}\n")]);
    put(&p, "refs/proc2017", &[("ref.bib", "@proceedings{proc2017,\n  title = {Proceedings},\n  year = {2017},\n}\n")]);
    put(&p, "refs/note2020", &[("ref.bib", "@article{note2020,\n  author = {Note, Nat},\n  title = {Note},\n  year = {2020},\n  note = {mine},\n  annote = {private},\n}\n")]);
    put(&p, "refs/bad2020", &[("ref.bib", "@article{bad2020,\n  title = {\n")]);
    ok_in(&p, &root, &["link", "note2020", "--collection", "ml"]);
    let of = |args: &[&str]| json_in(&p, &root, &[&["bib"], args].concat());
    let ml = of(&["--collection", "ml"]);
    assert_eq!(ml["keys"], serde_json::json!(["note2020", "paper2017"]));
    // On its own the paper has what it took from the entry it named; beside it, it names it still.
    let alone = of(&["PAPER2017"])["bib"].as_str().unwrap().to_string();
    assert!(alone.contains("booktitle = {Proceedings}") && alone.contains("year = {2017}") && !alone.contains("crossref"), "{alone}");
    let both = of(&["paper2017", "proc2017"])["bib"].as_str().unwrap().to_string();
    assert!(both.contains("crossref = {proc2017}"), "{both}");
    // Without some fields, whatever the format, and the item keeps them; one it can't be without is refused.
    let without = |to: &str| of(&["note2020", "--to", to, "--without", "Annotation,url", "--without", "note"]);
    assert_eq!(without("bibtex")["bib"], "@article{note2020,\n  author = {Note, Nat},\n  title = {Note},\n  year = {2020},\n}\n");
    let ris = without("ris")["text"].as_str().unwrap().to_string();
    assert!(ris.contains("TI  - Note") && !ris.contains("mine") && !ris.contains("private"), "{ris}");
    assert!(of(&["note2020"])["bib"].as_str().is_some_and(|b| b.contains("annote = {private}")));
    assert_eq!(err_in(&p, &root, &["bib", "--without", "title"]).1, 2);
    // Asked for by name, one that doesn't read is left out and named, as in the whole project's.
    assert_eq!(of(&["bad2020", "note2020"])["skipped"], serde_json::json!(["bad2020"]));
    assert_eq!(err_in(&p, &root, &["bib", "nobody2020"]), ("no_such_item".into(), 2));
    assert_eq!(err_in(&p, &root, &["bib", "--collection", "nowhere"]), ("no_such_collection".into(), 2));

    // Another format, by the file's name; what it can't hold is said, and --strict writes nothing.
    let ris = p.join("some.ris");
    let ris = ris.to_str().unwrap();
    let j = of(&["paper2017", "-o", ris]);
    assert_eq!((j["format"].as_str(), j["written"].as_bool()), (Some("ris"), Some(true)));
    let text = std::fs::read_to_string(ris).unwrap();
    assert!(text.contains("ID  - paper2017") && text.contains("Proceedings"), "{text}");
    let before = std::fs::read(ris).unwrap();
    put(&p, "refs/odd2020", &[("ref.bib", "@misc{odd2020,\n  title = {Odd},\n}\n")]);
    assert_eq!(of(&["odd2020", "--to", "ris"])["lost"][0]["key"], "odd2020");
    let strict = lib_in(&p, &root, &["bib", "odd2020", "--strict", "-o", ris, "--json"]);
    let doc: serde_json::Value = serde_json::from_slice(&strict.stdout).unwrap();
    assert_eq!((strict.status.code(), doc["written"].as_bool()), (Some(1), Some(false)));
    assert_eq!(std::fs::read(ris).unwrap(), before);
}

/// An item with every kind of file, its key in each place a rename changes.
fn full_item(p: &Path) -> PathBuf {
    put(p, "refs/coll/vaswani2017attention", &[
        ("ref.bib", "% kept as it is\n@article{vaswani2017attention,\n  title = {Attention},     year = 2017,\n}\n"),
        ("metadata.toml", "# about it\ntags = [\"nlp\"]\ntrack = [\"notes.md\"]\nadded = 2026-12-20T10:00:00Z\nunknown = 1\n"),
        ("lock.toml", &format!("# machine-written\n[[file]]\nname = \"vaswani2017attention.pdf\"\nhash = \"{HELLO_HASH}\"\nurl = \"https://arxiv.org/pdf/1706.03762\"\nmirror = \"kept\"\n\n[[file]]\nname = \"assets/notes.md\"\nhash = \"{HELLO_HASH}\"\n")),
        ("annotation.jsonc", "{\n  \"version\": 1,\n  \"annotations\": [\n    // the claim\n    {\"id\": \"k3f9\", \"file\": \"vaswani2017attention.pdf\", \"page\": 3, \"kind\": \"highlight\", \"quads\": [[72.0, 540.2, 310.5, 540.2, 72.0, 552.0, 310.5, 552.0]], \"quote\": \"attention\", \"comment\": \"核心主张\", \"x-tool\": {\"v\": 2}},\n    {\"id\": \"z\", \"file\": \"other.pdf\", \"page\": 4}\n  ]\n}\n"),
        ("vaswani2017attention.pdf", "hello"),
        ("vaswani2017attention.pdf.ocr.json", "{}"),
        ("other.pdf", "o"),
        ("assets/notes.md", "hello"),
    ])
}

#[test]
fn rename_changes_everything_together() {
    let (p, root) = project("rename");
    let d = full_item(&p);
    put(&p, "refs/taken2020", &[("ref.bib", &bib("taken2020", ""))]);
    let original = snapshot(&d);
    let whole = snapshot(&p);

    // Refused, and nothing changes: the key is taken (any case), invalid, or the item unknown.
    assert_eq!(err_in(&p, &root, &["rename", "vaswani2017attention", "taken2020"]), ("key_exists".into(), 2));
    assert_eq!(err_in(&p, &root, &["rename", "vaswani2017attention", "TAKEN2020"]), ("key_exists".into(), 2));
    assert_eq!(err_in(&p, &root, &["rename", "vaswani2017attention", "has space"]), ("invalid_key".into(), 2));
    assert_eq!(err_in(&p, &root, &["rename", "nobody", "x2020"]), ("no_such_item".into(), 2));
    let dry = json_in(&p, &root, &["rename", "vaswani2017attention", "vaswani2017", "--dry-run"]);
    assert_eq!(dry["writes"], serde_json::json!(["ref.bib", "lock.toml", "annotation.jsonc"]));
    assert_eq!(snapshot(&p), whole);

    let r = json_in(&p, &root, &["rename", "vaswani2017attention", "vaswani2017"]);
    assert_eq!(r["schema"], "lanti.lib-rename/1");
    assert_eq!((&r["from"], &r["to"]), (&"refs/coll/vaswani2017attention".into(), &"refs/coll/vaswani2017".into()));
    let n = p.join("refs/coll/vaswani2017");
    assert!(!d.exists() && n.is_dir());
    let now = snapshot(&n);
    let names: Vec<&str> = now.keys().map(String::as_str).collect();
    assert_eq!(names, ["annotation.jsonc", "assets/notes.md", "lock.toml", "metadata.toml", "other.pdf", "ref.bib", "vaswani2017.pdf", "vaswani2017.pdf.ocr.json"]);
    let text = |f: &str| String::from_utf8(now[f].clone()).unwrap();
    assert_eq!(text("ref.bib"), "% kept as it is\n@article{vaswani2017,\n  title = {Attention},     year = 2017,\n}\n");
    assert_eq!(text("lock.toml"), String::from_utf8(original["lock.toml"].clone()).unwrap().replace("vaswani2017attention.pdf", "vaswani2017.pdf"));
    assert!(text("annotation.jsonc").contains("\"file\": \"vaswani2017.pdf\"") && text("annotation.jsonc").contains("\"file\": \"other.pdf\""));
    assert_eq!(now["metadata.toml"], original["metadata.toml"]);
    let c = json_in(&p, &root, &["check"]);
    assert_eq!(c["errors"], 0, "{c}");

    // And back: every byte as it was.
    ok_in(&p, &root, &["rename", "vaswani2017", "vaswani2017attention"]);
    assert_eq!(snapshot(&d), original);

    // A key that is also the stem of the item's own files (a PDF called metadata.pdf gives it)
    // renames the attachment only.
    put(&p, "refs/metadata", &[("ref.bib", &bib("metadata", "")), ("metadata.toml", "tags = []\n"), ("metadata.pdf", "m")]);
    ok_in(&p, &root, &["rename", "metadata", "renamed2020"]);
    let names: Vec<String> = snapshot(&p.join("refs/renamed2020")).into_keys().collect();
    assert_eq!(names, ["metadata.toml", "ref.bib", "renamed2020.pdf"]);
}

/// A bug found: the other arXiv version kept beside the PDF (`<key>-v2.pdf`, spec 7.2) kept the
/// old key when the item was renamed. It follows now, in `lock.toml` and the annotations too;
/// another file that only starts with the key stays.
/// The details pane shows a field's text and takes text (spec 8): the file gets BibTeX, and what the
/// person left keeps the way it was written.
#[test]
fn text_typed_in_the_app_is_written_as_bibtex() {
    let (p, _) = project("typed");
    let dir = put(&p, "refs/afs2022", &[(
        "ref.bib",
        "@inproceedings{afs2022,\n  author = {{ACM Group} and van der Berg, Jan},\n  title = {{AFS}: Fast \\& $O(n)$ Decoding},\n  booktitle = {{HPCA} 2022},\n  year = {2022},\n  month = apr,\n  doi = {10.1/a},\n}\n",
    )]);
    let bib = || std::fs::read_to_string(dir.join("ref.bib")).unwrap();
    let set = |field: &str, text: &str| lanti_library::edit::set_field(&dir, field, text);
    let was = bib();
    for (field, same) in [("author", "ACM Group; Jan van der Berg"), ("title", "AFS: Fast & O(n) Decoding"), ("month", "April")] {
        set(field, same).unwrap();
        assert_eq!(bib(), was, "{field} was left as it is");
    }
    assert!(set("doi", "10.1/{a").is_err(), "an identifier is kept as typed, and this one would end early");
    assert_eq!(bib(), was);
    for (field, text) in [("author", "ACM Group; 张三; Jan van der Berg; et al."), ("title", "AFS: Fast & O(n) Decoding of 5% NISQ_1"), ("booktitle", ""), ("month", "6月"), ("pages", "1–12")] {
        set(field, text).unwrap();
    }
    assert_eq!(bib(), "@inproceedings{afs2022,\n  author = {{ACM Group} and 张三 and van der Berg, Jan and others},\n  title = {{AFS}: Fast \\& $O(n)$ Decoding of 5\\% {NISQ}\\_1},\n  pages = {1--12},\n  year = {2022},\n  month = jun,\n  doi = {10.1/a},\n}\n");
}

#[test]
fn rename_to_another_case_never_replaces_a_file() {
    let (p, root) = project("rename-case");
    put(&p, "refs/Smith", &[("ref.bib", &bib("Smith", "")), ("Smith.pdf", "MAIN"), ("notes.txt", "n")]);
    let supplement = p.join("refs/Smith/smith.pdf");
    // Where the file system tells the two apart, there are two files, and both stay.
    if !supplement.exists() {
        std::fs::write(&supplement, "SUPPLEMENT").unwrap();
        let before = snapshot(&p);
        assert_eq!(err_in(&p, &root, &["rename", "Smith", "smith"]).0, "key_exists");
        assert_eq!(snapshot(&p), before);
        std::fs::remove_file(&supplement).unwrap();
        // Nor a loose folder of the new name.
        put(&p, "refs/smith", &[]);
        assert_eq!(err_in(&p, &root, &["rename", "Smith", "smith"]).0, "key_exists");
        std::fs::remove_dir(p.join("refs/smith")).unwrap();
    }
    json_in(&p, &root, &["rename", "Smith", "smith"]);
    assert_eq!(std::fs::read_to_string(p.join("refs/smith/smith.pdf")).unwrap(), "MAIN");
    let names: Vec<String> = std::fs::read_dir(p.join("refs")).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    assert_eq!(names, ["smith"]);
}

#[test]
fn rename_takes_another_version_along() {
    let (p, root) = project("rename-version");
    put(&p, "refs/smith2020deep", &[
        ("ref.bib", &bib("smith2020deep", "  eprint = {2001.00001},\n")),
        ("lock.toml", &format!("[[file]]\nname = \"smith2020deep-notes.pdf\"\nhash = \"{HELLO_HASH}\"\n\n[[file]]\nname = \"smith2020deep-v2.pdf\"\nhash = \"{HELLO_HASH}\"\n\n[[file]]\nname = \"smith2020deep.pdf\"\nhash = \"{HELLO_HASH}\"\n")),
        ("annotation.jsonc", "{\"version\": 1, \"annotations\": [{\"id\": \"a\", \"file\": \"smith2020deep-v2.pdf\", \"page\": 1}, {\"id\": \"b\", \"file\": \"smith2020deep-notes.pdf\", \"page\": 1}]}\n"),
        ("smith2020deep.pdf", "hello"),
        ("smith2020deep-v2.pdf", "hello"),
        ("smith2020deep-notes.pdf", "hello"),
    ]);
    ok_in(&p, &root, &["rename", "smith2020deep", "smith2020"]);
    let now = snapshot(&p.join("refs/smith2020"));
    let names: Vec<&str> = now.keys().map(String::as_str).collect();
    assert_eq!(names, ["annotation.jsonc", "lock.toml", "ref.bib", "smith2020-v2.pdf", "smith2020.pdf", "smith2020deep-notes.pdf"]);
    let text = |f: &str| String::from_utf8(now[f].clone()).unwrap();
    assert!(text("lock.toml").contains("\"smith2020-v2.pdf\"") && text("lock.toml").contains("\"smith2020deep-notes.pdf\""));
    assert!(text("annotation.jsonc").contains("\"file\": \"smith2020-v2.pdf\"") && text("annotation.jsonc").contains("\"file\": \"smith2020deep-notes.pdf\""));
    assert_eq!(json_in(&p, &root, &["check"])["errors"], 0);
}

/// A bug found: `show`, `fetch`, `rename` and `@KEY` wanted the key's exact case while `complete`
/// and `add --to` didn't. Every lookup ignores case now (no two keys differ only in case, spec
/// 4.1), and what is written keeps the item's own spelling.
#[test]
fn a_key_is_found_in_any_case() {
    let (p, root) = project("key-case");
    put(&p, "refs/smith2020deep", &[("ref.bib", &bib("smith2020deep", "")), ("smith2020deep.pdf", "hello")]);
    assert_eq!(json_in(&p, &root, &["show", "Smith2020Deep"])["key"], "smith2020deep");
    ok_in(&p, &root, &["fetch", "SMITH2020DEEP"]);
    ok_in(&p, &root, &["rename", "Smith2020Deep", "smith2020"]);
    let names: Vec<String> = snapshot(&p.join("refs/smith2020")).into_keys().collect();
    assert_eq!(names, ["ref.bib", "smith2020.pdf"]);
    assert_eq!(json_in(&p, &root, &["check"])["errors"], 0);
}

#[test]
fn files_round_trip_byte_for_byte() {
    let (p, root) = project("roundtrip");
    let d = full_item(&p);
    std::fs::write(d.join("ref.bib"), "@article{vaswani2017attention,\n  author = {Vaswani, Ashish},\n  title = {Attention Is All You Need},\n  year = {2017},\n  x-unknown = {kept},\n}\n").unwrap();
    let before = snapshot(&d);
    let rt = json_in(&p, &root, &["diag", "roundtrip", d.to_str().unwrap(), "--write"]);
    for f in ["ref.bib", "metadata.toml", "lock.toml", "annotation.jsonc"] {
        assert_eq!(rt["files"][f]["identical"], true, "{f}: {rt}");
    }
    assert_eq!(snapshot(&d), before);

    // A hand-written annotation file comes out in the one canonical form, then stays.
    std::fs::write(d.join("annotation.jsonc"), "// header\n{\"version\":1, \"x\": [1,2], \"annotations\":[\n {\"page\": 5, \"id\": \"b\", \"file\": \"o.pdf\", \"rect\": [1,2,3,4]}, // inline\n // above a\n {\"file\": \"o.pdf\", \"id\": \"a\", \"page\": 2, \"quads\": [[1, 700, 5, 700, 1, 710, 5, 710]], \"s\": \"\\u00e9\\n\"},\n {\"file\": \"o.pdf\", \"id\": \"c\", \"page\": 2, \"quads\": [[1, 800, 5, 800, 1, 810, 5, 810]]},\n]}\n").unwrap();
    ok_in(&p, &root, &["diag", "roundtrip", d.to_str().unwrap(), "--write"]);
    assert_eq!(
        std::fs::read_to_string(d.join("annotation.jsonc")).unwrap(),
        "{\n  // header\n  \"version\": 1,\n  \"x\": [1, 2],\n  \"annotations\": [\n    {\"id\": \"c\", \"file\": \"o.pdf\", \"page\": 2, \"quads\": [[1, 800, 5, 800, 1, 810, 5, 810]]},\n    // above a\n    {\"id\": \"a\", \"file\": \"o.pdf\", \"page\": 2, \"quads\": [[1, 700, 5, 700, 1, 710, 5, 710]], \"s\": \"é\\n\"},\n    // inline\n    {\"id\": \"b\", \"file\": \"o.pdf\", \"page\": 5, \"rect\": [1, 2, 3, 4]}\n  ]\n}\n"
    );
    let again = json_in(&p, &root, &["diag", "roundtrip", d.to_str().unwrap()]);
    assert_eq!(again["files"]["annotation.jsonc"]["identical"], true);

    // An entry is tidied; the comments around it stay (a bug found: any edit dropped them).
    std::fs::write(d.join("ref.bib"), "% from Li\n@Article{vaswani2017attention, title=\"Attention\"}\n\nread twice\n").unwrap();
    ok_in(&p, &root, &["diag", "roundtrip", d.to_str().unwrap(), "--write"]);
    assert_eq!(std::fs::read_to_string(d.join("ref.bib")).unwrap(), "% from Li\n@article{vaswani2017attention,\n  title = {Attention},\n}\n\nread twice\n");
}

#[test]
fn citation_keys() {
    let (p, root) = project("keys");
    let key = |entry: &str, extra: &[&str]| -> String {
        let f = p.join("entry.bib");
        std::fs::write(&f, entry).unwrap();
        json_in(&p, &root, &[&["diag", "key", f.to_str().unwrap()], extra].concat())["key"].as_str().unwrap().to_string()
    };
    assert_eq!(key("@article{x, author = {Vaswani, Ashish and Shazeer, Noam}, title = {Attention Is All You Need}, year = 2017}", &[]), "vaswani2017attention");
    assert_eq!(key("@article{x, author = {Ashish Vaswani}, title = {The Attention of a Transformer}, year = {2017}}", &[]), "vaswani2017attention");
    assert_eq!(key("@article{x, author = {张三}, title = {深度学习综述}, year = {2020}}", &[]), "zhang2020shendu");
    // Surnames by their surname reading.
    assert_eq!(key("@article{x, author = {曾小明 and 李四}, title = {单细胞测序}, year = {2021}}", &[]), "zeng2021danxi");
    assert_eq!(key("@article{x, author = {单雄}, title = {解析}, year = {2021}}", &[]), "shan2021jiexi");
    assert_eq!(key("@article{x, author = {M{\\\"u}ller, J{\\\"o}rg}, title = {{\\\"U}ber Grenzen}, year = {2019}}", &[]), "muller2019uber");
    assert_eq!(key("@article{x, author = {Ødegård, Åse}, title = {Straße}, year = {2019}}", &[]), "odegard2019strasse");
    // No year: left out. No author: the title's first two content words.
    assert_eq!(key("@article{x, author = {Knuth, Donald}, title = {The Art of Computer Programming}}", &[]), "knuthart");
    assert_eq!(key("@article{x, title = {The Art of Computer Programming}, year = {1968}}", &[]), "artcomputer1968");
    // Nothing usable: the file name.
    assert_eq!(key("@article{x, year = {1968}}", &["--file-name", "Some Paper (v2).pdf"]), "somepaperv2");
    // Taken in the project (any reference directory, any case): a, then b.
    put(&p, "refs/vaswani2017attention", &[("ref.bib", &bib("vaswani2017attention", ""))]);
    let v = "@article{x, author = {Vaswani, Ashish}, title = {Attention}, year = 2017}";
    assert_eq!(key(v, &[]), "vaswani2017attentiona");
    put(&p, "refs/c/Vaswani2017attentionA", &[("ref.bib", &bib("Vaswani2017attentionA", ""))]);
    assert_eq!(key(v, &[]), "vaswani2017attentionb");
}

/// `batch --project DIR`: every job's `lib` command and `@KEY` is in that project, not the one
/// the current folder is in (none here).
#[test]
fn batch_jobs_work_in_the_batchs_project() {
    use std::io::Write;
    let (p, root) = project("batch-project");
    put(&p, "refs/k", &[("ref.bib", &bib("k", "  title = {In The Project},\n"))]);
    let outside = p.parent().unwrap();
    let mut c = Command::new(bin())
        .args(["batch", "--project", p.to_str().unwrap()])
        .current_dir(outside)
        .env("RUNE_DIRS_ROOT", &root)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    c.stdin.take().unwrap().write_all(b"[\"lib\", \"show\", \"k\"]\n").unwrap();
    let o = c.wait_with_output().unwrap();
    let r: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!((r["exit"].as_u64(), r["records"][0]["title"].as_str()), (Some(0), Some("In The Project")), "{r}");
}

/// Two folders holding one key (here in two collections, differing in case): `lib show`, `@KEY`
/// and `lib relocate` refuse to pick one, naming both.
#[test]
fn a_key_two_folders_hold_is_refused_not_picked() {
    let (p, root) = project("dup-key");
    put(&p, "refs/a/k", &[("ref.bib", &bib("k", "  title = {One},\n")), ("k.pdf", "%PDF-1.4\n")]);
    put(&p, "refs/b/K", &[("ref.bib", &bib("K", "  title = {Two},\n"))]);
    assert_eq!(err_in(&p, &root, &["show", "k"]), ("duplicate_key".to_string(), 4));
    assert_eq!(err_in(&p, &root, &["relocate", "k"]), ("duplicate_key".to_string(), 4));
    let o = Command::new(bin()).args(["info", "@k", "--json"]).current_dir(&p).env("RUNE_DIRS_ROOT", &root).output().unwrap();
    let e: serde_json::Value = serde_json::from_slice(&o.stderr).unwrap();
    assert_eq!((e["error"]["code"].as_str(), o.status.code()), (Some("duplicate_key"), Some(4)), "{e}");
    assert!(e["error"]["message"].as_str().unwrap().contains("refs/a/k") && e["error"]["message"].as_str().unwrap().contains("refs/b/K"), "{e}");
}

/// `lib list`'s reading status is the app's (spec 8): absent without the state store, and
/// `--unread` then refused; with it, a stored row decides, else unread only for an item added
/// after the store first saw the project.
#[test]
fn list_reports_the_reading_status_and_filters_unread() {
    let (p, root) = dirs("status");
    std::fs::create_dir_all(&p).unwrap();
    ok_in(&p, &root, &["init"]);
    let hash = |n: char| format!("{}{n}", &HELLO_HASH[..HELLO_HASH.len() - 1]);
    for (key, added, h) in [("old", "2000-01-01T00:00:00Z", '1'), ("new", "2999-01-01T00:00:00Z", '2'), ("opened", "2000-01-01T00:00:00Z", '3')] {
        let d = p.join("refs").join(key);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("ref.bib"), format!("@misc{{{key},\n  title = {{T}},\n}}\n")).unwrap();
        std::fs::write(d.join("metadata.toml"), format!("added = {added}\n")).unwrap();
        std::fs::write(d.join("lock.toml"), format!("[[file]]\nname = \"{key}.pdf\"\nhash = \"{}\"\n", hash(h))).unwrap();
        std::fs::write(d.join(format!("{key}.pdf")), "hello").unwrap();
    }
    let status = |v: &serde_json::Value| -> Vec<(String, Option<String>)> { v["items"].as_array().unwrap().iter().map(|i| (i["key"].as_str().unwrap().to_string(), i["status"].as_str().map(str::to_string))).collect() };
    // No store yet: listed without a status; --unread says why it can't.
    assert!(status(&json_in(&p, &root, &["list"])).iter().all(|(_, s)| s.is_none()));
    assert_eq!(err_in(&p, &root, &["list", "--unread"]), ("io".to_string(), 3));
    // The store sees the project now (as the app's first look does); one attachment was opened.
    ok_in(&p, &root, &["state", "seen"]);
    ok_in(&p, &root, &["state", "status", &hash('3'), "reading"]);
    let s = |k: &str, v: &str| (k.to_string(), Some(v.to_string()));
    assert_eq!(status(&json_in(&p, &root, &["list"])), vec![s("new", "unread"), s("old", "read"), s("opened", "reading")]);
    assert_eq!(status(&json_in(&p, &root, &["list", "--unread"])), vec![s("new", "unread")]);
    assert_eq!(status(&json_in(&p, &root, &["list", "--unread", "--status", "reading", "--pdf", "yes"])), vec![s("new", "unread"), s("opened", "reading")]);
    // The app's reading shelf goes by the same: what's being read, then what waits.
    let shelf = json_in(&p, &root, &["shelf"]);
    let on = |part: &str| shelf["projects"][0][part].as_array().unwrap().iter().map(|i| i["key"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    assert_eq!((shelf["schema"].as_str(), on("reading"), on("next")), (Some("lanti.lib-shelf/1"), vec!["opened".to_string()], vec!["new".to_string()]), "{shelf}");
    // Every project's, the one read in last first; one with nothing to read has no row.
    let q = tmp("lib-shelf-2").join("proj");
    std::fs::create_dir_all(&q).unwrap();
    ok_in(&q, &root, &["init"]);
    assert_eq!(json_in(&q, &root, &["shelf", "--all-projects"])["projects"], shelf["projects"]);
}

/// An author that is only a tie (`~`): the name has no word in it, and `lib list` panicked
/// taking its last one. It is no author, as an empty name is.
#[test]
fn an_author_without_a_word_is_no_author() {
    let (p, root) = project("empty-author");
    put(&p, "refs/a", &[("ref.bib", &bib("a", "  author = {~},\n  title = {One},\n"))]);
    put(&p, "refs/b", &[("ref.bib", &bib("b", "  author = {Smith, John and ~~ and Doe, Jane},\n  title = {Two},\n"))]);
    let v = json_in(&p, &root, &["list"]);
    assert_eq!(keys(&v), ["a", "b"], "{v}");
    let families = |i: usize| -> Vec<&str> { v["items"][i]["authors"].as_array().unwrap().iter().map(|a| a["family"].as_str().unwrap()).collect() };
    assert_eq!((families(0), families(1)), (vec![], vec!["Smith", "Doe"]), "{v}");
}

/// An address as LaTeX writes it: its commands are read, and nothing else in it is LaTeX. `~` was a
/// space and `--` a dash, and then every command's name stayed in and every `$` and `{` went.
#[test]
fn an_address_in_latex_is_that_address() {
    let (p, root) = project("latex-address");
    let cases = [
        (r"http://e.org/\~{}me/a--b\_c\%20d", "http://e.org/~me/a--b_c%20d"),
        (r"http://e.org/$\sim$me/{\$}FILE", "http://e.org/~me/$FILE"),
        (r"\url{http://e.org/$FILE/{id}}", "http://e.org/$FILE/{id}"),
        (r"\href{http://e.org/a\_b}{the page}", "http://e.org/a_b"),
        (r"http://e.org/caf\'{e}/a{\textbar}b", "http://e.org/café/a|b"),
    ];
    for (i, (written, _)) in cases.iter().enumerate() {
        put(&p, &format!("refs/k{i}"), &[("ref.bib", &bib(&format!("k{i}"), &format!("  title = {{T}},\n  url = {{{written}}},\n")))]);
    }
    for (i, (written, plain)) in cases.iter().enumerate() {
        let v = json_in(&p, &root, &["show", &format!("k{i}")]);
        assert_eq!((v["fields"]["url"].as_str(), v["web_page"].as_str()), (Some(*plain), Some(*plain)), "{written}");
        // The citation styles read an entry another way, and have the same address.
        let cited = json_in(&p, &root, &["cite", &format!("k{i}"), "--bibliography", "--style", "apa"]).to_string();
        assert!(cited.contains(plain), "{written}: {cited}");
    }
}

/// `\u` escapes in the annotation file. Four hex digits and nothing else: a sign was taken, so
/// `"\u+041"` read as `A`. And a high surrogate pairs only with a low one: before another
/// escape the two were merged into one wrong character, and the second was lost on rewriting.
#[test]
fn annotation_escapes_take_hex_digits_and_real_pairs_only() {
    let (p, root) = project("escapes");
    let file = |s: &str| format!("{{\n  \"version\": 1,\n  \"annotations\": [\n    {{\"id\": \"a\", \"file\": \"o.pdf\", \"page\": 1, \"comment\": \"{s}\"}}\n  ]\n}}\n");
    let d = put(&p, "refs/pair", &[("ref.bib", &bib("pair", "")), ("annotation.jsonc", &file("\\ud83d\\u0041 \\ud83d\\ude00"))]);
    ok_in(&p, &root, &["diag", "roundtrip", d.to_str().unwrap(), "--write"]);
    let text = std::fs::read_to_string(d.join("annotation.jsonc")).unwrap();
    assert!(text.contains("\"comment\": \"\u{fffd}A \u{1f600}\""), "{text}");

    put(&p, "refs/sign", &[("ref.bib", &bib("sign", "")), ("annotation.jsonc", &file("\\u+041"))]);
    let doc: serde_json::Value = serde_json::from_slice(&lib_in(&p, &root, &["check", "--json"]).stdout).unwrap();
    let got: Vec<(&str, &str)> = doc["problems"].as_array().unwrap().iter().map(|p| (p["code"].as_str().unwrap(), p["path"].as_str().unwrap())).collect();
    assert!(got.contains(&("unparseable", "refs/sign/annotation.jsonc")), "{doc}");
}

/// A project can be someone else's, links and all: one to a device is an error of that file, not
/// read until the memory is gone, and one to a file of another name isn't written through.
#[cfg(unix)]
#[test]
fn links_out_of_an_item_do_no_harm() {
    let (p, root) = project("links-out");
    let d = put(&p, "refs/smith2020deep", &[("ref.bib", &bib("smith2020deep", ""))]);
    std::os::unix::fs::symlink("/dev/zero", d.join("metadata.toml")).unwrap();
    let doc: serde_json::Value = serde_json::from_slice(&lib_in(&p, &root, &["check", "--json"]).stdout).unwrap();
    assert!(doc["problems"].as_array().unwrap().iter().any(|x| x["code"] == "unparseable" && x["path"] == "refs/smith2020deep/metadata.toml"), "{doc}");

    let config = p.join("config.toml");
    std::fs::write(&config, "[tool]\nx = 1\n").unwrap();
    std::fs::remove_file(d.join("metadata.toml")).unwrap();
    std::os::unix::fs::symlink(&config, d.join("lock.toml")).unwrap();
    assert!(!lib_in(&p, &root, &["diag", "roundtrip", d.to_str().unwrap(), "--write"]).status.success());
    assert_eq!(std::fs::read_to_string(&config).unwrap(), "[tool]\nx = 1\n");
    assert!(d.join("lock.toml").is_symlink());
}

/// Linux has two types for `.bib`, each with an app of its own. When the second can't be given back,
/// asking again goes on with it.
#[cfg(target_os = "linux")]
#[test]
fn default_app_gives_back_every_type_of_a_kind() {
    let d = tmp("default-app");
    // An `xdg-mime` that keeps each type's app in a file. Written by a shell: a program this process
    // had open for writing could still be busy when it is run.
    let made = r#"mkdir -p bin text application data/applications
cat > bin/xdg-mime <<'END'
#!/bin/sh
if [ "$1" = query ]; then cat "$3"; else [ "$3" != "$BROKEN" ] && echo "$2" > "$3"; fi
END
chmod +x bin/xdg-mime
touch "data/applications/$ID.desktop" data/applications/one.desktop data/applications/two.desktop
echo one.desktop > text/x-bibtex; echo two.desktop > application/x-bibtex"#;
    assert!(Command::new("sh").args(["-c", made]).current_dir(&d).env("ID", brand("BUNDLE_ID")).status().unwrap().success());
    let run = |how: &str, broken: &str| {
        let path = format!("{}:/usr/bin:/bin", d.join("bin").display());
        let o = Command::new(bin()).args(["default-app", how, "bib"]).current_dir(&d).env("PATH", path).env("XDG_DATA_HOME", d.join("data")).env("RUNE_DIRS_ROOT", d.join("root")).env("BROKEN", broken).output().unwrap();
        o.status.success()
    };
    let has = || ["text", "application"].map(|t| std::fs::read_to_string(d.join(t).join("x-bibtex")).unwrap().trim().to_string());
    assert!(run("--set", ""));
    let ours = format!("{}.desktop", brand("BUNDLE_ID"));
    assert_eq!(has(), [ours.clone(), ours.clone()]);
    assert!(!run("--unset", "application/x-bibtex"));
    assert_eq!(has(), ["one.desktop", &ours]);
    assert!(run("--unset", ""));
    assert_eq!(has(), ["one.desktop", "two.desktop"]);
}
