//! Completing an item ingest left to be completed (spec 7.1: `incomplete = true`, added while
//! offline or not recognised): the identifiers its `ref.bib` kept are resolved, or, when it kept
//! none, its PDF is recognised again first (a book says what it is); the entry found is written to `ref.bib` and the mark
//! is cleared. The citation key never changes here (spec 4.1: it may be cited already): the key
//! the new data would give is reported, for the caller to offer as a rename.

use super::{AddError, FirstLook, Ingest, dup, fill_from_recognized};
use crate::bibtex::Entry;
use crate::ids::{self, EntryIds, Identifier};
use crate::item;
use crate::kept::{Kept, Of};
use crate::net::{NetError, NetErrorKind, Recognized};
use crate::{Error, ErrorKind, FileKind, Run, key};
use std::path::PathBuf;

/// What completing an item did (in a dry run: would do).
#[derive(Clone, Debug)]
pub struct Completed {
    pub key: String,
    pub dir: PathBuf,
    /// The entry as `ref.bib` has it now.
    pub entry: Entry,
    /// The resolver's BibTeX as it came, as `Added::kept` has it.
    pub kept: Vec<Kept>,
    pub resolved: Option<Identifier>,
    pub recognized: Option<Recognized>,
    /// The key the new data would give, when it isn't the item's: offered, never applied.
    pub suggested_key: Option<String>,
    /// Items that may be the same paper (title, first author, year).
    pub possible_duplicates: Vec<String>,
}

impl Ingest<'_> {
    /// Complete the item `key` (it must be marked incomplete). Errors: `NoSuchItem`,
    /// `NotIncomplete`; `Unrecognized` (still nothing to go on), `Unreadable`, `NoText`; the
    /// network's (`Network`, `NotFound`...: try again later); a duplicate, when what it turns out
    /// to be is another item already. Nothing is written on an error.
    pub fn complete(&mut self, key: &str, run: Run) -> std::result::Result<Completed, AddError> {
        let pos = self.position(key)?;
        let item = self.lib.items[pos].clone();
        let (mut dir, key) = (item.dir.clone(), item.key.clone());
        if !item.incomplete {
            return Err(Error::new(ErrorKind::NotIncomplete, format!("{key} isn't marked to be completed")).at(&dir).into());
        }
        // One that doesn't read is not one that names no identifier: that is what to say.
        let old = match item.bib.clone() {
            Some(bib) => bib,
            None if dir.join(item::BIB_FILE).exists() => item::read_bib(&dir)?.1,
            None => Entry::new("misc", &key),
        };
        let mut list = ids::of_entry(&old).identifiers();
        let mut recognized = None;
        if list.is_empty() {
            // Nothing kept to look up: the main attachment goes to the recogniser again, as when
            // it was added.
            let Some(name) = item.main_attachment().map(str::to_string) else {
                return Err(Error::new(ErrorKind::Unrecognized, format!("{key} has no identifier in its ref.bib and no PDF or book to recognise")).at(&dir).into());
            };
            if !item.files.contains(&name) {
                return Err(Error::new(ErrorKind::AttachmentMissing, format!("{key} has no identifier in its ref.bib, and {name} isn't on disk to recognise")).at(dir.join(&name)).into());
            }
            // An arXiv PDF names itself in its stamp, as at ingest: then the recogniser isn't asked.
            match self.look(&dir.join(&name), &name).map_err(|why| why.error().at(dir.join(&name)))? {
                FirstLook::Stamp(stamp) => list = vec![Identifier::Arxiv(stamp.versioned())],
                FirstLook::Book(book) => {
                    if book.title.is_none() {
                        return Err(Error::new(ErrorKind::Unrecognized, "the book doesn't say its title").at(dir.join(&name)).into());
                    }
                    list = book.identifiers();
                    recognized = Some(*book);
                }
                FirstLook::Input(input) => {
                    let r = self.services.recognizer.recognize(&input)?.ok_or_else(|| Error::new(ErrorKind::Unrecognized, "the recogniser didn't recognise it"))?;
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
                None => return Err(Error::new(ErrorKind::Unrecognized, "nothing to look up").into()),
            },
            // No catalogue knows the book: what its publisher put in it is what there is (`ready_paper`).
            Err(Some(e)) if e.kind == NetErrorKind::NotFound && old.title().is_some() && item.main_attachment().and_then(FileKind::of_name) == Some(FileKind::Epub) => (old.clone(), None, None),
            Err(last) => return Err(last.unwrap_or_else(|| NetError::new(NetErrorKind::NotFound, "no source knows it")).into()),
        };
        if let Some(r) = &recognized
            && resolved.is_none()
        {
            ids::write_missing(&mut entry, &r.identifiers());
        }
        let ids = dup::entry_ids(&entry).or(EntryIds::of(&list));
        entry.key.clone_from(&key);
        // Looking it up took its time: from here on the project and the item are held, and are
        // what they are now.
        let (pos, held) = match run {
            Run::Dry => (pos, None),
            Run::Real => self.hold(&item).map(|held| (held.pos, Some(held)))?,
        };
        dir.clone_from(&self.lib.items[pos].dir);
        // Another item that is this paper: say so, change nothing (the person keeps one).
        if let Some((rule, other)) = self.index.by_ids(&ids, Some(pos)).map(|(r, p)| (r, &self.lib.items[p])) {
            return Err(AddError::Duplicate { rule, key: other.key.clone(), dir: other.dir.clone() });
        }
        // What's found wins, but over what the person wrote meanwhile; a field the source hasn't
        // got stays.
        let now = match run {
            Run::Dry => old.clone(),
            Run::Real => item::read_bib(&dir)?.1,
        };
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
        if run.is_real() {
            let mut meta = item::read_metadata(&dir)?;
            if !meta.incomplete() {
                return Err(Error::new(ErrorKind::NotIncomplete, format!("{key} was completed meanwhile")).at(&dir).into());
            }
            item::write_bib(&dir, &entry)?;
            meta.set_incomplete(false);
            // The key was made before the data was known: the app offers the data's until the
            // item is renamed or the offer dismissed (spec 4.1: never applied by itself).
            meta.set_provisional_key(!key::same(&suggested, &key));
            item::write_metadata(&dir, &meta)?;
            self.read_again(pos);
        }
        drop(held);
        let kept = fetched.filter(|_| run.is_real()).map(|bib| Kept::Fetched(Of::new(&self.lib.project.root, &key), bib)).into_iter().collect();
        Ok(Completed { suggested_key: (!key::same(&suggested, &key)).then_some(suggested), key, dir, entry, kept, resolved, recognized, possible_duplicates: possible })
    }
}
