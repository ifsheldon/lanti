//! The PDF commands on library items end to end (spec 11.1, 11.2, 4.6, 5, 16): `@KEY` arguments,
//! the refusal to write a library attachment, `annotate @KEY --quote` into annotation.jsonc,
//! `annotations @KEY`, and `lib relocate`. A temporary project per test, small PDFs with known
//! text made here, the real binary.

use super::library::{project, put, snapshot};
use lopdf::{Document, Object, Stream, dictionary};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// A PDF of letter-size pages, each with these lines of 12 pt Helvetica from (72, 700) down by 20.
/// `highlight`: a highlight annotation of the PDF's own on the first page.
fn pdf(path: &Path, pages: &[&[&str]], highlight: bool) {
    let mut doc = Document::with_version("1.7");
    let pages_id = doc.new_object_id();
    let font = doc.add_object(dictionary! { "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica", "Encoding" => "WinAnsiEncoding" });
    let mut kids = Vec::new();
    for (n, lines) in pages.iter().enumerate() {
        let s: String = lines.iter().enumerate().map(|(i, l)| format!("BT /F1 12 Tf 72 {} Td ({l}) Tj ET\n", 700 - 20 * i)).collect();
        let content = doc.add_object(Stream::new(dictionary! {}, s.into_bytes()));
        let mut page = dictionary! { "Type" => "Page", "Parent" => pages_id, "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()], "Contents" => content, "Resources" => dictionary! { "Font" => dictionary! { "F1" => font } } };
        if highlight && n == 0 {
            let hl = doc.add_object(dictionary! {
                "Type" => "Annot", "Subtype" => "Highlight", "Rect" => vec![70.into(), 696.into(), 200.into(), 714.into()],
                "QuadPoints" => vec![72.into(), 712.into(), 200.into(), 712.into(), 72.into(), 698.into(), 200.into(), 698.into()],
                "Contents" => Object::string_literal("the PDF's own"), "T" => Object::string_literal("Reviewer"),
            });
            page.set("Annots", vec![Object::Reference(hl)]);
        }
        kids.push(Object::Reference(doc.add_object(page)));
    }
    doc.objects.insert(pages_id, Object::Dictionary(dictionary! { "Type" => "Pages", "Count" => kids.len() as i64, "Kids" => kids }));
    let catalog = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id });
    doc.trailer.set("Root", catalog);
    doc.save(path).unwrap();
}

const PAGE1: &[&str] = &["Intro line here", "the quick brown fox jumps", "over the lazy dog today"];
const PAGE2: &[&str] = &["A second page", "and another lazy dog sleeps"];

/// A project with one item `k` (its PDF `PAGE1`, `PAGE2`), the project folder and the registry root.
fn item(name: &str) -> (PathBuf, PathBuf, PathBuf) {
    let (p, root) = project(&format!("annot-{name}"));
    let dir = put(&p, "refs/k", &[("ref.bib", "@misc{k,\n  title = {K},\n}\n")]);
    pdf(&dir.join("k.pdf"), &[PAGE1, PAGE2], true);
    (p, root, dir)
}

fn run_in(cwd: &Path, root: &Path, args: &[&str]) -> Output {
    Command::new(crate::common::bin()).args(args).current_dir(cwd).env("RUNE_DIRS_ROOT", root).output().unwrap()
}

/// `ARGS --json`, which must succeed.
fn json_in(cwd: &Path, root: &Path, args: &[&str]) -> Value {
    let o = run_in(cwd, root, &[args, &["--json"]].concat());
    assert!(o.status.success(), "{args:?} failed: {}", String::from_utf8_lossy(&o.stderr));
    serde_json::from_slice(&o.stdout).unwrap()
}

/// `ARGS --json`, which must fail: the error and the exit status.
fn err_in(cwd: &Path, root: &Path, args: &[&str]) -> (Value, i32) {
    let o = run_in(cwd, root, &[args, &["--json"]].concat());
    assert!(!o.status.success(), "{args:?} should fail");
    let last = String::from_utf8_lossy(&o.stderr).lines().last().unwrap_or_default().to_string();
    (serde_json::from_str::<Value>(&last).unwrap()["error"].clone(), o.status.code().unwrap())
}

/// The annotation file with ids and times made fixed.
fn annotations_text(dir: &Path) -> String {
    let s = std::fs::read_to_string(dir.join("annotation.jsonc")).unwrap();
    let re = |s: &str, key: &str, with: &str| {
        let mut out = String::new();
        let mut rest = s;
        let pat = format!("\"{key}\": \"");
        while let Some(i) = rest.find(&pat) {
            out.push_str(&rest[..i + pat.len()]);
            let after = &rest[i + pat.len()..];
            let end = after.find('"').unwrap();
            out.push_str(with);
            rest = &after[end..];
        }
        out.push_str(rest);
        out
    };
    re(&re(&s, "id", "ID"), "created", "T")
}

