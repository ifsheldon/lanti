//! Completing an item ingest left to be completed (spec 7.1: `incomplete = true`, added while
//! offline or not recognised): the identifiers its `ref.bib` kept are resolved, or, when it kept
//! none, its PDF is recognised again first; the entry found is written to `ref.bib` and the mark
//! is cleared. The citation key never changes here (spec 4.1: it may be cited already): the key
//! the new data would give is reported, for the caller to offer as a rename.

use super::{AddError, FirstLook, Ingest, dup, add_id_fields, fill_from_recognized, ids_of, merge_ids, net_failed};
use crate::bibtex::Entry;
use crate::ids::{self, Identifier};
use crate::item::{self, Item};
use crate::net::{NetError, NetErrorKind, Recognized};
use crate::{Error, guard, key};
use std::path::PathBuf;

/// What completing an item did (in a dry run: would do).
#[derive(Clone, Debug)]
pub struct Completed {
    pub key: String,
    pub dir: PathBuf,
    /// The entry as `ref.bib` has it now.
    pub entry: Entry,
    /// The resolver's BibTeX as it came, for the app's state (as `Added::fetched`).
    pub fetched: Option<String>,
    pub resolved: Option<Identifier>,
    pub recognized: Option<Recognized>,
    /// The key the new data would give, when it isn't the item's: offered, never applied.
    pub suggested_key: Option<String>,
    /// Items that may be the same paper (title, first author, year).
    pub possible_duplicates: Vec<String>,
}

/// The identifiers an entry names, in the order ingest tries them (spec 7.1: arXiv, DOI, ISBN).
fn identifiers_of(e: &Entry) -> Vec<Identifier> {
    let ids = ids::of_entry(e);
    let mut out = Vec::new();
    if let Some((a, v)) = ids.arxiv {
        out.push(Identifier::Arxiv(v.map_or_else(|| a.clone(), |v| format!("{a}v{v}"))));
    }
    if let Some(d) = ids.doi {
        out.push(Identifier::Doi(d));
    }
    out.extend(ids.isbns.into_iter().map(Identifier::Isbn));
    out
}

