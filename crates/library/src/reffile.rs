//! A reference file opened as a file: what is in it, written in another format, its citation keys
//! made by this app's convention, its entries changed. Nothing goes into a project unless asked
//! ([`RefFile::requests`]).
//!
//! A `.bib` file is changed where it is, only the bytes that change: it is most often a paper's
//! own bibliography, kept in a repository, whose diff should show the one line. (`ref.bib` is this
//! app's file, written whole in one form.) The other formats are read into items, which keep what
//! Zotero would and not the rest, so they are never written over: the first change makes a `.bib`
//! of them ([`RefFile::as_bib`]).

use crate::bibtex::{self, Comment, Entry, Loose, Part};
use crate::ingest::dup::{self, Same};
use crate::ingest::{self, Input, Request};
use crate::{Error, Result, fsio, guard, key};
use ref_formats::audit::{self, Loss, LossKind};
use ref_formats::export::{self, Target};
use ref_formats::{Coding, Format, Item, ReadError, Records, bibtex_edit, bibtex_item, decode_as_is, xml};
use std::path::{Path, PathBuf};

/// A record that can't be read: the others are shown all the same.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unread {
    /// Where, in a `.bib` (counted from 1).
    pub line: Option<usize>,
    /// Which record, in the other formats (counted from 1).
    pub record: Option<usize>,
    pub message: String,
}

/// Something a conversion loses, and of which record: its place in [`RefFile::entries`], `None`
/// for a comment after the last.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lost {
    pub record: Option<usize>,
    pub loss: Loss,
}

/// A file's records written in another format.
#[derive(Clone, Debug)]
pub struct Converted {
    pub text: String,
    /// Each record's key, in the order of those written.
    pub keys: Vec<String>,
    pub lost: Vec<Lost>,
}

enum Body {
    Bib { text: String, coding: Coding, loose: Loose },
    Items { items: Vec<Item>, comments: Vec<Comment> },
}

pub struct RefFile {
    pub format: &'static Format,
    /// The records, each as the entry `ref.bib` would get, a macro of the file's written out.
    /// Without a key when its record has none.
    pub entries: Vec<Entry>,
    pub unread: Vec<Unread>,
    /// The same with what their `crossref` gives them, when any has one.
    whole: Option<Vec<Entry>>,
    body: Body,
}

/// The entries of a `.bib` as they are shown and added: macros written out, the file's `\r\n` or
/// `\r` as `\n`.
fn shown(loose: &Loose, carriage: bool) -> Vec<Entry> {
    loose
        .entries
        .iter()
        .map(|p| {
            let mut e = p.entry.clone();
            e.expand(&loose.strings);
            if carriage {
                for part in e.fields.iter_mut().flat_map(|f| &mut f.value.parts) {
                    if let Part::Braced(t) | Part::Quoted(t) = part
                        && t.contains('\r')
                    {
                        *t = t.replace("\r\n", "\n").replace('\r', "\n");
                    }
                }
            }
            e
        })
        .collect()
}

fn broken(loose: &Loose) -> Vec<Unread> {
    loose.broken.iter().map(|b| Unread { line: Some(b.line), record: None, message: b.message.clone() }).collect()
}

impl RefFile {
    /// Read a file: which format it is by its content, the extension breaking ties.
    pub fn open(path: &Path) -> Result<RefFile> {
        let bytes = std::fs::read(path).map_err(|e| Error::io(path, e))?;
        let ext = path.extension().map(|e| e.to_string_lossy());
        RefFile::read(&bytes, ext.as_deref()).map_err(|e| e.at(path))
    }

    pub fn read(bytes: &[u8], extension: Option<&str>) -> Result<RefFile> {
        let parsed = match ref_formats::read(bytes, extension) {
            Ok(p) => p,
            // A `.bib` with no entry yet (empty, or macros alone) is one all the same.
            Err(ReadError::NotRecognised { .. }) if extension.is_some_and(|e| e.eq_ignore_ascii_case("bib")) => return Ok(RefFile::of_bib(bytes)),
            Err(e) => return Err(Error::new("unparseable", e.to_string())),
        };
        let records = match parsed.records {
            Records::Bibtex(_) => return Ok(RefFile::of_bib(bytes)),
            Records::Items(r) => r,
        };
        let (mut items, mut entries, mut unread) = (Vec::new(), Vec::new(), Vec::new());
        // How many of those before each record read: the place it has among them.
        let mut place = vec![0];
        for (n, r) in records.into_iter().enumerate() {
            match r {
                Ok(i) => {
                    let mut e = ingest::entry_of(&i);
                    e.sort_fields();
                    items.push(i);
                    entries.push(e);
                }
                Err(message) => unread.push(Unread { line: None, record: Some(n + 1), message }),
            }
            place.push(items.len());
        }
        let mut comments = ref_formats::decode(bytes).filter(|t| t.trim_start().starts_with('<')).map_or_default(|t| xml::comments(&t, parsed.format, place.len() - 1));
        for c in &mut comments {
            c.entry = place.get(c.entry).copied().unwrap_or(items.len());
        }
        Ok(RefFile { format: parsed.format, entries, unread, whole: None, body: Body::Items { items, comments } })
    }