#[test]
fn at_key_opens_the_items_pdf_and_says_why_when_it_cant() {
    let (p, root, dir) = item("at");
    let v = json_in(&p, &root, &["info", "@k"]);
    assert_eq!(v["page_count"], 2);
    let o = run_in(&p.join("refs"), &root, &["text", "@k", "--pages", "2"]);
    assert!(String::from_utf8_lossy(&o.stdout).contains("another lazy dog"), "{o:?}");
    // From outside the project, --project names it.
    let outside = p.parent().unwrap();
    assert_eq!(json_in(outside, &root, &["search", "@k", "lazy dog", "--project", p.to_str().unwrap()])["hit_count"], 2);
    // The three errors.
    assert_eq!(err_in(outside, &root, &["info", "@k"]).0["code"], "not_a_project");
    assert_eq!(err_in(&p, &root, &["info", "@nope"]).0["code"], "no_such_item");
    std::fs::rename(dir.join("k.pdf"), dir.join("k.moved")).unwrap();
    let (e, code) = err_in(&p, &root, &["info", "@k"]);
    assert_eq!((e["code"].as_str(), code), (Some("attachment_missing"), 2));
    assert!(e["hint"].as_str().unwrap().contains("lib fetch k"), "{e}");
    // Another attachment by name; a file named with @ by its path.
    assert_eq!(json_in(&p, &root, &["info", "@k/k.moved"])["page_count"], 2);
    std::fs::copy(dir.join("k.moved"), p.join("@k.pdf")).unwrap();
    assert_eq!(json_in(&p, &root, &["info", "./@k.pdf"])["page_count"], 2);
}

#[test]
fn a_library_attachment_is_never_written() {
    let (p, root, dir) = item("write");
    let before = std::fs::read(dir.join("k.pdf")).unwrap();
    for target in ["@k", "refs/k/k.pdf"] {
        let (e, code) = err_in(&p, &root, &["metadata", "set", target, "--title", "X", "--in-place"]);
        assert_eq!((e["code"].as_str(), code), (Some("library_attachment"), 2), "{target}");
        assert!(e["hint"].as_str().unwrap().contains("-o"), "{e}");
    }
    // Over it from elsewhere, by its path.
    let other = p.parent().unwrap().join("other.pdf");
    pdf(&other, &[&["Other"]], false);
    assert_eq!(err_in(&p, &root, &["metadata", "set", other.to_str().unwrap(), "--title", "X", "-o", "refs/k/k.pdf"]).0["code"], "library_attachment");
    assert_eq!(std::fs::read(dir.join("k.pdf")).unwrap(), before);
    // To another file it works.
    std::fs::create_dir(dir.join("assets")).unwrap();
    json_in(&p, &root, &["metadata", "set", "@k", "--title", "X", "-o", "refs/k/assets/k-titled.pdf"]);
    assert!(dir.join("assets/k-titled.pdf").is_file());
    assert_eq!(std::fs::read(dir.join("k.pdf")).unwrap(), before);
}

#[test]
fn annotate_a_quote_writes_one_line_to_the_annotation_file() {
    let (p, root, dir) = item("quote");
    let pdf_before = std::fs::read(dir.join("k.pdf")).unwrap();
    // An existing file: a comment, a field and a key this version doesn't know.
    std::fs::write(
        dir.join("annotation.jsonc"),
        "{\n  \"version\": 1,\n  \"x-tool\": \"kept\",\n  \"annotations\": [\n    // mine\n    {\"id\": \"ID\", \"file\": \"k.pdf\", \"page\": 2, \"kind\": \"note\", \"rect\": [72.0, 600.0, 90.0, 618.0], \"comment\": \"hi\", \"zz\": 1}\n  ]\n}\n",
    )
    .unwrap();

    // --dry-run writes nothing.
    let files = snapshot(&p);
    let v = json_in(&p, &root, &["annotate", "@k", "--quote", "quick  brown\nfox", "--by", "agent-7", "--comment", "a fox", "--dry-run"]);
    assert_eq!((v["written"].as_bool(), v["annotation"]["quote"].as_str()), (Some(false), Some("quick brown fox")));
    assert_eq!(snapshot(&p), files);

    let v = json_in(&p, &root, &["annotate", "@k", "--quote", "quick  brown\nfox", "--by", "agent-7", "--comment", "a fox"]);
    assert_eq!(v["written"], true);
    let without_by = json_in(&p, &root, &["annotate", "@k", "--quote", "Intro", "--kind", "underline", "--color", "blue"]);
    assert!(without_by["annotation"].get("by").is_none(), "{without_by}");
    assert_eq!(
        annotations_text(&dir),
        "{\n  \"version\": 1,\n  \"x-tool\": \"kept\",\n  \"annotations\": [\n    \
         {\"id\": \"ID\", \"file\": \"k.pdf\", \"page\": 1, \"kind\": \"underline\", \"color\": \"blue\", \"quads\": [[72.0, 697.36, 96.01, 697.36, 72.0, 710.56, 96.01, 710.56]], \"quote\": \"Intro\", \"before\": \"\", \"after\": \" line here the quick brown fox ju\", \"created\": \"T\"},\n    \
         {\"id\": \"ID\", \"file\": \"k.pdf\", \"page\": 1, \"kind\": \"highlight\", \"color\": \"yellow\", \"quads\": [[92.02, 677.36, 175.38, 677.36, 92.02, 690.56, 175.38, 690.56]], \"quote\": \"quick brown fox\", \"before\": \"Intro line here the \", \"after\": \" jumps over the lazy dog today\", \"comment\": \"a fox\", \"by\": \"agent-7\", \"created\": \"T\"},\n    \
         // mine\n    \
         {\"id\": \"ID\", \"file\": \"k.pdf\", \"page\": 2, \"kind\": \"note\", \"rect\": [72.0, 600.0, 90.0, 618.0], \"comment\": \"hi\", \"zz\": 1}\n  ]\n}\n"
    );
    // Canonical: read and written back, the same bytes.
    let rt = json_in(&p, &root, &["lib", "diag", "roundtrip", dir.to_str().unwrap()]);
    assert_eq!(rt["files"]["annotation.jsonc"]["identical"], true);
    assert_eq!(std::fs::read(dir.join("k.pdf")).unwrap(), pdf_before);

    // In two places: each listed, nothing written; a page picks one.
    let files = snapshot(&p);
    let (e, code) = err_in(&p, &root, &["annotate", "@k", "--quote", "lazy dog"]);
    assert_eq!((e["code"].as_str(), code), (Some("quote_ambiguous"), 2));
    let m = e["message"].as_str().unwrap();
    assert!(m.contains("page 1: …e quick brown fox jumps over the [lazy dog] today…") && m.contains("page 2: …A second page and another [lazy dog] sleeps…"), "{m}");
    assert_eq!(snapshot(&p), files);
    assert_eq!(json_in(&p, &root, &["annotate", "@k", "--quote", "lazy dog", "--page", "2"])["annotation"]["page"], 2);
    // Nowhere.
    assert_eq!(err_in(&p, &root, &["annotate", "@k", "--quote", "Lazy dog"]).0["code"], "quote_not_found");
}

