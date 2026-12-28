//! Rows that open, as in Zotero (spec 10): below an item its files and its notes, below a file the
//! annotations on it. Which are open is each window's own, by the items' folders; what is below one is
//! read when it opens (`contents`), so a list in which none is open costs what it did.

use crate::library::contents::Cache;
use crate::library::parts::{Part, What};
use crate::library::{Data, State};
use lanti_library::Item;
use lanti_library::contents::Contents;
use rune_kit::TableRowNesting;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// Between an item's row id and what is below it, and between a file's and its annotation's: in no
/// path, so in no item's id and no file's name.
const BELOW: &str = "//";

/// The rows open, of each project (its root).
#[derive(Default)]
pub struct Tree {
    open: BTreeMap<PathBuf, BTreeMap<PathBuf, Open>>,
    /// What is below the open ones that show, by their places in the list. As they were when the
    /// list was last filtered: the project shown before a switch stays in view with its own.
    spans: Vec<Span>,
}

/// An item that is open: which of its files are, and what is below it as it was last built.
#[derive(Default)]
struct Open {
    files: BTreeSet<String>,
    under: Option<Rc<Under>>,
}

/// What is below one item.
pub struct Under {
    /// The item's own row, and its folder.
    pub id: String,
    pub dir: PathBuf,
    contents: Rc<Contents>,
    rows: Vec<Row>,
}

struct Row {
    id: String,
    what: At,
    /// The file an annotation is on, by its place among these.
    up: Option<usize>,
    open: Option<bool>,
}

/// What a row below an item is, by its place in [`Contents`].
#[derive(Clone, Copy)]
enum At {
    File(usize),
    Note(usize),
    Mark { file: usize, at: usize },
}

struct Span {
    /// The item's place among those shown.
    at: usize,
    /// How many rows are below the items before it.
    before: usize,
    under: Rc<Under>,
}

/// What shows in a row of the list.
#[derive(Clone, Copy)]
pub enum Place<'a> {
    /// An item, by its place among those shown.
    Item(usize),
    /// A row below one: which, and the row its item is in.
    Below(&'a Under, usize, usize),
}

impl Under {
    fn new(id: &str, dir: &Path, contents: &Rc<Contents>, open: &BTreeSet<String>) -> Under {
        let mut rows = Vec::new();
        for (file, f) in contents.files.iter().enumerate() {
            let (id, up) = (below(id, &f.name), rows.len());
            let shows = !f.annotations.is_empty() && open.contains(&f.name);
            rows.push(Row { id: id.clone(), what: At::File(file), up: None, open: (!f.annotations.is_empty()).then_some(shows) });
            // An id twice in a file written by hand: each row still has its own.
            let mut seen: HashMap<&str, usize> = HashMap::new();
            for (at, a) in f.annotations.iter().enumerate().filter(|_| shows) {
                let its = a.id().unwrap_or_default();
                let n = seen.entry(its).and_modify(|n| *n += 1).or_default();
                let again = if *n > 0 { format!("{BELOW}{n}") } else { String::new() };
                rows.push(Row { id: format!("{id}{BELOW}{its}{again}"), what: At::Mark { file, at }, up: Some(up), open: None });
            }
        }
        rows.extend(contents.notes.iter().enumerate().map(|(at, n)| Row { id: below(id, &n.name), what: At::Note(at), up: None, open: None }));
        Under { id: id.to_string(), dir: dir.to_path_buf(), contents: Rc::clone(contents), rows }
    }

    /// Row `n`'s id.
    pub fn id(&self, n: usize) -> &str {
        self.rows.get(n).map_or("", |r| r.id.as_str())
    }

