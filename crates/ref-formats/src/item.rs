//! A Zotero item as the translators build it, and the clean-up Zotero's translate framework
//! applies when one is completed.
//!
//! Derived from Zotero's translate framework (`translate.js`: `Sandbox.Base._itemDone`,
//! `Sandbox.Web._itemDone`, `Sandbox.Search._itemDone`, `_cleanTitle`) and utilities
//! (`utilities_item.js`: `itemToAPIJSON`, `itemToLegacyExportFormat`). Copyright © 2009 Center for History and New Media, George Mason
//! University, Fairfax, Virginia, USA; Copyright © 2021 Corporation for Digital Scholarship.
//! Licensed under the GNU Affero General Public License, version 3 or later.

use crate::ids::isbn_list;
use crate::schema::{creator_valid_for, field_or_base_valid, field_valid, is_creator_type, is_field, item_type, primary_creator, specific_for_base};
use crate::text::js_trim;
use regex::Regex;
use std::sync::OnceLock;

/// One creator. `last` alone (or `single`) is a one-field name: an institution.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Creator {
    /// The given name.
    pub first: Option<String>,
    /// The family name, or an institution's whole name.
    pub last: Option<String>,
    /// Zotero's name for the role: `author`, `editor`, `translator`.
    pub kind: String,
    /// Zotero's `fieldMode: 1`.
    pub single: bool,
}

impl Creator {
    /// A person in the role `kind`.
    pub fn person(first: Option<String>, last: Option<String>, kind: &str) -> Self {
        Creator { first, last, kind: kind.into(), single: false }
    }

    /// An institution in the role `kind`.
    pub fn institution(name: Option<String>, kind: &str) -> Self {
        Creator { first: None, last: name, kind: kind.into(), single: true }
    }

    /// `Last, First`, or the one of them there is.
    pub(crate) fn name(&self) -> String {
        [&self.last, &self.first].into_iter().flatten().filter(|s| !s.is_empty()).map(String::as_str).collect::<Vec<_>>().join(", ")
    }
}

/// A file an item links to, as an import translator records it (RIS `L1`, a `file` field): a
/// path on the computer the record was exported from, or a URL. Nothing is fetched or opened.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Attachment {
    /// What the record calls it; may be empty.
    pub title: String,
    /// A path or a URL, as the record gives it.
    pub path: String,
    /// `text/html` for a web page's link; `None` when the record doesn't say.
    pub mime_type: Option<String>,
}

/// A bibliographic record the way Zotero holds one: an item type from Zotero's schema
/// (`journalArticle`, `book`), fields by Zotero's names
/// (`title`, `publicationTitle`, `DOI`), creators with their roles, tags (the publisher's
/// keywords), notes, and links to files. Every reader in this crate produces one;
/// [`crate::to_bibtex`] writes one as BibTeX.
///
/// A reader leaves a field under the name its translator gives it, which may be the one several
/// types share: [`Item::to_saved`] puts each under the type's own.
///
/// Fields keep the order they were first set in, as a JavaScript object's keys do, because when
/// two fields land on one (`institution` and `publisher` on a report) the first one set wins.
#[derive(Clone, Debug, Default)]
pub struct Item {
    /// Zotero's name for the type: `journalArticle`, `book`.
    pub item_type: String,
    fields: Vec<(String, String)>,
    /// Its authors, editors and so on, in the record's order.
    pub creators: Vec<Creator>,
    /// Its keywords.
    pub tags: Vec<String>,
    /// Notes, as the translator made them: HTML (`<p>…</p>`) or plain text.
    pub notes: Vec<String>,
    /// The files and pages it links to.
    pub attachments: Vec<Attachment>,
    /// The record's fields as the source has them, name and value, whether or not the reader
    /// took them: what [`crate::audit`] tells what was passed over from.
    pub source: Vec<(String, String)>,
}

fn some(v: &str) -> Option<&str> {
    (!v.is_empty()).then_some(v)
}

impl Item {
    /// An item of a type, by Zotero's name for it, with nothing in it.
    pub fn new(item_type: &str) -> Self {
        Item { item_type: item_type.into(), ..Default::default() }
    }

    /// Set a field; `None` or empty clears it (the key keeps its place, as in JavaScript).
    pub fn set(&mut self, field: &str, value: Option<impl Into<String>>) {
        let v = value.map_or_default(Into::into);
        match self.fields.iter_mut().find(|(k, _)| k == field) {
            Some(slot) => slot.1 = v,
            None => self.fields.push((field.into(), v)),
        }
    }

    /// A field by Zotero's name (`publicationTitle`, `DOI`); `None` when absent or empty.
    pub fn get(&self, field: &str) -> Option<&str> {
        self.fields.iter().find(|(k, _)| k == field).and_then(|(_, v)| some(v))
    }

    /// Whether [`Item::get`] gives anything.
    pub fn has(&self, field: &str) -> bool {
        self.get(field).is_some()
    }

