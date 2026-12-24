//! What an earlier import of an item missed, brought by importing again: files that weren't on
//! this computer then. Nothing else of the item is touched, for it is the person's by now.
//!
//! An import leaves a table of what it couldn't bring in the item's `metadata.toml`
//! (`Metadata::zotero_left`). The first version kept none, and lost some things without a word:
//! annotations and notes on a file linked from a folder it didn't know, notes on a web address or
//! a missing file, all but one of the annotation files of pages saved under one name, the entry
//! of an item that had an identifier twice. In an item with no table those are looked for; where
//! one of them could have been lost, the import that sees to it leaves a table, an empty one too,
//! so what the person deletes later isn't brought back.

use super::{Contents, FileJob, Found, NoteJob, One, Planner, Problem, TextJob, Words, find, is_html, is_pdf, last_part, missing, own_names, web};
use crate::entry;
use crate::names::{self, Taken};
use crate::note::plain;
use crate::source::{Attachment, Held};
use lanti_library::bibtex::Entry;
use lanti_library::fsio::{is_safe_relative, read_opt};
use lanti_library::ingest::refuse_symlinks;
use lanti_library::item::{ASSETS_DIR, BIB_FILE};
use lanti_library::{Item, Json, Library, lock};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;

/// What the table calls the item's own PDF: its key may change before the file comes.
pub const MAIN: &str = "<key>.pdf";

/// What there is to add to an item an earlier import made.
#[derive(Clone, Debug)]
pub struct MoreJob {
    /// Zotero's link to it.
    pub link: String,
    pub title: String,
    pub key: String,
    pub dir: PathBuf,
    pub files: Vec<FileJob>,
    pub texts: Vec<TextJob>,
    pub notes: Vec<NoteJob>,
    /// Its entry as it is, and as it is to be.
    pub entry: Option<(Entry, Entry)>,
    /// Names listed for files that come under others now.
    pub replaced: Vec<String>,
    /// What it still doesn't get.
    pub problems: Vec<Problem>,
}

impl MoreJob {
    /// Whether it brings anything, or only writes down what is still to come.
    pub fn brings(&self) -> bool {
        self.entry.is_some() || !self.texts.is_empty() || !self.notes.is_empty() || self.files.iter().any(|f| f.from.is_some() || f.marks)
    }
}

/// An item an earlier import made.
pub(super) struct Before<'a> {
    pub(super) item: &'a Item,
    left: Option<BTreeMap<String, String>>,
}

/// What earlier imports made, by the link they left.
pub(super) fn made_before(lib: &Library) -> HashMap<String, Before<'_>> {
    let mut out = HashMap::new();
    for item in lib.items.iter().filter(|i| i.has_metadata && !i.outside) {
        if let Ok(m) = item.read_metadata()
            && let Some(l) = m.zotero()
        {
            out.insert(l.to_string(), Before { item, left: m.zotero_left() });
        }
    }
    out
}

