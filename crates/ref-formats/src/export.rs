//! Items written in another format: BibTeX, RIS, CSL JSON and EndNote XML, which between them are
//! what LaTeX, the reference managers and Pandoc read. Every format this crate reads goes through
//! [`Item`], so each can be written as any of the four.
//!
//! What is lost on the way is told, record by record ([`crate::audit`]).

use crate::audit::{self, Loss};
use crate::bibtex::Comment;
use crate::item::Item;
use crate::{Format, Source, bibtex_item, csl, endnote_xml, ris};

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

    /// BibTeX has no writer of files: it is written entry by entry ([`crate::to_bibtex`]), the
    /// keys the library's to make (spec 4.1).
    fn format(self) -> (&'static Format, Option<&'static Writer>) {
        match self {
            Target::Bibtex => (&bibtex_item::FORMAT, None),
            Target::Ris => (&ris::FORMAT, Some(&ris::WRITER)),
            Target::CslJson => (&csl::FORMAT, Some(&csl::WRITER)),
            Target::EndnoteXml => (&endnote_xml::FORMAT, Some(&endnote_xml::WRITER)),
        }
    }

    /// The id of the format in [`crate::FORMATS`].
    pub fn id(self) -> &'static str {
        self.format().0.id
    }

    /// Its name as people know it.
    pub fn name(self) -> &'static str {
        self.format().0.name
    }

    /// What its files are called: `bib`.
    pub fn extension(self) -> &'static str {
        self.format().0.extensions.first().copied().unwrap_or_default()
    }

    /// The format files with this extension are in (without the dot, any case).
    pub fn from_extension(ext: &str) -> Option<Target> {
        Target::ALL.into_iter().find(|t| ext.eq_ignore_ascii_case(t.extension()))
    }

    /// Whether its files can hold comments.
    pub fn has_comments(self) -> bool {
        self.format().1.is_none_or(|w| w.comments)
    }
}

/// What writing this item as `target` would lose: it is written, read back and compared.
pub fn loses(item: &Item, target: Target) -> Vec<Loss> {
    let (format, writer) = target.format();
    let before = item.to_write();
    let after = match writer {
        None => Some(bibtex_item::read(&crate::to_bibtex(item))),
        Some(w) => {
            let text = (w.write)(std::slice::from_ref(&before), &[]).replace("\r\n", "\n");
            format.reader.items(&Source::new(text.as_bytes(), Some(&text), None)).and_then(|read| read.into_iter().next()?.ok())
        }
    };
    let mut after = after.unwrap_or_default();
    after.base_done();
    audit::written(&before, &after.to_write(), writer.is_some_and(|w| w.key))
}

/// The items as a file of `target`'s, the comments where it can hold them. For
/// BibTeX the entries alone, their keys the items' own.
pub fn write(items: &[Item], comments: &[Comment], target: Target) -> String {
    match target.format().1 {
        None => items.iter().map(|i| crate::to_bibtex(i).to_canonical()).collect::<Vec<_>>().join("\n"),
        Some(w) => (w.write)(&items.iter().map(Item::to_write).collect::<Vec<_>>(), comments),
    }
}
