//! What an import will do, worked out before anything is written: a dry run is this and no more.
//! Every name a file gets is decided here, so no two of an item's can be the same.

mod again;
mod find;
mod folders;
mod loose;

use crate::entry;
use crate::marks::has_words;
use crate::names::{self, Taken};
use crate::note::plain;
use crate::source::{Annotation, Attachment, Data, Held, Item, Library, Location, Note, Object, Tag, uri_path};
use find::{ASSET_EXT, Found, PLAIN_TITLES, find, is_html, kind, last_part, web};
use folders::Folders;
use lanti_library::bibtex::Entry;
use lanti_library::ids::EntryIds;
use lanti_library::ingest::dup::{self, Index, Rule};
use lanti_library::item::{ASSETS_DIR, is_item_file};
use crate::{Error, ErrorKind, Result};
use lanti_library::{Collection, FileKind, Project, collection, key};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

pub use again::MoreJob;
pub use loose::{LooseNote, LoosePicture, ending};

#[derive(Clone, Debug, Default)]
pub struct Options {
    /// The libraries to bring in, by [`Library::id`] ([`Data::libraries_named`] finds them by name).
    /// `None`: the person's own.
    pub libraries: Option<Vec<i64>>,
    /// Collection folders everything goes under; empty: the reference directory's top.
    pub collection: Collection,
    /// Bring in the papers the project has already, too.
    pub force: bool,
}

/// Something that couldn't come in as it was, and the item came in without it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    pub kind: ProblemKind,
    pub message: String,
}

/// What a [`Problem`] is, with what it is about by the name it has there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProblemKind {
    /// A file that isn't on this computer.
    MissingFile(String),
    /// A file that couldn't be copied.
    UnreadableFile(String),
    /// The citation key it has in Zotero couldn't be kept.
    KeyChanged,
    /// An annotation on this file has no place this app reads.
    AnnotationSkipped(String),
    /// It isn't linked in this collection.
    LinkFailed(String),
    /// What it is related to in Zotero isn't written here.
    RelateFailed,
}

impl ProblemKind {
    /// The plain word reports use.
    pub fn code(&self) -> &'static str {
        match self {
            ProblemKind::MissingFile(_) => "missing_file",
            ProblemKind::UnreadableFile(_) => "unreadable_file",
            ProblemKind::KeyChanged => "key_changed",
            ProblemKind::AnnotationSkipped(_) => "annotation_skipped",
            ProblemKind::LinkFailed(_) => "link_failed",
            ProblemKind::RelateFailed => "relate_failed",
        }
    }
}

impl Problem {
    pub(crate) fn new(kind: ProblemKind, message: impl Into<String>) -> Self {
        Problem { kind, message: message.into() }
    }
}

/// A file an item gets.
#[derive(Clone, Debug)]
pub struct FileJob {
    /// The attachment's place in [`Data::attachments`].
    pub attachment: usize,
    /// What the table of what is still to come calls it (`Metadata::zotero_left`): Zotero's key,
    /// and for a file beside an attachment's own its path there, too.
    pub key: String,
    /// Where it is; `None` when it isn't on this disk.
    pub from: Option<PathBuf>,
    /// Its path in the item's folder.
    pub name: String,
    /// The item's own PDF, called by its key.
    pub main: bool,
    pub url: Option<String>,
    /// The other files of its folder in Zotero (a web page's pictures and styles), and the
    /// folder in the item they go into, by the same relative paths.
    pub rest: Vec<PathBuf>,
    pub rest_dir: String,
    /// Its annotations go into the item's annotation file with it.
    pub marks: bool,
}

impl FileJob {
    pub fn is_asset(&self) -> bool {
        lanti_library::lock::is_asset(&self.name)
    }

    /// It and each of the files beside it: what the table of what is still to come calls it, and
    /// where that says it goes.
    pub fn places(&self) -> impl Iterator<Item = (String, String)> {
        let own = (self.key.clone(), if self.main { again::main(names::split(&self.name).1) } else { self.name.clone() });
        std::iter::once(own).chain(self.rest.iter().map(|r| {
            let rel = r.iter().map(std::ffi::OsStr::to_string_lossy).collect::<Vec<_>>().join("/");
            (format!("{}/{rel}", self.key), format!("{}/{rel}", self.rest_dir))
        }))
    }