#[test]
fn annotations_lists_the_files_and_the_pdfs_own() {
    let (p, root, _) = item("list");
    json_in(&p, &root, &["annotate", "@k", "--quote", "brown fox", "--by", "me"]);
    let v = json_in(&p, &root, &["annotations", "@k", "--markup-only"]);
    assert_eq!(v["schema"], "reader.lib-annotations/1");
    let a = v["annotations"].as_array().unwrap();
    let pick = |s: &str| a.iter().find(|x| x["source"] == s).unwrap_or_else(|| panic!("no {s} in {v}"));
    let (lib, own) = (pick("library"), pick("pdf"));
    assert_eq!((lib["text"].as_str(), lib["by"].as_str(), lib["read_only"].as_bool()), (Some("brown fox"), Some("me"), Some(false)));
    assert_eq!((own["kind"].as_str(), own["comment"].as_str(), own["read_only"].as_bool()), (Some("Highlight"), Some("the PDF's own"), Some(true)));
}

#[test]
fn relocate_moves_a_unique_quote_and_marks_an_ambiguous_one() {
    let (p, root, dir) = item("relocate");
    pdf(&dir.join("k.pdf"), &[&["Intro line here", "alpha beta gamma", "zeta delta phrase eta"]], false);
    json_in(&p, &root, &["annotate", "@k", "--quote", "alpha beta"]);
    json_in(&p, &root, &["annotate", "@k", "--quote", "delta phrase"]);
    let old_delta = annotations_text(&dir).lines().find(|l| l.contains("\"quote\": \"delta phrase\"")).unwrap().to_string();
    // A new version: the passage on page 2; the other phrase twice, in other words.
    pdf(&dir.join("k.pdf"), &[&["New first page"], &["Intro line here", "alpha beta gamma", "theta delta phrase iota", "kappa delta phrase lambda"]], false);
    let files = snapshot(&p);
    let v = json_in(&p, &root, &["lib", "relocate", "k", "--dry-run"]);
    assert_eq!(snapshot(&p), files);
    let outcomes: Vec<(String, u64)> = v["results"].as_array().unwrap().iter().map(|r| (r["outcome"].as_str().unwrap().to_string(), r["new_page"].as_u64().unwrap())).collect();
    assert_eq!(outcomes, [("moved".to_string(), 2), ("unlocated".to_string(), 1)]);
    let v = json_in(&p, &root, &["lib", "relocate", "k"]);
    assert_eq!(v["written"], true);
    let text = annotations_text(&dir);
    let alpha = text.lines().find(|l| l.contains("\"alpha beta\"")).unwrap();
    assert!(alpha.contains("\"page\": 2") && !alpha.contains("unlocated"), "{alpha}");
    // Unlocated: its place kept, the flag added.
    let delta = text.lines().find(|l| l.contains("\"quote\": \"delta phrase\"")).unwrap();
    assert_eq!(delta.trim_end_matches(',').replace(", \"unlocated\": true", ""), old_delta.trim_end_matches(','));
    assert!(delta.trim_end_matches(',').ends_with("\"unlocated\": true}"), "{delta}");
    let check = run_in(&p, &root, &["lib", "check", "--json"]);
    assert!(String::from_utf8_lossy(&check.stdout).contains("annotation_unlocated"));
}
