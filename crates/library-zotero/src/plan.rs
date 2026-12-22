//! What an import will do, worked out before anything is written: a dry run is this and no more.

use crate::entry;
use crate::names::{self, Taken};
use crate::source::{Annotation, Attachment, Data, Held, Item, Library, Location, Note, Object, uri_path};
use lanti_library::bibtex::Entry;
use lanti_library::ingest::dup::{Index, Rule};
use lanti_library::ingest::refuse_symlinks;
use lanti_library::item::{ASSETS_DIR, BIB_FILE, is_item_file};
use lanti_library::{Error, Project, Result, ids, key, transfer};
use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default)]
pub struct Options {
    /// The libraries to bring in: `None` is the person's own, else those of these group names
    /// (`My Library`, or an empty name, for the person's own).
    pub libraries: Option<Vec<String>>,
    /// Collection folders everything goes under; empty: the reference directory's top.
    pub collection: String,
    /// Bring in the papers the project has already, too.
    pub force: bool,
    /// Who made the annotations that don't say (`by`); `None` leaves them without a name.
    pub by: Option<String>,
}

/// Something that couldn't come in as it was, and the item came in without it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    /// `missing_file`, `unreadable_file`, `key_changed`, `annotation_skipped`.
    pub code: &'static str,
    pub message: String,
    /// The file it is about, as it is called: empty for a changed key.
    pub file: String,
}

impl Problem {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Problem { code, message: message.into(), file: String::new() }
    }

    /// One about the file called `file`.
    pub fn of_file(code: &'static str, file: &str, message: impl Into<String>) -> Self {
        Problem { file: file.to_string(), ..Problem::new(code, message) }
    }
}

/// A file an item gets.
#[derive(Clone, Debug)]
pub struct FileJob {
    /// The attachment's place in [`Data::attachments`].
    pub attachment: usize,
    /// Where it is; `None` when it isn't on this disk.
    pub from: Option<PathBuf>,
    /// Its path in the item's folder.
    pub name: String,
    pub url: Option<String>,
    /// The other files of its folder in Zotero (a web page's pictures and styles), and the
    /// folder in the item they go into, by the same relative paths.
    pub rest: Vec<PathBuf>,
    pub rest_dir: String,
}

impl FileJob {
    pub fn is_asset(&self) -> bool {
        lanti_library::lock::is_asset(&self.name)
    }
}

/// A picture in a note: where it is, and its name beside the note.
#[derive(Clone, Debug)]
pub struct Picture {
    pub key: String,
    pub from: PathBuf,
    pub name: String,
}

#[derive(Clone, Debug)]
pub struct NoteJob {
    /// Its file's name: in `assets/`, or in the collection's folder for a note on its own.
    pub name: String,
    pub html: String,
    pub pictures: Vec<Picture>,
}

/// An item to make.
#[derive(Clone, Debug)]
pub struct ItemJob {
    /// Zotero's link to it.
    pub link: String,
    pub title: String,
    /// The collection's folder, and the item's in it.
    pub parent: PathBuf,
    pub collection: Vec<String>,
    /// The folders of the other collections it is in: it gets a link in each.
    pub also: Vec<PathBuf>,
    pub key: String,
    /// The key it has in Zotero, when that one couldn't be kept.
    pub old_key: Option<String>,
    pub entry: Entry,
    pub tags: Vec<String>,
    pub added: String,
    /// Made from a file alone: its bibliographic data is still to be found.
    pub incomplete: bool,
    pub files: Vec<FileJob>,
    pub notes: Vec<NoteJob>,
    /// Web addresses attached to it: title and address.
    pub links: Vec<(String, String)>,
    /// Related items, as Zotero's paths.
    pub related: Vec<String>,
    pub problems: Vec<Problem>,
}