    fn of_bib(bytes: &[u8]) -> RefFile {
        let (text, coding) = decode_as_is(bytes).map_or_default(|(t, c)| (t.into_owned(), c));
        RefFile::from_bib_text(text, coding)
    }

    fn from_bib_text(text: String, coding: Coding) -> RefFile {
        let loose = bibtex::parse_loose(&text);
        let entries = shown(&loose, text.contains('\r'));
        RefFile { format: &bibtex_item::FORMAT, whole: bibtex::inherit(&entries), entries, unread: broken(&loose), body: Body::Bib { text, coding, loose } }
    }

    /// The records with what they have from the entry their `crossref` names (its year, its
    /// title as theirs of the proceedings): what they say when shown, named, added or converted.
    /// [`RefFile::entries`] are as the file has them.
    pub fn whole(&self) -> &[Entry] {
        self.whole.as_deref().unwrap_or(&self.entries)
    }

    /// Whether its changes are written where it is.
    pub fn is_bib(&self) -> bool {
        matches!(self.body, Body::Bib { .. })
    }

    /// A `.bib`'s whole text, as changed so far.
    pub fn text(&self) -> Option<&str> {
        match &self.body {
            Body::Bib { text, .. } => Some(text),
            Body::Items { .. } => None,
        }
    }

    /// The record with this key; without case when none has it just so, as a library's keys are
    /// compared.
    pub fn find(&self, k: &str) -> Option<usize> {
        let at = |same: fn(&str, &str) -> bool| self.entries.iter().position(|e| same(&e.key, k));
        at(|a, b| a == b).or_else(|| at(key::same))
    }

    /// The line each record starts on, in a `.bib`.
    pub fn line(&self, record: usize) -> Option<usize> {
        match &self.body {
            Body::Bib { loose, .. } => loose.entries.get(record).map(|p| p.line),
            Body::Items { .. } => None,
        }
    }

    /// The text of one record's entry as its file has it, for copying; of another format's, as
    /// `ref.bib` would.
    pub fn entry_text(&self, record: usize) -> Option<String> {
        match &self.body {
            Body::Bib { text, loose, .. } => {
                let (a, b) = loose.entries.get(record)?.span;
                text.get(a..b).map(str::to_string)
            }
            Body::Items { .. } => {
                let mut e = self.entries.get(record)?.clone();
                e.key = self.keys().swap_remove(record);
                Some(e.to_canonical())
            }
        }
    }

    /// The key each record gets when it is written as `ref.bib`'s are (spec 4.1): its own when it
    /// is valid and free, else one made by the convention.
    pub fn keys(&self) -> Vec<String> {
        name_all(self.whole(), |e| Some(e.key.as_str()).filter(|k| key::is_valid(k) && !key::is_reserved(k)))
    }

    /// The key each record would have by the convention, in place of its own.
    pub fn conventional_keys(&self) -> Vec<String> {
        // One whose data makes no key keeps the one it has.
        name_all(self.whole(), |e| if key::of_entry(e).is_some() { None } else { Some(e.key.as_str()).filter(|k| !k.is_empty()) })
    }

    /// Records as an item each.
    fn items(&self) -> Vec<Item> {
        match &self.body {
            Body::Bib { .. } => self.whole().iter().map(bibtex_item::read).collect(),
            Body::Items { items, .. } => items.clone(),
        }
    }

    fn comments(&self) -> &[Comment] {
        match &self.body {
            Body::Bib { loose, .. } => &loose.comments,
            Body::Items { comments, .. } => comments,
        }
    }

