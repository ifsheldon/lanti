//! The fields an entry is copied, exported or converted without (spec 10). A publisher's BibTeX has
//! the abstract in it and a file has the path of a PDF on someone's disk: a paper's bibliography has no
//! use for either. `ref.bib` keeps them: they are left out of what is made of it.

use crate::bibtex::{self, Entry, is_field_name, same_field};
use ref_formats::{Item, bibtex_edit, bibtex_item};
use std::borrow::Cow;

/// What a reference is made of: who, what, where and when; and the entry it has some of that from.
const NEEDED: [&str; 9] = ["author", "editor", "title", "year", "date", "journal", "booktitle", "crossref", "xdata"];

/// Whether an entry is still a reference without this field.
pub fn can_go(name: &str) -> bool {
    !NEEDED.iter().any(|n| same_field(n, name))
}

/// Fields to leave out, by their BibTeX names, or BibLaTeX's.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Without(Vec<String>);

impl Without {
    /// The fields `names` says, each once and in lower case; not what isn't a field's name, nor one an
    /// entry needs ([`can_go`]).
    pub fn new(names: impl IntoIterator<Item = impl AsRef<str>>) -> Self {
        let mut all = Without::default();
        for name in names {
            let name = name.as_ref().trim();
            if is_field_name(name) && can_go(name) && !all.has(name) {
                all.0.push(name.to_ascii_lowercase());
            }
        }
        all
    }

    pub fn names(&self) -> &[String] {
        &self.0
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Whether the field `name` is one of them, by either of its names (`location` is `address`).
    pub fn has(&self, name: &str) -> bool {
        self.0.iter().any(|n| same_field(n, name))
    }

    /// An entry without them.
    pub fn of<'a>(&self, e: &'a Entry) -> Cow<'a, Entry> {
        if e.fields.iter().any(|f| self.has(&f.name)) {
            Cow::Owned(Entry { kind: e.kind.clone(), key: e.key.clone(), fields: e.fields.iter().filter(|f| !self.has(&f.name)).cloned().collect() })
        } else {
            Cow::Borrowed(e)
        }
    }

    /// The entries of a BibTeX text without them, the rest as it is written.
    pub fn text<'a>(&self, bib: &'a str) -> Cow<'a, str> {
        if self.is_empty() {
            return Cow::Borrowed(bib);
        }
        let read = bibtex::parse_loose(bib);
        if read.entries.iter().flat_map(|p| &p.entry.fields).any(|f| self.has(&f.name)) {
            Cow::Owned(bibtex_edit::remove_fields(bib, &read, |name| self.has(name)))
        } else {
            Cow::Borrowed(bib)
        }
    }

    /// Take them out of another format's record.
    pub fn take_out(&self, item: &mut Item) {
        if !self.is_empty() {
            bibtex_item::take_out(item, |name| self.has(name));
        }
    }
}
