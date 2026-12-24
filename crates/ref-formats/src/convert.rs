//! Items written in another format: BibTeX, RIS, CSL JSON and EndNote XML, which between them are
//! what LaTeX, the reference managers and Pandoc read. Every format this crate reads goes through
//! [`Item`], so each can be written as any of the four.
//!
//! What is lost on the way is told, record by record ([`crate::audit`]).

use crate::audit::{self, Loss};
use crate::bibtex::Comment;
use crate::item::Item;
use crate::{bibtex_item, csl, endnote_xml, ris, xml};

/// A format that can be written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Bibtex,
    Ris,
    CslJson,
    EndnoteXml,
}

impl Target {
    pub const ALL: [Target; 4] = [Target::Bibtex, Target::Ris, Target::CslJson, Target::EndnoteXml];

    /// The id of the format in [`crate::FORMATS`].
    pub fn id(self) -> &'static str {
        match self {
            Target::Bibtex => "bibtex",
            Target::Ris => "ris",
            Target::CslJson => "csl-json",
            Target::EndnoteXml => "endnote-xml",
        }
    }

    /// Its name as people know it.
    pub fn name(self) -> &'static str {
        crate::FORMATS.iter().find(|f| f.id == self.id()).map_or_else(|| self.id(), |f| f.name)
    }

    /// What its files are called: `bib`.
    pub fn extension(self) -> &'static str {
        match self {
            Target::Bibtex => "bib",
            Target::Ris => "ris",
            Target::CslJson => "json",
            Target::EndnoteXml => "xml",
        }
    }

    pub fn from_extension(ext: &str) -> Option<Target> {
        Target::ALL.into_iter().find(|t| ext.eq_ignore_ascii_case(t.extension()))
    }

    /// Whether its files can hold comments.
    pub fn has_comments(self) -> bool {
        matches!(self, Target::Bibtex | Target::EndnoteXml)
    }
}

/// What writing this item as `target` would lose: it is written, read back and compared.
pub fn loses(item: &Item, target: Target) -> Vec<Loss> {
    let before = item.to_write();
    let first = |read: Vec<Result<Item, String>>| read.into_iter().next().and_then(Result::ok);
    let after = match target {
        Target::Bibtex => Some(bibtex_item::from_entry(&crate::to_bibtex(item))),
        Target::Ris => first(ris::read(&ris::write(&before).replace("\r\n", "\n"))),
        Target::CslJson => first(csl::read(&csl::write(&before).to_string())),
        Target::EndnoteXml => xml::parse_file(&format!("<xml><records>{}</records></xml>", endnote_xml::write(&before))).ok().and_then(|doc| first(endnote_xml::read(&doc))),
    };
    let mut after = after.unwrap_or_default();
    after.base_done();
    // BibTeX's key is the caller's to make (spec 4.1).
    audit::written(&before, &after.to_write(), matches!(target, Target::Ris | Target::Bibtex))
}

/// The items as a file of `target`'s. For BibTeX use [`crate::to_bibtex`], entry by entry: the keys
/// are the library's to make. `comments` are written where they can be.
pub fn write(items: &[Item], comments: &[Comment], target: Target) -> String {
    match target {
        Target::Bibtex => items.iter().map(|i| crate::to_bibtex(i).to_canonical()).collect::<Vec<_>>().join("\n"),
        Target::Ris => items.iter().map(|i| ris::write(&i.to_write())).collect(),
        Target::CslJson => {
            let all: Vec<_> = items.iter().map(|i| csl::write(&i.to_write())).collect();
            let mut out = serde_json::to_string_pretty(&all).unwrap_or_default();
            out.push('\n');
            out
        }
        Target::EndnoteXml => {
            let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<xml><records>\n");
            let said = |out: &mut String, at: usize| {
                for c in comments.iter().filter(|c| c.entry == at) {
                    out.push_str("<!-- ");
                    // `--` can't be in an XML comment: no reader takes the file.
                    let mut dash = false;
                    for c in c.text.chars().filter(|c| xml::allowed(*c)) {
                        if dash && c == '-' {
                            out.push(' ');
                        }
                        dash = c == '-';
                        out.push(c);
                    }
                    out.push_str(" -->\n");
                }
            };
            for (i, item) in items.iter().enumerate() {
                said(&mut out, i);
                out.push_str(&endnote_xml::write(&item.to_write()));
                out.push('\n');
            }
            said(&mut out, items.len());
            out.push_str("</records></xml>\n");
            out
        }
    }
}

/// An XML file's comments, each with the record it stands before or in; those of a format whose
/// records aren't one element each stand before the first.
pub fn xml_comments(text: &str, records: usize) -> Vec<Comment> {
    let Ok(doc) = xml::parse_file(text) else { return Vec::new() };
    const RECORDS: &[&str] = &["record", "PubmedArticle", "PubmedBookArticle", "mods", "doi_record", "Reference"];
    let mut ends: Vec<usize> = Vec::new();
    for n in doc.root().descendants().filter(|n| n.is_element() && RECORDS.contains(&n.tag_name().name())) {
        if ends.last().is_none_or(|e| n.range().start >= *e) {
            ends.push(n.range().end);
        }
    }
    let known = ends.len() == records;
    doc.root()
        .descendants()
        .filter(roxmltree::Node::is_comment)
        .filter_map(|n| {
            let text = n.text().map(str::trim).filter(|t| !t.is_empty())?;
            Some(Comment { text: text.to_string(), entry: if known { ends.iter().filter(|e| **e <= n.range().start).count() } else { 0 } })
        })
        .collect()
}
