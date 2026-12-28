//! Items that are related (spec 3.3): a paper and its longer version, methods compared with each other.
//! It is the project's to say, in its marker file:
//!
//! ```toml
//! related = [
//!   ["devlin2019bert", "radford2018improving", "vaswani2017attention"],
//!   ["he2016deep", "vaswani2017attention"],
//! ]
//! ```
//! A list is a group, every two in it related; an item can be in several. No direction, no kinds,
//! and only the project's own items: a key means nothing in another.
//!
//! What is said is which two are related; the groups are how it is written, worked out from that
//! ([`Pairs::groups`]), so the same relations are the same bytes however they came about.
//!
//! Whatever changes a key or takes an item away tells this ([`renamed`], [`gone`], [`brought`]).

use crate::link::Unlinked;
use crate::marker::{ProjectConfig, Wrong};
use crate::project::Project;
use crate::scan::Library;
use crate::{Error, ErrorKind, Item, Result, Run, fsio, guard, key, toml_list};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use toml_edit::{Array, DocumentMut, Value};

/// The most that can be related at once: every two of them are, and the pane lists them all.
pub const MOST: usize = 100;

/// More than this isn't changed: a file somebody else wrote could ask for any amount of memory.
const MOST_PAIRS: usize = 1_000_000;

/// Citation keys, every two related.
pub type Group = Vec<String>;

/// The groups of a project, as they are read.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Related {
    groups: Vec<Group>,
    /// Which groups a key is in, by it in lower case.
    of: HashMap<String, Vec<usize>>,
}

/// `k` as keys are compared ([`key::same`]).
fn folded(k: &str) -> String {
    k.to_ascii_lowercase()
}

/// Sorted, and each once.
fn tidy(keys: &mut Vec<String>) {
    keys.sort_by_cached_key(|k| folded(k));
    keys.dedup_by(|a, b| key::same(a, b));
}

impl Related {
    pub(crate) fn new(mut groups: Vec<Group>) -> Related {
        groups.iter_mut().for_each(tidy);
        groups.retain(|g| g.len() > 1);
        let mut of: HashMap<String, Vec<usize>> = HashMap::new();
        for (i, k) in groups.iter().enumerate().flat_map(|(i, g)| g.iter().map(move |k| (i, k))) {
            of.entry(folded(k)).or_default().push(i);
        }
        Related { groups, of }
    }

    pub(crate) fn groups(&self) -> &[Group] {
        &self.groups
    }

    pub fn is_empty(&self) -> bool {
        self.groups.is_empty()
    }

    /// The keys related to `k`, sorted.
    pub fn of(&self, k: &str) -> Vec<String> {
        let mut out: Vec<String> = self.of.get(&folded(k)).into_iter().flatten().filter_map(|&i| self.groups.get(i)).flatten().filter(|o| !key::same(o, k)).cloned().collect();
        tidy(&mut out);
        out
    }

    /// How many of the pairs `keys` make are related.
    pub fn among(&self, keys: &[&str]) -> Among {
        let all: HashSet<String> = keys.iter().map(|k| folded(k)).collect();
        let (mut any, mut every) = (false, all.len() > 1);
        for k in keys {
            let n = self.of(k).iter().filter(|o| all.contains(&folded(o))).count();
            any |= n > 0;
            every &= n + 1 == all.len();
            if any && !every {
                break;
            }
        }
        match (any, every) {
            (false, _) => Among::None,
            (true, false) => Among::Some,
            (true, true) => Among::All,
        }
    }
}

/// How many of the pairs some items make are related ([`Related::among`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Among {
    None,
    Some,
    All,
}

/// Which two are related.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Pairs {
    /// In lower case, the first of the two first.
    all: BTreeSet<(String, String)>,
    /// How each key is written, by it in lower case.
    names: BTreeMap<String, String>,
}

impl Pairs {
    /// `None` when they are too many.
    fn of(related: &Related) -> Option<Pairs> {
        let n = related.groups.iter().fold(0_usize, |n, g| n.saturating_add(g.len().saturating_mul(g.len()) / 2));
        if n > MOST_PAIRS {
            return None;
        }
        let mut pairs = Pairs::default();
        related.groups.iter().for_each(|g| pairs.join(g));
        Some(pairs)
    }

    fn pair(a: &str, b: &str) -> Option<(String, String)> {
        let (a, b) = (folded(a), folded(b));
        match a.cmp(&b) {
            std::cmp::Ordering::Less => Some((a, b)),
            std::cmp::Ordering::Greater => Some((b, a)),
            std::cmp::Ordering::Equal => None,
        }
    }

    fn put(&mut self, a: &str, b: &str) {
        let Some(pair) = Self::pair(a, b) else { return };
        for k in [a, b] {
            self.names.entry(folded(k)).or_insert_with(|| k.to_string());
        }
        self.all.insert(pair);
    }