    /// Whether the annotation file has places for what is marked on it.
    pub fn has_places(&self) -> bool {
        !self.is_asset() && FileKind::of_name(&self.name).is_some()
    }

    /// Whether `lock.toml` lists it: every attachment that came or can be fetched, or has
    /// annotations; of the assets, those that can be fetched again.
    pub fn is_listed(&self, came: bool) -> bool {
        if self.is_asset() { self.url.is_some() && self.rest.is_empty() } else { came || self.url.is_some() || self.marks }
    }
}

/// The annotations of a file the annotation file has no places for (a web page), as a Markdown file.
#[derive(Clone, Debug)]
pub struct TextJob {
    pub attachment: usize,
    /// Its file's name, in `assets/`.
    pub name: String,
    /// What the file they are on is called.
    pub of: String,
}

/// A picture in a note: where it is, when it is on this disk, and its name beside the note.
#[derive(Clone, Debug)]
pub struct Picture {
    pub key: String,
    pub from: Option<PathBuf>,
    pub name: String,
}

#[derive(Clone, Debug)]
pub struct NoteJob {
    /// Its file's name: in `assets/`, or in the collection's folder for a note on its own.
    pub name: String,
    pub html: String,
    pub pictures: Vec<Picture>,
}

impl NoteJob {
    /// The pictures it comes without.
    pub fn problems(&self) -> Vec<Problem> {
        self.pictures.iter().filter(|p| p.from.is_none()).map(|p| Problem::new(ProblemKind::MissingFile(p.name.clone()), format!("{}, a picture in a note, isn't on this computer", p.name))).collect()
    }
}

/// An item to make.
#[derive(Clone, Debug)]
pub struct ItemJob {
    /// Zotero's link to it.
    pub link: String,
    pub title: String,
    /// The collection's folder, and the item's in it.
    pub parent: PathBuf,
    /// The folders of the other collections it is in: it gets a link in each.
    pub also: Vec<PathBuf>,
    pub key: String,
    /// The key it has in Zotero, when that one couldn't be kept.
    pub old_key: Option<String>,
    pub entry: Entry,
    /// What says it is a paper the project has; nothing when it is to come in anyway.
    pub ids: EntryIds,
    pub tags: Vec<String>,
    pub added: String,
    /// Made from a file alone: its bibliographic data is still to be found.
    pub incomplete: bool,
    pub files: Vec<FileJob>,
    pub texts: Vec<TextJob>,
    pub notes: Vec<NoteJob>,
    /// Web addresses attached to it.
    pub links: Vec<WebLink>,
    /// Related items, as Zotero's paths.
    pub related: Vec<String>,
    pub problems: Vec<Problem>,
}

/// An item left out, and why.
#[derive(Clone, Debug)]
pub enum Left {
    /// An earlier import made this one.
    Already { key: String },
    /// The project has the paper, from elsewhere.
    Duplicate { rule: Rule, key: String },
}

#[derive(Clone, Debug)]
pub struct LeftOut {
    /// Zotero's link to it.
    pub link: String,
    pub title: String,
    pub why: Left,
    /// What an earlier import couldn't bring of it, and this one can't either.
    pub problems: Vec<Problem>,
}

/// What an import will do ([`plan()`]), for [`run`](crate::run) to do it.
#[derive(Clone, Debug)]
pub struct Plan<'a> {
    /// What it was made from.
    pub(crate) data: &'a Data,
    /// Folders for collections, parents first.
    pub(crate) folders: Vec<PathBuf>,
    pub(crate) items: Vec<ItemJob>,
    /// Items an earlier import made, for what it couldn't bring.
    pub(crate) more: Vec<MoreJob>,
    pub(crate) notes: Vec<LooseNote>,
    /// Pictures an earlier import missed of notes that belong to no item.
    pub(crate) pictures: Vec<LoosePicture>,
    pub(crate) left: Vec<LeftOut>,
    /// The annotations on each attachment, by its place in [`Data::attachments`].
    pub(crate) marks: HashMap<usize, Vec<Annotation>>,
    /// Zotero's path of an item → its citation key here, for citations and related items.
    pub(crate) keys: HashMap<String, String>,
    /// The libraries brought in.
    pub libraries: Vec<Library>,
}