/// A note that belongs to no item: a Markdown file in its collection's folder.
#[derive(Clone, Debug)]
pub struct LooseNote {
    pub link: String,
    pub title: String,
    pub parent: PathBuf,
    pub note: NoteJob,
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
pub struct Plan {
    /// Folders for collections, parents first.
    pub folders: Vec<PathBuf>,
    pub items: Vec<ItemJob>,
    pub notes: Vec<LooseNote>,
    /// Link, title, why.
    pub left: Vec<(String, String, Left)>,
    /// The annotations on each attachment, by its place in [`Data::attachments`].
    pub marks: HashMap<usize, Vec<Annotation>>,
    /// Zotero's path of an item → its citation key here, for citations and related items.
    pub keys: HashMap<String, String>,
    /// The libraries brought in.
    pub libraries: Vec<Library>,
}

/// Kinds of file that go into `assets/` whatever Zotero says they are: media, what goes with
/// them, and saved web pages. Papers and data stay attachments.
const ASSET_EXT: &[&str] = &[
    "mp4", "m4v", "mov", "mkv", "webm", "avi", "wmv", "flv", "mpg", "mpeg", "ogv", "3gp", "mp3", "m4a", "m4b", "aac", "wav", "flac", "ogg", "oga", "opus", "aiff", "aif", "wma", "srt", "vtt", "ass", "lrc", "png", "jpg", "jpeg", "gif", "webp", "svg", "bmp", "heic", "avif", "tif", "tiff", "html", "htm", "xhtml",
    "mhtml", "mht", "webarchive", "md",
];

/// Titles Zotero and its translators give a file, which say less than its name.
const PLAIN_TITLES: &[&str] = &["pdf", "epub", "full text", "full text pdf", "fulltext", "full-text pdf", "snapshot", "submitted version", "accepted version", "published version", "attachment", "video", "audio", "image", "preprint pdf", "arxiv.org snapshot", "arxiv fulltext pdf"];

fn is_pdf(a: &Attachment, name: &str) -> bool {
    a.mime == "application/pdf" || names::split(name).1.eq_ignore_ascii_case("pdf")
}

fn is_html(a: &Attachment, name: &str) -> bool {
    a.mime == "text/html" || a.mime == "application/xhtml+xml" || matches!(names::split(name).1.to_ascii_lowercase().as_str(), "html" | "htm" | "xhtml")
}

fn web(url: &str) -> Option<String> {
    let u = url.trim();
    let scheme = u.get(..8).unwrap_or(u).to_ascii_lowercase();
    (scheme.starts_with("http://") || scheme.starts_with("https://")).then(|| u.to_string())
}

/// The last part of a path written on any system.
fn last_part(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

/// Every file under `dir` by relative path but the hidden ones (Zotero's own notes on the file:
/// `.zotero-ft-cache`) and anything reached through a link.
fn files_in(dir: &Path, prefix: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let name = e.file_name();
        let Ok(t) = e.file_type() else { continue };
        if name.as_encoded_bytes().starts_with(b".") {
            continue;
        }
        let rel = prefix.join(&name);
        if t.is_dir() && depth < 16 {
            files_in(&e.path(), &rel, depth + 1, out);
        } else if !t.is_dir() && !t.is_symlink() {
            out.push(rel);
        }
    }
}

/// Where an attachment's file is, its name, and the others in its folder.
struct Found {
    from: Option<PathBuf>,
    name: String,
    rest: Vec<PathBuf>,
}

fn find(a: &Attachment, at: &Location) -> std::result::Result<Found, String> {
    if a.held == Held::Linked {
        let path = match a.path.strip_prefix("attachments:") {
            Some(rel) => match &at.linked_base {
                Some(b) => b.join(rel.replace('\\', "/")),
                None => return Err(format!("{rel} is a linked file, and Zotero has no folder set for those")),
            },
            None => PathBuf::from(&a.path),
        };
        let name = last_part(&a.path.replace("attachments:", "")).to_string();
        // The person's own link to a file is followed; a folder or a device is no attachment.
        let there = std::fs::metadata(&path).is_ok_and(|m| m.is_file());
        return Ok(Found { from: there.then_some(path), name, rest: Vec::new() });
    }
    // A name only: one with a path in it (a shared library's database could hold one) must
    // not reach outside the attachment's own folder.
    let name = last_part(a.path.strip_prefix("storage:").unwrap_or(&a.path)).to_string();
    let key_ok = !a.object.key.is_empty() && a.object.key.bytes().all(|b| b.is_ascii_alphanumeric());
    if !key_ok || name == ".." || name == "." {
        return Err(format!("{:?} isn't a stored file's name", a.path));
    }
    let dir = at.data.join("storage").join(&a.object.key);
    let mut all = Vec::new();
    files_in(&dir, Path::new(""), 0, &mut all);
    all.sort();
    let own = dir.join(&name);
    if !name.is_empty() && std::fs::metadata(&own).is_ok_and(|m| m.is_file()) {
        all.retain(|r| *r != Path::new(&name));
        return Ok(Found { from: Some(own), name, rest: all });
    }
    // Zotero looks for the name in the other Unicode form too, and a file renamed by hand is
    // still the only one there.
    match all.as_slice() {
        [one] => Ok(Found { from: Some(dir.join(one)), name: one.to_string_lossy().into_owned(), rest: Vec::new() }),
        _ => Ok(Found { from: None, name, rest: Vec::new() }),
    }
}

/// The collections as folders: each one's path under the reference directory.
struct Folders {
    refs: PathBuf,
    /// By library: where its top is.
    tops: HashMap<i64, Vec<String>>,
    of: HashMap<i64, Vec<String>>,
    /// Names in each folder that are given out: collections, items, notes.
    taken: HashMap<PathBuf, Taken>,
    made: Vec<PathBuf>,
}

impl Folders {
    fn dir(&self, path: &[String]) -> PathBuf {
        path.iter().fold(self.refs.clone(), |d, p| d.join(p))
    }