    pub fn what(&self, n: usize) -> Option<What<'_>> {
        let c = &self.contents;
        Some(match self.rows.get(n)?.what {
            At::File(f) => What::File(c.files.get(f)?),
            At::Note(n) => What::Note(c.notes.get(n)?),
            At::Mark { file, at } => {
                let f = c.files.get(file)?;
                What::Mark(f, f.annotations.get(at)?)
            }
        })
    }

    /// All that the item holds.
    pub fn contents(&self) -> &Rc<Contents> {
        &self.contents
    }

    /// The same, for later.
    pub fn part(&self, n: usize) -> Option<Part> {
        Some(Part::new(&self.dir, self.what(n)?))
    }

    fn row(&self, id: &str) -> Option<usize> {
        self.rows.iter().position(|r| r.id == id)
    }
}

/// The id of the row of the file or note `name`, below the item whose row is `item`.
pub fn below(item: &str, name: &str) -> String {
    format!("{item}{BELOW}{name}")
}

/// The item a row is of or below: its row's id.
pub fn item_of(id: &str) -> &str {
    id.split_once(BELOW).map_or(id, |(item, _)| item)
}

/// Whether the row `id` is below an item.
pub fn is_below(id: &str) -> bool {
    id.contains(BELOW)
}

/// Whether the row `id` is below the row `of`, an item's or a file's.
pub fn is_under(id: &str, of: &str) -> bool {
    id.strip_prefix(of).is_some_and(|rest| rest.starts_with(BELOW))
}

impl Tree {
    /// The items open in the project at `root`, by their folders.
    pub fn open<'a>(&'a self, root: &Path) -> impl Iterator<Item = &'a PathBuf> + use<'a> {
        self.open.get(root).into_iter().flat_map(BTreeMap::keys)
    }

    pub fn is_open(&self, root: &Path, dir: &Path) -> bool {
        self.open.get(root).is_some_and(|o| o.contains_key(dir))
    }

    /// Opens or closes the item in `dir`, or `file` of it, open itself then.
    pub fn set(&mut self, root: &Path, dir: &Path, file: Option<&str>, open: bool) {
        let all = self.open.entry(root.to_path_buf()).or_default();
        match file {
            None if !open => {
                all.remove(dir);
            }
            None => {
                all.entry(dir.to_path_buf()).or_default();
            }
            Some(f) => {
                let o = all.entry(dir.to_path_buf()).or_default();
                if open {
                    o.files.insert(f.to_string());
                } else {
                    o.files.remove(f);
                }
                o.under = None;
            }
        }
    }

    /// Those whose folders `is` no longer knows are forgotten.
    pub fn prune(&mut self, root: &Path, is: impl Fn(&Path) -> bool) {
        if let Some(all) = self.open.get_mut(root) {
            all.retain(|dir, _| is(dir));
        }
    }

    /// Those that are elsewhere now, by where they are: a folder's path and a file's name in it.
    pub fn follow(&mut self, now: impl Fn(&Path) -> Option<PathBuf>) {
        for all in self.open.values_mut() {
            *all = std::mem::take(all)
                .into_iter()
                .map(|(dir, mut o)| {
                    let Some(to) = now(&dir) else { return (dir, o) };
                    o.files = o.files.iter().map(|f| now(&dir.join(f)).and_then(|p| Some(p.strip_prefix(&to).ok()?.to_str()?.to_string())).unwrap_or_else(|| f.clone())).collect();
                    (to, Open { under: None, ..o })
                })
                .collect();
        }
    }

    /// What is below the open items that show, as `shown_at` has their places. Built again for those
    /// that changed alone.
    pub fn lay(&mut self, d: &Data, shown_at: &[u32], read: &Cache) {
        self.spans.clear();
        for (dir, o) in self.open.get_mut(&d.lib.project.root).into_iter().flatten() {
            let Some((ix, contents)) = d.at(dir).zip(read.of(dir)) else { continue };
            let Some(at) = shown_at.get(ix).filter(|at| **at != u32::MAX).and_then(|at| usize::try_from(*at).ok()) else { continue };
            let under = match &o.under {
                Some(u) if u.id == d.ids[ix] && Rc::ptr_eq(&u.contents, contents) => Rc::clone(u),
                _ => Rc::new(Under::new(&d.ids[ix], dir, contents, &o.files)),
            };
            o.under = Some(Rc::clone(&under));
            self.spans.push(Span { at, before: 0, under });
        }
        self.spans.sort_unstable_by_key(|s| s.at);
        let mut before = 0;
        for s in &mut self.spans {
            s.before = before;
            before += s.under.rows.len();
        }
    }

    /// Nothing is in the list.
    pub fn clear(&mut self) {
        self.spans.clear();
    }

    /// How many rows are below items.
    pub fn len(&self) -> usize {
        self.spans.last().map_or(0, |s| s.before + s.under.rows.len())
    }

    /// What shows in row `i`.
    pub fn at(&self, i: usize) -> Place<'_> {
        let after = self.spans.partition_point(|s| s.at + s.before < i);
        let Some(s) = after.checked_sub(1).and_then(|k| self.spans.get(k)) else { return Place::Item(i) };
        let item = s.at + s.before;
        let n = i - item - 1;
        if n < s.under.rows.len() { Place::Below(&s.under, n, item) } else { Place::Item(i - s.before - s.under.rows.len()) }
    }

    /// The row of the item at `at` among those shown.
    pub fn row_of(&self, at: usize) -> usize {
        let before = self.spans.partition_point(|s| s.at < at).checked_sub(1).and_then(|k| self.spans.get(k));
        at + before.map_or(0, |s| s.before + s.under.rows.len())
    }

    /// The row below an item with this id, while it shows: with it, which of them it is and its row
    /// in the list.
    pub fn find(&self, id: &str) -> Option<(&Rc<Under>, usize, usize)> {
        let item = item_of(id);
        let s = self.spans.iter().find(|s| s.under.id == item)?;
        let n = s.under.row(id)?;
        Some((&s.under, n, s.at + s.before + 1 + n))
    }

    /// Where the selection goes from the row `id` that was below an item and isn't there any more: the
    /// file the annotation was on, else the item. `None` while the item isn't open or isn't in
    /// the list: the row may show again.
    pub fn instead(&self, id: &str) -> Option<String> {
        let item = item_of(id);
        let s = self.spans.iter().find(|s| s.under.id == item)?;
        if s.under.row(id).is_some() {
            return None;
        }
        let file = id.rsplit_once(BELOW).map(|(f, _)| f).filter(|f| s.under.row(f).is_some());
        Some(file.unwrap_or(item).to_string())
    }
}

