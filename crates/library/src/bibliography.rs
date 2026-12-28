//! A project's bibliography as one file (spec 4.4): the whole project's, some items', or a
//! collection's, as BibTeX or in another format reference managers read.

use crate::bibtex::{self, Entry, same_field};
use crate::item::{BIB_FILE, Item};
use crate::key;
use crate::reffile::Lost;
use crate::scan::Library;
use crate::without::{Without, can_go};
use crate::{Collection, Error, ErrorKind, collection};
use ref_formats::export::{self, Target};
use ref_formats::{audit, from_bibtex};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// Which items are written.
#[derive(Clone, Copy, Debug)]
pub enum Which<'a> {
    All,
    /// Those with these citation keys.
    Keys(&'a [String]),
    /// Those in these folders: a key can be held by two.
    Folders(&'a [PathBuf]),
    /// Those in this collection and below it, by a link too.
    In(&'a Collection),
}

/// What [`Library::export`] gives.
#[derive(Debug, Default)]
pub struct Exported {
    pub text: String,
    /// The items in it, in their order there: by key.
    pub keys: Vec<String>,
    /// The papers that should be in it and aren't, by their keys.
    pub left: Vec<Left>,
    /// What the format has no place for, each by its item's place in `keys`.
    pub lost: Vec<Lost>,
}

/// A paper that isn't among the written ones, by its key, and why.
pub type Left = (String, LeftOut);

/// Why a paper isn't in the exported file.
#[derive(Debug)]
pub enum LeftOut {
    /// Its `ref.bib` doesn't read: which, and what is wrong.
    Unread(String),
    /// Another project's, linked here, and it isn't there.
    Elsewhere,
}

fn unread(i: &Item) -> Left {
    let why = i.errors.iter().find(|e| e.file == BIB_FILE).map_or("it doesn't read", |e| e.message.as_str());
    (i.key.clone(), LeftOut::Unread(format!("{}/{BIB_FILE}: {why}", i.rel_dir())))
}

impl Library {
    /// The entries of `which` as one file in `target`, by key: BibTeX in the canonical form, a blank
    /// line between, each under its folder's name (the key's one source), and `without` some fields.
    /// Refused when two of the folders hold one key (`DuplicateKey`: a file can't have it twice), when
    /// a folder's name isn't a key BibTeX can take (`InvalidKey`: a space would break the file), naming
    /// the folders, and when there is no such item or collection. All of a project or a collection is
    /// refused too when a folder couldn't be read or isn't there (`Io`): a file written before may have
    /// the items in it, and would lose them.
    pub fn export(&self, which: Which, target: Target, without: &Without) -> crate::Result<Exported> {
        let items = self.chosen(which)?;
        let mut keys = HashSet::new();
        if let Some(two) = items.iter().find(|i| !keys.insert(i.key.to_ascii_lowercase())) {
            let n = items.iter().filter(|i| key::same(&i.key, &two.key)).count();
            return Err(Error::new(ErrorKind::DuplicateKey, format!("the key {} is held by {n} folders; one file can't have it twice", two.key)));
        }
        if target == Target::Bibtex {
            let invalid: Vec<String> = items.iter().filter(|i| i.bib.is_some() && !key::is_valid(&i.key)).map(|i| i.rel_dir()).collect();
            if !invalid.is_empty() {
                return Err(Error::new(ErrorKind::InvalidKey, format!("{} isn't a valid citation key, which the .bib needs", invalid.join(", "))));
            }
        }
        let mut out = Exported::default();
        let whole = self.whole(&items, target, &keys);
        let mut written = Vec::new();
        for i in &items {
            let Some(own) = &i.bib else {
                out.left.push(unread(i));
                continue;
            };
            let e = without.of(whole.get(&i.dir).unwrap_or(own));
            if target == Target::Bibtex {
                if !out.text.is_empty() {
                    out.text.push('\n');
                }
                out.text.push_str(&e.to_canonical_as(&i.key));
            } else {
                let mut item = from_bibtex(&e);
                let record = Some(out.keys.len());
                item.set("citationKey", Some(i.key.as_str()));
                out.lost.extend(audit::read(&item).into_iter().chain(export::loses(&item, target)).map(|loss| Lost { record, loss }));
                written.push(item);
            }
            out.keys.push(i.key.clone());
        }
        if target != Target::Bibtex {
            out.text = export::write(&written, &[], target);
        }
        out.left.extend(self.elsewhere(which));
        Ok(out)
    }

    /// The fields an export of `which` could go without ([`can_go`]), in the order they are written in,
    /// and how many of the items have each. One with two names is once there, by the name written.
    pub fn fields(&self, which: Which, target: Target) -> crate::Result<Vec<(String, usize)>> {
        let items = self.chosen(which)?;
        let whole = self.whole(&items, target, &items.iter().map(|i| i.key.to_ascii_lowercase()).collect());
        let entries: Vec<&Entry> = items.iter().filter_map(|i| whole.get(&i.dir).or(i.bib.as_ref())).collect();
        let mut by_name: HashMap<&str, usize> = HashMap::new();
        for f in entries.iter().flat_map(|e| &e.fields) {
            *by_name.entry(&f.name).or_default() += 1;
        }
        if !by_name.contains_key("address")
            && let Some(n) = by_name.remove("location")
        {
            by_name.insert("address", n);
        }
        let mut names: Vec<(&str, usize)> = by_name.into_iter().filter(|(name, _)| can_go(name)).collect();
        names.sort_by(|a, b| bibtex::in_order(a.0, b.0));
        let mut out: Vec<(String, usize)> = Vec::with_capacity(names.len());
        for (name, n) in names {
            match out.iter_mut().find(|(have, _)| same_field(have, name)) {
                Some((have, count)) => *count += n - entries.iter().filter(|e| e.get(have).is_some() && e.get(name).is_some()).count(),
                None => out.push((name.to_string(), n)),
            }
        }
        Ok(out)
    }

    /// The entries of `which` themselves, by key, each whole and under its folder's name, for what
    /// lays them out; and the papers that should be among them and aren't.
    pub fn entries(&self, which: Which) -> crate::Result<(Vec<Entry>, Vec<Left>)> {
        let items = self.chosen(which)?;
        let whole = self.whole(&items, Target::CslJson, &HashSet::new());
        let (mut entries, mut left) = (Vec::with_capacity(items.len()), Vec::new());
        for i in &items {
            match &i.bib {
                Some(own) => {
                    let mut e = whole.get(&i.dir).unwrap_or(own).clone();
                    e.key.clone_from(&i.key);
                    entries.push(e);
                }
                None => left.push(unread(i)),
            }
        }
        left.extend(self.elsewhere(which));
        Ok((entries, left))
    }

    /// Other projects' items that `which` has by a link, and that aren't there.
    fn elsewhere(&self, which: Which) -> Vec<Left> {
        let gone = match which {
            Which::All => self.lost_outside(&Collection::default()),
            Which::In(c) => self.lost_outside(c),
            Which::Keys(_) | Which::Folders(_) => Vec::new(),
        };
        gone.into_iter().map(|k| (k.to_string(), LeftOut::Elsewhere)).collect()
    }

    /// The items of `which`, by key.
    fn chosen(&self, which: Which) -> crate::Result<Vec<&Item>> {
        let mut items: Vec<&Item> = match which {
            Which::Keys(keys) => {
                let wanted: HashSet<String> = keys.iter().map(|k| k.to_ascii_lowercase()).collect();
                let found: Vec<&Item> = self.items.iter().filter(|i| wanted.contains(&i.key.to_ascii_lowercase())).collect();
                let there: HashSet<String> = found.iter().map(|i| i.key.to_ascii_lowercase()).collect();
                if let Some(gone) = keys.iter().find(|k| !there.contains(&k.to_ascii_lowercase())) {
                    self.find(gone)?;
                }
                found
            }
            Which::Folders(dirs) => {
                let mut found: HashMap<&Path, &Item> = self.items.iter().map(|i| (i.dir.as_path(), i)).collect();
                dirs.iter().map(|d| found.remove(d.as_path()).ok_or_else(|| Error::new(ErrorKind::NoSuchItem, format!("{} isn't there any more", d.display())).at(d))).collect::<crate::Result<_>>()?
            }
            Which::All | Which::In(_) => {
                self.project.refs_known()?;
                if let Some(p) = self.problems.iter().find(|p| p.hides_items()) {
                    return Err(p.error());
                }
                match which {
                    Which::In(c) if !c.is_empty() => {
                        if !self.collections.contains(c) {
                            return Err(collection::missing(&self.project, c));
                        }
                        self.items.iter().filter(|i| i.place_in(c).is_some()).collect()
                    }
                    _ => self.items.iter().collect(),
                }
            }
        };
        items.sort_by(|a, b| a.key.cmp(&b.key));
        Ok(items)
    }

    /// Of `items`, whose keys are `keys` in lower case, those whose `crossref` names an entry that
    /// isn't written as they need it, by their folders, with what they have from it written into them:
    /// another format has no such thing, and a `.bib` of some of the project may be without the one
    /// named.
    fn whole(&self, items: &[&Item], target: Target, keys: &HashSet<String>) -> HashMap<PathBuf, Entry> {
        let named = |i: &Item| i.bib.as_ref()?.clean("crossref").filter(|k| !k.is_empty()).map(|k| k.to_ascii_lowercase());
        let with = |i: &Item| {
            let mut e = i.bib.clone()?;
            e.key.clone_from(&i.key);
            Some(e)
        };
        let wanting: Vec<(&Item, String)> = items.iter().filter_map(|i| Some((*i, named(i)?))).filter(|(_, k)| target != Target::Bibtex || !keys.contains(k)).collect();
        if wanting.is_empty() {
            return HashMap::new();
        }
        // Also by the keys it had: those of the items that were merged into it.
        let had = |i: &Item| i.bib.as_ref().and_then(|e| e.clean("ids")).unwrap_or_default().split(',').map(|k| k.trim().to_ascii_lowercase()).collect::<Vec<_>>();
        let mut by_key: HashMap<String, &Item> = self.items.iter().flat_map(|i| had(i).into_iter().map(move |k| (k, i))).collect();
        by_key.extend(self.items.iter().map(|i| (i.key.to_ascii_lowercase(), i)));
        let whole = |(i, named): (&Item, String)| {
            let mut parent = with(by_key.get(&named)?)?;
            parent.key = named;
            Some((i.dir.clone(), bibtex::inherit(&[with(i)?, parent])?.into_iter().next()?))
        };
        wanting.into_iter().filter_map(whole).collect()
    }
}
