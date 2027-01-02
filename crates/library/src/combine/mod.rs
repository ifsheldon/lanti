//! Several items that are one work made into one (spec 3.4): the same paper added twice, a preprint
//! and its published version.
//!
//! In three steps. [`read`] gives the items beside each other, [`suggest`] says what each field of
//! the one is to be, and a person may choose otherwise ([`Choice`]). [`plan`] works out from that
//! what goes where, and changes nothing. [`Plan::apply`] puts the one together out of sight, sets
//! the others aside under hidden names and puts it in place: until [`Merged::finish`] sends them
//! to the trash, [`Merged::undo`] puts all of it back.

mod apply;
mod files;

pub use apply::{Finished, Merged, Original};
pub use files::{MainPdf, Plan, PlannedFile};

use crate::bibtex::{Entry, Value};
use crate::ids;
use crate::item::Item;
use crate::project::Project;
use crate::scan::Places;
use crate::tree::stamps;
use crate::{Collection, Error, ErrorKind, ItemType, Result, bibtex_text, delete, edit, item_type, key};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// The most that are merged at once: more wouldn't fit beside each other, nor be looked through.
pub const MOST: usize = 5;

/// Every file of a folder with its size and time: whether it has changed since.
type Stamps = Vec<(PathBuf, u64, Option<SystemTime>)>;

/// The folder's [`stamps`], but for what the Finder writes there just by looking.
fn stamps_of(dir: &Path) -> Result<Stamps> {
    let mut out = stamps(dir).map_err(|e| Error::io(dir, e))?;
    // A folder's own time is that file's too.
    out.retain(|(p, ..)| !p.is_dir() && p.file_name().is_none_or(|n| n != crate::link::DS_STORE));
    Ok(out)
}

/// One of the items, as its files were when it was read.
#[derive(Clone, Debug)]
pub struct Source {
    pub item: Item,
    /// In the canonical form, so that one thing has one name in all of them (`journal`).
    pub entry: Entry,
    /// `ref.bib` as it is, the person's comments in it.
    text: String,
    stamps: Stamps,
}

impl Source {
    pub fn key(&self) -> &str {
        &self.item.key
    }

    /// Whether `now`, read again, is as this was.
    pub fn is_same(&self, now: &Source) -> bool {
        self.item.dir == now.item.dir && self.stamps == now.stamps
    }

    /// Whether anything in its folder has changed since it was read.
    fn is_stale(&self) -> bool {
        stamps_of(&self.item.dir).ok().as_ref() != Some(&self.stamps)
    }
}

/// The items in the folders `dirs`, in that order: two to [`MOST`], the project's own, each with a
/// `ref.bib` that reads.
pub fn read(project: &Project, dirs: &[PathBuf]) -> Result<Vec<Source>> {
    let mut seen = HashSet::new();
    let dirs: Vec<&PathBuf> = dirs.iter().filter(|d| seen.insert(d.as_path())).collect();
    if dirs.len() < 2 {
        return Err(Error::new(ErrorKind::InvalidArgument, "name two items at least: they become one"));
    }
    if dirs.len() > MOST {
        return Err(Error::new(ErrorKind::InvalidArgument, format!("{} items are too many to merge at once: {MOST} at most", dirs.len())));
    }
    let places = Places::new(project);
    let one = |dir: &PathBuf| {
        let stamps = stamps_of(dir)?;
        let item = places.load(dir).ok_or_else(|| Error::new(ErrorKind::NoSuchItem, format!("no item is in {}", dir.display())).at(dir))?;
        delete::check_own(&item)?;
        let (text, entry) = item.read_bib().map_err(Error::fix_first)?;
        let entry = Entry::parse_one(&entry.to_canonical()).unwrap_or(entry);
        Ok(Source { item, entry, text, stamps })
    };
    dirs.into_iter().map(one).collect()
}

/// What the one is to be: which of the items (by their places in the list) gives what.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    /// Whose collection it is in itself, being in the others' by a link.
    pub base: usize,
    /// Whose citation key it keeps. The others go into `ids`, by which Biber finds it too.
    pub key: usize,
    /// Whose PDF (or book) is its main one; `None` when none of them has one.
    pub pdf: Option<usize>,
    /// The entry's type.
    pub kind: String,
    /// Its fields. A blank one is left out.
    pub fields: Vec<(String, Value)>,
}

/// A field whose text an entry can't have ([`Choice::unsound`]).
#[derive(Clone, Debug)]
pub struct Unsound<'a> {
    pub field: &'a str,
    pub why: Error,
}