    /// The folder for a collection `name` in `parent`: the one there by that name (case apart)
    /// when it is a collection's and no sister of this one has it, else a new one.
    fn place(&mut self, parent: &[String], name: &str) -> Vec<String> {
        let dir = self.dir(parent);
        let want = names::folder(name);
        let on_disk: Vec<String> = std::fs::read_dir(&dir).map_or_default(|rd| rd.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect());
        let taken = self.taken.entry(dir.clone()).or_default();
        let mut n = 1;
        let name = loop {
            let try_ = if n == 1 { want.clone() } else { format!("{want} {n}") };
            n += 1;
            if taken.has(&try_) {
                continue;
            }
            match on_disk.iter().find(|d| d.to_lowercase() == try_.to_lowercase()) {
                Some(d) if std::fs::symlink_metadata(dir.join(d)).is_ok_and(|m| m.is_dir()) && !dir.join(d).join(BIB_FILE).exists() => break d.clone(),
                Some(_) => {}
                None => break try_,
            }
        };
        taken.add(&name);
        let mut path = parent.to_vec();
        path.push(name);
        self.made.push(self.dir(&path));
        path
    }
}

fn is_prefix(a: &[String], b: &[String]) -> bool {
    a.len() <= b.len() && a.iter().zip(b).all(|(x, y)| x == y)
}

/// The collection an item goes into, and the others, where it gets links: the deepest (it says
/// the most), the first by name among those; it shows in one above any of them anyway.
fn choose(within: &[i64], library: i64, folders: &Folders) -> (Vec<String>, Vec<Vec<String>>) {
    let mut paths: Vec<&Vec<String>> = within.iter().filter_map(|c| folders.of.get(c)).collect();
    paths.sort_by_key(|p| (Reverse(p.len()), p.join("/").to_lowercase()));
    paths.dedup();
    let Some((home, others)) = paths.split_first() else { return (folders.tops.get(&library).cloned().unwrap_or_default(), Vec::new()) };
    let links = others.iter().filter(|o| !paths.iter().any(|p| p != *o && is_prefix(o, p))).map(|o| (*o).clone()).collect();
    ((*home).clone(), links)
}

/// The libraries `wanted` names.
fn pick(data: &Data, wanted: Option<&[String]>) -> Result<Vec<Library>> {
    let Some(names) = wanted else { return Ok(data.libraries.iter().filter(|l| l.group.is_none()).cloned().collect()) };
    let mut out: Vec<Library> = Vec::new();
    for n in names {
        let own = n.trim().is_empty() || n.eq_ignore_ascii_case("my library");
        let found: Vec<&Library> = data.libraries.iter().filter(|l| l.group.as_ref().map_or(own, |(id, g)| g.eq_ignore_ascii_case(n) || id.to_string() == *n)).collect();
        if found.is_empty() {
            let there: Vec<&str> = data.libraries.iter().map(|l| l.group.as_ref().map_or("My Library", |(_, g)| g.as_str())).collect();
            return Err(Error::new("no_such_library", format!("Zotero has no library {n:?}: it has {}", there.join(", "))));
        }
        for l in found {
            if !out.iter().any(|o| o.id == l.id) {
                out.push(l.clone());
            }
        }
    }
    Ok(out)
}

struct Planner<'a> {
    data: &'a Data,
    at: &'a Location,
    index: &'a Index,
    /// By the note they are in.
    pictures: HashMap<i64, Vec<usize>>,
    folders: Folders,
    /// Keys given out, without case.
    keys: HashSet<String>,
}