impl Ingest<'_> {
    /// Complete the item `key` (it must be marked incomplete). Errors: `no_such_item`,
    /// `not_incomplete`; `unrecognized` (still nothing to go on), `unreadable`, `no_text`; the
    /// network's (`network`, `not_found`...: try again later); a duplicate, when what it turns out
    /// to be is another item already. Nothing is written on an error.
    pub fn complete(&mut self, key: &str, dry_run: bool) -> std::result::Result<Completed, AddError> {
        let pos = self.position(key)?;
        let item = &self.lib.items[pos];
        let (dir, key) = (item.dir.clone(), item.key.clone());
        if !item.incomplete {
            return Err(Error::new("not_incomplete", format!("{key} isn't marked to be completed")).at(&dir).into());
        }
        let old = item.bib.clone().unwrap_or_else(|| Entry::new("misc", &key));
        let mut list = identifiers_of(&old);
        let mut recognized = None;
        if list.is_empty() {
            // Nothing kept to look up: the main attachment goes to the recogniser again, as when
            // it was added.
            let Some(name) = item.main_attachment().map(str::to_string) else {
                return Err(Error::new("unrecognized", format!("{key} has no identifier in its ref.bib and no PDF to recognise")).at(&dir).into());
            };
            if !item.files.contains(&name) {
                return Err(Error::new("attachment_missing", format!("{key} has no identifier in its ref.bib, and its PDF {name} isn't on disk to recognise; `lib fetch {key}` downloads it")).at(dir.join(&name)).into());
            }
            // An arXiv PDF names itself in its stamp, as at ingest: then the recogniser isn't asked.
            match self.look(&dir.join(&name), &name).map_err(|why| Error::new(why.reason, why.message).at(dir.join(&name)))? {
                FirstLook::Stamp(stamp) => list = vec![Identifier::Arxiv(stamp.versioned())],
                FirstLook::Input(input) => {
                    let r = self.services.recognizer.recognize(&input).map_err(net_failed)?.ok_or_else(|| Error::new("unrecognized", "the recogniser didn't recognise it"))?;
                    list = r.identifiers();
                    recognized = Some(r);
                }
            }
        }
        let (mut entry, fetched, resolved) = match self.resolve_first(&list) {
            Ok((mut e, raw, id)) => {
                if let Some(r) = &recognized {
                    fill_from_recognized(&mut e, r);
                }
                (e, Some(raw), Some(id))
            }
            // The recogniser gave a title and authors but no identifier: an entry of those, which
            // ingest doesn't count as incomplete either (spec 7.1).
            Err(_) if list.is_empty() => match &recognized {
                Some(r) => (r.to_entry(), None, None),
                None => return Err(Error::new("unrecognized", "nothing to look up").into()),
            },
            Err(last) => return Err(net_failed(last.unwrap_or_else(|| NetError::new(NetErrorKind::NotFound, "no source knows it")))),
        };
        if let Some(r) = &recognized
            && resolved.is_none()
        {
            add_id_fields(&mut entry, &r.identifiers());
        }
        let ids = merge_ids(dup::entry_ids(&entry), &ids_of(&list));
        entry.key.clone_from(&key);
        // Looking it up took its time: from here on the project and the item are held, and are
        // what they are now.
        let held = if dry_run {
            None
        } else {
            let project = guard::projects([self.lib.project.root.as_path()])?;
            self.catch_up();
            Some((project, guard::item(&dir)?))
        };
        let pos = self.lib.items.iter().position(|i| i.dir == dir).ok_or_else(|| Error::new("no_such_item", format!("{key} isn't there any more")).at(&dir))?;
        // Another item that is this paper: say so, change nothing (the person keeps one).
        if let Some((rule, other)) = self.index.by_ids(&ids, Some(pos)).map(|(r, p)| (r, &self.lib.items[p])) {
            return Err(AddError::Duplicate { rule, key: other.key.clone(), dir: other.dir.clone() });
        }
        // What's found wins, but over what the person wrote meanwhile; a field the source hasn't
        // got stays.
        let now = if dry_run { old.clone() } else { item::read_bib(&dir)?.1 };
        if now.kind != old.kind {
            entry.kind.clone_from(&now.kind);
        }
        for f in &now.fields {
            if entry.get(&f.name).is_none() || old.get(&f.name) != Some(&f.value) {
                entry.remove(&f.name);
                entry.fields.push(f.clone());
            }
        }
        let parent = dir.parent().map_or_default(std::path::Path::to_path_buf);
        let (lib, index) = (&*self.lib, &self.index);
        let suggested = key::generate(Some(&entry), None, |k| !key::same(k, &key) && (index.is_taken(k) || parent.join(k).exists()));
        let possible = self.index.possible(&entry).iter().filter(|&&p| p != pos).map(|&p| lib.items[p].key.clone()).collect();
        if !dry_run {
            let mut meta = item::read_metadata(&dir)?;
            if !meta.incomplete() {
                return Err(Error::new("not_incomplete", format!("{key} was completed meanwhile")).at(&dir).into());
            }
            item::write_bib(&dir, &entry)?;
            meta.set_incomplete(false);
            // The key was made before the data was known: the app offers the data's until the
            // item is renamed or the offer dismissed (spec 4.1: never applied by itself).
            meta.set_provisional_key(!key::same(&suggested, &key));
            item::write_metadata(&dir, &meta)?;
            let item = &self.lib.items[pos];
            self.lib.items[pos] = Item::load(&dir, &item.refs, item.collection.clone());
            self.reindex(pos);
        }
        drop(held);
        Ok(Completed { suggested_key: (!key::same(&suggested, &key)).then_some(suggested), key, dir, entry, fetched, resolved, recognized, possible_duplicates: possible })
    }
}
