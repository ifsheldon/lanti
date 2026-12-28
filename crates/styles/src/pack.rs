//! The pack: every style and locale the program comes with, in one file that
//! `examples/pack.rs` makes.
//!
//! The styles stand in blocks of about 1 MB, alike ones together, each block compressed by itself:
//! one style is had by unpacking one block (4 ms), and together they are 1/34 of their size. The
//! index is text, a line for each thing, its first letter saying what it is:
//!
//! ```text
//! V where the files came from
//! B offset length                                 a block, `offset` from the end of the index
//! L language block start length
//! R old-id new-id                                 a style that was renamed
//! S id title short format fields locale updated block start length
//! D id title short format fields locale updated parent-id
//! ```
//! with tabs between; `format` is one letter (`Format`), the fields have commas between.

use crate::{Error, Result};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

/// What the file starts with; the index's length follows, in four bytes, the lowest first.
pub const MAGIC: &[u8] = b"lanti styles 1\n";

static BYTES: &[u8] = include_bytes!("../styles.pack");

/// How a style cites.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    AuthorDate,
    Numeric,
    Note,
    Author,
    Label,
}

impl Kind {
    pub const ALL: [Self; 5] = [Self::AuthorDate, Self::Numeric, Self::Note, Self::Author, Self::Label];

    /// CSL's name for it.
    pub fn id(self) -> &'static str {
        match self {
            Self::AuthorDate => "author-date",
            Self::Numeric => "numeric",
            Self::Note => "note",
            Self::Author => "author",
            Self::Label => "label",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.id() == id)
    }
}

/// A style as the index has it.
#[derive(Clone, Debug)]
pub struct Entry {
    /// What it is asked for by: the end of its address (`apa`).
    pub id: String,
    pub title: String,
    pub short: Option<String>,
    pub kind: Option<Kind>,
    /// CSL's names of the subjects it is for (`medicine`).
    pub fields: Vec<String>,
    /// The language it is always in, when it says one.
    pub locale: Option<String>,
    /// The day it was last changed.
    pub updated: String,
    /// The style it is laid out as, when it is only another's name.
    pub parent: Option<String>,
    /// One the person added.
    pub own: bool,
}

/// Where a file is: in which block, from where, how long.
#[derive(Clone, Copy)]
struct Spot {
    block: usize,
    start: usize,
    len: usize,
}

pub struct Pack {
    /// Where the blocks are, in [`BYTES`].
    blocks: Vec<(usize, usize)>,
    index: String,
    locales: HashMap<String, Spot>,
    /// The blocks unpacked last: the styles in a list are often neighbours.
    open: Mutex<Vec<(usize, Arc<[u8]>)>>,
}

/// How many blocks stay unpacked: 1 MB each.
const KEPT: usize = 4;

fn broken() -> Error {
    Error::new("styles_unreadable", "the styles that come with the program don't read: install it again")
}

pub(crate) fn unpack(bytes: &[u8]) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    brotli_decompressor::BrotliDecompress(&mut &bytes[..], &mut out).map_err(|_e| broken())?;
    Ok(out)
}

fn number(s: Option<&str>) -> Option<usize> {
    s?.parse().ok()
}