/// The libraries `wanted` are.
fn pick(data: &Data, wanted: Option<&[i64]>) -> Result<Vec<Library>> {
    let Some(ids) = wanted else { return Ok(data.libraries.iter().filter(|l| l.group.is_none()).cloned().collect()) };
    let mut out: Vec<Library> = Vec::new();
    for id in ids {
        let l = data.libraries.iter().find(|l| l.id == *id).ok_or_else(|| Error::zotero(ErrorKind::NoSuchLibrary, format!("Zotero has no library with the id {id}"), None))?;
        if !out.iter().any(|o| o.id == l.id) {
            out.push(l.clone());
        }
    }
    Ok(out)
}

/// An item of Zotero's, or a file on its own, which becomes one too.
struct One<'a> {
    item: &'a Item,
    /// The file it is made from, by its place in [`Data::attachments`].
    file: Option<usize>,
    /// Zotero's link to it, and its path in Zotero's own links.
    link: String,
    path: String,
    title: String,
    library: i64,
    /// Its attachments, by their places in [`Data::attachments`], and its notes.
    files: &'a [usize],
    notes: &'a [&'a Note],
}

impl One<'_> {
    fn attachments<'d>(&self, data: &'d Data) -> impl Iterator<Item = (usize, &'d Attachment)> {
        self.files.iter().filter_map(|&i| Some((i, data.attachments.get(i)?)))
    }

    /// Its tags, those of its attachments and notes among them.
    fn tags(&self, data: &Data) -> Vec<Tag> {
        let mut tags = self.item.object.tags.clone();
        if self.file.is_none() {
            tags.extend(self.attachments(data).flat_map(|(_, a)| a.object.tags.iter().cloned()));
        }
        tags.extend(self.notes.iter().flat_map(|n| n.object.tags.iter().cloned()));
        tags
    }

    /// The words written on it: the notes of its own, then those on its attachments, whatever
    /// became of the files.
    fn words<'d>(&self, data: &'d Data) -> Vec<Words<'d>>
    where
        Self: 'd,
    {
        let mut out: Vec<Words> = self.notes.iter().filter(|n| is_written(&n.html)).map(|n| Words { of: n.object.id, title: n.title.clone(), html: &n.html }).collect();
        out.extend(self.attachments(data).filter(|(_, a)| is_written(&a.note)).map(|(_, a)| {
            let title = a.title.trim();
            let name = a.file_name();
            let called = if name.is_empty() || !(title.is_empty() || PLAIN_TITLES.contains(&title.to_lowercase().as_str())) { title } else { name };
            Words { of: a.object.id, title: format!("{} notes", names::split(called).0), html: &a.note }
        }));
        out
    }
}

/// A note to write: Zotero's number for what has it, and what it is called.
struct Words<'a> {
    of: i64,
    title: String,
    html: &'a str,
}

/// Whether a note has anything in it: Zotero keeps the wrapper of an emptied one.
fn is_written(html: &str) -> bool {
    html.contains("<img") || !plain(html).is_empty()
}

fn link(l: &Library, o: &Object) -> String {
    format!("zotero://select/{}/items/{}", l.path(), o.key)
}

/// A web address attached to an item.
#[derive(Clone, Debug)]
pub struct WebLink {
    /// Empty when it was given none.
    pub title: String,
    pub url: String,
}

/// What an item's folder gets besides its entry.
#[derive(Default)]
struct Contents {
    files: Vec<FileJob>,
    texts: Vec<TextJob>,
    notes: Vec<NoteJob>,
    links: Vec<WebLink>,
    problems: Vec<Problem>,
}

/// The names an item's files don't get: they are its own files'.
fn own_names() -> Taken {
    let mut taken = Taken::default();
    for n in [ASSETS_DIR, "ref.bib", "metadata.toml", "lock.toml", "annotation.jsonc", "links.md"] {
        taken.add(n);
    }
    taken
}