    /// The file in another format: all of its records, or those at `which`; and everything that
    /// is lost, in reading it and in writing.
    pub fn convert(&self, target: Target, which: Option<&[usize]>) -> Converted {
        let chosen = |i: usize| which.is_none_or(|w| w.contains(&i));
        if let (Body::Bib { text, loose, .. }, Target::Bibtex) = (&self.body, target) {
            // Nothing in between: what is written is what is there.
            let text = match which {
                None => text.clone(),
                Some(_) => bibtex_edit::remove_entries(text, loose, &(0..self.entries.len()).filter(|i| !chosen(*i)).collect::<Vec<_>>()),
            };
            return Converted { text, keys: self.entries.iter().enumerate().filter(|(i, _)| chosen(*i)).map(|(_, e)| e.key.clone()).collect(), lost: Vec::new() };
        }
        let made = self.keys();
        let (mut items, mut keys, mut lost, mut places) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for (i, mut item) in self.items().into_iter().enumerate().filter(|(i, _)| chosen(*i)) {
            let mut losses = audit::read(&item);
            losses.extend(export::loses(&item, target));
            // Only a `.bib` is held to what a folder can be called.
            let own = item.get("citationKey").map(str::to_string);
            let new = made.get(i).cloned().unwrap_or_default();
            let k = match own {
                Some(own) if target != Target::Bibtex => own,
                Some(own) if own != new => {
                    losses.push(Loss { kind: LossKind::Field("citationKey".into()), value: own, became: Some(new.clone()) });
                    new
                }
                _ => new,
            };
            item.set("citationKey", Some(k.as_str()));
            lost.extend(losses.into_iter().map(|loss| Lost { record: Some(i), loss }));
            items.push(item);
            keys.push(k);
            places.push(i);
        }
        // Comments follow the record they stand before; those of a record left out go with it.
        let last = self.entries.len();
        let comments: Vec<Comment> = self.comments().iter().filter(|c| c.entry >= last || chosen(c.entry)).map(|c| Comment { text: c.text.clone(), entry: places.iter().filter(|p| **p < c.entry).count() }).collect();
        if !target.has_comments() {
            lost.extend(self.comments().iter().filter(|c| c.entry >= last || chosen(c.entry)).map(|c| Lost { record: (c.entry < last).then_some(c.entry), loss: Loss { kind: LossKind::Comment, value: c.text.clone(), became: None } }));
        }
        let text = if target == Target::Bibtex {
            let entries = places.iter().zip(&keys).filter_map(|(i, k)| {
                let mut e = self.entries.get(*i)?.clone();
                e.key.clone_from(k);
                Some(e)
            });
            bib_text(entries, &comments)
        } else {
            export::write(&items, &comments, target)
        };
        Converted { text, keys, lost }
    }

    /// The file as a `.bib` that can be changed, not on disk yet, and what isn't in it.
    pub fn as_bib(&self) -> (RefFile, Vec<Lost>) {
        let c = self.convert(Target::Bibtex, None);
        let mut file = RefFile::from_bib_text(c.text, Coding::Utf8);
        file.unread.splice(0..0, self.unread.iter().filter(|_| !self.is_bib()).cloned());
        (file, c.lost)
    }

    /// Records to add to a project, as adding the whole file would.
    pub fn requests(&self, which: Option<&[usize]>, label: &str) -> Vec<Request> {
        let named = |i: usize, e: &Entry| if self.is_bib() { format!("{label}#{}", e.key) } else { format!("{label}#{}", i + 1) };
        self.whole().iter().enumerate().filter(|(i, _)| which.is_none_or(|w| w.contains(i))).map(|(i, e)| Request { label: named(i, e), input: Input::Bib(e.clone()), lost: self.lost_adding(i) }).collect()
    }

    /// What of a record adding it leaves out.
    fn lost_adding(&self, record: usize) -> Vec<Loss> {
        match &self.body {
            Body::Items { items, .. } => items.get(record).map_or_default(ingest::losses),
            Body::Bib { loose, .. } => ingest::comments_lost(&loose.comments, record, loose.entries.len()),
        }
    }

    /// The papers that are in it more than once.
    pub fn repeated(&self) -> Vec<Same> {
        dup::repeated(self.whole().iter())
    }

    /// The records whose `crossref` or the like would name none with those at `gone` taken out:
    /// which, and in which field.
    pub fn left_dangling(&self, gone: &[usize]) -> Vec<(usize, &str)> {
        match &self.body {
            Body::Bib { text, loose, .. } => bibtex_edit::left_dangling(text, loose, gone),
            Body::Items { .. } => Vec::new(),
        }
    }

    fn bib(&self) -> Result<(&str, &Loose)> {
        match &self.body {
            Body::Bib { text, loose, .. } => Ok((text, loose)),
            Body::Items { .. } => Err(Error::new("invalid_argument", format!("{} isn't changed where it is: convert it to BibTeX first", self.format.name))),
        }
    }