/// What one of the items says that the one won't ([`left_out`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LeftOut<'a> {
    pub field: String,
    /// The item's.
    pub key: &'a str,
    pub value: String,
}

impl Choice {
    pub fn field(&self, name: &str) -> Option<&Value> {
        self.fields.iter().find(|(n, _)| n == name).map(|(_, v)| v).filter(|v| !v.latex().trim().is_empty())
    }

    /// The text of the field `name`, as a person reads it.
    pub fn shown(&self, name: &str) -> String {
        self.field(name).map(|v| bibtex_text::value_shown(name, v)).unwrap_or_default()
    }

    /// Give it the field `name` as `value` has it, or none.
    pub fn set(&mut self, name: &str, value: Option<Value>) {
        let at = self.fields.iter().position(|(n, _)| n == name);
        match (at, value) {
            (Some(at), Some(v)) => self.fields[at].1 = v,
            (Some(at), None) => drop(self.fields.remove(at)),
            (None, Some(v)) => self.fields.push((name.to_string(), v)),
            (None, None) => {}
        }
    }

    /// Give it the field `name` as a person typed it over what [`Choice::shown`] gives: as one of the
    /// items has it where that reads the same.
    pub fn set_typed(&mut self, sources: &[Source], name: &str, text: &str) {
        let text = text.trim();
        if self.shown(name) == text {
            return;
        }
        let theirs = sources.iter().filter_map(|s| s.entry.get(name)).find(|v| bibtex_text::value_shown(name, v) == text);
        self.set(name, theirs.cloned().or_else(|| bibtex_text::value(name, self.field(name), text)));
    }

    /// Its type and its fields as an entry, sound or not.
    pub fn work(&self) -> Entry {
        let mut e = Entry::new(&self.kind, "");
        for (name, value) in &self.fields {
            e.put(name, value.clone());
        }
        e
    }

    /// What kind of work it is.
    pub fn item_type(&self) -> ItemType {
        ItemType::of(&self.work())
    }

    /// Make it the kind of work `e` is: its entry type, with the subtype where that says it.
    pub fn set_type(&mut self, e: &Entry) {
        if item_type::subtype_says(&self.work()) {
            self.set(SUBTYPE, None);
        }
        self.kind.clone_from(&e.kind);
        if item_type::subtype_says(e) {
            self.set(SUBTYPE, e.get(SUBTYPE).cloned());
        }
    }

    /// The first field whose text an entry can't have.
    pub fn unsound(&self) -> Option<Unsound<'_>> {
        self.fields.iter().find_map(|(field, v)| Some(Unsound { field, why: edit::checked_field(field, &v.latex()).err()? }))
    }

    /// All of the item at `at`, and nothing of the others.
    pub fn all_of(sources: &[Source], at: usize) -> Choice {
        let entry = sources.get(at).map(|s| &s.entry);
        Choice {
            base: at,
            key: at,
            pdf: if pdf_of(sources, at).is_some() { Some(at) } else { (0..sources.len()).find(|i| pdf_of(sources, *i).is_some()) },
            kind: entry.map_or_default(|e| e.kind.clone()),
            fields: entry.map_or_default(|e| e.fields.iter().filter(|f| f.name != IDS).map(|f| (f.name.clone(), f.value.clone())).collect()),
        }
    }

    /// The entry it comes to, under the key it keeps.
    fn entry(&self, sources: &[Source]) -> Result<Entry> {
        let key = sources.get(self.key).map_or_default(Source::key);
        if !crate::bibtex::is_entry_type(&self.kind) {
            return Err(Error::new(ErrorKind::InvalidArgument, format!("{:?} isn't a BibTeX entry type", self.kind)));
        }
        let mut out = Entry::new(&self.kind, key);
        for (name, value) in &self.fields {
            if edit::checked_field(name, &value.latex())?.is_some() {
                out.put(name, value.clone());
            }
        }
        let mut ids: Vec<String> = Vec::new();
        let theirs = sources.iter().flat_map(|s| s.entry.clean(IDS).unwrap_or_default().split(',').map(|k| k.trim().to_string()).collect::<Vec<_>>());
        for k in sources.iter().map(|s| s.key().to_string()).chain(theirs).filter(|k| !k.is_empty()) {
            if k != key && !ids.contains(&k) {
                ids.push(k);
            }
        }
        if !ids.is_empty() {
            out.set(IDS, ids.join(", "));
        }
        Ok(out)
    }
}

/// The field for an entry's other keys: this program's own business here.
const IDS: &str = "ids";
/// The field that says what kind of work it is where the entry type leaves it open.
const SUBTYPE: &str = "entrysubtype";