struct Planner<'a> {
    data: &'a Data,
    at: &'a Location,
    index: &'a Index,
    /// By the note they are in.
    pictures: HashMap<i64, Vec<usize>>,
    marks: HashMap<usize, Vec<Annotation>>,
    folders: Folders,
    /// Keys given out, without case, and those kept as another name of an item's (`ids`).
    keys: HashSet<String>,
    /// How many suffixes each base has had tried (`key::with_suffix_from`): 12,000 items of one
    /// author and year would each try all those before.
    tried: HashMap<String, usize>,
}

impl Planner<'_> {
    fn pictures(&self, note: i64, stem: &str, taken: &mut Taken) -> Vec<Picture> {
        let mut out = Vec::new();
        for a in self.pictures.get(&note).into_iter().flatten().filter_map(|i| self.data.attachments.get(*i)) {
            let f = find(a, self.at);
            let ext = names::split(&f.name).1;
            let ext = if ext.is_empty() { "png" } else { ext };
            out.push(Picture { key: a.object.key.clone(), from: f.from, name: taken.free(&format!("{stem} {}.{ext}", out.len() + 1)) });
        }
        out
    }

    /// The key for `entry`: Zotero's when it can be a folder's name and is free, else a new one.
    /// The old one when it couldn't be kept, which the entry keeps as another of its names.
    fn key(&mut self, entry: &mut Entry, item: &Item, old: Option<String>, file_name: Option<&str>, parents: &[&PathBuf]) -> (String, Option<String>) {
        // Free in every folder it gets one in: its own and its links'.
        let taken = |k: &str| self.is_taken(k) || parents.iter().any(|p| self.folders.has(p, k) || p.join(k).exists());
        let k = match &old {
            Some(k) if key::is_valid(k) && !key::is_reserved(k) && !taken(k) => k.clone(),
            _ => {
                let base = key::base(Some(&entry::for_key(entry, item)), file_name);
                let mut n = self.tried.get(&base).copied().unwrap_or_default();
                let k = key::with_suffix_from(&base, &mut n, taken);
                self.tried.insert(base, n);
                k
            }
        };
        self.keys.insert(k.to_ascii_lowercase());
        let changed = old.filter(|o| *o != k);
        // Biber finds an entry by `ids` too, so a text citing the old key still compiles; a key
        // two items share, or with a character BibTeX can't take, would break the file.
        if let Some(o) = changed.as_ref().filter(|o| !o.contains(|c: char| c.is_whitespace() || ",{}()\"=#%\\~'".contains(c)) && !self.is_taken(o)) {
            entry.set("ids", o.as_str());
            self.keys.insert(o.to_ascii_lowercase());
        }
        entry.key.clone_from(&k);
        (k, changed)
    }

    fn is_taken(&self, k: &str) -> bool {
        self.index.is_taken(k) || self.keys.contains(&k.to_ascii_lowercase())
    }

    /// What attachment `i` becomes in the folder of an item whose names are `taken`: `<main>.pdf`, `<main>.epub`
    /// when it is to be the item's own PDF.
    fn file(&self, i: usize, a: &Attachment, f: Found, main: Option<&str>, taken: &mut Taken) -> FileJob {
        let ext = names::split(&f.name).1.to_ascii_lowercase();
        let kind = kind(a, &f.name);
        let ext = kind.filter(|_| ext.is_empty()).map_or(ext, |k| k.ext().to_string());
        let asset = kind.is_none() && (ASSET_EXT.contains(&ext.as_str()) || is_html(a, &f.name) || ["video/", "audio/", "image/"].iter().any(|p| a.mime.starts_with(p)));
        let title = a.title.trim();
        let stem = names::split(&f.name).0;
        // A title the person wrote says more than `41586_2020_ESM.pdf`.
        let say = if !title.is_empty() && web(title).is_none() && !PLAIN_TITLES.contains(&title.to_lowercase().as_str()) { names::split(title).0 } else { stem };
        let name = main.map_or_else(|| names::file(&if ext.is_empty() { say.to_string() } else { format!("{say}.{ext}") }), |k| format!("{k}.{}", kind.unwrap_or(FileKind::Pdf).ext()));
        let name = if main.is_none() && !asset && is_item_file(&name) { format!("file-{name}") } else { name };
        let folder = asset && is_html(a, &f.name) && !f.rest.is_empty();
        let mut job = FileJob { attachment: i, key: a.object.key.clone(), from: f.from, name: String::new(), main: main.is_some(), url: web(&a.url), rest: f.rest, rest_dir: String::new(), marks: false };
        if folder {
            // A saved page and what it shows keep their names: it links to them.
            let dir = taken.free(names::split(&name).0);
            job.rest_dir = format!("{ASSETS_DIR}/{dir}");
            job.name = format!("{ASSETS_DIR}/{dir}/{}", names::file(&f.name));
        } else if asset {
            job.name = format!("{ASSETS_DIR}/{}", taken.free(&name));
        } else {
            job.name = taken.free(&name);
        }
        if !folder && !job.rest.is_empty() {
            job.rest_dir = format!("{ASSETS_DIR}/{}", taken.free(&format!("{} files", names::split(&name).0)));
        }
        job.marks = job.has_places() && self.marks.contains_key(&i);
        job
    }

    /// The file for the annotations on `f`, when they can't go into the annotation file.
    fn text(&self, f: &FileJob, taken: &mut Taken) -> Option<TextJob> {
        self.marks.get(&f.attachment).filter(|m| !f.has_places() && m.iter().any(has_words))?;
        let of = last_part(&f.name).to_string();
        // Of a page with files of its own, by its folder: every one of them is called `index`.
        let by = if !f.rest_dir.is_empty() && f.name.starts_with(&f.rest_dir) { last_part(&f.rest_dir) } else { &of };
        let name = taken.free(&format!("{by} annotations.md"));
        Some(TextJob { attachment: f.attachment, name, of })
    }

    fn contents(&self, one: &One, k: &str) -> Contents {
        let mut taken = own_names();
        let mut out = Contents::default();
        let url = one.item.field("url").unwrap_or("");
        let mut found: Vec<(usize, &Attachment, Found)> = Vec::new();
        for (i, a) in one.attachments(self.data) {
            if a.held == Held::Url {
                if let Some(u) = web(&a.url).filter(|u| u.trim_end_matches('/') != url.trim_end_matches('/')) {
                    out.links.push(WebLink { title: a.title.trim().to_string(), url: u });
                }
            } else {
                found.push((i, a, find(a, self.at)));
            }
        }
        // Zotero's own order for the one it opens: PDFs, then the one from the item's address,
        // then the oldest; one that is on the disk before one that isn't.
        found.sort_by_key(|(_, a, f)| (kind(a, &f.name).map_or(FileKind::ALL.len(), |k| k as usize), f.from.is_none(), a.url.is_empty() || a.url != url, a.object.added.clone(), a.object.id));
        for (i, a, f) in found {
            if f.from.is_none() {
                out.problems.push(missing(a, &f));
            }
            // One of each, as they are named when added here.
            let main = kind(a, &f.name).filter(|kind| !out.files.iter().any(|f| f.main && FileKind::of_name(&f.name) == Some(*kind))).map(|_| k);
            let job = self.file(i, a, f, main, &mut taken);
            out.files.push(job);
        }
        out.texts = out.files.iter().filter_map(|f| self.text(f, &mut taken)).collect();
        out.notes = self.notes(one.words(self.data), &mut taken, &mut out.problems);
        out
    }

    /// Notes as files in a folder whose names are `taken`; a single one is `notes.md`.
    fn notes(&self, words: Vec<Words>, taken: &mut Taken, problems: &mut Vec<Problem>) -> Vec<NoteJob> {
        let single = words.len() == 1;
        let mut out = Vec::new();
        for w in words {
            let name = if single { "notes.md".to_string() } else { names::file(&format!("{}.md", if w.title.trim().is_empty() { "note" } else { w.title.trim() })) };
            let name = taken.free(&name);
            let pictures = self.pictures(w.of, names::split(&name).0, taken);
            let job = NoteJob { name, html: w.html.to_string(), pictures };
            problems.extend(job.problems());
            out.push(job);
        }
        out
    }

    /// `one` as an item to make, or why it is left out.
    fn item(&mut self, one: &One, lib: &lanti_library::Library, force: bool) -> std::result::Result<ItemJob, LeftOut> {
        let item = one.item;
        let tags = one.tags(self.data);
        let mut keywords: Vec<String> = Vec::new();
        for t in &tags {
            if t.automatic && !keywords.contains(&t.name) {
                keywords.push(t.name.clone());
            }
        }
        let (mut e, old) = entry::of(item, keywords);
        let old = old.or_else(|| self.data.bbt_keys.get(&(one.library, item.object.key.clone())).cloned());
        let mut ids = EntryIds::default();
        if !force {
            ids = dup::entry_ids(&e);
            if let Some((rule, at)) = self.index.by_ids(&ids, None)
                && let Some(there) = lib.items.get(at)
            {
                return Err(LeftOut { link: one.link.clone(), title: one.title.clone(), why: Left::Duplicate { rule, key: there.key.clone() }, problems: Vec::new() });
            }
        }
        let (home, others) = self.folders.choose(&item.collections, one.library);
        let parent = self.folders.dir(&home);
        let also: Vec<PathBuf> = others.iter().map(|o| self.folders.dir(o)).collect();
        let file_name = one.file.and_then(|f| self.data.attachments.get(f)).map(|a| a.file_name().to_string());
        let (k, old_key) = self.key(&mut e, item, old, file_name.as_deref(), &also.iter().chain([&parent]).collect::<Vec<_>>());
        let mut c = self.contents(one, &k);
        if let Some(o) = &old_key {
            c.problems.insert(0, Problem::new(ProblemKind::KeyChanged, format!("the citation key {o} is {k} here")));
        }
        Ok(ItemJob {
            link: one.link.clone(),
            title: one.title.clone(),
            parent,
            also,
            key: k,
            old_key,
            entry: e,
            ids,
            tags: tags.into_iter().filter(|t| !t.automatic).map(|t| t.name).collect(),
            added: item.object.added.clone(),
            incomplete: one.file.is_some(),
            files: c.files,
            texts: c.texts,
            notes: c.notes,
            links: c.links,
            related: item.related.clone(),
            problems: c.problems,
        })
    }
}

