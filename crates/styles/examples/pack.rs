//! Makes `styles.pack` (`src/pack.rs` says what is in it) and `journals.br` (`src/abbreviations.rs`) of checkouts of the projects the files
//! come from. `scripts/styles.sh` gets them and runs this.
//!
//!     cargo run --release -p lanti-styles --example pack -- STYLES CHINESE LOCALES JOURNALS OUT FROM [words]
//!
//! JOURNALS is Zotero's `abbreviations.json`, OUT the folder to write to. With `words` the short forms
//! of single words go in too.

#![expect(clippy::unwrap_used, clippy::panic, clippy::string_slice, clippy::print_stdout, reason = "a tool of ours, run by hand on known files: what is wrong with them stops it")]

use std::collections::{BTreeMap, HashSet};
use std::fmt::Write as _;
use std::hash::{DefaultHasher, Hash as _, Hasher as _};
use std::path::{Path, PathBuf};

const MAGIC: &[u8] = b"lanti styles 1\n";
/// Styles a block holds, before it is compressed. In blocks a quarter as long the pack is 1.5 times
/// as big, in ones four times as long a fifth smaller, and a style then takes 15 ms to get.
const BLOCK: usize = 1 << 20;
/// Locales are few and one is always wanted with English: in smaller blocks, English first.
const LOCALES: usize = 1 << 18;

struct Style {
    line: String,
    text: String,
    dependent: bool,
}

fn files(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut all: Vec<PathBuf> = std::fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())).map(|e| e.unwrap().path()).collect();
    all.sort();
    for p in all {
        if p.is_dir() {
            files(&p, out);
        } else if p.extension().is_some_and(|e| e == "csl") {
            out.push(p);
        }
    }
}

