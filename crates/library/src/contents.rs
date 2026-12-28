//! What an item holds, as the app's table shows it below the item's row, and its details (spec
//! 10): its files, with the annotations on each, and its notes. Read when someone looks at it, one
//! item at a time: a scan counts the annotations, and of `assets/` sees only that it is there
//! ([`Item`] says why).

use crate::annotation::Annotation;
use crate::item::ASSETS_DIR;
use crate::{Error, ErrorKind, Item, Result, fsio};
use std::io::Read as _;
use std::ops::Range;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Contents {
    /// The main attachment, the others ([`Item::attachments`]), then what `assets/` has but for
    /// the notes.
    pub files: Vec<File>,
    pub notes: Vec<Note>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct File {
    /// Its path in the item's folder, `/`-separated.
    pub name: String,
    pub on_disk: bool,
    /// A folder in `assets/`: one row, whatever it has in it.
    pub folder: bool,
    pub stamp: Stamp,
    /// Those on it, in the annotation file's order: by page, then from top to bottom.
    pub annotations: Vec<Annotation>,
}

impl File {
    fn new(name: String, on_disk: bool, folder: bool) -> File {
        File { name, on_disk, folder, stamp: Stamp::default(), annotations: Vec::new() }
    }
}

/// A Markdown file, wherever in `assets/` it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Note {
    /// Its path in the item's folder, `/`-separated.
    pub name: String,
    /// Its first line with words, without Markdown's marks; the file's name when it has none.
    pub title: String,
    pub stamp: Stamp,
}

/// What the disk says of a file: nothing of one that isn't there.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stamp {
    /// When it came into the folder (Unix seconds): its creation, or its last change where the
    /// file system keeps no more.
    pub added: Option<i64>,
    pub modified: Option<i64>,
    pub size: Option<u64>,
}

impl Stamp {
    fn of(path: &Path) -> Stamp {
        let Ok(m) = std::fs::metadata(path) else { return Stamp::default() };
        let secs = |t: std::io::Result<SystemTime>| i64::try_from(t.ok()?.duration_since(UNIX_EPOCH).ok()?.as_secs()).ok();
        let modified = secs(m.modified());
        Stamp { added: secs(m.created()).or(modified), modified, size: m.is_file().then_some(m.len()) }
    }
}

/// How much of a note is read for its title, and the most letters one has.
const TITLE_READ: u64 = 4096;
const TITLE_MAX: usize = 200;

impl Contents {
    /// What there is to see in `item` without reading more than its scan did: whether its row can
    /// open. An `assets/` with nothing in it says yes too.
    pub fn any(item: &Item) -> bool {
        item.has_assets || item.annotation_count > 0 || !item.files.is_empty() || item.lock.iter().any(|e| !e.is_asset())
    }

    /// What its scan found of them: the attachments, by their names alone.
    pub fn scanned(item: &Item) -> Contents {
        let mut attachments = item.attachments();
        attachments.sort_by_key(|a| !a.primary);
        Contents { files: attachments.into_iter().map(|a| File::new(a.name, a.on_disk, false)).collect(), notes: Vec::new() }
    }

    /// `item`'s, read now. An annotation file that doesn't read gives none: `item` says so itself
    /// ([`Item::errors`]).
    pub fn read(item: &Item) -> Contents {
        let mut out = Contents::scanned(item);
        for rel in item.assets() {
            let name = format!("{ASSETS_DIR}/{rel}");
            if is_note(&rel) {
                let title = title(&item.dir.join(&name)).unwrap_or_else(|| last_part(&rel).to_string());
                out.notes.push(Note { stamp: Stamp::of(&item.dir.join(&name)), title, name });
                continue;
            }
            // They are sorted: a folder's files come one after the other.
            let top = rel.split('/').next().unwrap_or(&rel);
            let (name, folder) = (format!("{ASSETS_DIR}/{top}"), top.len() < rel.len());
            if out.files.last().is_none_or(|f| f.name != name) {
                out.files.push(File::new(name, true, folder));
            }
        }
        for a in item.read_annotations().ok().flatten().map_or_default(|f| f.annotations) {
            // Without a file it is on nothing (`check` says so).
            let Some(on) = a.file().map(str::to_string) else { continue };
            match out.files.iter_mut().find(|f| f.name == on) {
                Some(f) => f.annotations.push(a),
                // On a file that is gone, from the disk and from the lock: still to be seen.
                None => out.files.push(File { annotations: vec![a], ..File::new(on, false, false) }),
            }
        }
        for f in out.files.iter_mut().filter(|f| f.on_disk) {
            f.stamp = Stamp::of(&item.dir.join(&f.name));
        }
        out
    }