    fn entry(&self, record: usize) -> Result<(&str, &bibtex::Placed)> {
        let (text, loose) = self.bib()?;
        loose.entries.get(record).map(|e| (text, e)).ok_or_else(|| Error::new("no_such_item", "there's no such entry in the file"))
    }

    /// Its text with other keys, by place, the fields that name an entry by its key following.
    /// Each must be a key and no two entries' (without case).
    pub fn rekeyed(&self, keys: &[(usize, String)]) -> Result<String> {
        let (text, loose) = self.bib()?;
        let new: std::collections::HashMap<usize, &str> = keys.iter().map(|(i, k)| (*i, k.as_str())).collect();
        // How many entries would have each key; one that doesn't change may share its own.
        let mut held: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
        for (i, p) in loose.entries.iter().enumerate() {
            *held.entry(new.get(&i).unwrap_or(&p.entry.key.as_str()).to_ascii_lowercase()).or_default() += 1;
        }
        for (_, k) in keys {
            if !key::is_valid(k) {
                return Err(Error::new("invalid_key", format!("{k:?} isn't a citation key: ASCII letters, digits, `_`, `-` and `.`, starting with a letter or digit")));
            }
            if held.get(&k.to_ascii_lowercase()).is_some_and(|n| *n > 1) {
                return Err(Error::new("key_exists", format!("two entries would have the key {k}")));
            }
        }
        Ok(bibtex_edit::rekey(text, loose, keys))
    }

    /// Its text with one field set, to LaTeX text as the file has it.
    pub fn with_field(&self, record: usize, name: &str, value: &str) -> Result<String> {
        let (text, e) = self.entry(record)?;
        if !crate::kind::is_field_name(name) {
            return Err(Error::new("invalid_argument", format!("{name:?} isn't a field's name")));
        }
        let new = bibtex_edit::set_field(text, e, name, value).filter(|new| {
            // Read again: whatever the value has in it, the entries are the same ones.
            let (_, was) = self.bib().map_or(("", None), |(t, l)| (t, Some(l)));
            let now = bibtex::parse_loose(new);
            was.is_some_and(|w| w.entries.len() == now.entries.len() && w.broken.len() == now.broken.len())
        });
        new.ok_or_else(|| Error::new("invalid_argument", "the value's braces don't pair"))
    }

    /// Its text with one entry another kind of work.
    pub fn with_kind(&self, record: usize, kind: &str) -> Result<String> {
        let (text, e) = self.entry(record)?;
        if !crate::kind::is_valid(kind) {
            return Err(Error::new("invalid_argument", format!("{kind:?} isn't a BibTeX entry type")));
        }
        bibtex_edit::set_kind(text, e, kind).ok_or_else(|| Error::new("invalid_argument", format!("{} can't be changed", e.entry.key)))
    }

    pub fn without_field(&self, record: usize, name: &str) -> Result<String> {
        let (text, e) = self.entry(record)?;
        bibtex_edit::remove_field(text, e, name).ok_or_else(|| Error::new("invalid_argument", format!("{} has no field {name}", e.entry.key)))
    }

    pub fn without(&self, records: &[usize]) -> Result<String> {
        let (text, loose) = self.bib()?;
        Ok(bibtex_edit::remove_entries(text, loose, records))
    }

    /// Its text with one entry of a paper left of several: what named another names this one.
    pub fn merged(&self, kept: usize, gone: &[usize]) -> Result<String> {
        let (text, loose) = self.bib()?;
        Ok(bibtex_edit::merge(text, loose, kept, gone))
    }

    /// The file with a new text: one of the above, or an earlier one again.
    #[must_use]
    pub fn with_text(&self, new: String) -> RefFile {
        let coding = match self.body {
            Body::Bib { coding, .. } => coding,
            Body::Items { .. } => Coding::Utf8,
        };
        RefFile::from_bib_text(new, coding)
    }

    /// Its records as a list shows them, those at `which`: items that are in no project.
    pub fn listed(&self, which: std::ops::Range<usize>) -> Vec<crate::Item> {
        self.whole().get(which).unwrap_or_default().iter().map(|e| crate::Item { key: e.key.clone(), bib: Some(e.clone()), ..crate::Item::default() }).collect()
    }

    /// For each record, the item of a project that is the same paper, which adding it would stop
    /// at (spec 7.2): its place in the library `ix` was made of.
    pub fn already_in(&self, ix: &dup::Index) -> Vec<Option<usize>> {
        self.entries.iter().map(|e| ix.by_ids(&dup::entry_ids(e), None).map(|(_, at)| at)).collect()
    }