/// How row `i` nests, `first` rows being above the list's own: a chevron only where something is
/// below. `wide`: an annotation's words go over every column.
pub fn nesting(st: &State, i: usize, first: usize, wide: bool) -> TableRowNesting {
    let Some(d) = &st.data else { return TableRowNesting::leaf(0) };
    match st.tree.at(i) {
        Place::Item(at) => {
            let Some(item) = st.visible.get(at).and_then(|&ix| d.lib.items.get(ix)) else { return TableRowNesting::leaf(0) };
            if opens(st, item) { TableRowNesting::branch(0, st.tree.is_open(&d.lib.project.root, &item.dir)) } else { TableRowNesting::leaf(0) }
        }
        Place::Below(under, n, item) => {
            let Some(r) = under.rows.get(n) else { return TableRowNesting::leaf(1) };
            let row = |n: usize| first + item + 1 + n;
            match r.up {
                Some(up) => TableRowNesting::leaf(2).span_columns(wide).parent(row(up)),
                None => TableRowNesting::new(1, r.open).parent(first + item),
            }
        }
    }
}

/// Whether `item`'s row has something to show below it: by what its scan saw, and once it is read
/// by what was found (an `assets/` can be empty).
fn opens(st: &State, item: &Item) -> bool {
    Contents::any(item) && st.contents.of(&item.dir).is_none_or(|c| !c.is_empty())
}