/// Whether a file is more than an address: its bytes are there, or are known.
fn is_known(item: &Item, name: &str) -> bool {
    item.attachments().iter().any(|a| a.name == name && (a.on_disk || a.hash.is_some()))
}

/// What the item at `at` opens with (a PDF, or a book), by its name. One that was never downloaded is none while another
/// item has one: that is what it was waiting for.
fn pdf_of(sources: &[Source], at: usize) -> Option<&str> {
    let own = sources.get(at)?;
    let name = own.item.main_attachment()?;
    let known = |s: &Source| s.item.main_attachment().is_some_and(|n| is_known(&s.item, n));
    (known(own) || !sources.iter().any(known)).then_some(name)
}

/// What says where and when a work came out. It is one thing: another's page numbers beside this
/// one's journal would be wrong, not more complete.
const PUBLISHED: &[&str] = &[
    "journal", "booktitle", "booksubtitle", "maintitle", "eventtitle", "eventdate", "volume", "number", "issue", "pages", "pagetotal", "eid", "articleno", "numpages", "series", "publisher", "address", "organization", "institution", "school", "edition", "chapter", "date", "year", "month", "day", "issn", "isbn", "doi", "editor", "howpublished", "type", SUBTYPE, "pubstate", "version", "crossref", "xref",
];
/// The same of its address in a preprint archive.
const ARCHIVED: &[&str] = &["eprint", "archiveprefix", "primaryclass", "eprinttype", "eprintclass"];

/// Where it came out, as far as that is more than an archive of preprints.
fn venue(e: &Entry) -> Option<String> {
    e.venue().filter(|v| {
        let v = v.to_lowercase();
        !v.contains("arxiv") && v != "corr"
    })
}

fn plain(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

/// Whether two entries can be of one publication: nothing both say of it differs.
fn same_publication(a: &Entry, b: &Entry) -> bool {
    let agree = |f: &dyn Fn(&Entry) -> Option<String>| f(a).zip(f(b)).is_none_or(|(a, b)| plain(&a) == plain(&b));
    a.kind == b.kind && venue(a).is_some() == venue(b).is_some() && agree(&venue) && agree(&Entry::year) && agree(&|e| e.clean("doi").map(|d| ids::doi_key(&d)))
}

/// What a person would most often choose: the item that says most as it is, a published one before
/// a preprint, and from the others what it lacks.
pub fn suggest(sources: &[Source]) -> Choice {
    let mut order: Vec<usize> = (0..sources.len()).collect();
    let said = |s: &Source| s.entry.fields.iter().filter(|f| !f.value.clean().is_empty()).count();
    order.sort_by_key(|i| sources.get(*i).map(|s| (s.item.incomplete, venue(&s.entry).is_none(), std::cmp::Reverse(said(s)))));
    let base = order.first().copied().unwrap_or_default();
    let mut out = Choice::all_of(sources, base);
    let Some(first) = sources.get(base).map(|s| &s.entry) else { return out };
    for s in order.iter().skip(1).filter_map(|i| sources.get(*i)) {
        let e = &s.entry;
        let (publication, archive) = (same_publication(first, e), first.clean("eprint").zip(e.clean("eprint")).is_none_or(|(a, b)| plain(&a) == plain(&b)));
        let taken: Vec<&str> = e
            .fields
            .iter()
            .filter(|f| !f.value.latex().trim().is_empty())
            .map(|f| f.name.as_str())
            .filter(|n| *n != IDS && out.field(n).is_none() && (!PUBLISHED.contains(n) || publication) && (!ARCHIVED.contains(n) || archive))
            // Two names of one thing.
            .filter(|n| !(*n == "date" && out.field("year").is_some() || *n == "year" && out.field("date").is_some()))
            // The day an address was looked at is of that address.
            .filter(|n| *n != "urldate" || out.field("url").is_none_or(|u| e.get("url") == Some(u)))
            .collect();
        for n in taken {
            out.set(n, e.get(n).cloned());
        }
    }
    out
}

/// What the items are compared by.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum What {
    Key,
    Kind,
    Pdf,
    Field(String),
}

/// How the items' values of one thing are to each other.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum How {
    /// Two say different things of it.
    Differ,
    /// Some don't have it, and the others say the same.
    Lacking,
    Same,
}

/// One thing the items are compared by, and what each has for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub what: What,
    /// One for each item: the PDF's name, a field's text as a person reads it
    /// ([`bibtex_text::value_shown`]).
    pub values: Vec<Option<String>>,
    pub how: How,
}