impl Planner<'_> {
    fn pictures(&self, note: i64, stem: &str, taken: &mut Taken) -> Vec<Picture> {
        let mut out = Vec::new();
        for a in self.pictures.get(&note).into_iter().flatten().filter_map(|i| self.data.attachments.get(*i)) {
            let Ok(Found { from: Some(from), name, .. }) = find(a, self.at) else { continue };
            let ext = names::split(&name).1;
            let ext = if ext.is_empty() { "png" } else { ext };
            out.push(Picture { key: a.object.key.clone(), from, name: taken.free(&format!("{stem} {}.{ext}", out.len() + 1)) });
        }
        out
    }

    /// The key for `entry`: Zotero's when it can be a folder's name and is free, else a new one.
    /// The old one when it couldn't be kept, which the entry keeps as another of its names.
    fn key(&mut self, entry: &mut Entry, item: &Item, old: Option<String>, file_name: Option<&str>, parents: &[&PathBuf]) -> (String, Option<String>) {
        // Free in every folder it gets one in: its own and its links'.
        let taken = |k: &str| self.index.is_taken(k) || self.keys.contains(&k.to_ascii_lowercase()) || parents.iter().any(|p| self.folders.taken.get(*p).is_some_and(|t| t.has(k)) || p.join(k).exists());
        let k = match &old {
            Some(k) if key::is_valid(k) && !key::is_reserved(k) && !taken(k) => k.clone(),
            _ => key::generate(Some(&entry::for_key(entry, item)), file_name, taken),
        };
        self.keys.insert(k.to_ascii_lowercase());
        let changed = old.filter(|o| *o != k);
        // Biber finds an entry by `ids` too, so a text citing the old key still compiles; a key
        // two items share, or with a character BibTeX can't take, would break the file.
        if let Some(o) = changed.as_ref().filter(|o| !o.contains(|c: char| c.is_whitespace() || ",{}()\"=#%\\~'".contains(c)) && !taken_by_other(&self.keys, self.index, o)) {
            entry.set("ids", o.as_str());
        }
        entry.key.clone_from(&k);
        (k, changed)
    }

    #[expect(clippy::too_many_arguments, reason = "what one item's files are worked out from, and the three lists they add to")]
    fn files(&self, children: &[usize], url: &str, k: &str, taken: &mut Taken, problems: &mut Vec<Problem>, links: &mut Vec<(String, String)>, marked: &HashMap<usize, Vec<Annotation>>) -> Vec<FileJob> {
        let mut found: Vec<(usize, &Attachment, Found)> = Vec::new();
        for &i in children {
            let Some(a) = self.data.attachments.get(i) else { continue };
            if a.held == Held::Url {
                if let Some(u) = web(&a.url).filter(|u| u.trim_end_matches('/') != url.trim_end_matches('/')) {
                    links.push((a.title.trim().to_string(), u));
                }
                continue;
            }
            match find(a, self.at) {
                Ok(f) => found.push((i, a, f)),
                Err(e) => problems.push(Problem::of_file("missing_file", last_part(a.path.trim_prefix("storage:").trim_prefix("attachments:")), e)),
            }
        }
        // Zotero's own order for the one it opens: PDFs, then the one from the item's address,
        // then the oldest; one that is on the disk before one that isn't.
        found.sort_by_key(|(_, a, f)| (!is_pdf(a, &f.name), f.from.is_none(), a.url.is_empty() || a.url != url, a.object.added.clone(), a.object.id));
        let mut out: Vec<FileJob> = Vec::new();
        for (i, a, f) in found {
            let main = out.is_empty() && is_pdf(a, &f.name);
            let source = web(&a.url);
            if f.from.is_none() {
                let what = if f.name.is_empty() { &a.title } else { &f.name };
                problems.push(Problem::of_file("missing_file", what, format!("{what} isn't on this computer")));
                // Listed, when it can be fetched or something is marked on it.
                if source.is_none() && !marked.contains_key(&i) {
                    continue;
                }
            }
            let ext = names::split(&f.name).1.to_ascii_lowercase();
            let ext = if ext.is_empty() && is_pdf(a, &f.name) { "pdf".to_string() } else { ext };
            let asset = !is_pdf(a, &f.name) && (ASSET_EXT.contains(&ext.as_str()) || is_html(a, &f.name) || ["video/", "audio/", "image/"].iter().any(|p| a.mime.starts_with(p)));
            let title = a.title.trim();
            let stem = names::split(&f.name).0;
            // A title the person wrote says more than `41586_2020_ESM.pdf`.
            let say = if !title.is_empty() && web(title).is_none() && !PLAIN_TITLES.contains(&title.to_lowercase().as_str()) { names::split(title).0 } else { stem };
            let name = if main { format!("{k}.pdf") } else { names::file(&if ext.is_empty() { say.to_string() } else { format!("{say}.{ext}") }) };
            let name = if !main && !asset && is_item_file(&name) { format!("file-{name}") } else { name };
            let folder = asset && is_html(a, &f.name) && !f.rest.is_empty();
            let mut job = FileJob { attachment: i, from: f.from, name: String::new(), url: source, rest: f.rest, rest_dir: String::new() };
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
            out.push(job);
        }
        out
    }

    fn notes(&self, notes: Vec<(i64, String, &str)>, taken: &mut Taken) -> Vec<NoteJob> {
        let single = notes.len() == 1;
        let mut out = Vec::new();
        for (id, title, html) in notes {
            let name = if single { "notes.md".to_string() } else { names::file(&format!("{}.md", if title.trim().is_empty() { "note" } else { title.trim() })) };
            let name = taken.free(&name);
            let pictures = self.pictures(id, names::split(&name).0, taken);
            out.push(NoteJob { name, html: html.to_string(), pictures });
        }
        out
    }
}