fn style(path: &Path) -> Style {
    let text = std::fs::read_to_string(path).unwrap();
    let doc = roxmltree::Document::parse(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let root = doc.root_element();
    let info = root.children().find(|n| n.has_tag_name((root.tag_name().namespace().unwrap(), "info"))).unwrap();
    let named = |name: &str| info.children().filter(|n| n.tag_name().name() == name).collect::<Vec<_>>();
    let one = |name: &str| named(name).first().and_then(roxmltree::Node::text).unwrap_or_default().split_whitespace().collect::<Vec<_>>().join(" ");
    let last = |s: &str| s.trim_end_matches('/').rsplit('/').next().unwrap().to_owned();
    // Its file's name, which is its id's end but for the letters' case.
    let id = path.file_stem().unwrap().to_str().unwrap().to_owned();
    if !last(&one("id")).eq_ignore_ascii_case(&id) {
        println!("{id}: its id is {}", one("id"));
    }
    let category = |attribute: &str| named("category").iter().filter_map(|n| n.attribute(attribute)).map(str::to_owned).collect::<Vec<_>>();
    let parent = named("link").iter().find(|n| n.attribute("rel") == Some("independent-parent")).and_then(|n| n.attribute("href")).map(last);
    let day: String = one("updated").chars().take(10).collect();
    let (kind, locale) = (category("citation-format").first().cloned().unwrap_or_default(), root.attribute("default-locale").unwrap_or_default().to_owned());
    let line = [id, one("title"), one("title-short"), kind, category("field").join(","), locale, day].join("\t");
    let dependent = parent.is_some();
    Style { line: parent.map_or_else(|| line.clone(), |p| format!("{line}\t{p}")), text, dependent }
}

/// The texts in an order that has alike ones together: each is followed by the one with most of
/// its lines, by 32 hashes of them.
fn alike(texts: &[&str]) -> Vec<usize> {
    let sign = |t: &str| {
        let lines: HashSet<&str> = t.lines().map(str::trim).filter(|l| l.len() > 12).collect();
        let mut least = [u64::MAX; 32];
        #[expect(clippy::iter_over_hash_type, reason = "the least of them is the same in any order")]
        for l in lines {
            for (k, slot) in least.iter_mut().enumerate() {
                let mut h = DefaultHasher::new();
                (k, l).hash(&mut h);
                *slot = h.finish().min(*slot);
            }
        }
        least
    };
    let signs: Vec<[u64; 32]> = texts.iter().map(|t| sign(t)).collect();
    let mut left: Vec<usize> = (0..texts.len()).collect();
    let mut out = Vec::new();
    let mut at = 0;
    while !left.is_empty() {
        let now = left.remove(at);
        out.push(now);
        let same = |i: usize| signs[i].iter().zip(&signs[now]).filter(|(a, b)| a == b).count();
        at = left.iter().enumerate().max_by_key(|(n, i)| (same(**i), std::cmp::Reverse(*n))).map_or(0, |(n, _)| n);
    }
    out
}

fn pack(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let params = brotli::enc::BrotliEncoderParams { quality: 11, lgwin: 24, size_hint: bytes.len(), ..Default::default() };
    brotli::BrotliCompress(&mut &bytes[..], &mut out, &params).unwrap();
    let mut back = Vec::new();
    brotli::BrotliDecompress(&mut &out[..], &mut back).unwrap();
    assert_eq!(back, bytes);
    out
}

/// Things put after each other into blocks.
#[derive(Default)]
struct Blocks {
    all: Vec<Vec<u8>>,
}

impl Blocks {
    /// Where it is: block, start, length.
    fn put(&mut self, text: &str, size: usize) -> String {
        if self.all.last().is_none_or(|b| b.len() + text.len() > size) {
            self.all.push(Vec::new());
        }
        let block = self.all.last_mut().unwrap();
        let start = block.len();
        block.extend_from_slice(text.as_bytes());
        format!("{}\t{start}\t{}", self.all.len() - 1, text.len())
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [styles, chinese, locales, journals, out, from, more @ ..] = args.as_slice() else { panic!("see the first lines of this file") };
    let mut index = format!("V\t{from}\n");
    let mut blocks = Blocks::default();

    let mut langs: Vec<PathBuf> = std::fs::read_dir(locales).unwrap().map(|e| e.unwrap().path()).filter(|p| p.extension().is_some_and(|e| e == "xml")).collect();
    let lang = |p: &Path| p.file_stem().unwrap().to_str().unwrap().strip_prefix("locales-").unwrap().to_owned();
    // The ones asked for most with the first.
    let rank = |p: &Path| ["en-US", "zh-CN", "en-GB", "zh-TW", "de-DE", "fr-FR", "es-ES", "ja-JP"].iter().position(|l| *l == lang(p)).unwrap_or(99);
    langs.sort_by_key(|p| (rank(p), lang(p)));
    let mut places = String::new();
    for p in &langs {
        writeln!(places, "L\t{}\t{}", lang(p), blocks.put(&std::fs::read_to_string(p).unwrap(), LOCALES)).unwrap();
    }

    let table: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(journals).unwrap()).unwrap();
    let mut lines = String::new();
    let lists = [("container-title", ""), ("container-title-word", "~")];
    for (list, mark) in lists.into_iter().take(if more == ["words"] { 2 } else { 1 }) {
        let sorted: BTreeMap<&String, &str> = table["default"][list].as_object().unwrap().iter().map(|(k, v)| (k, v.as_str().unwrap())).collect();
        for (long, short) in sorted {
            assert!(!long.contains(['\t', '\n']) && !short.contains(['\t', '\n']));
            writeln!(lines, "{mark}{long}\t{short}").unwrap();
        }
    }
    let journals = pack(lines.as_bytes());
    println!("journals: {} bytes", journals.len());
    std::fs::write(Path::new(out).join("journals.br"), journals).unwrap();
    // The next text starts a block of its own.
    blocks.all.push(Vec::new());

    let mut paths = Vec::new();
    files(Path::new(styles), &mut paths);
    files(&Path::new(chinese).join("src"), &mut paths);
    let all: Vec<Style> = paths.iter().map(|p| style(p)).collect();
    let texts: Vec<&str> = all.iter().filter(|s| !s.dependent).map(|s| s.text.as_str()).collect();
    let whole: Vec<&Style> = all.iter().filter(|s| !s.dependent).collect();
    let renamed: BTreeMap<String, String> = serde_json::from_str(&std::fs::read_to_string(Path::new(styles).join("renamed-styles.json")).unwrap()).unwrap();
    for (old, new) in renamed {
        writeln!(places, "R\t{old}\t{new}").unwrap();
    }
    let mut lines = Vec::new();
    for i in alike(&texts) {
        lines.push(format!("S\t{}\t{}", whole[i].line, blocks.put(texts[i], BLOCK)));
    }
    lines.extend(all.iter().filter(|s| s.dependent).map(|s| format!("D\t{}", s.line)));
    // By id, which is what compresses best too.
    lines.sort_by(|a, b| a[2..].cmp(&b[2..]));

    let packed: Vec<Vec<u8>> = std::thread::scope(|s| {
        #[expect(clippy::needless_collect, reason = "all of them start before the first is waited for")]
        let threads: Vec<_> = blocks.all.chunks(blocks.all.len().div_ceil(8)).map(|c| s.spawn(move || c.iter().map(|b| pack(b)).collect::<Vec<_>>())).collect();
        threads.into_iter().flat_map(|t| t.join().unwrap()).collect()
    });
    let mut at = 0;
    for b in &packed {
        writeln!(index, "B\t{at}\t{}", b.len()).unwrap();
        at += b.len();
    }
    index.push_str(&places);
    index.push_str(&lines.join("\n"));
    let index_packed = pack(index.as_bytes());
    let mut file = MAGIC.to_vec();
    file.extend(u32::try_from(index_packed.len()).unwrap().to_le_bytes());
    file.extend(&index_packed);
    file.extend(packed.concat());
    std::fs::write(Path::new(out).join("styles.pack"), &file).unwrap();
    println!("{} styles, {} others' names, {} locales: {} bytes, {} of them the index ({} unpacked)", texts.len(), all.len() - texts.len(), langs.len(), file.len(), index_packed.len(), index.len());
}