    /// Every two of `keys` related.
    fn join(&mut self, keys: &[String]) {
        for (i, a) in keys.iter().enumerate() {
            for b in keys.iter().skip(i + 1) {
                self.put(a, b);
            }
        }
    }

    /// No two of `keys` related; of one alone, it to nothing.
    fn part(&mut self, keys: &[String]) {
        let keys: HashSet<String> = keys.iter().map(|k| folded(k)).collect();
        let alone = keys.len() == 1;
        self.all.retain(|(a, b)| if alone { !keys.contains(a) && !keys.contains(b) } else { !(keys.contains(a) && keys.contains(b)) });
    }

    /// `what` done, as far as it is about items that are `there`.
    fn make(&mut self, what: &Change, there: impl Fn(&str) -> bool) {
        for (a, b) in &what.remove {
            if let Some(pair) = Self::pair(a, b) {
                self.all.remove(&pair);
            }
        }
        for (a, b) in what.add.iter().filter(|(a, b)| there(a) && there(b)) {
            self.put(a, b);
        }
    }

    /// Items are called other keys now, or are gone (`Some(None)`), by the old one in lower case.
    fn follow(&mut self, now: impl Fn(&str) -> Option<Option<String>>) {
        let old = std::mem::take(self);
        let called = |k: &String| now(k).unwrap_or_else(|| old.names.get(k).cloned());
        for (a, b) in &old.all {
            if let (Some(a), Some(b)) = (called(a), called(b)) {
                self.put(&a, &b);
            }
        }
    }

    /// How `k`, in lower case, is written.
    fn name(&self, k: &str) -> String {
        self.names.get(k).cloned().unwrap_or_else(|| k.to_string())
    }

    /// The groups that say it: from the first pair on, each with all that are related to the
    /// whole of it, until every pair is said.
    fn groups(&self) -> Vec<Group> {
        let mut near: HashMap<&str, BTreeSet<&str>> = HashMap::new();
        for (a, b) in &self.all {
            near.entry(a).or_default().insert(b);
            near.entry(b).or_default().insert(a);
        }
        let mut said: HashSet<(&str, &str)> = HashSet::new();
        let mut out = Vec::new();
        for (a, b) in &self.all {
            if said.contains(&(a.as_str(), b.as_str())) {
                continue;
            }
            let mut g = vec![a.as_str(), b.as_str()];
            if let (Some(of_a), Some(of_b)) = (near.get(a.as_str()), near.get(b.as_str())) {
                for c in of_a.intersection(of_b) {
                    if near.get(c).is_some_and(|n| g.iter().all(|k| n.contains(k))) {
                        g.push(c);
                    }
                }
            }
            g.sort_unstable();
            said.extend(g.iter().enumerate().flat_map(|(i, a)| g.iter().skip(i + 1).map(move |b| (*a, *b))));
            out.push(g);
        }
        out.sort_unstable();
        out.into_iter().map(|g| g.into_iter().map(|k| self.name(k)).collect()).collect()
    }

    /// What `after` has and this hasn't, and the other way round.
    fn to(&self, after: &Pairs) -> Change {
        let of = |a: &Pairs, b: &Pairs| a.all.difference(&b.all).map(|(x, y)| (a.name(x), a.name(y))).collect();
        Change { add: of(after, self), remove: of(self, after) }
    }
}

/// Which two became related, and which two no longer are: what was done, and what takes it back.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Change {
    pub add: Vec<(String, String)>,
    pub remove: Vec<(String, String)>,
}

impl Change {
    pub fn is_empty(&self) -> bool {
        self.add.is_empty() && self.remove.is_empty()
    }

    /// What takes it back.
    pub fn back(self) -> Change {
        Change { add: self.remove, remove: self.add }
    }

    /// The keys it is about, sorted.
    pub fn keys(&self) -> Vec<String> {
        let mut out: Vec<String> = self.add.iter().chain(&self.remove).flat_map(|(a, b)| [a.clone(), b.clone()]).collect();
        tidy(&mut out);
        out
    }

    /// The item with the key `old` has the key `new` now.
    pub fn rename(&mut self, old: &str, new: &str) {
        for k in self.add.iter_mut().chain(&mut self.remove).flat_map(|(a, b)| [a, b]).filter(|k| key::same(k, old)) {
            *k = new.to_string();
        }
    }
}

