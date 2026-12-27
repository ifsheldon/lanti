//! `lib file` end to end (spec 16): a reference file looked into, converted, its keys and fields
//! changed, without a project.

use super::library::{project, put};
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

/// Several at once on one file: each read it, changed its own entry and wrote the whole, and all but
/// one's change was gone though each said `changed`. The same with `-o` naming the file itself.
#[test]
fn edits_at_once_all_stay() {
    let text: String = (0..8).map(|i| format!("@article{{k{i}, title = {{T}}}}\n")).collect();
    let (d, ..) = folder("at-once", &[("a.bib", &text), ("b.bib", &text)]);
    std::thread::scope(|s| {
        for i in 0..8 {
            let d = &d;
            s.spawn(move || assert!(run(d, &["edit", "a.bib", &format!("k{i}"), "--set", "year=2020"]).status.success()));
            s.spawn(move || assert!(run(d, &["edit", "b.bib", &format!("k{i}"), "--set", "year=2020", "-o", "./b.bib", "--force"]).status.success()));
        }
    });
    for f in ["a.bib", "b.bib"] {
        assert_eq!(read(&d, f).matches("2020").count(), 8, "{}", read(&d, f));
    }
}

/// An item's `ref.bib` is changed as any `.bib`; another `.bib` in its folder is an attachment.
#[test]
fn an_attachment_is_never_edited() {
    let (_, p, _) = folder("attached", &[]);
    let entry = "@article{k1,\n  title = {T},\n}\n";
    put(&p, "refs/k1", &[("ref.bib", entry), ("more.bib", entry)]);
    let edit = |f: &str| run(&p, &["edit", f, "k1", "--set", "year=2017"]).status.code();
    assert_eq!((edit("refs/k1/ref.bib"), edit("refs/k1/more.bib")), (Some(0), Some(2)));
    assert_eq!(read(&p, "refs/k1/more.bib"), entry);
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

/// An entry without a key isn't one whose key is its first field.
#[test]
fn an_entry_without_a_key_is_told() {
    let (d, ..) = folder("no-key", &[("a.bib", "@book{title=\"Foo\", year=2020}\n@book{a, title = {A}}\n")]);
    let (v, _) = json(&d, &["show", "a.bib"]);
    assert_eq!((v["unread"][0]["line"].as_u64(), v["unread"].as_array().map(Vec::len)), (Some(1), Some(1)), "{v}");
}

/// 200,000 fields in one entry, 2 MB, took over half a minute to read: more than any has are told.
#[test]
fn an_entry_with_thousands_of_fields_is_told() {
    let many: String = (0..2_000).map(|i| format!(", f{i} = 1")).collect();
    let (d, ..) = folder("many-fields", &[("a.bib", &format!("@misc{{a{many}}}\n@book{{b, title = {{B}}}}\n"))]);
    let (v, _) = json(&d, &["show", "a.bib"]);
    assert_eq!((v["unread"].as_array().map(Vec::len), v["unread"][0]["line"].as_u64()), (Some(1), Some(1)), "{v}");
}

/// A record that says its DOI in two places is one entry.
#[test]
fn an_identifier_given_twice_converts() {
    let (d, ..) = folder("twice", &[("a.json", r#"[{"type": "article-journal", "id": "a", "title": "Doubled", "DOI": "10.1234/x", "note": "DOI: 10.1234/x\nDOI: 10.9/other"}]"#)]);
    let (v, code) = json(&d, &["convert", "a.json", "--to", "bibtex", "--strict"]);
    let bib = v["text"].as_str().unwrap();
    assert!(code == 0 && bib.contains("doi = {10.1234/x}") && bib.contains("note = {DOI: 10.9/other}"), "{v}");
}

/// What an entry's `crossref` names is one thing however it is looked for: without case, and the
/// first of two.
#[test]
fn crossref_finds_one_entry_everywhere() {
    let bib = "@inproceedings{a, title = {T}, crossref = {Proc2020}}\n@proceedings{proc2020, title = {P}, year = 2001}\n";
    let (d, ..) = folder("crossref", &[("a.bib", bib), ("two.bib", &format!("{bib}@proceedings{{PROC2020, title = {{Q}}, year = 2002}}\n"))]);
    assert_eq!(run(&d, &["edit", "a.bib", "--delete", "proc2020"]).status.code(), Some(2));
    assert!(run(&d, &["rekey", "a.bib", "--key", "proc2020=newkey"]).status.success());
    assert_eq!(read(&d, "a.bib"), bib.replace("Proc2020", "newkey").replace("proc2020", "newkey"));
    let (v, _) = json(&d, &["convert", "two.bib", "--to", "csl-json"]);
    let items: Value = serde_json::from_str(v["text"].as_str().unwrap()).unwrap();
    assert_eq!((&items[0]["container-title"], &items[0]["issued"]["date-parts"][0][0]), (&json!("P"), &json!(2001)), "{v}");
}

/// The `and` between two short names is most of their letters, and is no name that got lost.
#[test]
fn short_names_are_kept() {
    let (d, ..) = folder("short-names", &[("a.bib", "@article{a, title = {T}, author = {张, 三 and 李, 四}}\n")]);
    let (v, code) = json(&d, &["convert", "a.bib", "--to", "ris", "--strict"]);
    assert!(code == 0 && v["text"].as_str().is_some_and(|t| t.contains("AU  - 李, 四")), "{v}");
}

/// A macro made of another is their text, and a name's accent isn't a particle.
#[test]
fn macros_and_accents_read() {
    let bib = "@string{a = \"Proceedings\"}\n@string{b = a # \" of Y\"}\n@inproceedings{k1, title = {T}, booktitle = b, year = 2001, author = {\\v{S}tefan Novak}}\n";
    let (d, p, root) = folder("macros", &[("a.bib", bib)]);
    let (v, _) = json(&d, &["convert", "a.bib", "--to", "ris", "--strict"]);
    let ris = v["text"].as_str().unwrap();
    assert!(ris.contains("  - Proceedings of Y\r\n") && ris.contains("AU  - Novak, Štefan\r\n"), "{v}");
    // One may be the key a `crossref` names.
    std::fs::write(d.join("named.bib"), "@string{c = \"k3\"}\n@inproceedings{k2, title = {U}, crossref = c}\n@proceedings{k3, title = {P}, year = 2002}\n").unwrap();
    let o = Command::new(crate::common::bin()).args(["lib", "add"]).args([d.join("a.bib"), d.join("named.bib")]).current_dir(&p).env("RUNE_DIRS_ROOT", &root).env("LANTI_NET_FAKE", &d).output().unwrap();
    assert!(o.status.success() && read(&p, "refs/k1/ref.bib").contains("booktitle = {Proceedings of Y}") && read(&p, "refs/k2/ref.bib").contains("year = {2002}"));
    // One of 1 MB in 3,000 entries was 3 GB: a very long one stays a name.
    std::fs::write(d.join("long.bib"), format!("@string{{s = {{{}}}}}\n@misc{{a, title = s}}\n", "x".repeat(5000))).unwrap();
    let (v, _) = json(&d, &["convert", "long.bib", "--to", "ris"]);
    assert!(v["text"].as_str().is_some_and(|t| t.contains("TI  - s\r\n")), "{v}");
}

/// The bytes that change are those of the field: a CRLF file stays one, and the file its links'.
#[test]
fn an_edit_keeps_line_ends_and_links() {
    let (d, ..) = folder("bytes", &[("a.bib", "@book{a,\r\n  title = {A},\r\n}\r\n")]);
    std::fs::hard_link(d.join("a.bib"), d.join("same.bib")).unwrap();
    assert!(run(&d, &["edit", "a.bib", "a", "--set", "note=one\ntwo"]).status.success());
    let text = "@book{a,\r\n  title = {A},\r\n  note = {one\r\ntwo},\r\n}\r\n";
    assert_eq!(read(&d, "a.bib"), text);
    #[cfg(unix)]
    {
        assert_eq!(read(&d, "same.bib"), text);
        std::os::unix::fs::symlink("later.ris", d.join("link.ris")).unwrap();
        assert!(run(&d, &["convert", "a.bib", "-o", "link.ris", "--force"]).status.success());
        assert!(d.join("later.ris").is_file() && d.join("link.ris").is_symlink());
    }
}

/// `<` is a character of a DOI and of a formula, not only a tag's start; and a tag is one whatever
/// its name.
#[test]
fn what_is_between_angle_brackets_stays() {
    let doi = "10.1002/(SICI)1097-0258(19980815)17:15<1661::AID-SIM968>3.0.CO;2-2";
    let ris = format!("TY  - JOUR\r\nTI  - A <inf>model</inf> for p<0.05 and q>3, a<b>c\r\nPY  - 1998\r\nDO  - {doi}\r\nER  - \r\n");
    let (d, ..) = folder("angle", &[("a.ris", &ris)]);
    let (v, _) = json(&d, &["convert", "a.ris", "--to", "csl-json", "--strict"]);
    let items: Value = serde_json::from_str(v["text"].as_str().unwrap()).unwrap();
    assert_eq!((&items[0]["DOI"], &items[0]["title"]), (&json!(doi), &json!("A model for p<0.05 and q>3, a<b>c")), "{v}");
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
    // RIS has a tag for the day a web page was read; it isn't the page's volume.
    std::fs::write(d.join("e.bib"), "@online{e, title = {E}, url = {https://a.b}, urldate = {2020-01-02}}\n").unwrap();
    let (v, _) = json(&d, &["convert", "e.bib", "--to", "ris", "--strict"]);
    assert!(v["text"].as_str().is_some_and(|t| t.contains("Y2  - 2020/01/02/") && !t.contains("VL  - ")), "{v}");
    // A program's version is its version in all three that have a place for it, and in BibTeX again.
    std::fs::write(d.join("v.bib"), "@software{v, title = {V}, version = {2.4.1}}\n").unwrap();
    for to in ["ris", "json", "xml"] {
        let as_other = format!("v.{to}");
        assert!(run(&d, &["convert", "v.bib", "-o", &as_other, "--strict"]).status.success(), "{to}");
        let (v, _) = json(&d, &["convert", &as_other, "--to", "bibtex"]);
        assert!(v["text"].as_str().is_some_and(|t| t.contains("@software{") && t.contains("version = {2.4.1}")), "{to}: {v}");
    }
    // Nor is the 19 of `[19--?]` a year.
    std::fs::write(d.join("d.xml"), r#"<collection xmlns="http://www.loc.gov/MARC21/slim"><record><leader>01142cam a2200301 a 4500</leader><datafield tag="245" ind1="1" ind2="0"><subfield code="a">T</subfield></datafield><datafield tag="260" ind1=" " ind2=" "><subfield code="c">[19--?]</subfield></datafield></record></collection>"#).unwrap();
    let (v, code) = json(&d, &["convert", "d.xml", "--strict"]);
    assert_eq!((&v["lost"][0]["field"], code), (&json!("date"), 1), "{v}");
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
    assert_eq!((lost, code), (vec![("comment", "My bibliography"), ("comment", "the one everyone cites"), ("comment", "See nips17 in the proceedings.")], 1), "{v}");
    assert!(!d.join("a.ris").exists());
    // `crossref` isn't lost: the paper has its volume's editor written into it.
    let (v, _) = json(&d, &["convert", "a.bib", "--to", "ris"]);
    let text = v["text"].as_str().unwrap();
    // Nor is a field BibTeX itself has no name for, which an entry from Zotero keeps.
    assert!(text.matches("Guyon, Isabelle").count() == 2 && text.contains("QA76.87"), "{v}");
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