/// That attachment `a` isn't there to copy.
fn missing(a: &Attachment, f: &Found) -> Problem {
    Problem::new(ProblemKind::MissingFile(if f.name.is_empty() { a.title.clone() } else { f.name.clone() }), f.why.clone())
}

/// The files that are in no item, as items to be completed.
fn alone(data: &Data) -> Vec<(usize, Item)> {
    let own = data.attachments.iter().enumerate().filter(|(_, a)| a.parent.is_none() && a.held != Held::Embedded);
    own.map(|(i, a)| {
        let title = if a.title.trim().is_empty() { a.file_name() } else { a.title.trim() };
        let stem = names::split(title).0;
        let mut fields = vec![("title".to_string(), stem.to_string())];
        fields.extend(web(&a.url).map(|u| ("url".to_string(), u)));
        (i, Item { object: a.object.clone(), kind: if a.held == Held::Url { "webpage" } else { "document" }.to_string(), fields, creators: Vec::new(), collections: a.collections.clone(), related: Vec::new() })
    })
    .collect()
}

fn title_of(item: &Item) -> String {
    item.fields.iter().find(|(k, _)| k == "title").or_else(|| item.fields.iter().find(|(k, _)| ref_formats::schema::base_field(&item.kind, k) == "title")).map_or_default(|(_, v)| plain(v))
}

