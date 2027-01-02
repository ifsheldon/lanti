//! What an earlier import couldn't bring of an item, brought by importing again: files that
//! weren't on this computer then, or couldn't be read. It left a table of them in the item's
//! `metadata.toml` (`Metadata::zotero_left`), and an item without one lacks nothing. Nothing else
//! of the item is touched or looked at, for it is the person's by now.

use super::{FileJob, Found, Left, LeftOut, One, Plan, Planner, Problem, find, is_html, last_part, missing, own_names, web};
use crate::names::{self, Taken};
use crate::source::Attachment;
use lanti_library::fsio::is_safe_relative;
use lanti_library::tree::refuse_symlinks;
use lanti_library::item::ASSETS_DIR;
use lanti_library::{FileKind, Item, Library};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

/// What the table calls the item's own PDF or book, by its extension: its key may change before the
/// file comes.
pub(super) fn main(ext: &str) -> String {
    format!("<key>.{ext}")
}

/// What there is to add to an item an earlier import made.
#[derive(Clone, Debug)]
pub struct MoreJob {
    /// Zotero's link to it.
    pub link: String,
    pub title: String,
    pub key: String,
    pub dir: PathBuf,
    pub files: Vec<FileJob>,
    /// What the table lists and is there already, from the person or by `lib fetch`: no longer
    /// waited for. Each with its name here.
    pub settled: Vec<(String, String)>,
    /// What it still doesn't get.
    pub problems: Vec<Problem>,
}

/// An item an earlier import made.
pub(super) struct Before<'a> {
    pub(super) item: &'a Item,
    left: BTreeMap<String, String>,
}

/// What earlier imports made, by the link they left: several items have one link when the person
/// copied one, the original first (a copy's key is the original's and a letter).
pub(super) fn made_before(lib: &Library) -> HashMap<String, Vec<Before<'_>>> {
    let mut out: HashMap<String, Vec<Before>> = HashMap::new();
    for item in lib.items.iter().filter(|i| i.has_metadata && !i.outside) {
        // Of several when they were merged into it.
        let Ok(m) = item.read_metadata() else { continue };
        for l in m.zotero() {
            out.entry(l.to_string()).or_default().push(Before { item, left: m.zotero_left() });
        }
    }
    out
}

/// Where the file `rel`, one beside the attachment's own, is now that `f` is where that one is.
fn beside(f: &Found, rel: &str) -> Found {
    let dir = f.from.as_deref().and_then(Path::parent).filter(|_| f.rest.iter().any(|r| r == Path::new(rel)));
    Found { from: dir.map(|d| d.join(rel)), name: rel.to_string(), why: format!("{rel} isn't on this computer"), ..Found::default() }
}

impl Planner<'_> {
    /// The names `b`'s folder has, or will have.
    fn names_in(b: &Before) -> Taken {
        let mut taken = own_names();
        let assets = b.item.assets();
        let listed = b.item.lock.iter().map(|e| &e.name).chain(b.left.values());
        for n in b.item.files.iter().chain(&assets).chain(listed) {
            let n = n.strip_prefix(ASSETS_DIR).and_then(|n| n.strip_prefix('/')).unwrap_or(n);
            taken.add(n.split('/').next().unwrap_or(n));
        }
        taken
    }

    /// Attachment `i`, for the name `name` it was given when it wasn't here, and those beside it for
    /// the folder `rest_dir`, when they were given one. Else a saved page that has some gets a
    /// folder after all: it links to them.
    fn late(&self, (i, a): (usize, &Attachment), key: &str, f: Found, name: String, rest_dir: Option<&str>, taken: &mut Taken) -> FileJob {
        let rest_dir = match rest_dir {
            Some(d) => d.to_string(),
            None if f.rest.is_empty() => String::new(),
            None if is_html(a, &f.name) => return FileJob { marks: false, ..self.file(i, a, f, None, taken) },
            None => format!("{ASSETS_DIR}/{}", taken.free(&format!("{} files", names::split(last_part(&name)).0))),
        };
        // What is in a folder of `assets/` goes with the others there, and isn't fetched alone.
        let url = web(&a.url).filter(|_| name.split('/').count() < 3);
        FileJob { attachment: i, key: key.to_string(), from: f.from, name, main: false, url, rest: f.rest, rest_dir, marks: false }
    }

    /// What the table of `b` says is still to come of `one`: what is here now, and what isn't.
    fn more(&self, one: &One, b: &Before) -> MoreJob {
        let Before { item, left } = b;
        let mut job = MoreJob { link: one.link.clone(), title: one.title.clone(), key: item.key.clone(), dir: item.dir.clone(), files: Vec::new(), settled: Vec::new(), problems: Vec::new() };
        if left.is_empty() {
            return job;
        }
        let mut taken = Self::names_in(b);
        let pictures: Vec<(usize, &Attachment)> = one.words(self.data).iter().filter_map(|w| self.pictures.get(&w.of)).flatten().filter_map(|&i| Some((i, self.data.attachments.get(i)?))).collect();
        for (key, name) in left {
            let (of, rel) = key.split_once('/').map_or((key.as_str(), None), |(of, rel)| (of, Some(rel)));
            if rel.is_some() && left.contains_key(of) && !job.settled.iter().any(|(k, _)| k == of) {
                // It comes with the file it is beside, which is before it in the table.
                continue;
            }
            // Gone from Zotero since: nothing to bring.
            let Some((i, a)) = one.attachments(self.data).chain(pictures.iter().copied()).find(|(_, a)| a.object.key == of) else { continue };
            let kind = FileKind::ALL.into_iter().find(|k| *name == main(k.ext()));
            let main = kind.is_some();
            let name = kind.map_or_else(|| name.clone(), |k| format!("{}.{}", item.key, k.ext()));
            if !is_safe_relative(&name) || refuse_symlinks(&item.dir, &name).is_err() {
                continue;
            }
            let f = find(a, self.at);
            let f = if let Some(rel) = rel { beside(&f, rel) } else { f };
            let rest_dir = left.iter().find_map(|(k, n)| n.strip_suffix(k.strip_prefix(of).filter(|r| r.starts_with('/'))?)).filter(|d| rel.is_none() && is_safe_relative(d));
            // One there without a hash may be one an import copied and was stopped before listing;
            // not a page that would only now get its folder.
            let there = item.dir.join(&name).exists();
            let listed = || item.lock.iter().any(|e| e.name == name && e.hash.is_some());
            if there && (f.from.is_none() || listed() || (rest_dir.is_none() && is_html(a, &f.name) && !f.rest.is_empty())) {
                job.settled.push((key.clone(), name));
            } else if f.from.is_none() {
                job.problems.push(missing(a, &f));
            } else {
                job.files.push(FileJob { main, ..self.late((i, a), key, f, name, rest_dir, &mut taken) });
            }
        }
        job
    }

    /// `one`, which is `there` already, into `out`: what each of those still gets. One of them at
    /// least is in the report.
    pub(super) fn again(&self, one: &One, there: &[Before], out: &mut Plan) {
        for (n, b) in there.iter().enumerate() {
            let job = self.more(one, b);
            if !job.files.is_empty() || !job.settled.is_empty() {
                out.more.push(job);
            } else if n == 0 || !job.problems.is_empty() {
                out.left.push(LeftOut { link: job.link, title: job.title, why: Left::Already { key: job.key }, problems: job.problems });
            }
        }
    }
}
