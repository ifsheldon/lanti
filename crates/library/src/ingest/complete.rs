//! Completing an item ingest left to be completed (spec 7.1: `incomplete = true`, added while
//! offline or not recognised): the identifiers its `ref.bib` kept are resolved, or, when it kept
//! none, its PDF is recognised again first; the entry found is written to `ref.bib` and the mark
//! is cleared. The citation key never changes here (spec 4.1: it may be cited already): the key
//! the new data would give is reported, for the caller to offer as a rename.

use super::dup;
use super::{AddError, Ingest, add_id_fields, ids_of, merge_ids, net_failed, parse_resolved};
use crate::bibtex::Entry;
use crate::ids::{self, Identifier};
use crate::item::{self, Item};
use crate::net::{NetError, NetErrorKind, Recognized};
use crate::{Error, key};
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
        out.push(Identifier::Arxiv(v.map_or(a.clone(), |v| format!("{a}v{v}"))));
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
        let pos = self.lib.items.iter().position(|i| key::same(&i.key, key)).ok_or_else(|| Error::new("no_such_item", format!("no item {key} in the project")))?;
        let item = &self.lib.items[pos];
        let (dir, key) = (item.dir.clone(), item.key.clone());
        if !item.incomplete {
            return Err(Error::new("not_incomplete", format!("{key} isn't marked to be completed")).at(&dir).into());
        }
        let old = item.bib.clone().unwrap_or_else(|| Entry::new("misc", &key));
        let mut list = identifiers_of(&old);
        let mut recognized = None;
        if list.is_empty() {
            // Nothing kept to look up: the PDF goes to the recogniser again (the item's main
            // attachment, else its first PDF on disk), as when it was added.
            let a = item.attachments();
            let pdf = a.iter().find(|a| a.primary && a.on_disk).or_else(|| a.iter().find(|a| a.on_disk && a.name.to_ascii_lowercase().ends_with(".pdf"))).map(|a| a.name.clone());
            let Some(name) = pdf else {
                return Err(Error::new("unrecognized", format!("{key} has no identifier in its ref.bib and no PDF to recognise")).at(&dir).into());
            };
            // An arXiv PDF names itself in its stamp, as at ingest: then the recogniser isn't asked.
            if let Some(stamp) = self.services.pdf.arxiv_stamp(&dir.join(&name)) {
                list = vec![Identifier::Arxiv(stamp.versioned())];
            } else {
                let input = self.services.pdf.recognizer_input(&dir.join(&name), &name).map_err(|e| Error::new("unreadable", format!("the PDF's text can't be read: {e}")).at(dir.join(&name)))?;
                if input.pages.iter().all(|p| p.lines.iter().all(|l| l.is_empty())) {
                    return Err(Error::new("no_text", "the first pages have no text (a scan without OCR?)").at(dir.join(&name)).into());
                }
                let r = self.services.recognizer.recognize(&input).map_err(net_failed)?.ok_or_else(|| Error::new("unrecognized", "the recogniser didn't recognise it"))?;
                list = r.identifiers();
                recognized = Some(r);
            }
        }
        let mut found: Option<(Entry, String, Identifier)> = None;
        let mut last_err: Option<NetError> = None;
        for id in &list {
            match self.services.resolver.resolve(id).and_then(|res| parse_resolved(&res.bibtex).map(|e| (e, res.bibtex))) {
                Ok((e, raw)) => {
                    found = Some((e, raw, id.clone()));
                    break;
                }
                Err(e) => last_err = Some(e),
            }
        }
        let (mut entry, fetched, resolved) = match found {
            Some((mut e, raw, id)) => {
                // As ingest does: the recogniser's abstract and language fill what the source lacked.
                if let Some(r) = &recognized {
                    for (field, v) in [("abstract", &r.abstract_), ("language", &r.language)] {
                        if e.get(field).is_none()
                            && let Some(v) = v
                        {
                            e.set(field, crate::net::latex_text(v));
                        }
                    }
                }
                (e, Some(raw), Some(id))
            }
            // The recogniser gave a title and authors but no identifier: an entry of those, which
            // ingest doesn't count as incomplete either (spec 7.1).
            None if list.is_empty() => match &recognized {
                Some(r) => (r.to_entry(), None, None),
                None => return Err(Error::new("unrecognized", "nothing to look up").into()),
            },
            None => return Err(net_failed(last_err.unwrap_or_else(|| NetError::new(NetErrorKind::NotFound, "no source knows it")))),
        };
        if let Some(r) = &recognized
            && resolved.is_none()
        {
            add_id_fields(&mut entry, &r.identifiers());
        }
        // Another item that is this paper: say so, change nothing (the person keeps one).
        let ids = merge_ids(ids::of_entry(&entry), &recognized.as_ref().map(|r| ids_of(&r.identifiers())).unwrap_or_default());
        if let Some((rule, other)) = dup::by_ids_except(self.lib, &ids, &dir) {
            return Err(AddError::Duplicate { rule, key: other.key.clone(), dir: other.dir.clone() });
        }
        // What's found wins; a field only the old entry has stays (one the person typed).
        entry.key = key.clone();
        for f in &old.fields {
            if entry.get(&f.name).is_none() {
                entry.fields.push(f.clone());
            }
        }
        let parent = dir.parent().map(|p| p.to_path_buf()).unwrap_or_default();
        let lib = &*self.lib;
        let suggested = key::generate(Some(&entry), None, |k| !key::same(k, &key) && (lib.is_taken(k) || parent.join(k).exists()));
        let possible = dup::possible(lib, &entry).into_iter().filter(|i| i.dir != dir).map(|i| i.key.clone()).collect();
        if !dry_run {
            let mut meta = self.lib.items[pos].read_metadata()?;
            item::write_bib(&dir, &entry)?;
            meta.set_incomplete(false);
            // The key was made before the data was known: the app offers the data's until the
            // item is renamed or the offer dismissed (spec 4.1: never applied by itself).
            meta.set_provisional_key(!key::same(&suggested, &key));
            item::write_metadata(&dir, &meta)?;
            let (refs, coll) = (self.lib.items[pos].refs.clone(), self.lib.items[pos].collection.clone());
            self.lib.items[pos] = Item::load(&dir, &refs, coll);
        }
        Ok(Completed { suggested_key: (!key::same(&suggested, &key)).then_some(suggested), key, dir, entry, fetched, resolved, recognized, possible_duplicates: possible })
    }
}