/// The reference directory everything goes into, and the collection in it.
fn place(project: &Project, collection: &Collection) -> Result<(PathBuf, Collection)> {
    let to = collection::target(project, collection)?;
    Ok((project.root.join(to.refs), to.collection))
}

/// The annotations on each attachment, by its place in [`Data::attachments`].
fn marks_of(data: &Data) -> HashMap<usize, Vec<Annotation>> {
    let by_id: HashMap<i64, usize> = data.attachments.iter().enumerate().map(|(i, a)| (a.object.id, i)).collect();
    let mut marks: HashMap<usize, Vec<Annotation>> = HashMap::new();
    for m in &data.annotations {
        if let Some(i) = by_id.get(&m.parent) {
            marks.entry(*i).or_default().push(m.clone());
        }
    }
    marks
}

/// Work out the import of `data` into the project `lib` was read from.
pub fn plan<'a>(data: &'a Data, lib: &lanti_library::Library, options: &Options) -> Result<Plan<'a>> {
    let libraries = pick(data, options.libraries.as_deref())?;
    let (refs, base) = place(&lib.project, &options.collection)?;
    let index = Index::new(lib);
    let before = again::made_before(lib);

    let mut files: HashMap<i64, Vec<usize>> = HashMap::new();
    let mut pictures: HashMap<i64, Vec<usize>> = HashMap::new();
    for (i, a) in data.attachments.iter().enumerate() {
        if let Some(p) = a.parent {
            if a.held == Held::Embedded { &mut pictures } else { &mut files }.entry(p).or_default().push(i);
        }
    }
    let mut notes: HashMap<i64, Vec<&Note>> = HashMap::new();
    for n in &data.notes {
        if let Some(p) = n.parent {
            notes.entry(p).or_default().push(n);
        }
    }
    // A file on its own becomes an item too, to be completed; both by when they were added, so
    // the earlier of two items with one key keeps it.
    let alone = alone(data);
    let mut all: Vec<(&Item, Option<usize>)> = data.items.iter().map(|i| (i, None)).chain(alone.iter().map(|(n, i)| (i, Some(*n)))).collect();
    all.sort_by(|(a, _), (b, _)| (&a.object.added, a.object.id).cmp(&(&b.object.added, b.object.id)));

    let folders = Folders::of(data, &libraries, refs, &base);
    let mut p = Planner { data, at: &data.at, index: &index, pictures, marks: marks_of(data), folders, keys: HashSet::new(), tried: HashMap::new() };
    let mut out = Plan { data, folders: Vec::new(), items: Vec::new(), more: Vec::new(), notes: Vec::new(), pictures: Vec::new(), left: Vec::new(), marks: HashMap::new(), keys: HashMap::new(), libraries: libraries.clone() };
    let mut again: HashSet<i64> = HashSet::new();
    for (item, file) in all {
        let Some(l) = libraries.iter().find(|l| l.id == item.object.library) else { continue };
        let own = file.as_ref().map(std::slice::from_ref);
        let one = One {
            item,
            file,
            link: link(l, &item.object),
            path: format!("{}/items/{}", l.path(), item.object.key),
            title: title_of(item),
            library: l.id,
            files: own.unwrap_or_else(|| files.get(&item.object.id).map_or(&[], Vec::as_slice)),
            notes: notes.get(&item.object.id).map_or(&[], Vec::as_slice),
        };
        if let Some(there) = before.get(&one.link) {
            again.insert(l.id);
            out.keys.extend(there.first().map(|b| (one.path.clone(), b.item.key.clone())));
            p.again(&one, there, &mut out);
            continue;
        }
        match p.item(&one, lib, options.force) {
            Ok(j) => {
                out.keys.insert(one.path, j.key.clone());
                out.items.push(j);
            }
            Err(l) => {
                if let Left::Duplicate { key, .. } = &l.why {
                    out.keys.insert(one.path, key.clone());
                }
                out.left.push(l);
            }
        }
    }
    (out.notes, out.pictures) = p.loose(&libraries, lib);
    let used: Vec<PathBuf> = out.items.iter().flat_map(|i| i.also.iter().chain([&i.parent])).chain(out.notes.iter().map(|n| &n.parent)).cloned().collect();
    out.marks = std::mem::take(&mut p.marks);
    out.folders = p.folders.missing(&again, &used);
    Ok(out)
}

/// The path of the item a citation names ([`uri_path`]), for a note's keys.
pub fn cited(plan: &Plan, uri: &str) -> Option<String> {
    plan.keys.get(&uri_path(uri)?).cloned()
}
