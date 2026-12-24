//! `lib file` end to end (spec 16): a reference file looked into, converted, its keys and fields
//! changed, without a project.

use super::library::project;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// A folder of its own, with these files, beside a project.
fn folder(name: &str, files: &[(&str, &str)]) -> (PathBuf, PathBuf, PathBuf) {
    let (p, root) = project(&format!("file-{name}"));
    let dir = p.parent().unwrap().join("files");
    std::fs::create_dir_all(&dir).unwrap();
    for (n, text) in files {
        std::fs::write(dir.join(n), text).unwrap();
    }
    (dir, p, root)
}

fn run(dir: &Path, args: &[&str]) -> Output {
    Command::new(crate::common::bin()).args(["lib", "file"]).args(args).current_dir(dir).output().unwrap()
}

fn json(dir: &Path, args: &[&str]) -> (Value, i32) {
    let o = run(dir, &[args, &["--json"]].concat());
    (serde_json::from_slice(&o.stdout).unwrap_or_else(|e| panic!("{args:?}: {e}: {}", String::from_utf8_lossy(&o.stderr))), o.status.code().unwrap())
}

fn read(dir: &Path, name: &str) -> String {
    std::fs::read_to_string(dir.join(name)).unwrap()
}

const BIB: &str = r#"% My bibliography
@string{neurips = "Advances in Neural Information Processing Systems"}

@inproceedings{Vaswani:2017,
    author    = {Vaswani, Ashish and Shazeer, Noam},
    title     = "Attention is {All} You Need",
    % the one everyone cites
    booktitle = neurips,
    crossref  = {nips17},
    year      = 2017,
    callnumber = {QA76.87},
}