impl Pack {
    /// The pack, its index read once.
    pub fn get() -> Result<&'static Self> {
        static PACK: OnceLock<Option<Pack>> = OnceLock::new();
        PACK.get_or_init(|| Self::read().ok()).as_ref().ok_or_else(broken)
    }

    fn read() -> Result<Self> {
        let rest = BYTES.strip_prefix(MAGIC).ok_or_else(broken)?;
        let (len, rest) = rest.split_first_chunk::<4>().ok_or_else(broken)?;
        let len = usize::try_from(u32::from_le_bytes(*len)).map_err(|_e| broken())?;
        let index = String::from_utf8(unpack(rest.get(..len).ok_or_else(broken)?)?).map_err(|_e| broken())?;
        let base = MAGIC.len() + 4 + len;
        let mut out = Self { blocks: Vec::new(), index: String::new(), locales: HashMap::new(), open: Mutex::default() };
        for line in index.lines() {
            let mut parts = line.split('\t');
            match parts.next() {
                Some("B") => {
                    let (Some(at), Some(len)) = (number(parts.next()), number(parts.next())) else { return Err(broken()) };
                    out.blocks.push((base + at, len));
                }
                Some("L") => {
                    let (Some(lang), Some(block), Some(start), Some(len)) = (parts.next(), number(parts.next()), number(parts.next()), number(parts.next())) else { return Err(broken()) };
                    out.locales.insert(lang.to_owned(), Spot { block, start, len });
                }
                // The styles come last: 11,000 lines, looked through when one is asked for.
                Some("R" | "S" | "D") => break,
                _ => {}
            }
        }
        out.index = index;
        Ok(out)
    }

    fn block(&self, n: usize) -> Result<Arc<[u8]>> {
        let mut open = self.open.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(at) = open.iter().position(|(i, _)| *i == n) {
            let found = open.remove(at);
            let block = Arc::clone(&found.1);
            open.push(found);
            return Ok(block);
        }
        let (at, len) = *self.blocks.get(n).ok_or_else(broken)?;
        let block: Arc<[u8]> = unpack(BYTES.get(at..at + len).ok_or_else(broken)?)?.into();
        if open.len() >= KEPT {
            open.remove(0);
        }
        open.push((n, Arc::clone(&block)));
        drop(open);
        Ok(block)
    }

    fn text(&self, s: Spot) -> Result<String> {
        let block = self.block(s.block)?;
        let bytes = block.get(s.start..s.start + s.len).ok_or_else(broken)?;
        std::str::from_utf8(bytes).map(str::to_owned).map_err(|_e| broken())
    }

    /// The lines of the index that are styles.
    fn styles(&self) -> impl Iterator<Item = &str> {
        self.index.lines().filter(|l| l.starts_with("S\t") || l.starts_with("D\t"))
    }

    fn line(&self, id: &str) -> Option<&str> {
        self.styles().find(|l| l.split('\t').nth(1).is_some_and(|i| i.eq_ignore_ascii_case(id)))
    }

    pub fn all(&self) -> Vec<Entry> {
        self.styles().filter_map(entry).collect()
    }

    pub fn entry(&self, id: &str) -> Option<Entry> {
        entry(self.line(id)?)
    }

    /// What a style that was renamed is called now.
    pub fn renamed(&self, id: &str) -> Option<&str> {
        let mut found = self.index.lines().filter_map(|l| l.strip_prefix("R\t")?.split_once('\t'));
        found.find(|(old, _)| old.eq_ignore_ascii_case(id)).map(|(_, new)| new)
    }

    /// The `.csl` file of a style that isn't only another's name.
    pub fn style(&self, id: &str) -> Result<Option<String>> {
        let Some(line) = self.line(id).filter(|l| l.starts_with('S')) else { return Ok(None) };
        let mut at = line.split('\t').skip(8);
        let (Some(block), Some(start), Some(len)) = (number(at.next()), number(at.next()), number(at.next())) else { return Err(broken()) };
        self.text(Spot { block, start, len }).map(Some)
    }

    /// The locale file of a language (`zh-CN`).
    pub fn locale(&self, lang: &str) -> Option<String> {
        self.text(*self.locales.get(lang)?).ok()
    }

    /// The languages there are locales for.
    pub fn languages(&self) -> Vec<&str> {
        let mut all: Vec<&str> = self.locales.keys().map(String::as_str).collect();
        all.sort_unstable();
        all
    }
}

fn entry(line: &str) -> Option<Entry> {
    let mut parts = line.split('\t');
    let dependent = parts.next()? == "D";
    let some = |s: &str| (!s.is_empty()).then(|| s.to_owned());
    let (id, title, short) = (parts.next()?.to_owned(), parts.next()?.to_owned(), some(parts.next()?));
    let kind = Kind::from_id(parts.next()?);
    let fields = parts.next()?.split(',').filter(|f| !f.is_empty()).map(str::to_owned).collect();
    let (locale, updated) = (some(parts.next()?), parts.next()?.to_owned());
    let parent = if dependent { some(parts.next()?) } else { None };
    Some(Entry { id, title, short, kind, fields, locale, updated, parent, own: false })
}