/// The items beside each other: their keys, what kind of work each is, their PDFs, then every field
/// one of them has, as the canonical text orders them, those that differ first.
pub fn rows(sources: &[Source]) -> Vec<Row> {
    let row = |what: What, values: Vec<Option<String>>, as_same: &dyn Fn(usize, &str) -> String| {
        let known: Vec<String> = values.iter().enumerate().filter_map(|(i, v)| Some(as_same(i, v.as_deref()?))).collect();
        let how = if known.windows(2).any(|w| w[0] != w[1]) {
            How::Differ
        } else if known.len() < values.len() {
            How::Lacking
        } else {
            How::Same
        };
        Row { what, values, how }
    };
    let as_is = |_: usize, v: &str| v.to_string();
    let mut out = vec![
        row(What::Key, sources.iter().map(|s| Some(s.key().to_string())).collect(), &as_is),
        // As finely as the list tells them apart: a preprint and a web page can both be `misc`.
        row(What::Kind, sources.iter().map(|s| Some(s.entry.kind.clone())).collect(), &|i, v| sources.get(i).map_or(v, |s| ItemType::of(&s.entry).id()).to_string()),
    ];
    let pdfs: Vec<Option<String>> = (0..sources.len()).map(|i| pdf_of(sources, i).map(str::to_string)).collect();
    if pdfs.iter().any(Option::is_some) {
        // By what is in it where that is known: two items' PDFs are called differently.
        out.push(row(What::Pdf, pdfs, &|i, v| sources.get(i).and_then(|s| s.item.main_hash()).unwrap_or(v).to_string()));
    }
    // Every field with its first value, for the order. A subtype that says the kind of work goes
    // with that.
    let mut all = Entry::new("misc", "");
    for s in sources {
        let said = item_type::subtype_says(&s.entry);
        for f in s.entry.fields.iter().filter(|f| f.name != IDS && !(said && f.name == SUBTYPE)) {
            if all.get(&f.name).is_none() {
                all.fields.push(f.clone());
            }
        }
    }
    all.sort_fields();
    let mut fields: Vec<Row> = all
        .fields
        .iter()
        .map(|f| {
            let values = sources.iter().map(|s| s.entry.get(&f.name).map(|v| bibtex_text::value_shown(&f.name, v)).filter(|v| !v.trim().is_empty())).collect();
            row(What::Field(f.name.clone()), values, &|_, v| if f.name == "doi" { ids::doi_key(v) } else { v.split_whitespace().collect::<Vec<_>>().join(" ") })
        })
        .filter(|r| r.values.iter().any(Option::is_some))
        .collect();
    fields.sort_by_key(|r| r.how);
    out.extend(fields);
    out
}

/// What was chosen that `choice` isn't any more, of fields the items disagree on: for a caller that
/// can't show them beside each other, what each of the others said, as `ref.bib` has it.
pub fn left_out<'a>(sources: &'a [Source], choice: &Choice) -> Vec<LeftOut<'a>> {
    let mut out = Vec::new();
    for r in rows(sources).into_iter().filter(|r| r.how != How::Same) {
        let What::Field(name) = &r.what else { continue };
        let now = plain(&choice.shown(name));
        for (s, v) in sources.iter().zip(&r.values) {
            if v.as_ref().is_some_and(|v| plain(v) != now) {
                out.push(LeftOut { field: name.clone(), key: s.key(), value: edit::field_source(&s.entry, name) });
            }
        }
    }
    out
}

/// What `choice` makes of the items `sources`, worked out from their files as they are now. Nothing
/// is changed. `Changed` when one of them isn't as it was read: what was chosen from isn't there
/// any more.
pub fn plan(project: &Project, sources: &[Source], choice: &Choice) -> Result<Plan> {
    if let Some(s) = sources.iter().find(|s| s.is_stale()) {
        return Err(changed(s));
    }
    files::plan(project, sources, choice)
}

fn changed(s: &Source) -> Error {
    Error::new(ErrorKind::Changed, format!("{} has changed meanwhile: look at it again before merging", s.key())).at(&s.item.dir)
}

/// The collections the one is in: its own first.
fn collections_of(sources: &[Source], links: &[&crate::link::Link], base: usize) -> Vec<Collection> {
    let own = sources.get(base).into_iter().chain(sources).map(|s| &s.item.collection);
    let mut out: Vec<Collection> = Vec::new();
    for c in own.chain(links.iter().map(|l| &l.collection)) {
        if !out.contains(c) {
            out.push(c.clone());
        }
    }
    out
}

/// Whether two keys name one item (they differ in case at most).
fn same_key(a: &Path, k: &str) -> bool {
    a.file_name().is_some_and(|n| key::same(&n.to_string_lossy(), k))
}