    /// The fields that have something in them, name and value, in the order they were first set.
    pub fn fields(&self) -> impl Iterator<Item = (&str, &str)> {
        self.fields.iter().filter(|(_, v)| !v.is_empty()).map(|(k, v)| (k.as_str(), v.as_str()))
    }

    fn map_fields(&mut self, f: impl Fn(&str, &str) -> String) {
        for (k, v) in &mut self.fields {
            *v = f(k, v);
        }
    }

    /// `Sandbox.Base._itemDone`, run by every translator that completes an item, a child's
    /// included: strings trimmed and empty fields dropped, the title cleaned, creators with no
    /// name dropped.
    #[doc(hidden)]
    pub fn base_done(&mut self) {
        self.map_fields(|_, v| js_trim(v).to_string());
        self.fields.retain(|(_, v)| !v.is_empty());
        if let Some(t) = self.get("title").map(str::to_string) {
            let clean = clean_title(&t, &self.item_type);
            self.set("title", Some(clean.clone()));
            if self.get("shortTitle") == Some(clean.as_str()) {
                self.set("shortTitle", None::<String>);
            }
        }
        self.creators.retain(|c| c.first.as_deref().is_some_and(|s| !s.is_empty()) || c.last.as_deref().is_some_and(|s| !s.is_empty()));
    }

    /// `Sandbox.Web._itemDone` for the translator at the top (the search one): a short title
    /// cut at the first colon or question mark, ISBNs validated, made ISBN-13 and deduplicated,
    /// overlong tags dropped. Then the base clean-up. Zotero also adds an access date for a URL;
    /// we never keep one (spec 7: the same identifier gives the same bytes).
    #[doc(hidden)]
    pub fn search_done(&mut self) {
        if !self.has("shortTitle")
            && field_valid("shortTitle", &self.item_type)
            && let Some(title) = self.get("title")
            && let Some(short) = short_title(title)
        {
            self.set("shortTitle", Some(short));
        }
        if let Some(isbn) = self.get("ISBN") {
            let joined = isbn_list(isbn).join(" ");
            self.set("ISBN", Some(joined));
        }
        self.tags.retain(|t| t.encode_utf16().count() <= 255);
        self.base_done();
    }

    /// `itemToAPIJSON`: only the fields the item type has, a base field (`publisher`) stored
    /// under the type's own name for it (`university`) unless that is set already, one-field
    /// creators for those without a first name, unknown creator types as authors.
    #[doc(hidden)]
    pub fn to_api(&self) -> Item {
        self.api(false)
    }

    /// The item as Zotero saves it after an import: only the fields its type has, each under the
    /// type's own name (a conference paper's `publicationTitle` is its `proceedingsTitle`), and
    /// roles the type has.
    // `Item.fromJSON`, field by field in the order they were set: as [`Item::to_api`], except that
    // a base field set after the type's own field for it replaces it (a book section's
    // `publicationTitle` after its `bookTitle`), and a creator given an empty first name keeps its
    // two fields.
    pub fn to_saved(&self) -> Item {
        let mut out = self.api(true);
        out.settle_roles();
        out
    }

    /// A role the type hasn't is its first one (`Item.setCreator`, which every way into Zotero
    /// goes through): DataCite and many a site give a program "authors".
    #[doc(hidden)]
    pub fn settle_roles(&mut self) {
        for c in &mut self.creators {
            if !creator_valid_for(&c.kind, &self.item_type) {
                c.kind = primary_creator(&self.item_type).to_string();
            }
        }
    }

    fn api(&self, base_replaces: bool) -> Item {
        let ty = item_type(&self.item_type).map_or("webpage", |t| t.name);
        let mut out = Item::new(ty);
        for (field, val) in self.fields() {
            if !is_field(field) {
                continue;
            }
            if let Some(specific) = specific_for_base(ty, field) {
                if specific != field && (base_replaces || !out.has(specific)) {
                    out.set(specific, Some(val));
                }
                continue;
            }
            if field_valid(field, ty) {
                out.set(field, Some(val));
            }
        }
        for c in &self.creators {
            let first = c.first.clone().filter(|s| !s.is_empty());
            let last = c.last.clone().filter(|s| !s.is_empty());
            if first.is_none() && last.is_none() {
                continue;
            }
            let kind = if is_creator_type(&c.kind) { c.kind.clone() } else { "author".into() };
            // `itemToAPIJSON` makes a creator without a first name a one-field name; saving
            // keeps the two fields as the translator set them (an empty first name).
            let one_field = c.single || (first.is_none() && (!base_replaces || c.first.is_none()));
            out.creators.push(if one_field { Creator { first: None, last: c.last.clone(), kind, single: true } } else { Creator { first: if base_replaces { c.first.clone() } else { first }, last: c.last.clone(), kind, single: false } });
        }
        out.tags = self.tags.iter().filter(|t| !t.is_empty()).cloned().collect();
        out.notes = self.notes.iter().filter(|n| !n.is_empty()).cloned().collect();
        out.attachments.clone_from(&self.attachments);
        out
    }

