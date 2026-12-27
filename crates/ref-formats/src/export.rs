//! Items written in another format: BibTeX, RIS, CSL JSON and EndNote XML, which between them are
//! what LaTeX, the reference managers and Pandoc read. Every format this crate reads goes through
//! [`Item`], so each can be written as any of the four.
//!
//! What is lost on the way is told, record by record ([`crate::audit`]).

use crate::audit::{self, Loss};
use crate::bibtex::{self, Comment, Entry};
use crate::item::Item;
use crate::{Format, Source, bibtex_item, csl, endnote_xml, ris};
use std::collections::{HashMap, HashSet};

/// A format that can be written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Target {
    /// BibTeX, which BibLaTeX reads too.
    Bibtex,
    /// RIS.
    Ris,
    /// CSL JSON, for Pandoc and other CSL processors.
    CslJson,
    /// EndNote's XML.
    EndnoteXml,
}

/// How a format is written: the `WRITER` beside its `FORMAT`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Writer {
    /// The items, each as [`Item::to_write`] makes it, as a file; the comments are written where it
    /// can hold them.
    pub write: fn(&[Item], &[Comment]) -> String,
    /// Whether its files can hold comments.
    pub comments: bool,
    /// Whether a record's key is written where the reader looks for one.
    pub key: bool,
}

impl Target {
    /// Every one of them.
    pub const ALL: [Target; 4] = [Target::Bibtex, Target::Ris, Target::CslJson, Target::EndnoteXml];

    /// BibTeX has no `WRITER`: its entries have a form of their own ([`crate::to_bibtex`]) between
    /// the item and the file ([`bibtex::write_file`]).
    fn parts(self) -> (&'static Format, Option<&'static Writer>) {
        match self {
            Target::Bibtex => (&bibtex_item::FORMAT, None),
            Target::Ris => (&ris::FORMAT, Some(&ris::WRITER)),
            Target::CslJson => (&csl::FORMAT, Some(&csl::WRITER)),
            Target::EndnoteXml => (&endnote_xml::FORMAT, Some(&endnote_xml::WRITER)),
        }
    }

    /// The format, one of [`crate::FORMATS`].
    pub fn format(self) -> &'static Format {
        self.parts().0
    }

    /// The id of the format in [`crate::FORMATS`].
    pub fn id(self) -> &'static str {
        self.format().id
    }

    /// Its name as people know it.
    pub fn name(self) -> &'static str {
        self.format().name
    }

    /// What its files are called: `bib`.
    pub fn extension(self) -> &'static str {
        self.format().extensions.first().copied().unwrap_or_default()
    }

    /// The format files with this extension are in (without the dot, any case).
    pub fn from_extension(ext: &str) -> Option<Target> {
        Target::ALL.into_iter().find(|t| ext.eq_ignore_ascii_case(t.extension()))
    }

    /// Whether its files can hold comments.
    pub fn has_comments(self) -> bool {
        self.parts().1.is_none_or(|w| w.comments)
    }
}

impl std::fmt::Display for Target {
    /// Its name as people know it.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.name())
    }
}

/// What writing this item as `target` would lose: it is written, read back and compared.
pub fn loses(item: &Item, target: Target) -> Vec<Loss> {
    let (format, writer) = target.parts();
    let before = item.to_write();
    let after = match writer {
        None => Some(crate::from_bibtex(&crate::to_bibtex(item))),
        Some(w) => {
            let text = (w.write)(std::slice::from_ref(&before), &[]).replace("\r\n", "\n");
            format.reader.items(&Source::new(text.as_bytes(), Some(&text), None)).and_then(|(read, _)| read.into_iter().next()?.ok())
        }
    };
    let mut after = after.unwrap_or_default();
    after.base_done();
    audit::written(&before, &after.to_write(), writer.is_some_and(|w| w.key))
}

/// The items as a file of `target`'s, the comments where it can hold them
/// ([`Target::has_comments`]). In BibTeX, where a key is one entry's, a second item with the key of
/// one before it gets a number after it (`knuth_art_1968-1`).
pub fn write(items: &[Item], comments: &[Comment], target: Target) -> String {
    match target.parts().1 {
        None => {
            let mut entries: Vec<Entry> = items.iter().map(crate::to_bibtex).collect();
            tell_apart(&mut entries);
            bibtex::write_file(&entries, comments)
        }
        Some(w) => (w.write)(&items.iter().map(Item::to_write).collect::<Vec<_>>(), comments),
    }
}

/// Give each entry a key of its own, without case as BibTeX compares them: `-1`, `-2` after a repeated
/// one, as Zotero's export does.
fn tell_apart(entries: &mut [Entry]) {
    let folded = |e: &Entry| e.key.to_ascii_lowercase();
    // Those to come too: a number must not make a key that a later entry has already.
    let mut taken: HashSet<String> = entries.iter().map(folded).collect();
    let mut seen: HashMap<String, usize> = HashMap::new();
    for e in entries {
        let Some(n) = seen.get_mut(&folded(e)) else {
            seen.insert(folded(e), 0);
            continue;
        };
        let key = loop {
            *n += 1;
            let key = format!("{}-{n}", e.key);
            if taken.insert(key.to_ascii_lowercase()) {
                break key;
            }
        };
        e.key = key;
    }
}