@article{broken, title = {No end

@proceedings{nips17, title = {Advances in Neural Information Processing Systems 30}, editor = {Guyon, Isabelle}, year = 2017}
See nips17 in the proceedings.
"#;

#[test]
fn rekey_and_edit_change_only_what_they_name() {
    let (d, ..) = folder("rekey", &[("a.bib", BIB)]);
    let (v, code) = json(&d, &["rekey", "a.bib"]);
    assert_eq!((v["keys"].clone(), v["unread"][0]["line"].as_u64(), code), (json!([{"old": "Vaswani:2017", "new": "vaswani2017attention"}, {"old": "nips17", "new": "guyon2017advances"}]), Some(14), 0), "{v}");
    // `crossref` follows; the comment that names the old key and the entry that doesn't read stay.
    let rekeyed = BIB.replace("{Vaswani:2017,", "{vaswani2017attention,").replace("{nips17", "{guyon2017advances");
    assert_eq!(read(&d, "a.bib"), rekeyed);
    let (v, _) = json(&d, &["rekey", "a.bib"]);
    assert_eq!((v["keys"].clone(), read(&d, "a.bib") == rekeyed), (json!([]), true));
    // Two entries can't have one key, and nothing is written.
    let o = run(&d, &["rekey", "a.bib", "--key", "vaswani2017attention=GUYON2017advances"]);
    assert_eq!((o.status.code(), read(&d, "a.bib") == rekeyed), (Some(2), true));

    assert!(run(&d, &["edit", "a.bib", "vaswani2017attention", "--set", "doi=10.1/x", "--set", "year=2018", "--unset", "callnumber"]).status.success());
    let edited = rekeyed.replace("year      = 2017,\n    callnumber = {QA76.87},", "year      = {2018},\n    doi = {10.1/x},");
    assert_eq!(read(&d, "a.bib"), edited);
    // An entry another names is deleted only when told to.
    assert_eq!(run(&d, &["edit", "a.bib", "--delete", "guyon2017advances"]).status.code(), Some(2));
    assert_eq!(read(&d, "a.bib"), edited);
}

/// BibTeX reads a key up to a comma or white space: a DOI is one, and so is `Smith(2010)`.
#[test]
fn keys_with_parentheses_read() {
    let bib = "@article{Smith(2010), title = {A}}\n@article{10.1002/(SICI)1097#1, title = {B}}\n@article(plain, title = {C})\n";
    let (d, ..) = folder("keys", &[("a.bib", bib)]);
    assert!(run(&d, &["edit", "a.bib", "Smith(2010)", "--set", "title=New"]).status.success());
    assert_eq!(read(&d, "a.bib"), bib.replace("{A}", "{New}"));
    let (v, code) = json(&d, &["rekey", "a.bib", "--key", "10.1002/(SICI)1097#1=b2000"]);
    assert_eq!((v["unread"].as_array().map(Vec::len), code), (Some(0), 0), "{v}");
}

/// A record that says its DOI in two places is one entry.
#[test]
fn an_identifier_given_twice_converts() {
    let (d, ..) = folder("twice", &[("a.json", r#"[{"type": "article-journal", "id": "a", "title": "Doubled", "DOI": "10.1234/x", "note": "DOI: 10.1234/x\nDOI: 10.9/other"}]"#)]);
    let (v, code) = json(&d, &["convert", "a.json", "--to", "bibtex", "--strict"]);
    let bib = v["text"].as_str().unwrap();
    assert!(code == 0 && bib.contains("doi = {10.1234/x}") && bib.contains("note = {DOI: 10.9/other}"), "{v}");
}

/// `<` is a character of a DOI and of a formula, not only a tag's start.
#[test]
fn what_is_between_angle_brackets_stays() {
    let doi = "10.1002/(SICI)1097-0258(19980815)17:15<1661::AID-SIM968>3.0.CO;2-2";
    let ris = format!("TY  - JOUR\r\nTI  - A <i>model</i> for p<0.05 and q>3\r\nPY  - 1998\r\nDO  - {doi}\r\nER  - \r\n");
    let (d, ..) = folder("angle", &[("a.ris", &ris)]);
    let (v, _) = json(&d, &["convert", "a.ris", "--to", "csl-json", "--strict"]);
    let items: Value = serde_json::from_str(v["text"].as_str().unwrap()).unwrap();
    assert_eq!((&items[0]["DOI"], &items[0]["title"]), (&json!(doi), &json!("A model for p<0.05 and q>3")), "{v}");
}

/// A rule of dashes in a comment made a file no XML reader takes; a date with no year, the year 0.
#[test]
fn what_is_written_reads_back() {
    let ris = "TY  - JOUR\r\nTI  - Forthcoming\r\nPY  - in press\r\nER  - \r\n";
    let (d, ..) = folder("back", &[("a.bib", "%---- Books ---- \u{7}\n@book{a, title = {A}}\n"), ("b.ris", ris)]);
    assert!(run(&d, &["convert", "a.bib", "-o", "a.xml", "--strict"]).status.success());
    let (v, _) = json(&d, &["convert", "a.xml", "--to", "bibtex"]);
    let text = v["text"].as_str().unwrap();
    assert!(text.contains("Books") && text.contains("title = {A}"), "{v}");
    let (v, _) = json(&d, &["convert", "b.ris", "--strict"]);
    assert!(v["text"].as_str().unwrap().contains("year = {in press}"), "{v}");
    // A season has no place in BibTeX, and it is said.
    std::fs::write(d.join("c.json"), r#"[{"type": "book", "id": "c", "title": "C", "issued": {"raw": "Spring 2020"}}]"#).unwrap();
    let (v, code) = json(&d, &["convert", "c.json", "--strict"]);
    assert_eq!((&v["lost"][0]["value"], &v["lost"][0]["became"], code), (&json!("Spring 2020"), &json!("2020"), 1), "{v}");
}

#[test]
fn convert_says_what_it_loses() {
    let ris = "TY  - JOUR\r\nAU  - Jumper, John\r\nTI  - Highly accurate protein structure prediction\r\nT2  - Nature\r\nPY  - 2021\r\nAD  - DeepMind, London\r\nCN  - QH505\r\nER  - \r\n";
    let (d, p, root) = folder("convert", &[("a.bib", BIB), ("b.ris", ris)]);
    let (v, code) = json(&d, &["convert", "a.bib", "-o", "a.ris", "--strict"]);
    let lost: Vec<(&str, &str)> = v["lost"].as_array().unwrap().iter().map(|l| (l["field"].as_str().unwrap(), l["value"].as_str().unwrap())).collect();
    assert_eq!((lost, code), (vec![("callnumber", "QA76.87"), ("comment", "My bibliography"), ("comment", "the one everyone cites"), ("comment", "See nips17 in the proceedings.")], 1), "{v}");
    assert!(!d.join("a.ris").exists());
    // `crossref` isn't lost: the paper has its volume's editor written into it.
    let (v, _) = json(&d, &["convert", "a.bib", "--to", "ris"]);
    assert_eq!(v["text"].as_str().unwrap().matches("Guyon, Isabelle").count(), 2, "{v}");
    // Both halves of a loss: a field that isn't read (AD), and one BibTeX has no place for (CN).
    let (v, code) = json(&d, &["convert", "b.ris"]);
    let lost: Vec<&str> = v["lost"].as_array().unwrap().iter().map(|l| l["field"].as_str().unwrap()).collect();
    assert_eq!((lost, code), (vec!["AD", "callNumber"], 0), "{v}");
    // The entry is the one adding it makes, and adding says the same is lost.
    let o = Command::new(crate::common::bin()).args(["lib", "add", "--json"]).arg(d.join("b.ris")).current_dir(&p).env("RUNE_DIRS_ROOT", &root).env("LANTI_NET_FAKE", &d).output().unwrap();
    let added: Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(added["results"][0]["lost"].as_array().map(Vec::len), Some(2), "{added}");
    assert_eq!(read(&p, "refs/jumper2021highly/ref.bib"), v["text"].as_str().unwrap());
    // Never over a file that is there.
    assert_eq!(run(&d, &["convert", "b.ris", "-o", "a.bib"]).status.code(), Some(2));
    assert_eq!(read(&d, "a.bib"), BIB);
}

#[test]
fn every_format_comes_back() {
    let base = "@article{hochreiter1997long,\n  author = {Hochreiter, Sepp and {World Health Organization}},\n  title = {Long short-term memory & more},\n  journal = {Neural Computation},\n  volume = {9},\n  number = {8},\n  pages = {1735--1780},\n  year = {1997},\n  month = nov,\n  doi = {10.1162/neco.1997.9.8.1735},\n  keywords = {rnn, memory},\n  abstract = {Learning to store information <1000 steps>.},\n}\n";
    let (d, ..) = folder("round", &[("0.bib", base)]);
    let all = ["bib", "ris", "json", "xml"];
    for from in all {
        let first = format!("1.{from}");
        assert!(run(&d, &["convert", "0.bib", "-o", &first, "--strict", "--force"]).status.success(), "{from}");
        for to in all.iter().filter(|t| **t != from) {
            let (there, back) = (format!("2-{from}.{to}"), format!("3-{to}.{from}"));
            for (a, b) in [(&first, &there), (&there, &back)] {
                let o = run(&d, &["convert", a, "-o", b, "--strict"]);
                assert!(o.status.success(), "{from} -> {to}: {}", String::from_utf8_lossy(&o.stderr));
            }
            if from != "bib" {
                assert_eq!(read(&d, &first), read(&d, &back), "{from} -> {to}");
            }
        }
    }
}
