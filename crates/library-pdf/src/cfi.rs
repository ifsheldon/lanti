//! Places in a book (EPUB) as other programs keep them (spec 7.4): an EPUB CFI names the steps from the
//! book's package down to a character of a chapter's document, `epubcfi(/6/14!/4/2,/1:0,/3:12)`. Here
//! a place is a chapter and which of its characters as it is laid out, which has more than is written (a
//! list's numbers) and less (what is hidden): the two are laid side by side.
//!
//! Read the way epub.js writes them, which Zotero's reader and many others are built on: an odd step is
//! the n-th piece of text among its siblings, where the standard counts the gaps between elements.

use crate::NoFonts;
use crate::book_marks::{BookText, Place, counts, settled};
use reader_core::Document;
use reader_format_epub::{EpubBook, Limits};
use ref_formats::html::unescape_html;
use roxmltree::{Node, NodeType, ParsingOptions};
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

/// A chapter with more elements and texts than this is taken for an attack.
const MOST_NODES: u32 = 2_000_000;

/// One that was read: a chapter, and two points of its document.
/// The longest name XHTML has for a character, and what is around it.
const LONGEST_NAME: usize = 33;
/// The field of a mark that is where another program has it, until the book is there.
pub const FIELD: &str = "cfi";
#[derive(Clone, Debug)]
pub struct Cfi {
    chapter: u32,
    start: Point,
    end: Point,
}

/// Steps from a chapter's root element, and how many UTF-16 units into the text they end at.
#[derive(Clone, Debug)]
struct Point {
    steps: Vec<usize>,
    offset: usize,
}

/// Without what is in brackets: names beside the numbers, for a program to check them by.
fn bare(s: &str) -> String {
    let (mut out, mut chars, mut inside) = (String::new(), s.chars(), false);
    while let Some(c) = chars.next() {
        match c {
            '^' => drop(chars.next()),
            '[' => inside = true,
            ']' => inside = false,
            c if !inside => out.push(c),
            _ => {}
        }
    }
    out
}

fn steps(s: &str) -> Option<Vec<usize>> {
    s.split('/').skip(1).map(|n| n.parse().ok()).collect()
}

impl Cfi {
    /// As the standard has it, or without `epubcfi(…)` around it.
    pub fn parse(s: &str) -> Option<Cfi> {
        let s = bare(s.trim());
        let s = s.strip_prefix("epubcfi(").and_then(|s| s.strip_suffix(')')).unwrap_or(&s);
        let (package, within) = s.split_once('!')?;
        let item = steps(package)?.last().copied().filter(|n| *n >= 2 && n % 2 == 0)?;
        let mut parts = within.split(',');
        let path = parts.next()?;
        let point = |rest: &str| {
            let (path, offset) = if rest.is_empty() { path.split_once(':') } else { rest.split_once(':') }.unwrap_or((if rest.is_empty() { path } else { rest }, "0"));
            let digits = offset.split(|c: char| !c.is_ascii_digit()).next()?;
            let mut all = if rest.is_empty() { Vec::new() } else { steps(within.split(',').next()?)? };
            all.extend(steps(path)?);
            Some(Point { steps: all, offset: digits.parse().ok()? })
        };
        let start = point(parts.next().unwrap_or(""))?;
        let end = match parts.next() {
            Some(end) => point(end)?,
            None => start.clone(),
        };
        Some(Cfi { chapter: u32::try_from(item / 2).ok()?, start, end })
    }

    /// The chapter it is in, from 1: whether or not the book is there.
    pub fn chapter(&self) -> u32 {
        self.chapter
    }
}

/// A chapter's document: what CFIs step through, and the characters that count of its text.
#[derive(Default)]
struct Source {
    elements: Vec<Element>,
    /// Each text, and how many characters are before it.
    texts: Vec<(usize, String)>,
    chars: Vec<char>,
}

#[derive(Default)]
struct Element {
    /// How many characters are before it.
    at: usize,
    elements: Vec<usize>,
    texts: Vec<usize>,
}

/// What Zotero's reader, like others, takes out before it counts.
fn is_left_out(n: Node) -> bool {
    matches!(n.tag_name().name(), "style" | "title") || (n.tag_name().name() == "link" && n.attribute("rel").is_some_and(|r| r.to_ascii_lowercase().contains("stylesheet")))
}

/// The names XHTML has for characters and XML hasn't (`&nbsp;`), as the characters.
fn without_names(xml: &str) -> String {
    let mut out = String::with_capacity(xml.len());
    let mut rest = xml;
    while let Some((before, from)) = rest.split_once('&') {
        out.push_str(before);
        // Not looked for to the end of the chapter: one of 2 MB with nothing but `&` took minutes.
        let name = from.bytes().take(LONGEST_NAME).position(|b| b == b';').and_then(|n| from.get(..n)).filter(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_alphanumeric()));
        rest = match name.filter(|n| !matches!(*n, "amp" | "lt" | "gt" | "quot" | "apos")).and_then(|n| from.get(n.len() + 1..).map(|after| (n, after))) {
            Some((name, after)) => {
                out.push_str(&unescape_html(&format!("&{name};")).replace('&', "&amp;"));
                after
            }
            None => {
                out.push('&');
                from
            }
        };
    }
    out.push_str(rest);
    out
}

