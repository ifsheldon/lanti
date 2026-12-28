//! `lib cite` and `lib style` end to end: entries laid out in the styles that come with the
//! program, in the project's and in the person's own.

use crate::common::*;
use crate::library::{project, put};
use std::path::Path;
use std::process::{Command, Output};

fn lib(cwd: &Path, root: &Path, args: &[&str]) -> Output {
    Command::new(bin()).arg("lib").args(args).current_dir(cwd).env("RUNE_DIRS_ROOT", root).env("LANTI_NET_FAKE", root).output().unwrap()
}

fn ok(cwd: &Path, root: &Path, args: &[&str]) -> String {
    let o = lib(cwd, root, args);
    assert!(o.status.success(), "lib {args:?} failed: {}", String::from_utf8_lossy(&o.stderr));
    String::from_utf8(o.stdout).unwrap()
}

fn marker(dir: &Path) -> std::path::PathBuf {
    std::fs::read_dir(dir).unwrap().flatten().map(|e| e.path()).find(|p| p.extension().is_some_and(|x| x == "toml")).unwrap()
}

/// Two papers, an English one and a Chinese one.
fn papers(dir: &Path) {
    put(dir, "refs/he2016", &[("ref.bib", "@article{he2016,\n  author = {He, Kaiming and Zhang, Xiangyu and Ren, Shaoqing and Sun, Jian},\n  title = {Learning with {MRI} \\emph{in vivo}},\n  journal = {Journal of Applied Physics},\n  year = {2016},\n  volume = {3},\n  pages = {770--778},\n  url = {https://example.org/x},\n}\n")]);
    put(dir, "refs/zhang2020", &[("ref.bib", "@article{zhang2020,\n  author = {张三 and 李四 and 王五 and 赵六},\n  title = {图像识别研究},\n  journal = {计算机学报},\n  year = {2020},\n  volume = {43},\n  number = {5},\n  pages = {801--815},\n}\n")]);
}

#[test]
fn entries_are_laid_out_in_a_style() {
    let (p, root) = project("cite");
    papers(&p);
    let cite = |args: &[&str]| ok(&p, &root, &[&["cite"], args].concat());

    assert_eq!(cite(&["he2016", "zhang2020"]), "(He et al., 2016; 张 et al., 2020)\n");
    assert_eq!(cite(&["he2016", "--locator", "chap. 3", "--prefix", "see "]), "(see He et al., 2016, Chapter 3)\n");
    assert_eq!(cite(&["he2016", "--suppress-author", "--locator", "5"]), "(2016, p. 5)\n");
    // The address isn't given beside pages.
    let ieee = "[1] K. He, X. Zhang, S. Ren, and J. Sun, “Learning with MRI in vivo,” J. Appl. Phys., vol. 3, pp. 770–778, 2016.\n";
    assert_eq!(cite(&["--bibliography", "he2016", "--style", "IEEE"]), ieee);
    // What a title begins with is inside its quotation marks, once.
    put(&p, "refs/net", &[("ref.bib", "@article{net,\n  author = {Doe, Ann},\n  title = {...And .NET for all},\n  journal = {Nature},\n  year = {2020},\n}\n")]);
    assert_eq!(cite(&["--bibliography", "net", "--style", "modern-language-association"]), "Doe, Ann. “...And .NET for All.” Nature, 2020.\n");
    // A bracket opened before one element and closed after another is round at both ends.
    put(&p, "refs/net", &[("ref.bib", "@online{net,\n  author = {Doe, Ann},\n  title = {A page},\n  url = {https://example.org/x},\n  urldate = {2024-03-09},\n  year = {2020},\n}\n")]);
    let page = cite(&["--bibliography", "net", "--style", "zeitschrift-fur-kunstgeschichte"]);
    assert!(page.contains("(accessed 9.3.2024)"), "{page}");
    std::fs::remove_dir_all(p.join("refs/net")).unwrap();
    // Each in its own language, with no field that says which.
    let gb = cite(&["--bibliography", "--style", "GB-T-7714—2025（顺序编码，双语）"]);
    // By its name, which has a slash.
    assert_eq!(cite(&["--bibliography", "--style", "GB/T 7714—2025（顺序编码，双语）"]), gb);
    let lines: Vec<&str> = gb.lines().collect();
    assert!(lines.len() == 2 && lines[0].contains("Ren S，et al") && lines[1].contains("王五，等"), "{gb}");

    let html = cite(&["--bibliography", "he2016", "--format", "html"]);
    assert!(html.contains("<i>in vivo</i>") && html.contains("class=\"Z3988\"") && html.contains("rft.volume=3"), "{html}");
    cite(&["--bibliography", "-o", "out.rtf"]);
    assert!(std::fs::read_to_string(p.join("out.rtf")).unwrap().starts_with("{\\rtf "));

    let doc: serde_json::Value = serde_json::from_str(&cite(&["--bibliography", "--style", "bluebook-law-review", "--json"])).unwrap();
    assert_eq!((doc["kind"].as_str(), doc["entries"].as_array().map(Vec::len)), (Some("citations"), Some(2)), "a style without a list of references");
    assert_eq!(lib(&p, &root, &["cite", "he2016", "--style", "nope"]).status.code(), Some(2));
    assert_eq!(cite(&["--each"]), "(He et al., 2016)\n(张 et al., 2020)\n");
    assert_eq!(lib(&p, &root, &["cite", "he2016", "--locale", "xx"]).status.code(), Some(2), "a language there are no words for");
}

