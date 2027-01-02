//! The PDF commands on library items end to end (spec 11.1, 11.2, 4.6, 5, 16): `@KEY` arguments,
//! the refusal to write a library attachment, `annotate @KEY --quote` into annotation.jsonc,
//! `annotations @KEY`, and `lib relocate`. A temporary project per test, small PDFs with known
//! text made here, the real binary.

use super::library::{project, put, snapshot};
use crate::common::book;
use lopdf::{Document, Object, Stream, dictionary};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// A PDF of letter-size pages, each with these lines of 12 pt Helvetica from (72, 700) down by 20,
/// in WinAnsi (Latin-1 here: `\u{AD}` is a soft hyphen). `highlight`: a highlight annotation of
/// the PDF's own on the first page.
fn pdf(path: &Path, pages: &[&[&str]], highlight: bool) {
    let mut doc = Document::with_version("1.7");
    let pages_id = doc.new_object_id();
    let font = doc.add_object(dictionary! { "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica", "Encoding" => "WinAnsiEncoding" });
    let mut kids = Vec::new();
    for (n, lines) in pages.iter().enumerate() {
        let s: String = lines.iter().enumerate().map(|(i, l)| format!("BT /F1 12 Tf 72 {} Td ({l}) Tj ET\n", 700 - 20 * i)).collect();
        let content = doc.add_object(Stream::new(dictionary! {}, s.chars().map(|c| u8::try_from(c).unwrap()).collect()));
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

/// The same for text beyond Latin-1: a font that isn't embedded, whose codes are UTF-16.
fn utf16_pdf(path: &Path, pages: &[&[&str]]) {
    let hex = |s: &str| s.encode_utf16().map(|u| format!("{u:04X}")).collect::<String>();
    let all: std::collections::BTreeSet<char> = pages.iter().flat_map(|p| p.iter()).flat_map(|l| l.chars()).collect();
    let map: String = all.iter().map(|c| hex(&c.to_string())).map(|h| format!("<{h}> <{h}>\n")).collect();
    let cmap = format!("/CMapName /U def\n1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n{} beginbfchar\n{map}endbfchar\n", all.len());
    let mut doc = Document::with_version("1.7");
    let pages_id = doc.new_object_id();
    let to_unicode = doc.add_object(Stream::new(dictionary! {}, cmap.into_bytes()));
    let info = dictionary! { "Registry" => Object::string_literal("Adobe"), "Ordering" => Object::string_literal("Identity"), "Supplement" => 0 };
    let cid = doc.add_object(dictionary! { "Type" => "Font", "Subtype" => "CIDFontType2", "BaseFont" => "Song", "CIDSystemInfo" => info, "DW" => 1000 });
    let font = doc.add_object(dictionary! { "Type" => "Font", "Subtype" => "Type0", "BaseFont" => "Song", "Encoding" => "Identity-H", "DescendantFonts" => vec![cid.into()], "ToUnicode" => to_unicode });
    let mut kids = Vec::new();
    for lines in pages {
        let s: String = lines.iter().enumerate().map(|(i, l)| format!("BT /F1 12 Tf 72 {} Td <{}> Tj ET\n", 700 - 20 * i, hex(l))).collect();
        let content = doc.add_object(Stream::new(dictionary! {}, s.into_bytes()));
        kids.push(Object::Reference(doc.add_object(dictionary! { "Type" => "Page", "Parent" => pages_id, "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()], "Contents" => content, "Resources" => dictionary! { "Font" => dictionary! { "F1" => font } } })));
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
    // A library command's output file too.
    let (e, code) = err_in(&p, &root, &["lib", "bib", "-o", "refs/k/k.pdf"]);
    assert_eq!((e["code"].as_str(), code), (Some("library_attachment"), 2));
    assert_eq!(std::fs::read(dir.join("k.pdf")).unwrap(), before);
    // To another file it works.
    std::fs::create_dir(dir.join("assets")).unwrap();
    json_in(&p, &root, &["metadata", "set", "@k", "--title", "X", "-o", "refs/k/assets/k-titled.pdf"]);
    assert!(dir.join("assets/k-titled.pdf").is_file());
    assert_eq!(std::fs::read(dir.join("k.pdf")).unwrap(), before);
}

#[test]
fn an_output_never_replaces_what_the_library_keeps() {
    let (p, root, dir) = item("write-own");
    json_in(&p, &root, &["lib", "link", "k", "--collection", "c"]);
    // The last two would make an item or a link of the collection, and what is in it would be gone.
    let own = ["refs/k/ref.bib", "refs/k/metadata.toml", "refs/k/lock.toml", "refs/k/annotation.jsonc", "refs/c/k/link.toml", "lanti.toml", "refs/c/ref.bib", "refs/c/link.toml"];
    let read = || own.map(|f| std::fs::read(p.join(f)).ok());
    let before = read();
    let pdf = dir.join("k.pdf");
    for f in own {
        for args in [&["lib", "bib", "-o", f][..], &["annotate", "export", "@k", "-o", f], &["metadata", "set", pdf.to_str().unwrap(), "--title", "X", "-o", f]] {
            let (e, code) = err_in(&p, &root, args);
            assert_eq!((e["code"].as_str(), code), (Some("library_file"), 2), "{args:?}");
        }
    }
    assert_eq!(read(), before);
    // A paper's own folder has a `ref.bib` too, and that one is an output like any other.
    std::fs::create_dir(p.join("paper")).unwrap();
    std::fs::write(p.join("paper/ref.bib"), "").unwrap();
    json_in(&p, &root, &["lib", "bib", "-o", "paper/ref.bib"]);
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
         {\"id\": \"ID\", \"file\": \"k.pdf\", \"page\": 1, \"kind\": \"underline\", \"color\": \"#0024b5\", \"quads\": [[72.0, 697.36, 96.01, 697.36, 72.0, 710.56, 96.01, 710.56]], \"quote\": \"Intro\", \"before\": \"\", \"after\": \" line here the quick brown fox ju\", \"created\": \"T\"},\n    \
         {\"id\": \"ID\", \"file\": \"k.pdf\", \"page\": 1, \"kind\": \"highlight\", \"color\": \"#ffb702\", \"quads\": [[92.02, 677.36, 175.38, 677.36, 92.02, 690.56, 175.38, 690.56]], \"quote\": \"quick brown fox\", \"before\": \"Intro line here the \", \"after\": \" jumps over the lazy dog today\", \"comment\": \"a fox\", \"by\": \"agent-7\", \"created\": \"T\"},\n    \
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
    assert_eq!(v["schema"], "lanti.lib-annotations/1");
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

/// A book's pages are as many as its text's size makes, so a mark there is kept by the words it is on:
/// counted in the chapter, and found again when the text before them has changed.
#[test]
fn a_mark_in_a_book_is_kept_by_its_words() {
    let (p, root, dir) = item("book");
    std::fs::remove_file(dir.join("k.pdf")).unwrap();
    let text = |start: &str| format!("<h1>One</h1>{start}<p>alpha beta gamma delta</p><p>alpha beta again</p>");
    book(&dir, "k.epub", "", &text(""));
    let (e, _) = err_in(&p, &root, &["annotate", "@k", "--quote", "alpha beta"]);
    assert_eq!(e["code"], "quote_ambiguous", "{e}");
    json_in(&p, &root, &["annotate", "@k", "--quote", "beta gamma"]);
    let made = annotations_text(&dir);
    assert!(made.contains("{\"id\": \"ID\", \"file\": \"k.epub\", \"chapter\": 1, \"at\": [8, 17], \"kind\": \"highlight\""), "{made}");
    assert_eq!(json_in(&p, &root, &["annotations", "@k"])["annotations"][0]["page"], 1);

    book(&dir, "k.epub", "", &text("<p>A new start.</p>"));
    let v = json_in(&p, &root, &["lib", "relocate", "k"]);
    assert_eq!(v["results"][0]["outcome"], "moved", "{v}");
    let moved = annotations_text(&dir);
    assert!(moved.contains("\"chapter\": 1, \"at\": [18, 27]") && moved.contains("\"quote\": \"beta gamma\""), "{moved}");

    book(&dir, "k.epub", "", "<p>Nothing of it is left.</p>");
    json_in(&p, &root, &["lib", "relocate", "k"]);
    assert!(annotations_text(&dir).contains("\"at\": [18, 27]") && annotations_text(&dir).contains("\"unlocated\": true"));
}

/// Of a book's words that differ only in their capitals the ones asked for are marked. A mark there without
/// its chapter, as on a PDF, is said to be wrong, for nobody sees it. And the book exported as a PDF
/// doesn't become the item's own file.
#[test]
fn a_book_is_not_taken_for_a_pdf() {
    let (p, root, dir) = item("book-odd");
    std::fs::remove_file(dir.join("k.pdf")).unwrap();
    book(&dir, "k.epub", "", "<h1>ALPHA BETA</h1><p>It is alpha beta.</p>");
    json_in(&p, &root, &["annotate", "@k", "--quote", "alpha beta"]);
    let made = annotations_text(&dir);
    assert!(made.contains("\"at\": [13, 22]"), "{made}");

    std::fs::write(dir.join("annotation.jsonc"), made.replace("\"chapter\": 1, \"at\": [13, 22]", "\"page\": 1")).unwrap();
    let check = run_in(&p, &root, &["lib", "check", "--json"]);
    assert!(String::from_utf8_lossy(&check.stdout).contains("annotation_invalid"));

    let (e, _) = err_in(&p, &root, &["lib", "export", "k", "--pdf", "-o", dir.join("k.pdf").to_str().unwrap()]);
    assert_eq!(e["code"], "library_attachment", "{e}");
    assert!(!dir.join("k.pdf").exists());
}

/// A mark still on its words stays, though another program drew it taller than the line, the words
/// are on every page, or it is on two passages apart: it was made unlocated in a PDF that hadn't
/// changed, and so left the page and what is exported.
#[test]
fn relocate_leaves_a_mark_that_is_still_on_its_words() {
    let (p, root, dir) = item("relocate-still");
    pdf(&dir.join("k.pdf"), &[&["Running head", "alpha beta gamma", "delta", "epsilon zeta"], &["Running head"]], false);
    let xfdf = p.join("m.xfdf");
    let mark = |name: &str, page: u32, coords: &str| format!("<highlight page=\"{page}\" rect=\"0,0,1,1\" name=\"{name}\" coords=\"{coords}\"/>");
    let marks = mark("a", 1, "70,716,200,716,70,692,200,692") + &mark("b", 0, "70,692,200,692,70,675,200,675,70,652,200,652,70,635,200,635");
    std::fs::write(&xfdf, format!("<xfdf xmlns=\"http://ns.adobe.com/xfdf/\"><annots>{marks}</annots></xfdf>")).unwrap();
    json_in(&p, &root, &["annotate", "import", "m.xfdf", "--to", "@k"]);
    let made = annotations_text(&dir);
    assert!(made.contains("\"quote\": \"Running head\"") && made.contains("\"quote\": \"alpha beta gamma epsilon zeta\""), "{made}");
    let v = json_in(&p, &root, &["lib", "relocate", "k"]);
    let outcomes: Vec<&str> = v["results"].as_array().unwrap().iter().map(|r| r["outcome"].as_str().unwrap()).collect();
    assert_eq!((outcomes, annotations_text(&dir)), (vec!["kept", "kept"], made), "{v}");
}

/// A quote the search has nothing to look for in (a soft hyphen alone, which a box over a
/// line-end hyphen recorded): `lib relocate` failed for the whole item with "the query is empty".
/// It is passed over like an annotation without a quote, and the others are still checked. Such
/// a quote is no longer written: the mark keeps its place and has no quote. A quote across a
/// line that ends in a soft hyphen was written `inter\u{AD} national`, which the search reads
/// as two words, so relocation never found it: it is written as the search reads the page.
#[test]
fn relocate_passes_over_a_quote_with_nothing_to_search_for() {
    let (p, root, dir) = item("relocate-unsearchable");
    pdf(&dir.join("k.pdf"), &[&["Intro line here", "the quick inter\u{AD}", "national brown fox"]], false);
    // A box over the soft hyphen alone (page space, from the top-left; it spans 146.7-150.7).
    let v = json_in(&p, &root, &["annotate", "add", "@k", "-p", "1", "--type", "highlight", "--box", "147,103,3,10"]);
    let a = &v["annotation"];
    assert!(a.get("quote").is_none() && a.get("before").is_none() && a.get("after").is_none() && a.get("quads").is_some(), "{a}");
    let v = json_in(&p, &root, &["annotate", "@k", "--quote", "quick international"]);
    assert_eq!((v["annotation"]["quote"].as_str(), v["annotation"]["after"].as_str()), (Some("quick international"), Some(" brown fox")), "{v}");
    let f = dir.join("annotation.jsonc");
    let soft = "    {\"id\": \"soft\", \"file\": \"k.pdf\", \"page\": 1, \"kind\": \"highlight\", \"quads\": [[72.0, 700.0, 80.0, 700.0, 72.0, 712.0, 80.0, 712.0]], \"quote\": \"\\u00ad\"},\n";
    std::fs::write(&f, std::fs::read_to_string(&f).unwrap().replacen("\"annotations\": [\n", &format!("\"annotations\": [\n{soft}"), 1)).unwrap();
    let v = json_in(&p, &root, &["lib", "relocate", "k"]);
    let outcomes: Vec<&str> = v["results"].as_array().unwrap().iter().map(|r| r["outcome"].as_str().unwrap()).collect();
    assert_eq!(outcomes, ["kept"], "{v}");
}

/// Chinese whose line ends in a full-width mark: the search read a space after it, as its form of the
/// mark is ASCII, so the words as written weren't found, and a mark across the lines was lost when its
/// PDF was replaced.
#[test]
fn a_chinese_quote_over_a_line_that_ends_in_a_full_width_mark_is_found() {
    let (p, root, dir) = item("chinese");
    let lines: &[&str] = &["那天他说，", "其余的时候：", "大概也是；", "真的吗？", "是啊！", "（在那儿）", "读一读"];
    let quote = lines.concat();
    utf16_pdf(&dir.join("k.pdf"), &[lines]);
    assert_eq!(json_in(&p, &root, &["search", "@k", "他说，其余的"])["hit_count"], 1);
    let v = json_in(&p, &root, &["annotate", "@k", "--quote", &quote]);
    assert_eq!(v["annotation"]["quote"], quote.as_str(), "{v}");
    utf16_pdf(&dir.join("k.pdf"), &[&["新的一页"], lines]);
    let v = json_in(&p, &root, &["lib", "relocate", "k"]);
    assert_eq!((v["results"][0]["outcome"].as_str(), v["results"][0]["new_page"].as_u64()), (Some("moved"), Some(2)), "{v}");
}

/// What a line's end leaves open is found either way, and a mark over it moves with its words to a
/// version whose lines break elsewhere: a word split by a hyphen was stored as `atten- tion`, and lost.
#[test]
fn a_quote_over_a_line_end_is_found_where_the_lines_break_elsewhere() {
    let (p, root, dir) = item("reflow");
    pdf(&dir.join("k.pdf"), &[&["We use self-", "attention in the atten-", "tion layer, and re-sign it."]], false);
    let hits = |q: &str| json_in(&p, &root, &["search", "@k", q])["hit_count"].as_u64().unwrap();
    assert_eq!(["self-attention in the attention layer", "selfattention", "re-sign", "resign"].map(hits), [1, 1, 1, 0]);
    let v = json_in(&p, &root, &["annotate", "@k", "--quote", "the attention layer"]);
    assert_eq!(v["annotation"]["quote"], "the attention layer", "{v}");
    json_in(&p, &root, &["annotate", "@k", "--quote", "use self-attention"]);
    pdf(&dir.join("k.pdf"), &[&["A new page"], &["We use self-attention", "in the attention lay-", "er, and re-sign it."]], false);
    let v = json_in(&p, &root, &["lib", "relocate", "k"]);
    assert!(v["results"].as_array().unwrap().iter().all(|r| r["outcome"] == "moved" && r["new_page"] == 2), "{v}");

    // Korean, which breaks a line inside a word too.
    let (p, root, dir) = item("reflow-korean");
    utf16_pdf(&dir.join("k.pdf"), &[&["많은 프로젝트 덕분", "에 만들 수 있었습니다"]]);
    json_in(&p, &root, &["annotate", "@k", "--quote", "프로젝트 덕분에 만들"]);
    utf16_pdf(&dir.join("k.pdf"), &[&["새 쪽"], &["많은 프로젝", "트 덕분에 만들 수 있었습니다"]]);
    let v = json_in(&p, &root, &["lib", "relocate", "k"]);
    assert_eq!((v["results"][0]["outcome"].as_str(), v["results"][0]["new_page"].as_u64()), (Some("moved"), Some(2)), "{v}");
}

/// Up to 0.1.3 a page's text had TeX's accents apart from their letters, before or after them, and so has
/// a quote stored then. The text has them on their letters now, and such a mark was lost.
#[test]
fn a_quote_with_its_accents_apart_is_found_on_their_letters() {
    let (p, root, dir) = item("accents");
    pdf(&dir.join("k.pdf"), &[&["by Go´mez, on K¨ahler metrics"]], false);
    let v = json_in(&p, &root, &["annotate", "@k", "--quote", "Go´mez, on K¨ahler"]);
    assert!(v["annotation"]["quote"].as_str().is_some_and(|q| q.contains('´')), "{v}");
    pdf(&dir.join("k.pdf"), &[&["A new page"], &["by Gómez, on Kähler metrics"]], false);
    let v = json_in(&p, &root, &["lib", "relocate", "k"]);
    assert_eq!((v["results"][0]["outcome"].as_str(), v["results"][0]["new_page"].as_u64()), (Some("moved"), Some(2)), "{v}");
}

/// Hindi as Typst writes it: the glyphs' own text is another cluster's, and an /ActualText says what
/// they are. Search missed the words, and a mark's quote was stored wrong. A word drawn with the space
/// after it in one piece keeps that space: "the fox" was read "thefox".
#[test]
fn a_word_said_in_an_actual_text_is_found_and_quoted() {
    let (p, root, dir) = item("actual-text");
    let path = dir.join("k.pdf");
    utf16_pdf(&path, &[&["कदी SECRET the fox"]]);
    let hex = |s: &str| s.encode_utf16().map(|u| format!("{u:04X}")).collect::<String>();
    let said = |drawn: &str, text: &str| format!("/Span <</ActualText <FEFF{}>>> BDC <{}> Tj EMC\n", hex(text), hex(drawn));
    // दादी, then Latin letters another text is given for: those stay as drawn.
    let s = format!("BT /F1 12 Tf 72 700 Td\n{}{}<0020> Tj\n{}0 -20 Td {}{}ET", said("दक", "दा"), said("दी", "दी"), said("SECRET", "PUBLIC"), said("the ", "the "), said("fox", "fox"));
    let mut doc = Document::load(&path).unwrap();
    let page = doc.page_iter().next().unwrap();
    doc.change_page_content(page, s.into_bytes()).unwrap();
    doc.save(&path).unwrap();
    let hits = |q: &str| json_in(&p, &root, &["search", "@k", q])["hit_count"].as_u64().unwrap();
    assert_eq!(["दादी", "SECRET", "PUBLIC", "the fox"].map(hits), [1, 1, 0, 1]);
    let v = json_in(&p, &root, &["annotate", "@k", "--quote", "दादी"]);
    assert_eq!(v["annotation"]["quote"], "दादी", "{v}");
}

fn sha(path: &Path) -> Vec<u8> {
    std::fs::read(path).unwrap()
}

/// The annotation file's records, parsed.
fn records(dir: &Path) -> Vec<Value> {
    let s = std::fs::read_to_string(dir.join("annotation.jsonc")).unwrap();
    s.lines().filter(|l| l.trim_start().starts_with("{\"id\"")).map(|l| serde_json::from_str(l.trim().trim_end_matches(',')).unwrap()).collect()
}

/// Writers at once each read, change and write the whole file: without the item folder's lock
/// eight of them kept one record.
#[test]
fn concurrent_annotates_keep_every_record() {
    let (p, root, dir) = item("concurrent");
    let children: Vec<_> = (0..8)
        .map(|_| Command::new(crate::common::bin()).args(["annotate", "@k", "--quote", "quick brown fox", "--json"]).current_dir(&p).env("RUNE_DIRS_ROOT", &root).stdout(std::process::Stdio::null()).spawn().unwrap())
        .collect();
    for mut c in children {
        assert!(c.wait().unwrap().success());
    }
    assert_eq!(records(&dir).len(), 8);
}

#[test]
fn annotate_add_on_an_item_goes_to_its_annotation_file() {
    let (p, root, dir) = item("add");
    let before = sha(&dir.join("k.pdf"));
    // By a box over "quick brown fox" (page space, from the top-left), as upstream's command takes it.
    let files = snapshot(&p);
    let v = json_in(&p, &root, &["annotate", "add", "@k", "-p", "1", "--type", "highlight", "--box", "92,101,84,14", "--dry-run"]);
    assert_eq!((v["action"].as_str(), v["written"].as_bool()), (Some("add"), Some(false)));
    assert_eq!(snapshot(&p), files);
    let v = json_in(&p, &root, &["annotate", "add", "@k", "-p", "1", "--type", "highlight", "--box", "92,101,84,14", "--by", "agent-7", "--text", "a fox"]);
    assert_eq!((v["schema"].as_str(), v["written"].as_bool()), (Some("lanti.lib-annotate/1"), Some(true)));
    let a = &v["annotation"];
    assert_eq!((a["quote"].as_str(), a["by"].as_str(), a["comment"].as_str(), a["color"].as_str()), (Some("quick brown fox"), Some("agent-7"), Some("a fox"), Some("#ffb702")));
    assert_eq!(a["quads"], serde_json::json!([[92.0, 677.0, 176.0, 677.0, 92.0, 691.0, 176.0, 691.0]]));
    // By quads, two lines, by its path; strike is the file's strikeout.
    let v = json_in(&p, &root, &["annotate", "add", "refs/k/k.pdf", "-p", "1", "--type", "strike", "--quads", "72,101,22,14;72,121,26,14", "--color", "Red", "--in-place"]);
    let a = &v["annotation"];
    assert_eq!((a["kind"].as_str(), a["color"].as_str(), a["quads"].as_array().map(Vec::len)), (Some("strikeout"), Some("#b30802"), Some(2)));
    assert_eq!(a["quote"], "the over", "{a}");
    assert!(a.get("by").is_none());
    // A note and ink.
    json_in(&p, &root, &["annotate", "add", "@k", "-p", "2", "--type", "note", "--at", "300,100", "--text", "see"]);
    json_in(&p, &root, &["annotate", "add", "@k", "-p", "2", "--type", "ink", "--points", "100,300;150,320;200,300"]);
    let recs = records(&dir);
    assert_eq!(recs.len(), 4);
    let note = recs.iter().find(|r| r["kind"] == "note").unwrap();
    assert_eq!(note["rect"], serde_json::json!([300.0, 672.0, 320.0, 692.0]));
    assert_eq!(recs.iter().find(|r| r["kind"] == "ink").unwrap()["color"], "#030404");
    assert_eq!(sha(&dir.join("k.pdf")), before);
}

/// On a page its PDF shows sideways, a mark's record says which way its words run, and what is made
/// of it is along them: the underline was a thick bar across the line's end (spec 5.1, `turn`).
#[test]
fn a_mark_on_a_sideways_page_says_which_way_its_words_run() {
    let (p, root, dir) = item("turned");
    let mut doc = Document::load(dir.join("k.pdf")).unwrap();
    let first = doc.page_iter().next().unwrap();
    doc.get_dictionary_mut(first).unwrap().set("Rotate", 90);
    doc.save(dir.join("k.pdf")).unwrap();
    json_in(&p, &root, &["annotate", "@k", "--quote", "lazy dog", "--page", "1", "--kind", "underline"]);
    // As shown, the line "over the lazy dog today" is a column 660 points down from user space's top.
    json_in(&p, &root, &["annotate", "add", "@k", "-p", "1", "--type", "strike", "--box", "655,70,20,60"]);
    json_in(&p, &root, &["annotate", "@k", "--quote", "another lazy dog", "--kind", "underline"]);
    let recs = records(&dir);
    let turns: Vec<_> = recs.iter().map(|r| (r["page"].as_u64(), r.get("turn").and_then(Value::as_u64))).collect();
    assert_eq!(turns, [(Some(1), Some(90)), (Some(1), Some(90)), (Some(2), None)], "{recs:#?}");

    let out = p.parent().unwrap().join("annot-turned-out.pdf");
    json_in(&p, &root, &["lib", "export", "k", "--pdf", "-o", out.to_str().unwrap()]);
    let sent = Document::load(&out).unwrap();
    for (page, _) in sent.page_iter().zip(0..2) {
        for a in sent.get_page_annotations(page).unwrap().iter().filter(|a| a.get(b"Subtype").and_then(Object::as_name).is_ok_and(|n| n != b"Highlight")) {
            // From its words' top left to their top right, then the bottom: across in user space.
            let q: Vec<f32> = a.get(b"QuadPoints").and_then(Object::as_array).unwrap().iter().map(|v| v.as_float().unwrap()).collect();
            assert!(q[2] - q[0] > 30.0 && (q[3] - q[1]).abs() < 0.1 && q[1] - q[5] > 5.0, "{q:?}");
        }
    }
    std::fs::remove_file(&out).unwrap();
}

#[test]
fn annotate_edit_move_delete_change_the_files_record_by_its_id() {
    let (p, root, dir) = item("edit");
    let before = sha(&dir.join("k.pdf"));
    let id = json_in(&p, &root, &["annotate", "add", "@k", "-p", "2", "--type", "note", "--at", "300,100", "--text", "see"])["annotation"]["id"].as_str().unwrap().to_string();
    let v = json_in(&p, &root, &["annotate", "edit", "@k", "-p", "2", "--id", &id, "--color", "green", "--text", "seen", "--by", "me"]);
    assert_eq!(v["action"], "edit");
    let r = &records(&dir)[0];
    assert_eq!((r["color"].as_str(), r["comment"].as_str(), r["by"].as_str()), (Some("#029500"), Some("seen"), Some("me")));
    assert!(r["modified"].is_string());
    json_in(&p, &root, &["annotate", "move", "@k", "-p", "2", "--id", &id, "--by", "10,-20"]);
    assert_eq!(records(&dir)[0]["rect"], serde_json::json!([310.0, 692.0, 330.0, 712.0]));
    // On the wrong page: said, nothing changed.
    assert_eq!(err_in(&p, &root, &["annotate", "move", "@k", "-p", "1", "--id", &id, "--by", "1,1"]).0["code"], "invalid_argument");
    // Several in one write, one of them named twice: each removed once.
    let id2 = json_in(&p, &root, &["annotate", "add", "@k", "-p", "2", "--type", "note", "--at", "100,100", "--text", "two"])["annotation"]["id"].as_str().unwrap().to_string();
    let v = json_in(&p, &root, &["annotate", "delete", "@k", "-p", "2", "--id", &id, "--id", &id2, "--id", &id]);
    assert_eq!(v["deleted"], serde_json::json!([id, id2]));
    assert!(records(&dir).is_empty());
    assert_eq!(sha(&dir.join("k.pdf")), before);
}

#[test]
fn what_the_annotation_file_has_no_place_for_is_refused_with_the_copy_hint() {
    let (p, root, dir) = item("refuse");
    let before = sha(&dir.join("k.pdf"));
    let files = snapshot(&p);
    for args in [
        &["annotate", "add", "@k", "-p", "1", "--type", "square", "--box", "72,72,50,50", "--subject", "s"][..],
        &["annotate", "sign", "@k", "-p", "1", "--box", "72,72,100,40", "--typed", "K"],
    ] {
        let (e, code) = err_in(&p, &root, args);
        assert_eq!(code, 2, "{args:?}");
        assert!(e["hint"].as_str().unwrap().contains("-o PATH"), "{args:?}: {e}");
    }
    // The PDF's own annotation: read-only on an item, whichever way its id is written.
    let own = json_in(&p, &root, &["annotations", "@k", "--type", "Highlight"])["annotations"].as_array().unwrap().iter().find(|a| a["source"] == "pdf").unwrap()["id"].as_str().unwrap().to_string();
    for id in [own.as_str(), own.split(' ').next().unwrap()] {
        assert_eq!(err_in(&p, &root, &["annotate", "edit", "@k", "-p", "1", "--id", id, "--text", "x"]).0["code"], "read_only");
        assert_eq!(err_in(&p, &root, &["annotate", "delete", "@k", "-p", "1", "--id", id]).0["code"], "read_only");
    }
    assert_eq!(snapshot(&p), files);
    assert_eq!(sha(&dir.join("k.pdf")), before);
    // With -o, upstream's command: an edited copy that has the square.
    std::fs::create_dir(dir.join("assets")).unwrap();
    json_in(&p, &root, &["annotate", "add", "@k", "-p", "1", "--type", "square", "--box", "72,72,50,50", "-o", "refs/k/assets/k-edited.pdf"]);
    let copy = json_in(&p, &root, &["annotations", "refs/k/assets/k-edited.pdf"]);
    assert!(copy.to_string().contains("\"Square\""), "{copy}");
    assert_eq!(sha(&dir.join("k.pdf")), before);
}

#[test]
fn a_plain_pdf_is_annotated_as_upstream_does() {
    let (p, root, _) = item("plain");
    let plain = p.parent().unwrap().join("plain-annot.pdf");
    pdf(&plain, &[PAGE1], false);
    let before = sha(&plain);
    let v = json_in(&p, &root, &["annotate", "add", plain.to_str().unwrap(), "-p", "1", "--type", "highlight", "--box", "92,101,84,14", "--in-place"]);
    assert_eq!(v["schema"], "reader.write/1");
    assert_ne!(sha(&plain), before);
    let listed = json_in(&p, &root, &["annotations", plain.to_str().unwrap()]);
    assert!(listed.to_string().contains("\"Highlight\""), "{listed}");
    // Without an output option it says where to write, as before.
    assert_eq!(err_in(&p, &root, &["annotate", "add", plain.to_str().unwrap(), "-p", "1", "--type", "note", "--at", "1,1"]).0["code"], "invalid_argument");
    // A bug found: given with an item, the plain PDF was written and then the item refused.
    // `annotate` takes one file now: the second is refused while parsing, and nothing is written.
    let (before, files) = (sha(&plain), snapshot(&p));
    let o = run_in(&p, &root, &["annotate", "add", plain.to_str().unwrap(), "@k", "-p", "1", "--type", "note", "--at", "1,1", "--in-place"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&o.stderr).contains("takes one file"), "{}", String::from_utf8_lossy(&o.stderr));
    assert_eq!((sha(&plain), snapshot(&p)), (before, files));
}

#[test]
fn annotations_on_an_item_leave_out_links_unless_asked() {
    let (p, root, dir) = item("links");
    let linked = p.parent().unwrap().join("linked.pdf");
    json_in(&p, &root, &["link", "add", dir.join("k.pdf").to_str().unwrap(), "-p", "1", "--box", "72,80,100,20", "--uri", "https://example.org", "-o", linked.to_str().unwrap()]);
    std::fs::copy(&linked, dir.join("k.pdf")).unwrap();
    let kinds = |v: Value| -> Vec<String> { v["annotations"].as_array().unwrap().iter().map(|a| a["kind"].as_str().unwrap().to_string()).collect() };
    assert_eq!(kinds(json_in(&p, &root, &["annotations", "@k"])), ["Highlight"]);
    assert_eq!(kinds(json_in(&p, &root, &["annotations", "@k", "--type", "Link"])), ["Link"]);
    // A plain PDF lists them as before.
    let plain = json_in(&p, &root, &["annotations", linked.to_str().unwrap()]);
    assert!(plain.to_string().contains("\"Link\""), "{plain}");
}

#[test]
fn an_item_folder_on_its_own_is_still_an_item_and_a_latex_folder_is_not() {
    let (p, root) = project("annot-standalone");
    let away = p.parent().unwrap().join("sent-to-a-colleague");
    let item = away.join("k");
    std::fs::create_dir_all(&item).unwrap();
    std::fs::write(item.join("ref.bib"), "@misc{k,\n  title = {K},\n}\n").unwrap();
    std::fs::write(item.join("metadata.toml"), "added = 2026-12-20T10:00:00Z\n").unwrap();
    pdf(&item.join("k.pdf"), &[PAGE1], false);
    let before = sha(&item.join("k.pdf"));
    let path = item.join("k.pdf");
    let path = path.to_str().unwrap();
    assert_eq!(err_in(&away, &root, &["metadata", "set", path, "--title", "X", "--in-place"]).0["code"], "library_attachment");
    let v = json_in(&away, &root, &["annotate", "add", path, "-p", "1", "--type", "underline", "--box", "92,101,84,14"]);
    assert_eq!((v["key"].as_str(), v["annotation"]["quote"].as_str()), (Some("k"), Some("quick brown fox")));
    assert_eq!(records(&item).len(), 1);
    assert_eq!(sha(&item.join("k.pdf")), before);

    // A LaTeX paper's folder: ref.bib beside the PDF, no metadata.toml, no project. A plain PDF.
    let tex = p.parent().unwrap().join("annot-latex-paper");
    std::fs::create_dir_all(&tex).unwrap();
    std::fs::write(tex.join("ref.bib"), "@misc{k,\n  title = {K},\n}\n").unwrap();
    pdf(&tex.join("paper.pdf"), &[PAGE1], false);
    let paper = tex.join("paper.pdf");
    let before = sha(&paper);
    json_in(&tex, &root, &["metadata", "set", paper.to_str().unwrap(), "--title", "X", "--in-place"]);
    json_in(&tex, &root, &["annotate", "add", paper.to_str().unwrap(), "-p", "1", "--type", "highlight", "--box", "92,101,84,14", "--in-place"]);
    assert_ne!(sha(&paper), before);
    assert!(!tex.join("annotation.jsonc").exists());

    // The same inside a project (one that is also the paper's repository), outside its
    // reference directories: still a plain PDF.
    let inside = p.join("paper");
    std::fs::create_dir_all(&inside).unwrap();
    std::fs::write(inside.join("ref.bib"), "@misc{k,\n  title = {K},\n}\n").unwrap();
    pdf(&inside.join("main.pdf"), &[PAGE1], false);
    let main = inside.join("main.pdf");
    let before = sha(&main);
    json_in(&p, &root, &["metadata", "set", main.to_str().unwrap(), "--title", "X", "--in-place"]);
    assert_ne!(sha(&main), before);

    // A reference directory that is a link out of the project: its items (only ref.bib, no
    // metadata.toml) are still library items, by the path through the project and by @KEY.
    #[cfg(unix)]
    {
        let ext = p.parent().unwrap().join("ext");
        std::fs::create_dir_all(ext.join("hand")).unwrap();
        std::fs::write(ext.join("hand/ref.bib"), "@misc{hand,\n  title = {H},\n}\n").unwrap();
        pdf(&ext.join("hand/hand.pdf"), &[PAGE1], false);
        std::fs::remove_dir_all(p.join("refs")).unwrap();
        std::os::unix::fs::symlink(&ext, p.join("refs")).unwrap();
        let before = sha(&ext.join("hand/hand.pdf"));
        let through = p.join("refs/hand/hand.pdf");
        for path in [through.to_str().unwrap(), "@hand"] {
            assert_eq!(err_in(&p, &root, &["metadata", "set", path, "--title", "X", "--in-place"]).0["code"], "library_attachment", "{path}");
        }
        assert_eq!(sha(&ext.join("hand/hand.pdf")), before);
    }
}

#[test]
fn render_draws_an_items_annotations_unless_asked_not_to() {
    let (p, root, _) = item("render");
    json_in(&p, &root, &["annotate", "@k", "--quote", "brown fox"]);
    json_in(&p, &root, &["annotate", "add", "@k", "-p", "2", "--type", "note", "--at", "300,100", "--text", "see"]);
    let out = p.join("r-{page}.png");
    let v = json_in(&p, &root, &["render", "@k", "--scale", "0.25", "-o", out.to_str().unwrap()]);
    let n: Vec<u64> = v["outputs"].as_array().unwrap().iter().map(|o| o["library_annotations"].as_u64().unwrap()).collect();
    assert_eq!(n, [1, 1]);
    let v = json_in(&p, &root, &["render", "@k", "--scale", "0.25", "--no-library-annotations", "-o", out.to_str().unwrap()]);
    assert!(v["outputs"][0].get("library_annotations").is_none(), "{v}");
}

#[test]
fn an_items_ocr_file_gives_its_scanned_pages_their_words() {
    let (p, root, dir) = item("ocr");
    // Page 2 has no text of its own (a scan, as far as text goes).
    pdf(&dir.join("k.pdf"), &[PAGE1, &[]], false);
    let rec = serde_json::json!({"schema": "reader.ocr/1", "file": "k.pdf", "page": 2, "width": 612.0, "height": 792.0, "engine": "test", "ms": 1.0,
        "regions": [{"rect": [0.0, 0.0, 612.0, 792.0], "whole_page": true}], "word_count": 2, "text": "scanned words",
        "lines": [{"text": "scanned words", "bbox": [72.0, 100.0, 200.0, 112.0], "block": 0, "words": [
            {"text": "scanned", "quad": [[72.0, 100.0], [130.0, 100.0], [130.0, 112.0], [72.0, 112.0]], "confidence": 0.9},
            {"text": "words", "quad": [[135.0, 100.0], [200.0, 100.0], [200.0, 112.0], [135.0, 112.0]], "confidence": 0.9}]}]});
    std::fs::write(dir.join("k.pdf.ocr.json"), format!("{rec}\n")).unwrap();
    let o = run_in(&p, &root, &["text", "@k", "--pages", "2"]);
    assert!(String::from_utf8_lossy(&o.stdout).contains("scanned words"), "{o:?}");
    assert_eq!(json_in(&p, &root, &["search", "@k", "scanned"])["hit_count"], 1);
    // A mark on them is found again by them.
    json_in(&p, &root, &["annotate", "@k", "--quote", "scanned words"]);
    assert_eq!(json_in(&p, &root, &["lib", "relocate", "k"])["results"][0]["outcome"], "kept");
}

/// `annotations` with several items lists each one's annotation file; an annotation file that
/// can't be used (here a newer version's) is said, its annotations neither listed nor drawn, and
/// the PDF's own still listed and the page still rendered (spec 6). Nothing is written.
#[test]
fn several_items_are_each_listed_and_an_unusable_annotation_file_is_said() {
    let (p, root, dir) = item("unusable");
    json_in(&p, &root, &["annotate", "@k", "--quote", "brown fox"]);
    let docs = |args: &[&str]| -> Vec<Value> {
        let o = run_in(&p, &root, &[args, &["--json"]].concat());
        assert!(o.status.success(), "{args:?} failed: {}", String::from_utf8_lossy(&o.stderr));
        String::from_utf8(o.stdout).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect()
    };
    let sources = |v: &Value| v["annotations"].as_array().unwrap().iter().map(|a| a["source"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    let both = docs(&["annotations", "@k", "refs/k/k.pdf"]);
    assert_eq!(both.len(), 2);
    for v in &both {
        assert_eq!(sources(v), ["library", "pdf"], "{v}");
    }

    let text = std::fs::read_to_string(dir.join("annotation.jsonc")).unwrap().replace("\"version\": 1", "\"version\": 99");
    std::fs::write(dir.join("annotation.jsonc"), &text).unwrap();
    let files = snapshot(&p);
    let v = &docs(&["annotations", "@k"])[0];
    assert_eq!(sources(v), ["pdf"], "{v}");
    assert!(v["annotation_error"].as_str().unwrap().contains("newer"), "{v}");
    let v = &docs(&["takeoff", "@k"])[0];
    assert!(v["annotation_error"].as_str().unwrap().contains("newer"), "{v}");
    let out = p.parent().unwrap().join("unusable.png");
    let r = &docs(&["render", "@k", "--pages", "1", "-o", out.to_str().unwrap()])[0];
    assert_eq!(r["outputs"][0]["library_annotations"], 0, "{r}");
    assert!(r["outputs"][0]["library_annotations_error"].is_string(), "{r}");
    assert!(out.is_file());
    std::fs::remove_file(&out).unwrap();
    assert_eq!(snapshot(&p), files);
}

/// An item's annotations go out as XFDF and in a PDF, and come back as they were, whatever XFDF
/// has no place for included; what is there already isn't added again. In an item whose PDF has
/// them drawn on its page, each is listed once, from the file, where it can be changed (spec 5.2).
#[test]
fn annotations_go_out_as_xfdf_and_come_back() {
    let (p, root, dir) = item("xfdf");
    let out = |n: &str| p.parent().unwrap().join(format!("annot-xfdf-{n}")).to_str().unwrap().to_string();
    let (xfdf, sent) = (out("a.xfdf"), out("a.pdf"));
    json_in(&p, &root, &["annotate", "@k", "--quote", "brown fox jumps over", "--comment", "<a> & \"b\"\n第二行", "--by", "Me"]);
    json_in(&p, &root, &["annotate", "add", "@k", "-p", "1", "--type", "square", "--box", "72,200,120,60", "--color", "#ff00aa", "--width", "3", "--dash", "4,2"]);
    json_in(&p, &root, &["annotate", "add", "@k", "-p", "2", "--type", "freetext", "--box", "72,400,200,40", "--text", "box", "--font", "Times-Roman", "--border-color", "#cccccc"]);
    json_in(&p, &root, &["annotate", "@k", "--quote", "dog today", "--kind", "note", "--comment", "why"]);
    let file = dir.join("annotation.jsonc");
    // A key this version doesn't know goes along too.
    let text = std::fs::read_to_string(&file).unwrap().replace("\"kind\": \"square\"", "\"kind\": \"square\", \"later\": [1, {\"a\": null}]");
    std::fs::write(&file, &text).unwrap();
    json_in(&p, &root, &["annotations", "@k"]);

    assert_eq!(json_in(&p, &root, &["annotate", "export", "@k", "-o", &xfdf])["exported"], 4);
    assert_eq!(json_in(&p, &root, &["lib", "export", "k", "--pdf", "--embed-xfdf", "-o", &sent])["annotations"], 4);
    let again = json_in(&p, &root, &["annotate", "import", &xfdf, "--to", "@k"]);
    assert_eq!((again["added"].as_array().unwrap().len(), &again["same"]), (0, &Value::from(4)));
    let records_of = |dir: &Path| records(dir).into_iter().map(|mut r| r.as_object_mut().map(|r| { r.remove("file"); r.clone() }).unwrap()).collect::<Vec<_>>();
    let was = records_of(&dir);
    for from in [&xfdf, &sent] {
        std::fs::remove_file(&file).unwrap();
        assert_eq!(json_in(&p, &root, &["annotate", "import", from, "--to", "@k"])["added"].as_array().unwrap().len(), 4);
        assert_eq!(records_of(&dir), was, "{from}");
    }

    // The PDF sent, added to a library: the page has them, and the file once they are brought in.
    let other = put(&p, "refs/m", &[("ref.bib", "@misc{m,\n  title = {M},\n}\n")]);
    std::fs::rename(&sent, other.join("m.pdf")).unwrap();
    let bytes = std::fs::read(other.join("m.pdf")).unwrap();
    let v = json_in(&p, &root, &["annotate", "import", "@m", "--to", "@m"]);
    assert_eq!((&v["source"], &v["hidden"]), (&Value::from("embedded"), &Value::from(4)));
    assert_eq!(records_of(&other), was);
    let id = was[0]["id"].as_str().unwrap();
    json_in(&p, &root, &["annotate", "delete", "@m", "--id", id]);
    let listed = json_in(&p, &root, &["annotations", "@m"]);
    let sources: Vec<&str> = listed["annotations"].as_array().unwrap().iter().map(|a| a["source"].as_str().unwrap()).collect();
    // The last is the first PDF's own, never the library's.
    assert_eq!((sources.iter().filter(|s| **s == "library").count(), sources.iter().filter(|s| **s == "pdf").count()), (3, 1));
    assert_eq!(std::fs::read(other.join("m.pdf")).unwrap(), bytes);
    // Asked again: the XFDF in it has nothing new, and the page's own comes too.
    let v = json_in(&p, &root, &["annotate", "import", "@m", "--to", "@m"]);
    assert_eq!((&v["source"], v["added"].as_array().unwrap().len()), (&Value::from("pages"), 1));
    std::fs::remove_file(&xfdf).unwrap();
}

/// A PDF may list one page object twice: a mark on either place is drawn and counted once.
#[test]
fn a_page_listed_twice_goes_out_with_its_marks() {
    let (p, root, dir) = item("twice");
    let path = dir.join("k.pdf");
    let mut doc = Document::load(&path).unwrap();
    let pages = doc.catalog().unwrap().get(b"Pages").unwrap().as_reference().unwrap();
    let tree = doc.get_dictionary_mut(pages).unwrap();
    let first = tree.get(b"Kids").unwrap().as_array().unwrap()[0].clone();
    tree.get_mut(b"Kids").unwrap().as_array_mut().unwrap().insert(0, first);
    tree.set("Count", 3);
    doc.save(&path).unwrap();
    let sent = p.parent().unwrap().join("annot-twice.pdf");
    for page in ["2", "1"] {
        json_in(&p, &root, &["annotate", "@k", "--quote", "brown fox", "-p", page]);
        let v = json_in(&p, &root, &["lib", "export", "k", "--pdf", "-o", sent.to_str().unwrap()]);
        assert_eq!((&v["annotations"], &v["skipped"]), (&Value::from(records(&dir).len()), &Value::from(0)), "{v}");
        std::fs::remove_file(&sent).unwrap();
    }
}

/// An XFDF file comes from outside: one that declares entities is refused whole (one can read
/// another file of this computer's, or grow without end), as is one with thousands of attributes on
/// an element (4 MB of them took the parser minutes), and another program's is read by what it
/// says, its replies joined to what they answer.
#[test]
fn an_xfdf_file_with_entities_is_refused_and_another_programs_is_read() {
    let (p, root, dir) = item("xfdf-in");
    let f = p.parent().unwrap().join("annot-in.xfdf");
    let import = ["annotate", "import", f.to_str().unwrap(), "--to", "@k"];
    let doc = |dtd: &str, body: &str| std::fs::write(&f, format!("<?xml version=\"1.0\"?>{dtd}<xfdf xmlns=\"http://ns.adobe.com/xfdf/\"><annots>{body}</annots></xfdf>")).unwrap();
    doc("<!DOCTYPE xfdf [<!ENTITY x SYSTEM \"file:///etc/hosts\">]>", "<text page=\"0\" rect=\"1,1,2,2\"><contents>&x;</contents></text>");
    let (e, code) = err_in(&p, &root, &import);
    assert_eq!((e["code"].as_str().unwrap(), code), ("invalid_xfdf", 4));
    let many: String = (0..2_000).map(|i| format!(" a{i}=''")).collect();
    doc("", &format!("<text page=\"0\" rect=\"1,1,2,2\"{many}/>"));
    assert_eq!(err_in(&p, &root, &import).0["code"], "invalid_xfdf");
    assert!(!dir.join("annotation.jsonc").exists());

    doc("", "<highlight page=\"0\" name=\"A-1\" color=\"#FFFF00\" rect=\"72,676,250,692\" coords=\"98,692,190,692,98,676,190,676\" date=\"D:20260102030405+08'00'\"><contents>first</contents></highlight>\
             <text page=\"0\" name=\"A-2\" inreplyto=\"A-1\" title=\"Bo\" rect=\"0,0,0,0\"><contents>second</contents></text><stamp page=\"0\" rect=\"1,1,9,9\"/><circle page=\"8\" rect=\"1,1,9,9\"/>");
    let v = json_in(&p, &root, &import);
    assert_eq!((&v["skipped"]["stamp"], &v["no_page"]), (&Value::from(1), &Value::from(1)));
    let r = &records(&dir)[0];
    assert_eq!((r["name"].as_str(), r["comment"].as_str(), r["modified"].as_str()), (Some("A-1"), Some("first\n\nBo: second"), Some("2026-01-02T03:04:05+08:00")));
    assert!(r["quote"].as_str().unwrap().contains("uick brown"), "{r}");
    std::fs::remove_file(&f).unwrap();
}