/// The relations of the project as they are on disk changed by `f`, and written when it changes
/// them; what changed. `InvalidProject` when the marker file has to be put right by hand first.
fn change(project: &Project, run: Run, f: impl FnOnce(&mut Pairs)) -> Result<Change> {
    let _held = run.is_real().then(|| guard::projects([project.root.as_path()])).transpose()?;
    let path = project.marker_path();
    let text = fsio::read_opt(&path)?.unwrap_or_default();
    let config = ProjectConfig::parse(&text);
    let unsound = |why: String| Error::new(ErrorKind::InvalidProject, why).at(&path);
    let now = Pairs::of(&config.related).ok_or_else(|| unsound("it relates more items to each other than can be changed here".to_string()))?;
    let mut after = now.clone();
    f(&mut after);
    if after == now {
        return Ok(Change::default());
    }
    // What isn't understood would be lost.
    let first = |why: String| unsound(format!("{why}. Put it right first, then relate them"));
    if let Some(f) = config.faults.iter().find(|f| f.is_syntax() || f.wrong == Wrong::Related) {
        return Err(first(f.to_string()));
    }
    let mut doc: DocumentMut = text.parse().map_err(|e: toml_edit::TomlError| first(e.message().to_string()))?;
    if run.is_real() {
        write(&mut doc, &after.groups());
        fsio::write_atomic(&path, doc.to_string().as_bytes())?;
    }
    Ok(now.to(&after))
}

fn value(g: &Group) -> Value {
    Value::Array(g.iter().map(String::as_str).collect())
}

/// `related` of the file, a group on a line. What the person wrote among them stays ([`toml_list`]).
fn write(doc: &mut DocumentMut, groups: &[Group]) {
    // With nothing to say it isn't there, unless the person wrote something with it.
    let noted = |doc: &DocumentMut| doc.get_key_value("related").is_some_and(|(k, v)| k.leaf_decor().prefix().and_then(toml_edit::RawString::as_str).is_some_and(|p| p.contains('#')) || v.to_string().contains('#'));
    if groups.is_empty() && !noted(doc) {
        doc.remove("related");
        return;
    }
    let at: HashMap<&Group, usize> = groups.iter().enumerate().map(|(i, g)| (g, i)).collect();
    let place = |v: &Value| {
        let mut keys: Vec<String> = v.as_array()?.iter().filter_map(Value::as_str).map(str::to_string).collect();
        tidy(&mut keys);
        at.get(&keys).copied()
    };
    let make = |i: usize| groups.get(i).map_or_else(|| Value::Array(Array::new()), value);
    let old = doc.get("related").and_then(toml_edit::Item::as_array);
    let list = old.and_then(|a| toml_list::changed(a, groups.len(), place, make)).unwrap_or_else(|| {
        if groups.is_empty() {
            return Array::new();
        }
        let mut a = Array::new();
        for g in groups {
            a.push_formatted(value(g).decorated("\n  ", ""));
        }
        a.set_trailing("\n");
        a.set_trailing_comma(true);
        a
    });
    match doc.get_mut("related").and_then(toml_edit::Item::as_value_mut) {
        Some(v) => {
            let decor = v.decor().clone();
            *v = Value::Array(list);
            *v.decor_mut() = decor;
        }
        None => drop(doc.insert("related", toml_edit::value(list))),
    }
}

/// The items of `keys`, each once: the project's own.
fn own<'a>(lib: &'a Library, keys: &[String]) -> Result<Vec<&'a Item>> {
    let mut out: Vec<&Item> = Vec::new();
    for k in keys {
        let i = lib.find(k)?;
        if i.outside {
            return Err(Error::new(ErrorKind::OutsideProject, format!("{} is another project's, here by a link: only items of one project can be related", i.key)).at(&i.dir));
        }
        if !out.iter().any(|o| o.dir == i.dir) {
            out.push(i);
        }
    }
    Ok(out)
}

/// The project as it is now, its marker file too, held.
fn hold(lib: &mut Library, run: Run) -> Result<Option<guard::Projects>> {
    if run == Run::Dry {
        return Ok(None);
    }
    let held = guard::projects([lib.project.root.as_path()])?;
    lib.project = Project::open(&lib.project.root, &lib.project.marker)?;
    lib.catch_up(&held);
    Ok(Some(held))
}

/// Every two of `keys` related. What changed: nothing, when they were.
pub fn relate(lib: &mut Library, keys: &[String], run: Run) -> Result<Change> {
    let _held = hold(lib, run)?;
    let items = own(lib, keys)?;
    if items.len() < 2 {
        return Err(Error::new(ErrorKind::InvalidArgument, "name two items at least: they are related to each other"));
    }
    if items.len() > MOST {
        return Err(Error::new(ErrorKind::InvalidArgument, format!("{} items are too many to relate to each other: {MOST} at most", items.len())));
    }
    let group: Group = items.iter().map(|i| i.key.clone()).collect();
    change(&lib.project, run, |p| p.join(&group))
}