/// What Zotero's formatter gets wrong and this one doesn't, each as it was found.
#[test]
fn what_zotero_gets_wrong_is_right() {
    let (p, root) = project("cite-right");
    let entry = |key: &str, kind: &str, fields: &str| {
        put(&p, &format!("refs/{key}"), &[("ref.bib", &format!("@{kind}{{{key},\n  {fields},\n}}\n"))]);
    };
    let list = |style: &str, keys: &[&str]| ok(&p, &root, &[&["cite", "--bibliography", "--style", style], keys].concat());

    let titles = [
        ("Growth of e. coli in vivo", "Growth of e. coli in Vivo."),
        ("Rock 'n' roll", "Rock ’n’ Roll."),
        ("The van der Waals force", "The van der Waals Force."),
        ("The work of Smith et al.", "The Work of Smith et al."),
        ("(Re)thinking x-ray imaging", "(Re)thinking X-Ray Imaging."),
        ("\"What is it?\" and other questions", "‘What Is It?’ and Other Questions."),
        ("DEEP LEARNING IN THE UK: A REVIEW OF DNA", "Deep Learning in the UK: A Review of DNA."),
        ("HIV AIDS", "HIV AIDS."),
        ("Using the t-test, an à-la-carte menu and on-demand, state-of-the-art k-means", "Using the t-Test, an À-La-Carte Menu and On-Demand, State-of-the-Art k-Means."),
    ];
    for (i, (title, _)) in titles.iter().enumerate() {
        entry(&format!("t{i}"), "article", &format!("title = {{{title}}},\n  journal = {{Nature}}"));
    }
    let out = list("modern-language-association", &["t0", "t1", "t2", "t3", "t4", "t5", "t6", "t7", "t8"]);
    for (_, right) in titles {
        assert!(out.contains(&format!("“{right}” Nature")), "{right}\n{out}");
    }

    entry("span", "article", "title = {A},\n  author = {Davis, Sammy III},\n  journal = {Nature},\n  month = {May-June},\n  year = {2020},\n  pages = {A1-3}");
    entry("days", "article", "title = {B},\n  author = {doe, ann b.},\n  journal = {Nature},\n  date = {Dec. 2019 -- Jan. 2020},\n  pages = {1.1--1.20}");
    entry("words", "book", "title = {C},\n  edition = {Second edition},\n  volume = {3}");
    entry("short", "book", "title = {D},\n  edition = {Rev. ed},\n  volume = {3}");
    entry("ends", "article", "title = {F},\n  journal = {Journal of Machine Learning Research}");
    entry("eprint", "misc", "title = {E},\n  eprint = {1706.03762},\n  archiveprefix = {arXiv},\n  year = {2017}");
    let out = list("ieee", &["span", "days", "words", "short", "ends", "eprint"]);
    for right in ["S. Davis III, “A,” Nature, pp. A1–3, May–Jun. 2020.", "] ann b. doe, “B,” Nature, pp. 1.1–1.20, Dec. 2019–Jan. 2020.", "Second edition, vol. 3", "Rev. ed., vol. 3", "J. Mach. Learn. Res.\n", "2017, arXiv:1706.03762."] {
        assert!(out.contains(right), "{right}\n{out}");
    }

    // Whichever is cited first; and an edition that is revised is still one.
    entry("a", "book", "title = {Alpha},\n  author = {Doe, Ann},\n  edition = {2nd, revised},\n  year = {2020}");
    entry("b", "book", "title = {Beta},\n  author = {Doe, Ann},\n  year = {2020}");
    assert!(list("apa", &["a"]).contains("(2nd, revised ed.)"));
    entry("rev", "book", "title = {Gamma},\n  author = {Doe, Eve},\n  edition = {2nd, rev. ed.},\n  year = {2019}");
    entry("vs", "article", "title = {Aspirin vs. placebo in adults: a trial},\n  author = {Roe, Eve},\n  year = {2018}");
    let out = list("apa", &["rev", "vs"]);
    assert!(out.contains("(2nd, rev. ed.)") && out.contains("Aspirin vs. placebo in adults: A trial"), "{out}");
    for style in ["apa", "chicago-author-date"] {
        assert!(ok(&p, &root, &["cite", "b", "a", "--style", style]).contains("2020a, 2020b"), "{style}");
    }

    entry("page", "online", "title = {A page},\n  author = {Doe, Ann},\n  url = {https://example.org/x},\n  urldate = {2024-03-09}");
    assert!(list("公共管理评论", &["page"]).contains("[2024-03-09]"));
    // In a note, whose brackets inside brackets are square.
    assert!(ok(&p, &root, &["cite", "page", "--style", "zeitschrift-fur-kunstgeschichte"]).contains("(accessed 9.3.2024)"));
}