    pub fn is_empty(&self) -> bool {
        self.files.is_empty() && self.notes.is_empty()
    }

    pub fn file(&self, name: &str) -> Option<&File> {
        self.files.iter().find(|f| f.name == name)
    }

    pub fn note(&self, name: &str) -> Option<&Note> {
        self.notes.iter().find(|n| n.name == name)
    }
}

/// Whether a file of this name is a note: Markdown, as an import writes them.
pub fn is_note(name: &str) -> bool {
    Path::new(name).extension().is_some_and(|e| e.eq_ignore_ascii_case("md") || e.eq_ignore_ascii_case("markdown"))
}

/// `name` without the folders it is in.
pub fn last_part(name: &str) -> &str {
    name.rsplit('/').next().unwrap_or(name)
}

/// The words of the note at `path`, all of them.
pub fn text(path: &Path) -> Result<String> {
    fsio::read_opt(path)?.ok_or_else(|| Error::new(ErrorKind::NotFound, "isn't there any more").at(path))
}

/// The title of the note at `path`: `None` when it has no words, or doesn't read.
pub fn title(path: &Path) -> Option<String> {
    let mut start = Vec::new();
    fsio::open(path).ok()?.0.take(TITLE_READ).read_to_end(&mut start).ok()?;
    // Cut inside a letter: that one goes.
    let start = String::from_utf8_lossy(&start);
    let mut lines = start.trim_end_matches('\u{FFFD}').lines().map(|l| l.trim_start_matches('\u{FEFF}').trim()).peekable();
    // What some editors keep before the words (`title: …`), between two lines of dashes.
    if lines.next_if(|l| *l == "---").is_some() {
        let named = lines.by_ref().take_while(|l| *l != "---").filter_map(|l| l.strip_prefix("title:")).map(|t| t.trim().trim_matches(['"', '\''])).find(|t| !t.is_empty());
        if let Some(t) = named {
            return Some(cut(t));
        }
    }
    lines.filter(|l| !l.starts_with("<!--")).map(bare).find(|l| l.chars().any(char::is_alphanumeric)).map(|l| cut(&l))
}

/// A line of Markdown as its words read: without what makes it a heading, a quotation or one of a
/// list, and without the marks around words, of emphasis and of code. Those go in pairs, so the one of
/// `A* search` stays, and inside a word a `_` is the word's own.
fn bare(line: &str) -> String {
    let line = line.trim_start_matches(['#', '>', '-', '+', ' ', '\t']);
    let all: Vec<char> = line.strip_prefix("* ").unwrap_or(line).trim_start().chars().collect();
    let mut gone = vec![false; all.len()];
    let mut open: Vec<Range<usize>> = Vec::new();
    let mut end = 0;
    for run in all.chunk_by(|a, b| a == b) {
        let here = end..end + run.len();
        end = here.end;
        let Some(mark @ ('*' | '_' | '`')) = run.first().copied() else { continue };
        let (before, after) = (here.start.checked_sub(1).and_then(|i| all.get(i)).copied(), all.get(here.end).copied());
        let words = |c: Option<char>| c.is_some_and(|c| !c.is_whitespace());
        let edge = |c: Option<char>| mark != '_' || !c.is_some_and(char::is_alphanumeric);
        if words(before)
            && edge(after)
            && let Some(at) = open.iter().rposition(|from| all[from.clone()] == *run)
        {
            gone[open[at].clone()].fill(true);
            gone[here].fill(true);
            open.truncate(at);
        } else if words(after) && edge(before) {
            open.push(here);
        }
    }
    all.into_iter().zip(gone).filter(|(_, gone)| !gone).map(|(c, _)| c).collect()
}

fn cut(line: &str) -> String {
    line.chars().take(TITLE_MAX).collect()
}