fn taken_by_other(keys: &HashSet<String>, index: &Index, k: &str) -> bool {
    index.is_taken(k) || keys.contains(&k.to_ascii_lowercase())
}

/// Whether a note has anything in it: Zotero keeps the wrapper of an emptied one.
fn has_words(html: &str) -> bool {
    html.contains("<img") || !crate::note::plain(html).is_empty()
}

fn link(l: &Library, o: &Object) -> String {
    format!("zotero://select/{}/items/{}", l.path(), o.key)
}

/// Work out the import of `data` (read at `at`) into `project`, whose items are `lib`.
pub fn plan(data: &Data, at: &Location, project: &Project, lib: &lanti_library::Library, options: &Options) -> Result<Plan> {
    let libraries = pick(data, options.libraries.as_deref())?;
    let base = transfer::parse_collection(&options.collection)?;
    let (_, refs) = project.refs_dirs().into_iter().next().ok_or_else(|| Error::new("invalid_project", "the project has no reference directory"))?;
    if !base.is_empty() {
        refuse_symlinks(&refs, &base.join("/"))?;
        if (1..=base.len()).any(|n| base.iter().take(n).fold(refs.clone(), |d, p| d.join(p)).join(BIB_FILE).exists()) {
            return Err(Error::new("invalid_argument", format!("{} is an item, not a collection", base.join("/"))));
        }
    }
    let index = Index::new(lib);
    // What an earlier import made, by the link it left.
    let mut before: HashMap<String, String> = HashMap::new();
    for item in lib.items.iter().filter(|i| i.has_metadata) {
        if let Ok(m) = item.read_metadata()
            && let Some(l) = m.zotero()
        {
            before.insert(l.to_string(), item.key.clone());
        }
    }

    let mut folders = Folders { refs, tops: HashMap::new(), of: HashMap::new(), taken: HashMap::new(), made: Vec::new() };
    for l in &libraries {
        let top = match &l.group {
            Some((_, name)) => folders.place(&base, name),
            None => base.clone(),
        };
        folders.tops.insert(l.id, top.clone());
        // Parents before children, whatever order Zotero has them in.
        let mut left: Vec<_> = data.collections.iter().filter(|c| c.library == l.id).collect();
        while !left.is_empty() {
            let n = left.len();
            left.retain(|c| {
                let parent = match c.parent {
                    None => Some(top.clone()),
                    Some(p) => folders.of.get(&p).cloned(),
                };
                let Some(parent) = parent else { return true };
                let path = folders.place(&parent, &c.name);
                folders.of.insert(c.id, path);
                false
            });
            if left.len() == n {
                break;
            }
        }
    }

    let mut children: HashMap<i64, Vec<usize>> = HashMap::new();
    let mut pictures: HashMap<i64, Vec<usize>> = HashMap::new();
    for (i, a) in data.attachments.iter().enumerate() {
        if let Some(p) = a.parent {
            if a.held == Held::Embedded { &mut pictures } else { &mut children }.entry(p).or_default().push(i);
        }
    }
    let mut noted: HashMap<i64, Vec<&Note>> = HashMap::new();
    for n in &data.notes {
        if let Some(p) = n.parent {
            noted.entry(p).or_default().push(n);
        }
    }
    let by_id: HashMap<i64, usize> = data.attachments.iter().enumerate().map(|(i, a)| (a.object.id, i)).collect();
    let mut marks: HashMap<usize, Vec<Annotation>> = HashMap::new();
    for m in &data.annotations {
        if let Some(i) = by_id.get(&m.parent) {
            marks.entry(*i).or_default().push(m.clone());
        }
    }

    // A file on its own becomes an item too, to be completed; both by when they were added, so
    // the earlier of two items with one key keeps it.
    let alone: Vec<(usize, Item)> = data
        .attachments
        .iter()
        .enumerate()
        .filter(|(_, a)| a.parent.is_none() && a.held != Held::Embedded)
        .map(|(i, a)| {
            let name = last_part(&a.path);
            let title = if a.title.trim().is_empty() { name } else { a.title.trim() };
            let stem = names::split(title.trim_start_matches("storage:")).0;
            let mut fields = vec![("title".to_string(), stem.to_string())];
            fields.extend(web(&a.url).map(|u| ("url".to_string(), u)));
            (i, Item { object: a.object.clone(), kind: if a.held == Held::Url { "webpage" } else { "document" }.to_string(), fields, creators: Vec::new(), collections: a.collections.clone(), related: Vec::new() })
        })
        .collect();
    let mut all: Vec<(&Item, Option<usize>)> = data.items.iter().map(|i| (i, None)).chain(alone.iter().map(|(n, i)| (i, Some(*n)))).collect();
    all.sort_by(|(a, _), (b, _)| (&a.object.added, a.object.id).cmp(&(&b.object.added, b.object.id)));

    let mut p = Planner { data, at, index: &index, pictures, folders, keys: HashSet::new() };
    let mut out = Plan { folders: Vec::new(), items: Vec::new(), notes: Vec::new(), left: Vec::new(), marks, keys: HashMap::new(), libraries: libraries.clone() };
    for (item, file) in all {
        let Some(l) = libraries.iter().find(|l| l.id == item.object.library) else { continue };
        let (path, link) = (format!("{}/items/{}", l.path(), item.object.key), link(l, &item.object));
        let title = item.fields.iter().find(|(k, _)| k == "title").or_else(|| item.fields.iter().find(|(k, _)| lanti_ref_formats::item::base_field(&item.kind, k) == "title")).map_or_default(|(_, v)| crate::note::plain(v));
        if let Some(k) = before.get(&link) {
            out.keys.insert(path, k.clone());
            out.left.push((link, title, Left::Already { key: k.clone() }));
            continue;
        }
        let mine: Vec<usize> = file.map_or_else(|| children.get(&item.object.id).cloned().unwrap_or_default(), |f| vec![f]);
        let mut tags = item.object.tags.clone();
        for a in mine.iter().filter_map(|i| data.attachments.get(*i)).filter(|_| file.is_none()) {
            tags.extend(a.object.tags.iter().cloned());
        }
        let own_notes = noted.get(&item.object.id).map_or(&[] as &[&Note], Vec::as_slice);
        for n in own_notes {
            tags.extend(n.object.tags.iter().cloned());
        }
        let mut keywords: Vec<String> = Vec::new();
        for (t, auto) in &tags {
            if *auto && !keywords.contains(t) {
                keywords.push(t.clone());
            }
        }
        let (mut e, old) = entry::of(item, keywords);
        let old = old.or_else(|| data.bbt_keys.get(&(l.id, item.object.key.clone())).cloned());
        if !options.force {
            let mut new = ids::of_entry(&e);
            // A chapter has its book's ISBN.
            if item.kind != "book" {
                new.isbns.clear();
            }
            if let Some((rule, at)) = p.index.by_ids(&new, None)
                && let Some(there) = lib.items.get(at)
            {
                out.keys.insert(path, there.key.clone());
                out.left.push((link, title, Left::Duplicate { rule, key: there.key.clone() }));
                continue;
            }
        }
        let (home, others) = choose(&item.collections, l.id, &p.folders);
        let tags: Vec<String> = tags.into_iter().filter(|(_, auto)| !auto).map(|(t, _)| t).collect();
        let parent = p.folders.dir(&home);
        let also: Vec<PathBuf> = others.iter().map(|o| p.folders.dir(o)).collect();
        let file_name = file.and_then(|f| data.attachments.get(f)).map(|a| last_part(a.path.trim_start_matches("storage:")).to_string());
        let (k, old_key) = p.key(&mut e, item, old, file_name.as_deref(), &also.iter().chain([&parent]).collect::<Vec<_>>());
        out.keys.insert(path, k.clone());
        let mut problems = Vec::new();
        if let Some(o) = &old_key {
            problems.push(Problem::new("key_changed", format!("the citation key {o} is {k} here")));
        }
        let mut taken = Taken::default();
        for n in [ASSETS_DIR, "ref.bib", "metadata.toml", "lock.toml", "annotation.jsonc", "links.md"] {
            taken.add(n);
        }
        let mut links = Vec::new();
        let url = item.field("url").unwrap_or("").to_string();
        let files = p.files(&mine, &url, &k, &mut taken, &mut problems, &mut links, &out.marks);
        let mut texts: Vec<(i64, String, &str)> = own_notes.iter().filter(|n| has_words(&n.html)).map(|n| (n.object.id, n.title.clone(), n.html.as_str())).collect();
        for f in &files {
            if let Some(a) = data.attachments.get(f.attachment).filter(|a| has_words(&a.note)) {
                texts.push((a.object.id, format!("{} notes", names::split(last_part(&f.name)).0), a.note.as_str()));
            }
        }
        let notes = p.notes(texts, &mut taken);
        out.items.push(ItemJob {
            link,
            title,
            parent,
            collection: home,
            also,
            key: k,
            old_key,
            entry: e,
            tags,
            added: item.object.added.clone(),
            incomplete: file.is_some(),
            files,
            notes,
            links,
            related: item.related.clone(),
            problems,
        });
    }

    for n in data.notes.iter().filter(|n| n.parent.is_none() && has_words(&n.html)) {
        let Some(l) = libraries.iter().find(|l| l.id == n.object.library) else { continue };
        let (home, _) = choose(&n.collections, l.id, &p.folders);
        let parent = p.folders.dir(&home);
        let link = link(l, &n.object);
        let title = if n.title.trim().is_empty() { "Note".to_string() } else { n.title.trim().to_string() };
        let mut taken = p.folders.taken.remove(&parent).unwrap_or_default();
        // One an earlier import wrote ends with its link.
        let on_disk: Vec<String> = std::fs::read_dir(&parent).map_or_default(|rd| rd.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect());
        let stem = names::split(&names::file(&format!("{title}.md"))).0.to_lowercase();
        let written = on_disk.iter().filter(|d| d.to_lowercase().starts_with(&stem) && d.to_lowercase().ends_with(".md")).any(|d| std::fs::read_to_string(parent.join(d)).is_ok_and(|t| t.contains(&format!("<!-- {link} -->"))));
        // Not an item, so a note that is here already isn't among the items left out.
        if !written {
            for d in &on_disk {
                taken.add(d);
            }
            let name = taken.free(&names::file(&format!("{title}.md")));
            let pictures = p.pictures(n.object.id, names::split(&name).0, &mut taken);
            out.notes.push(LooseNote { link, title, parent: parent.clone(), note: NoteJob { name, html: n.html.clone(), pictures } });
        }
        p.folders.taken.insert(parent, taken);
    }
    out.folders = std::mem::take(&mut p.folders.made);
    Ok(out)
}

/// The path of the item a citation names ([`uri_path`]), for a note's keys.
pub fn cited(plan: &Plan, uri: &str) -> Option<String> {
    plan.keys.get(&uri_path(uri)?).cloned()
}