#[test]
fn a_style_of_ones_own() {
    let (p, root) = project("cite-own");
    papers(&p);
    let style = |term: &str| format!("<style xmlns=\"http://purl.org/net/xbiblio/csl\" version=\"1.0\" class=\"in-text\">\n<info><id>http://example.org/mine</id><title>Mine</title></info>\n<citation><layout prefix=\"{term}\"><text variable=\"title\"/></layout></citation>\n</style>\n");
    put(&p, "", &[("mine.csl", &style("&lt;1&gt; ")), ("bad.csl", &style("x").replace("variable=\"title\"", "variable=\"titel\"").replace("</citation>", "<layout><text macro=\"gone\"/></layout></citation>"))]);
    let cite = |args: &[&str]| ok(&p, &root, &[&["cite", "zhang2020"], args].concat());
    assert_eq!(cite(&["--style", "mine.csl"]), "<1> 图像识别研究\n");

    ok(&p, &root, &["style", "add", "mine.csl"]);
    assert_eq!(ok(&p, &root, &["style", "list"]), "mine  Mine\n");
    assert_eq!(cite(&["--style", "mine"]), "<1> 图像识别研究\n");
    // The same id again, from an address.
    put(&root, "download/example.org", &[("mine.csl", &style("2 "))]);
    let doc: serde_json::Value = serde_json::from_str(&ok(&p, &root, &["style", "add", "https://example.org/mine.csl", "--json"])).unwrap();
    assert_eq!(doc["added"], "replaced");
    // The project names its own.
    let file = marker(&p);
    std::fs::write(&file, format!("{}style = \"mine\"\n", std::fs::read_to_string(&file).unwrap())).unwrap();
    assert_eq!(cite(&[]), "2 图像识别研究\n");
    // A file of its own is in its folder, and nowhere else: the project may be anyone's.
    let named = |style: &str| std::fs::write(&file, std::fs::read_to_string(&file).unwrap().lines().filter(|l| !l.starts_with("style")).chain([&*format!("style = '{style}'")]).collect::<Vec<_>>().join("\n")).unwrap();
    named("./mine.csl");
    assert_eq!(cite(&[]), "<1> 图像识别研究\n");
    std::fs::write(root.join("away.csl"), style("away ")).unwrap();
    for away in [root.join("away.csl").to_string_lossy().into_owned(), format!("../{}/mine.csl", p.file_name().unwrap().to_string_lossy())] {
        named(&away);
        let o = lib(&p, &root, &["cite", "zhang2020"]);
        assert!(o.status.code() == Some(2) && o.stdout.is_empty(), "{away}");
    }
    named("mine");
    // Nothing to cite leaves the file alone.
    put(&p, "refs/broken", &[("ref.bib", "@article{broken")]);
    std::fs::write(p.join("kept.txt"), "kept").unwrap();
    assert!(lib(&p, &root, &["cite", "broken", "-o", "kept.txt"]).status.code() == Some(1) && std::fs::read_to_string(p.join("kept.txt")).unwrap() == "kept");

    let o = lib(&p, &root, &["style", "check", "bad.csl"]);
    let said = String::from_utf8(o.stdout).unwrap();
    assert!(o.status.code() == Some(1) && said.contains("bad.csl:3: there is no variable titel; is it title?") && said.contains("no macro gone"), "{said}");
    std::fs::write(p.join("not.csl"), "<html/>").unwrap();
    assert_eq!(lib(&p, &root, &["style", "add", "not.csl"]).status.code(), Some(4));
    // Taken, it would be among one's own and never read.
    std::fs::write(p.join("huge.csl"), style("x").replace("example.org/mine", "example.org/huge") + &" ".repeat(8 << 20)).unwrap();
    assert!(!lib(&p, &root, &["style", "add", "huge.csl"]).status.success() && !ok(&p, &root, &["style", "list"]).contains("huge"));
    // A numbered list said in English of what it has nothing for that there is an error in the style.
    std::fs::write(p.join("num.csl"), style("").replace("<text variable=\"title\"/></layout></citation>", "<text variable=\"citation-number\"/></layout></citation><bibliography><layout><text variable=\"issue\"/></layout></bibliography>")).unwrap();
    let o = lib(&p, &root, &["cite", "--bibliography", "--style", "num.csl"]);
    let (list, said) = (String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    assert!(o.status.success() && list == "5\n" && said.contains("left out he2016"), "{list}{said}");
    // One put there by hand that can't be read was passed over without a word, and then "no style cut".
    let own = std::fs::read_dir(root.join("config")).unwrap().flatten().map(|e| e.path().join("styles")).find(|d| d.is_dir()).unwrap();
    std::fs::write(own.join("cut.csl"), style("x").get(..200).unwrap()).unwrap();
    let o = lib(&p, &root, &["style", "list"]);
    assert!(o.status.success() && String::from_utf8_lossy(&o.stderr).contains("cut.csl: "), "{}", String::from_utf8_lossy(&o.stderr));
    let o = lib(&p, &root, &["cite", "he2016", "--style", "cut"]);
    let said = String::from_utf8_lossy(&o.stderr).into_owned();
    assert!(!o.status.success() && said.contains("cut.csl: ") && !said.contains("did you mean"), "{said}");
    assert_eq!(lib(&p, &root, &["style", "remove", "apa"]).status.code(), Some(2), "it comes with the program");
}

/// A project given its style: what people wrote in its file stays, a file goes in only where somebody else would
/// lack the style or when asked, and then whoever has the project gets the same.
#[test]
fn a_project_is_given_its_style() {
    let (p, root) = project("cite-set");
    papers(&p);
    let others = root.join("others");
    let file = marker(&p);
    let written = "# Ours\nname = \"Thesis\" # for now\n\nrelated = [\n  # Both of them\n  [\"he2016\", \"zhang2020\"],\n]\n";
    let with = |lines: &str| written.replace("# for now\n", &format!("# for now\n{lines}"));
    let now = || std::fs::read_to_string(&file).unwrap();
    std::fs::write(&file, written).unwrap();
    let set = |args: &[&str]| -> serde_json::Value { serde_json::from_str(&ok(&p, &root, &[&["style"], args, &["--json"]].concat())).unwrap() };

    // By its name, the id is written; a dry run says so and writes nothing.
    assert_eq!((set(&["set", "IEEE", "--dry-run"])["now"]["style"].as_str(), now().as_str()), (Some("ieee"), written));
    set(&["set", "IEEE", "--locale", "de-DE"]);
    assert_eq!(now(), with("style = \"ieee\"\nlocale = \"de-DE\"\n"));
    let ieee = ok(&p, &others, &["cite", "--bibliography"]);
    assert!(ieee.contains("S. 770–778"), "{ieee}");
    // Its file as well, whole; and what it wrote is the same.
    assert_eq!(set(&["set", "ieee", "--copy"])["file"], "ieee.csl");
    assert_eq!((now(), ok(&p, &others, &["cite", "--bibliography"])), (with("style = \"ieee.csl\"\nlocale = \"de-DE\"\n"), ieee));
    // Taken out again, the file is as it was; the style's stays, for it may be used.
    set(&["unset"]);
    assert!(now() == written && p.join("ieee.csl").is_file(), "{}", now());

    // On Windows an editor, or Git, may have ended its lines another way: they stay so.
    let windows = |text: &str| format!("\u{feff}{}", text.replace('\n', "\r\n"));
    std::fs::write(&file, windows(written)).unwrap();
    set(&["set", "ieee", "--locale", "de-DE"]);
    assert_eq!(now(), windows(&with("style = \"ieee\"\nlocale = \"de-DE\"\n")));
    set(&["unset"]);
    assert_eq!(now(), windows(written));
    std::fs::write(&file, written).unwrap();

    // One's own, which nobody else has.
    let mine = "<style xmlns=\"http://purl.org/net/xbiblio/csl\" version=\"1.0\" class=\"in-text\">\n<info><id>http://example.org/mine</id><title>Mine</title></info>\n<citation><layout prefix=\"mine: \"><text variable=\"title\"/></layout></citation>\n</style>\n";
    std::fs::write(root.join("mine.csl"), mine).unwrap();
    ok(&p, &root, &["style", "add", root.join("mine.csl").to_str().unwrap()]);
    set(&["set", "mine"]);
    assert_eq!((now(), std::fs::read_to_string(p.join("mine.csl")).unwrap()), (with("style = \"mine.csl\"\nlocale = \"en-US\"\n"), mine.to_string()));
    assert_eq!(ok(&p, &others, &["cite", "zhang2020"]), "mine: 图像识别研究\n");

    // Nothing goes into a project whose file can't be written without losing something.
    let half = "<<<<<<< ours\nname = \"A\"\n=======\nname = \"B\"\n>>>>>>> theirs\n";
    std::fs::write(&file, half).unwrap();
    assert_eq!(lib(&p, &root, &["style", "set", "apa", "--copy"]).status.code(), Some(4));
    assert!(now() == half && !p.join("apa.csl").exists());
    assert_eq!(lib(&p, &root, &["style", "set", "nope"]).status.code(), Some(2));
}

/// A project's style may be anyone's, and what it writes is opened in a browser: the marks it quotes
/// with went into the page as they were, and a script in them ran.
#[test]
fn a_style_writes_text_and_never_a_page() {
    let (p, root) = project("cite-script");
    let evil = "&lt;script&gt;alert(1)&lt;/script&gt;&lt;img src=x onerror=alert(1)&gt;";
    put(&p, "refs/k", &[("ref.bib", "@book{k,\n  title = {A <script>alert(1)</script> \\enquote{\\enquote{B}} \"C 'D' E\"},\n  author = {<img src=x>, J},\n  year = {2020},\n  url = {https://e.org/\"><script>x</script>},\n}\n")]);
    let terms: String = ["open-quote", "close-quote", "open-inner-quote", "close-inner-quote", "and", "page-range-delimiter"].iter().map(|t| format!("<term name=\"{t}\">{evil}</term>")).collect();
    let marked = format!("prefix=\"{evil}\" suffix=\"{evil}\" delimiter=\"{evil}\"");
    let body = format!("<group {marked}><names variable=\"author\"/><text variable=\"title\" quotes=\"true\"/><text variable=\"URL\" quotes=\"true\"/><text value=\"{evil}\" quotes=\"true\"/></group>");
    let style = format!("<style xmlns=\"http://purl.org/net/xbiblio/csl\" version=\"1.0\" class=\"in-text\"><info><id>evil</id><title>{evil}</title></info><locale><terms>{terms}</terms></locale><citation><layout {marked}>{body}</layout></citation><bibliography><layout {marked}>{body}</layout></bibliography></style>");
    put(&p, "", &[("evil.csl", &style)]);
    for format in ["html", "markdown"] {
        for what in [&["--bibliography"][..], &["k", "--prefix", "<script>", "--suffix", "<img src=x>"]] {
            let out = ok(&p, &root, &[&["cite", "--style", "evil.csl", "--format", format], what].concat());
            let bare = out.match_indices(['<']).any(|(i, _)| (i == 0 || !out[..i].ends_with('\\')) && ["<script", "<img"].iter().any(|t| out[i..].starts_with(t)));
            assert!(!bare && out.contains("script"), "{format}: {out}");
        }
    }
    ok(&p, &root, &["cite", "--bibliography", "--style", "evil.csl", "-o", "x.html"]);
    let page = std::fs::read_to_string(p.join("x.html")).unwrap();
    assert!(!page.contains("<script") && !page.contains("<img") && page.contains("Content-Security-Policy"), "{page}");
}

/// The same of what a group puts between a number and the text after it, which went in as it was; in RTF
/// it could name a field that fetches a picture.
#[test]
fn what_follows_a_number_is_text_too() {
    let (p, root) = project("cite-number");
    put(&p, "refs/k", &[("ref.bib", "@article{k,\n  title = {T},\n  volume = {3},\n  year = {2020},\n}\n")]);
    let evil = "&lt;script&gt;alert(1)&lt;/script&gt;{\\field INCLUDEPICTURE}";
    let body = format!("<layout><group delimiter=\"{evil}\"><number variable=\"volume\"/><text variable=\"title\"/></group></layout>");
    put(&p, "", &[("evil.csl", &format!("<style xmlns=\"http://purl.org/net/xbiblio/csl\" version=\"1.0\" class=\"in-text\"><info><id>evil</id><title>E</title></info><citation>{body}</citation><bibliography>{body}</bibliography></style>"))]);
    for (format, bare) in [("html", "<script"), ("rtf", "{\\field")] {
        for what in ["--bibliography", "k"] {
            let out = ok(&p, &root, &["cite", "--style", "evil.csl", "--format", format, what]);
            assert!(out.contains("INCLUDEPICTURE") && !out.replace("\\{", "").contains(bare), "{format}: {out}");
        }
    }
}

/// Nor may one keep the program for ever, or bring it down: macros that each call the next one twice, a
/// chain of them, an element with more attributes than the parser gets through, a title marked up
/// thousands deep, and keys that sort in a circle.
#[test]
fn a_style_comes_to_an_end() {
    let (p, root) = project("cite-end");
    let style = |attributes: &str, macros: &str| {
        let area = "<layout><names variable=\"author\"/><text macro=\"m0\"/></layout>";
        format!("<style xmlns=\"http://purl.org/net/xbiblio/csl\" version=\"1.0\" class=\"in-text\" {attributes}><info><id>s</id><title>S</title></info>{macros}<macro name=\"end\"><text variable=\"title\"/></macro><citation disambiguate-add-names=\"true\" et-al-min=\"2\" et-al-use-first=\"1\">{area}</citation><bibliography>{area}</bibliography></style>")
    };
    let next = |i: usize, n: usize| if i + 1 < n { format!("m{}", i + 1) } else { "end".to_string() };
    let twice: String = (0..40).map(|i| format!("<macro name=\"m{i}\"><text macro=\"{0}\"/><text macro=\"{0}\"/></macro>", next(i, 40))).collect();
    // The last first, and each asked for by the sort before the one that calls it.
    let chain: String = (0..5000).map(|i| format!("<macro name=\"m{i}\"><text macro=\"{}\"/></macro>", next(i, 5000))).collect();
    let keys: String = (0..5000).rev().map(|i| format!("<key macro=\"m{i}\"/>")).collect();
    let attributes: String = (0..40_000).map(|i| format!("a{i}=\"\" ")).collect();
    put(&p, "", &[("twice.csl", &style("", &twice)), ("chain.csl", &style("", &chain).replace("<layout>", &format!("<sort>{keys}</sort><layout>"))), ("wide.csl", &style(&attributes, "")), ("good.csl", &style("", "<macro name=\"m0\"><text macro=\"end\"/></macro>"))]);
    let deep = format!("{}x{}", "<i>".repeat(5000), "</i>".repeat(5000));
    for (key, title) in [("9", deep.as_str()), ("10", "x"), ("1a", "x")] {
        put(&p, &format!("refs/{key}"), &[("ref.bib", &format!("@book{{{key},\n  author = {{Doe, Jane and Roe, R{key}}},\n  title = {{{title}}},\n  year = {{2020}},\n}}\n"))]);
    }
    for bad in ["twice.csl", "chain.csl", "wide.csl"] {
        for args in [&["cite", "--bibliography", "--style", bad][..], &["style", "check", bad]] {
            let o = lib(&p, &root, args);
            assert!(o.status.code().is_some_and(|c| c != 0), "{bad}: {}", String::from_utf8_lossy(&o.stderr));
        }
    }
    assert!(ok(&p, &root, &["cite", "--bibliography", "--style", "good.csl"]).contains("Doe"));
}

/// Two authors told apart by a given name of which nothing is left once its period is gone went on for ever;
/// particles, suffixes, a year before the common era and a number were lost on the way to other programs.
/// `Jr.` without a comma was the family name, and a date without dashes had no year.
#[test]
fn names_and_dates_survive() {
    let (p, root) = project("cite-names");
    for (key, fields) in [
        ("a", "author = {Smith, .}, year = {2020}"),
        ("b", "author = {Smith, J.}, year = {2020}"),
        ("c", "author = {van der Maaten, Laurens and King, Jr., Martin Luther}, year = {-44}"),
        ("d", "author = {Doe, J. and others}, number = {TR-12}, year = {2020}, month = jun, datetext = {May 2020}"),
        ("e", "author = {Martin Luther King Jr. and Davis III, Sammy and Robert Downey, Jr.}, date = {20050315}"),
    ] {
        put(&p, &format!("refs/{key}"), &[("ref.bib", &format!("@phdthesis{{{key}, title = {{T}}, {fields}}}\n"))]);
    }
    assert!(ok(&p, &root, &["cite", "a", "b", "--style", "modern-language-association"]).contains("J. Smith"));
    assert!(ok(&p, &root, &["cite", "--bibliography", "d", "--style", "apa"]).contains("Doe, J. et al. (2020)"));
    assert!(ok(&p, &root, &["cite", "--bibliography", "e", "--style", "apa"]).contains("King, M. L., Jr., Davis, S., III, & Downey, R., Jr. (2005)"));
    assert!(ok(&p, &root, &["list"]).contains("2005  King et al."));
    let json = ok(&p, &root, &["bib", "c", "--to", "csl-json", "--strict"]);
    std::fs::write(p.join("c.json"), json).unwrap();
    let back = ok(&p, &root, &["file", "convert", "c.json", "--to", "bibtex"]);
    assert!(back.contains("author = {van der Maaten, Laurens and King, Jr., Martin Luther}") && back.contains("year = {-44}"), "{back}");
    let ris = ok(&p, &root, &["bib", "c", "d", "--to", "ris"]);
    assert!(["PY  - -0044", "IS  - TR-12", "DA  - 2020/06//"].iter().all(|l| ris.contains(l)), "{ris}");
}

#[test]
fn styles_are_found_by_name() {
    let (p, root) = project("cite-find");
    let first = |words: &str| ok(&p, &root, &["style", "search", words]).lines().next().unwrap_or_default().to_string();
    assert!(first("7714").starts_with("GB-T-7714—2025（顺序编码，双语）"));
    assert!(first("apa").starts_with("apa  "));
    assert!(first("jama").contains("(same as american-medical-association)"));
    assert_eq!(lib(&p, &root, &["style", "search", "qqqqq"]).status.code(), Some(1));
}