impl Source {
    fn parse(xml: &str) -> Option<Source> {
        let options = || ParsingOptions { allow_dtd: true, nodes_limit: MOST_NODES, ..ParsingOptions::default() };
        let named;
        // What it names itself can be long, and said again and again: 107 KB came to more than there was
        // memory for. Hardly any book names anything.
        if xml.contains("<!ENTITY") {
            return None;
        }
        let doc = match roxmltree::Document::parse_with_options(xml, options()) {
            Ok(doc) => doc,
            Err(_) => {
                named = without_names(xml);
                roxmltree::Document::parse_with_options(&named, options()).ok()?
            }
        };
        let root = doc.root_element();
        let mut out = Source::default();
        // Each element with whether its text is read: that of the body, but for scripts.
        let mut seen: HashMap<roxmltree::NodeId, (usize, bool)> = HashMap::new();
        for n in root.descendants() {
            let parent = n.parent().filter(|_| n != root).map(|p| seen.get(&p.id()).copied());
            // Below something that was left out.
            let Some((parent, read)) = (if n == root { Some((None, false)) } else { parent.flatten().map(|(p, read)| (Some(p), read)) }) else { continue };
            match n.node_type() {
                NodeType::Element if !is_left_out(n) => {
                    let name = n.tag_name().name();
                    seen.insert(n.id(), (out.elements.len(), (read || name == "body") && name != "script"));
                    let own = out.elements.len();
                    if let Some(p) = parent.and_then(|p| out.elements.get_mut(p)) {
                        p.elements.push(own);
                    }
                    out.elements.push(Element { at: out.chars.len(), ..Element::default() });
                }
                NodeType::Text => {
                    let text = n.text().unwrap_or_default();
                    if let Some(p) = parent.and_then(|p| out.elements.get_mut(p)) {
                        p.texts.push(out.texts.len());
                    }
                    out.texts.push((out.chars.len(), if read { text.to_string() } else { String::new() }));
                    if read {
                        out.chars.extend(text.chars().filter(|c| counts(*c)));
                    }
                }
                _ => {}
            }
        }
        Some(out)
    }

    /// How many characters are before `p`.
    fn before(&self, p: &Point) -> Option<usize> {
        let mut e = self.elements.first()?;
        for n in &p.steps {
            if n % 2 == 0 {
                e = (n / 2).checked_sub(1).and_then(|n| e.elements.get(n)).and_then(|i| self.elements.get(*i))?;
                continue;
            }
            let Some((at, text)) = e.texts.get(n / 2).and_then(|i| self.texts.get(*i)) else { return Some(e.at) };
            let mut units = 0;
            let inside = text.chars().take_while(|c| {
                units += c.len_utf16();
                units <= p.offset
            });
            return Some(at + inside.filter(|c| counts(*c)).count());
        }
        Some(e.at)
    }
}

/// A book whose places other programs have named, as it is laid out and as it is written.
pub struct Written {
    text: BookText,
    book: Arc<EpubBook>,
    read: Mutex<HashMap<u32, Option<Arc<Chapter>>>>,
}

/// A chapter's document, and where each of its characters is in the layout.
struct Chapter {
    source: Source,
    shown: Vec<Option<usize>>,
}

impl Written {
    /// `None`: it can't be read.
    pub fn open(path: &Path) -> Option<Written> {
        let text = BookText::of(&settled(Document::open(path).ok()?).ok()?);
        let bytes = std::fs::read(path).ok()?;
        let book = EpubBook::open(Arc::new(bytes), Limits::for_target(), Arc::new(NoFonts), None).ok()?;
        Some(Written { text, book, read: Mutex::default() })
    }

    pub fn text(&self) -> &BookText {
        &self.text
    }

    fn chapter(&self, chapter: u32) -> Option<Arc<Chapter>> {
        if let Some(c) = self.read.lock().unwrap_or_else(PoisonError::into_inner).get(&chapter) {
            return c.clone();
        }
        let xml = usize::try_from(chapter).ok()?.checked_sub(1).and_then(|n| self.book.chapter_source(n).ok());
        let read = xml.and_then(|xml| Source::parse(&xml)).map(|source| Arc::new(Chapter { shown: self.text.of_written(chapter, &source.chars), source }));
        self.read.lock().unwrap_or_else(PoisonError::into_inner).insert(chapter, read.clone());
        read
    }

    /// Where `cfi` is. `words`: what the other program has as the words there, for a book it reads
    /// otherwise. `None` when it isn't shown, and they are nowhere.
    pub fn place(&self, cfi: &Cfi, words: &str) -> Option<Place> {
        let chapter = self.chapter(cfi.chapter);
        let at = chapter.as_deref().and_then(|c| Some((c, c.source.before(&cfi.start)?, c.source.before(&cfi.end)?))).filter(|(_, from, to)| from <= to);
        let Some((chapter, from, to)) = at else { return self.text.nearest(cfi.chapter, words, 0) };
        if words.is_empty() || from == to {
            // Before the first character from there on, or after the last before it: what is nearer.
            let (before, after) = (chapter.shown.get(..from)?, chapter.shown.get(from..)?);
            let after = after.iter().enumerate().find_map(|(n, c)| Some((n, (*c)?)));
            let before = before.iter().rev().enumerate().find_map(|(n, c)| Some((n + 1, (*c)? + 1)));
            let (_, at) = after.into_iter().chain(before).min_by_key(|(n, _)| *n)?;
            return Some(Place { chapter: cfi.chapter, from: at, to: at });
        }
        let shown = || chapter.shown.get(from..to).unwrap_or_default().iter().flatten();
        // Half of it at least, or it is of something that isn't shown.
        if let (Some(first), Some(last)) = (shown().next(), shown().last())
            && 2 * shown().count() >= to - from
        {
            return Some(Place { chapter: cfi.chapter, from: *first, to: last + 1 });
        }
        self.text.nearest(cfi.chapter, words, from)
    }
}