    /// Add a line to `extra`.
    pub(crate) fn add_extra(&mut self, line: &str) {
        match self.fields.iter_mut().find(|(k, v)| k == "extra" && !v.is_empty()) {
            Some((_, v)) => {
                v.push('\n');
                v.push_str(line);
            }
            None => self.set("extra", Some(line)),
        }
    }

    /// Add `Name: value` to `extra`, where Zotero keeps what an item has no field for; not when it
    /// is there already.
    pub(crate) fn add_extra_named(&mut self, name: &str, value: &str) {
        let line = format!("{name}: {value}");
        if !self.get("extra").is_some_and(|e| e.lines().any(|l| l == line)) {
            self.add_extra(&line);
        }
    }

    /// The value of `extra`'s first line for `name` (`PMID: 123`).
    pub(crate) fn in_extra(&self, name: &str) -> Option<&str> {
        self.get("extra")?.lines().filter_map(|l| l.split_once(':')).find(|(n, _)| n.trim() == name).map(|(_, v)| v.trim())
    }

    /// `extra` for a format with no place for a PubMed number: Zotero's line for each after it.
    pub(crate) fn extra_with_ids(&self) -> String {
        let mut out = self.get("extra").unwrap_or_default().trim().to_string();
        for id in ["PMID", "PMCID"] {
            if let Some(v) = self.get(id)
                && self.in_extra(id) != Some(v)
            {
                if !out.is_empty() {
                    out.push('\n');
                }
                out.push_str(id);
                out.push_str(": ");
                out.push_str(v);
            }
        }
        out
    }

    /// The item for a writer: fields under the names its type has for them, as [`Item::to_saved`],
    /// but those its type hasn't are kept, and the roles, since the other format may have a place
    /// for them (a BibTeX `misc` with pages).
    #[doc(hidden)]
    pub fn to_write(&self) -> Item {
        let mut item = self.clone();
        item.base_done();
        // A reader that knows only authors calls a program's or a patent's so.
        let primary = primary_creator(&item.item_type);
        for c in &mut item.creators {
            if matches!(c.kind.as_str(), "author" | "creator") && !creator_valid_for(&c.kind, &item.item_type) {
                c.kind = primary.to_string();
            }
        }
        let mut out = item.api(true);
        for (field, v) in item.fields() {
            if !field_or_base_valid(field, &out.item_type) {
                out.set(field, Some(v));
            }
        }
        out
    }

    /// A field as an export translator reads an item in Zotero's legacy export form: by its own
    /// name, or by the base name it stands for (`publisher` for a thesis's `university`).
    #[doc(hidden)]
    pub fn legacy(&self, name: &str) -> Option<&str> {
        self.get(name).or_else(|| specific_for_base(&self.item_type, name).and_then(|s| self.get(s)))
    }
}

/// `Zotero.Translate._cleanTitle`.
fn clean_title(title: &str, item_type: &str) -> String {
    if item_type == "book" || item_type == "bookSection" {
        static R: OnceLock<Regex> = OnceLock::new();
        let r = crate::pattern::re(&R, r"(?i)\s*:\s*a novel\s*$");
        return r.replace(title, "").into_owned();
    }
    title.to_string()
}

/// The short title `Sandbox.Web._itemDone` makes: up to the first colon, then up to and with the
/// first question mark that isn't last; unclosed rich-text tags closed. `None` when neither cut.
fn short_title(title: &str) -> Option<String> {
    let mut t = title.to_string();
    let mut cut = false;
    if let Some(i) = t.find(':') {
        t.truncate(i);
        cut = true;
    }
    if let Some(i) = t.find('?')
        && i + 1 != t.len()
    {
        t.truncate(i + 1);
        cut = true;
    }
    if !cut {
        return None;
    }
    const PAIRS: &[(&str, &str)] = &[("<i>", "</i>"), ("<b>", "</b>"), ("<sub>", "</sub>"), ("<sup>", "</sup>"), ("<span style=\"font-variant:small-caps;\">", "</span>"), ("<span class=\"nocase\">", "</span>")];
    let mut stack: Vec<&str> = Vec::new();
    let mut rest = t.as_str();
    while let Some((_, after)) = rest.split_once('<') {
        let Some((inside, next)) = after.split_once('>') else { break };
        // A tag as written, `<` and `>` around what's inside them.
        let is = |tag: &str| tag.strip_circumfix('<', '>') == Some(inside);
        if let Some((_, close)) = PAIRS.iter().find(|(open, _)| is(open)) {
            stack.push(close);
        } else if stack.last().is_some_and(|c| is(c)) {
            stack.pop();
        }
        rest = next;
    }
    while let Some(close) = stack.pop() {
        t.push_str(close);
    }
    Some(t)
}