    /// Its bytes, as its file has them.
    pub fn bytes(&self) -> Option<Vec<u8>> {
        match &self.body {
            Body::Bib { text, coding, .. } => Some(coding.encode(text)),
            Body::Items { .. } => None,
        }
    }
}

/// Write a changed `.bib` where it is, with its lock ([`guard::bib`]) `_held`. `was` is what it had
/// when it was read: an editor or a sync service asks for no lock, and what one wrote there since
/// isn't written over (`changed`), unless `was` is `None`. A file that is gone is no one's change:
/// it is written again.
pub fn write_over(_held: &guard::Guard, path: &Path, was: Option<&[u8]>, bytes: &[u8]) -> Result<()> {
    if let Some(was) = was {
        match std::fs::read(path) {
            Ok(now) if now != was => return Err(Error::new("changed", "another program changed the file meanwhile: nothing was written").at(path)),
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(Error::io(path, e)),
            Ok(_) | Err(_) => {}
        }
    }
    fsio::save(path, bytes)
}

/// A key for each entry: `own` of it when free, else one made of its data, without case unlike
/// those before it.
fn name_all<'a>(entries: &'a [Entry], own: impl Fn(&'a Entry) -> Option<&'a str>) -> Vec<String> {
    let mut taken: std::collections::HashSet<String> = std::collections::HashSet::new();
    // How far the suffixes of a base, and the numbers of those with nothing to go by, have come:
    // tried from the start each time, 5,000 entries of one key took a second.
    let (mut suffixes, mut unnamed) = (std::collections::HashMap::<String, usize>::new(), 0);
    let mut out = Vec::with_capacity(entries.len());
    for e in entries {
        let is_taken = |k: &str| taken.contains(&k.to_ascii_lowercase());
        let k = match own(e).filter(|k| !is_taken(k)) {
            Some(k) => k.to_string(),
            None => match key::of_entry(e) {
                Some(base) => key::with_suffix_from(&base, suffixes.entry(base.clone()).or_default(), is_taken),
                None => key::temporary_from(&mut unnamed, is_taken),
            },
        };
        taken.insert(k.to_ascii_lowercase());
        out.push(k);
    }
    out
}

/// Entries as a `.bib` file, a blank line between, comments as `%` lines before the entry they
/// belong to.
fn bib_text(entries: impl Iterator<Item = Entry>, comments: &[Comment]) -> String {
    let mut out = String::new();
    let say = |out: &mut String, at: usize| {
        for c in comments.iter().filter(|c| c.entry == at) {
            for l in c.text.lines() {
                out.push_str("% ");
                // BibTeX looks for an entry after any `@`, a comment's too.
                out.push_str(&l.replace('@', "(at)"));
                out.push('\n');
            }
            out.push('\n');
        }
    };
    let mut n = 0;
    for e in entries {
        if n > 0 {
            out.push('\n');
        }
        say(&mut out, n);
        out.push_str(&e.to_canonical());
        n += 1;
    }
    if comments.iter().any(|c| c.entry >= n) {
        out.push('\n');
        say(&mut out, n);
    }
    out
}

/// What a conversion loses, by kind: the field, and how many records lose it.
pub fn by_kind(lost: &[Lost]) -> Vec<(&LossKind, usize)> {
    let mut out: Vec<(&LossKind, usize)> = Vec::new();
    let mut seen: std::collections::HashSet<(&str, Option<usize>)> = std::collections::HashSet::new();
    for l in lost {
        // Comments are counted each; a record's fields once.
        if l.loss.kind != LossKind::Comment && !seen.insert((l.loss.kind.as_str(), l.record)) {
            continue;
        }
        // By name: a source's own `note` and an item's notes are one to who reads it.
        match out.iter_mut().find(|(k, _)| k.as_str() == l.loss.kind.as_str()) {
            Some((_, n)) => *n += 1,
            None => out.push((&l.loss.kind, 1)),
        }
    }
    out
}

/// Where a conversion of `path` is saved unless another place is chosen: beside it, under its own
/// name with the format's extension, a number after it when there is such a file.
pub fn beside(path: &Path, target: Target) -> PathBuf {
    let stem = path.file_stem().map_or_default(|s| s.to_string_lossy().into_owned());
    let named = |n: usize| path.with_file_name(if n < 2 { format!("{stem}.{}", target.extension()) } else { format!("{stem} {n}.{}", target.extension()) });
    (1..1000).map(named).find(|p| !p.exists()).unwrap_or_else(|| named(1))
}