fn letters(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// Whether what a note says is in one of `texts` (their letters): its longest line, for the rest
/// may have been changed since.
fn is_said(html: &str, texts: &[String]) -> bool {
    let line = plain(html).lines().map(letters).max_by_key(String::len).unwrap_or_default();
    texts.iter().any(|t| t.contains(&line))
}

/// `there` with what `made` has and it lacks, when it is what the first version wrote for an item
/// whose entry it couldn't make: a `misc` with a title and no people. What the person changed in
/// it since stays.
fn filled(there: &Entry, made: &Entry) -> Option<Entry> {
    let people = |e: &Entry| e.get("author").is_some() || e.get("editor").is_some();
    if there.kind != "misc" || made.kind == "misc" || people(there) || !people(made) {
        return None;
    }
    let mut out = made.clone();
    out.key.clone_from(&there.key);
    for f in &there.fields {
        // Under another name there: `journal` for what is a `booktitle`.
        let moved = made.get(&f.name).is_none() && (f.name == "entrysubtype" || made.fields.iter().any(|m| m.value == f.value));
        if !moved {
            out.set(&f.name, f.value.latex());
        }
    }
    Some(out)
}

impl Planner<'_> {
    /// Whether something of `one` is of the kinds the first version lost without a word.
    pub(super) fn doubtful(&self, one: &One) -> bool {
        let mut texts = 0;
        one.attachments(self.data).any(|(i, a)| {
            texts += usize::from(!is_pdf(a, last_part(&a.path)) && self.marks.contains_key(&i));
            is_linked_from_base(a) || texts > 1 || (!a.note.is_empty() && (a.held == Held::Url || find(a, self.at).from.is_none()))
        })
    }

    /// The names an item's folder has.
    fn names_in(&self, item: &Item) -> Taken {
        let mut taken = own_names();
        let assets = item.assets();
        let listed = item.lock.iter().map(|e| e.name.trim_prefix(ASSETS_DIR).trim_start_matches('/'));
        for n in item.files.iter().chain(&assets).map(String::as_str).chain(listed) {
            taken.add(n.split('/').next().unwrap_or(n));
        }
        taken
    }

    /// Attachment `i`, for the name `name` it was given when it wasn't here. A saved page that has
    /// files of its own gets a folder after all: it links to them.
    fn late(&self, (i, a): (usize, &Attachment), f: Found, name: String, taken: &mut Taken, replaced: &mut Vec<String>) -> FileJob {
        if is_html(a, &f.name) && !f.rest.is_empty() {
            let job = self.file(i, a, f, None, taken);
            replaced.push(name);
            return FileJob { marks: false, ..job };
        }
        let rest_dir = if f.rest.is_empty() { String::new() } else { format!("{ASSETS_DIR}/{}", taken.free(&format!("{} files", names::split(last_part(&name)).0))) };
        FileJob { attachment: i, from: f.from, name, main: false, url: web(&a.url), rest: f.rest, rest_dir, marks: false }
    }

    /// What the table says is still to come and is here now.
    fn told(&self, one: &One, item: &Item, left: &BTreeMap<String, String>, job: &mut MoreJob) {
        let mut taken = self.names_in(item);
        for n in left.values() {
            taken.add(last_part(n));
        }
        let pictures: Vec<(usize, &Attachment)> = one.words(self.data).iter().filter_map(|w| self.pictures.get(&w.of)).flatten().filter_map(|&i| Some((i, self.data.attachments.get(i)?))).collect();
        for (key, name) in left {
            // Gone from Zotero since: nothing to bring.
            let Some((i, a)) = one.attachments(self.data).chain(pictures.iter().copied()).find(|(_, a)| a.object.key == *key) else { continue };
            let main = name == MAIN;
            let name = if main { format!("{}.pdf", item.key) } else { name.clone() };
            if !is_safe_relative(&name) || refuse_symlinks(&item.dir, &name).is_err() {
                continue;
            }
            // One there already, put there by the person or fetched. Without a hash it is one an
            // import copied and was stopped before listing.
            let there = item.dir.join(&name).exists();
            if there && item.lock.iter().any(|e| e.name == name && e.hash.is_some()) {
                continue;
            }
            let f = find(a, self.at);
            if f.from.is_none() {
                if !there {
                    job.problems.push(missing(a, &f));
                }
                continue;
            }
            job.files.push(FileJob { main, ..self.late((i, a), f, name, &mut taken, &mut job.replaced) });
        }
    }

    /// What the first version, which left no table, can have lost of `one`.
    fn untold(&self, one: &One, item: &Item, job: &mut MoreJob) {
        let mut taken = self.names_in(item);
        let main = format!("{}.pdf", item.key);
        let Contents { files, .. } = self.contents(one, &item.key);
        for (at, was) in files.iter().enumerate() {
            let Some(a) = self.data.attachments.get(was.attachment) else { continue };
            let i = was.attachment;
            if is_linked_from_base(a) {
                self.linked(i, a, item, &mut taken, job);
                continue;
            }
            if self.marks.contains_key(&i) && files.iter().skip(at + 1).any(|f| last_part(&f.name) == last_part(&was.name) && self.marks.contains_key(&f.attachment)) {
                job.texts.extend(self.text(was, &mut taken));
            }
            let url = was.url.as_ref();
            let listed = item.lock.iter().find(|e| e.name == was.name || (url.is_some() && e.url.as_ref() == url));
            if listed.is_some_and(|e| e.hash.is_some()) || item.dir.join(listed.map_or(&was.name, |e| &e.name)).exists() {
                continue;
            }
            let f = find(a, self.at);
            match listed {
                Some(e) if f.from.is_some() => {
                    let new = self.late((i, a), f, e.name.clone(), &mut taken, &mut job.replaced);
                    job.files.push(FileJob { main: e.name == main, ..new });
                }
                // Still not here: written down from now on. One that is here and isn't listed was
                // brought and deleted since, as far as anyone can say.
                _ if f.from.is_none() => {
                    job.problems.push(missing(a, &f));
                    let new = match listed {
                        Some(e) => self.late((i, a), f, e.name.clone(), &mut taken, &mut job.replaced),
                        None => self.file(i, a, f, (was.main && !has_pdf(item)).then_some(item.key.as_str()), &mut taken),
                    };
                    job.files.push(FileJob { main: new.name == main, marks: false, ..new });
                }
                _ => {}
            }
        }
        if !self.doubtful(one) {
            return;
        }
        let texts: Vec<String> = item.assets().iter().filter(|n| n.ends_with(".md")).filter_map(|n| read_opt(&item.dir.join(ASSETS_DIR).join(n)).ok().flatten()).map(|t| letters(&t)).collect();
        let silent: HashSet<i64> = one.attachments(self.data).filter(|(_, a)| a.held == Held::Url || is_linked_from_base(a) || find(a, self.at).from.is_none()).map(|(_, a)| a.object.id).collect();
        let lost: Vec<Words> = one.words(self.data).into_iter().filter(|w| silent.contains(&w.of) && !is_said(w.html, &texts)).collect();
        job.notes = self.notes(lost, false, &mut taken, &mut job.problems);
    }

    /// Attachment `i`, a file relative to the folder Zotero has for linked ones, when it was passed
    /// over because that folder wasn't known.
    fn linked(&self, i: usize, a: &Attachment, item: &Item, taken: &mut Taken, job: &mut MoreJob) {
        let marks = self.marks.get(&i);
        let there: HashSet<String> = item.read_annotations().ok().flatten().map_or_default(|f| f.annotations.iter().filter_map(|a| a.get("created").and_then(Json::as_str).map(str::to_string)).collect());
        if marks.is_some_and(|m| m.iter().any(|m| there.contains(&m.object.added))) {
            return;
        }
        let f = find(a, self.at);
        let hash = f.from.as_ref().and_then(|p| lock::hash_file(p).ok());
        let same = item.lock.iter().find(|e| hash.is_some() && e.hash == hash);
        if let Some(e) = same {
            // The person added the file since: its annotations go on that one.
            let mut on = self.late((i, a), f, e.name.clone(), taken, &mut Vec::new());
            on.marks = on.has_places() && marks.is_some();
            if on.marks {
                job.files.push(on);
            }
            return;
        }
        let main = (is_pdf(a, &f.name) && !has_pdf(item)).then_some(item.key.as_str());
        if marks.is_none() && main.is_none() && taken.has(&names::file(&f.name)) {
            return;
        }
        if f.from.is_none() {
            job.problems.push(missing(a, &f));
        }
        let new = self.file(i, a, f, main, taken);
        job.texts.extend(self.text(&new, taken));
        job.files.push(new);
    }

    /// What an earlier import missed of `one` and this one can bring; else what is still missing.
    pub(super) fn more(&self, one: &One, b: &Before) -> Result<MoreJob, Vec<Problem>> {
        let item = b.item;
        let mut job = MoreJob {
            link: one.link.clone(),
            title: one.title.clone(),
            key: item.key.clone(),
            dir: item.dir.clone(),
            files: Vec::new(),
            texts: Vec::new(),
            notes: Vec::new(),
            entry: None,
            replaced: Vec::new(),
            problems: Vec::new(),
        };
        if let Some(left) = &b.left {
            self.told(one, item, left, &mut job);
        } else {
            self.untold(one, item, &mut job);
            job.entry = self.entry(one, item);
        }
        if job.files.is_empty() && job.texts.is_empty() && job.notes.is_empty() && job.entry.is_none() { Err(job.problems) } else { Ok(job) }
    }

    fn entry(&self, one: &One, item: &Item) -> Option<(Entry, Entry)> {
        let there = item.bib.as_ref().filter(|b| b.kind == "misc" && !one.item.creators.is_empty())?;
        let mut keywords: Vec<String> = one.tags(self.data).into_iter().filter(|(_, auto)| *auto).map(|(t, _)| t).collect();
        keywords.dedup();
        let made = filled(there, &entry::of(one.item, keywords).0)?;
        // Only over what an import wrote: a file with something else in it is left alone.
        let text = read_opt(&item.dir.join(BIB_FILE)).ok().flatten()?;
        (text == there.to_canonical()).then(|| (there.clone(), made))
    }
}

fn has_pdf(item: &Item) -> bool {
    item.files.iter().any(|n| n.to_ascii_lowercase().ends_with(".pdf"))
}

/// A file Zotero has by its place in a folder the person set, which only its profile knows.
fn is_linked_from_base(a: &Attachment) -> bool {
    a.held == Held::Linked && a.path.starts_with("attachments:")
}