/// No two of `keys` related any more, or a single one to nothing. A key of no item is one too: what
/// is left of an item that went is taken out this way.
pub fn unrelate(lib: &mut Library, keys: &[String], run: Run) -> Result<Change> {
    let _held = hold(lib, run)?;
    for k in keys {
        if lib.project.config.related.of(k).is_empty() {
            // Its item, or why there is none.
            lib.find(k)?;
        }
    }
    change(&lib.project, run, |p| p.part(keys))
}

/// `what` done: an undo, or relations another library has (Zotero's). Only between items the
/// project has: one may have gone since.
pub fn apply(lib: &mut Library, what: &Change) -> Result<Change> {
    let _held = hold(lib, Run::Real)?;
    let there: HashSet<String> = own_keys(lib);
    change(&lib.project, Run::Real, |p| p.make(what, |k| there.contains(&folded(k))))
}

/// The project's own items' keys, in lower case.
fn own_keys(lib: &Library) -> HashSet<String> {
    lib.items.iter().filter(|i| !i.outside).map(|i| folded(&i.key)).collect()
}

/// The relations to items the project hasn't got, taken out.
pub fn forget_missing(lib: &mut Library) -> Result<Change> {
    let _held = hold(lib, Run::Real)?;
    let missing: HashSet<String> = missing(lib).iter().map(|k| folded(k)).collect();
    change(&lib.project, Run::Real, |p| p.follow(|k| missing.contains(k).then_some(None)))
}

/// Keys related that are no item's of the project's own, sorted. None where that can't be told: the
/// marker file is wrong somewhere, or a folder can't be read, and they may be in there.
pub fn missing(lib: &Library) -> Vec<String> {
    let config = &lib.project.config;
    if config.related.is_empty() || !config.faults.is_empty() || lib.problems.iter().any(|p| p.hides_items() && !p.made_by_adding) {
        return Vec::new();
    }
    let there = own_keys(lib);
    let mut out: Vec<String> = config.related.groups.iter().flatten().filter(|k| !there.contains(&folded(k))).cloned().collect();
    tidy(&mut out);
    out
}

/// A change that follows another: what couldn't be written, with why, as a link left wrong is.
fn follow(project: &Project, f: impl FnOnce(&mut Pairs)) -> Option<Unlinked> {
    change(project, Run::Real, f).err().map(|e| (project.marker_path(), e))
}

/// What a caller that did it, and holds the project, tells: an item is called another key now.
pub(crate) fn renamed(project: &Project, old: &str, new: &str) -> Option<Unlinked> {
    follow(project, |p| p.follow(|k| key::same(k, old).then(|| Some(new.to_string()))))
}

/// The same of the items called `gone`, which the project hasn't got any more.
pub(crate) fn gone<'a>(project: &Project, gone: impl IntoIterator<Item = &'a String>) -> Option<Unlinked> {
    let gone: HashSet<String> = gone.into_iter().map(|k| folded(k)).collect();
    if gone.is_empty() { None } else { follow(project, |p| p.follow(|k| gone.contains(k).then_some(None))) }
}

/// Several items are the one called `now`: it is related to all they were. What changed.
pub(crate) fn merged<'a>(project: &Project, keys: impl IntoIterator<Item = &'a String>, now: &str) -> std::result::Result<Change, Unlinked> {
    let keys: HashSet<String> = keys.into_iter().map(|k| folded(k)).collect();
    change(project, Run::Real, |p| p.follow(|k| keys.contains(k).then(|| Some(now.to_string())))).map_err(|e| (project.marker_path(), e))
}

/// `what` done, for a caller that put the items it is about back.
pub(crate) fn restore(project: &Project, what: &Change) -> Option<Unlinked> {
    if what.is_empty() { None } else { follow(project, |p| p.make(what, |_| true)) }
}

/// The same of items that are in the project `to` now, copied or moved from the project `from`: each
/// with its key there and here. Those related to each other there are here too.
pub(crate) fn brought<'a>(from: &Project, to: &Project, went: impl IntoIterator<Item = (&'a String, &'a String)>) -> Option<Unlinked> {
    let went: HashMap<String, &String> = went.into_iter().map(|(there, here)| (folded(there), here)).collect();
    // As it is now: the caller may have read the project a while ago.
    let there = fsio::read_opt(&from.marker_path()).ok().flatten().map_or_default(|t| ProjectConfig::parse(&t).related);
    let groups: Vec<Group> = there.groups.iter().map(|g| g.iter().filter_map(|k| went.get(&folded(k)).copied().cloned()).collect::<Group>()).filter(|g| g.len() > 1).collect();
    if groups.is_empty() { None } else { follow(to, |p| groups.iter().for_each(|g| p.join(g))) }
}
