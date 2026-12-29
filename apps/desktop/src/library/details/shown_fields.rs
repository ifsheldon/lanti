//! Which fields the details pane shows: every one can be put away or brought in, from the
//! button beside its actions or a right-click on a field's name. What the person never touched
//! goes by itself: the usual fields show, empty or not, any other of the entry's when it has a
//! value, and what the app knows of the item (its type, when it was added…) not until picked.

use crate::library::table::columns;
use super::field_label;
use crate::app::App;
use crate::own_menu::{At, Item as MenuItem, Rows};
use lanti_library::columns::Column;
use lanti_library::{Entry, Item, ItemType, edit, item_type};
use reader_i18n::t;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;

// Ours start with a dot, which no BibTeX field's name can.
pub const REFERENCE: &str = ".reference";
pub const VENUE: &str = ".venue";
pub const TYPE: &str = ".type";
pub const KEY: &str = ".key";
pub const COLLECTIONS: &str = ".collections";
pub const TAGS: &str = ".tags";
pub const FILES: &str = ".files";
pub const ANNOTATIONS: &str = ".annotations";
pub const RELATED: &str = ".related";
pub const ABSTRACT: &str = "abstract";

/// The usual ones, in the pane's order.
const USUAL: [&str; 7] = [REFERENCE, "author", "year", VENUE, "doi", "url", KEY];
/// What the app knows of the item, read only: each says what the table's column does.
pub const KNOWN: [(&str, Column); 4] = [(TYPE, Column::ItemType), (".added", Column::Added), (".modified", Column::Modified), (".last-read", Column::LastRead)];
/// The pane's parts under the fields.
const PARTS: [&str; 5] = [ABSTRACT, TAGS, FILES, ANNOTATIONS, RELATED];
/// BibTeX fields to pick for an item without them yet: shown empty, to be filled in place.
const OTHERS: [&str; 21] = [
    "editor", "month", "volume", "number", "pages", "publisher", "address", "edition", "series", "chapter", "school", "institution", "organization", "type", "howpublished", "isbn", "issn",
    "language", "keywords", "note", "eprint",
];

/// What the person changed, kept in the state file with the rest of the library's view.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Fields {
    hidden: Vec<String>,
    /// Shown even when empty.
    shown: Vec<String>,
}

impl Fields {
    /// Whether field `id` shows, for an entry that has it or not.
    pub fn shows(&self, id: &str, has: bool) -> bool {
        let picked = |l: &[String]| l.iter().any(|x| x == id);
        !picked(&self.hidden) && (has || picked(&self.shown) || USUAL.contains(&id) || PARTS.contains(&id))
    }

    fn set(&mut self, id: &str, on: bool) {
        self.hidden.retain(|x| x != id);
        self.shown.retain(|x| x != id);
        if on { &mut self.shown } else { &mut self.hidden }.push(id.to_string());
    }

    /// The BibTeX fields beside the usual ones to show for `item`: the entry's own in its order,
    /// then those picked that it hasn't got; for one being filled in by hand, after those, the
    /// ones a work of its type usually has.
    pub fn others<'a>(&'a self, item: &'a Item, by_hand: bool) -> Vec<&'a str> {
        let has = extras(item);
        let mut out: Vec<&str> = has.iter().copied().filter(|n| self.shows(n, true)).collect();
        out.extend(self.shown.iter().map(String::as_str).filter(|id| !id.starts_with('.') && !USUAL.contains(id) && *id != ABSTRACT && !has.contains(id)));
        if let Some(e) = item.bib.as_ref().filter(|_| by_hand) {
            for f in ItemType::of(e).fields() {
                if !out.contains(f) && *f != edit::venue_field(e) && self.shows(f, true) {
                    out.push(f);
                }
            }
        }
        out
    }
}

/// The entry's fields that have no place of their own in the pane. `date` shows as the year, and
/// a subtype as the type.
fn extras(item: &Item) -> Vec<&str> {
    const PLACED: [&str; 9] = ["title", "author", "year", "journal", "booktitle", "doi", "url", ABSTRACT, "date"];
    let Some(e) = &item.bib else { return Vec::new() };
    let venue = edit::venue_field(e);
    let sub = item_type::subtype_says(e).then_some("entrysubtype");
    e.fields.iter().map(|f| f.name.as_str()).filter(|n| !PLACED.contains(n) && *n != venue && Some(*n) != sub).collect()
}

/// A field's name in the entry of a work: an article's `number` is its issue, a report's its own.
pub fn name_in(e: &Entry, id: &str) -> Cow<'static, str> {
    if id == "number" && matches!(e.kind.as_str(), "article" | "periodical") { Cow::Borrowed(t::library_col_issue()) } else { name(id) }
}

/// A field's name in the pane and the menu, in the interface's language: who doesn't know BibTeX
/// can't tell what `howpublished` is. One we have no word for stays as `ref.bib` has it.
pub fn name(id: &str) -> Cow<'static, str> {
    let ours = match id {
        REFERENCE => t::library_reference(),
        "title" => t::library_col_title(),
        "author" => t::library_col_authors(),
        "year" => t::library_col_year(),
        VENUE => t::library_col_venue(),
        "doi" => t::library_doi(),
        "url" => t::library_url(),
        KEY => t::library_citation_key(),
        ABSTRACT => t::library_abstract(),
        COLLECTIONS => t::library_collections(),
        TAGS => t::library_tags(),
        FILES => t::library_files(),
        ANNOTATIONS => t::library_col_annotations(),
        RELATED => t::library_related(),
        "journal" | "journaltitle" => t::library_field_journal(),
        "booktitle" => t::library_field_book(),
        "editor" => t::library_field_editor(),
        "translator" => t::library_field_translator(),
        "month" => t::library_field_month(),
        "volume" => t::library_col_volume(),
        "number" => t::library_col_number(),
        "issue" => t::library_col_issue(),
        "pages" => t::library_col_pages(),
        "numpages" | "pagetotal" => t::library_page_count(),
        "chapter" => t::library_field_chapter(),
        "publisher" => t::library_col_publisher(),
        "address" | "location" => t::library_col_place(),
        "edition" => t::library_col_edition(),
        "series" => t::library_col_series(),
        "school" => t::library_field_school(),
        "institution" => t::library_field_institution(),
        "organization" => t::library_field_organization(),
        "type" => t::library_col_type(),
        "howpublished" => t::library_field_how_published(),
        "language" | "langid" => t::library_col_language(),
        "keywords" => t::meta_keywords(),
        "note" => t::library_field_note(),
        "eprint" => t::library_field_eprint(),
        "archiveprefix" | "eprinttype" => t::library_field_eprint_server(),
        "primaryclass" | "eprintclass" => t::library_field_eprint_class(),
        "urldate" => t::library_col_accessed(),
        "shorttitle" => t::library_col_short_title(),
        _ => match KNOWN.iter().find(|(k, _)| *k == id) {
            Some((_, c)) => columns::name(*c),
            None => return Cow::Owned(field_label(id)),
        },
    };
    Cow::Borrowed(ours)
}

/// The menu to pick them: `on` is the field it was opened on, offered to be hidden first.
pub fn menu(s: &mut App, on: Option<&str>, at: At) {
    let st = &s.library;
    let Some(item) = st.selected_item() else { return };
    let f = &st.fields;
    let own = extras(item);
    let label = |id: &str| item.bib.as_ref().map_or_else(|| name(id), |e| name_in(e, id));
    let pick = |id: &str, has: bool| MenuItem::new(id, label(id)).checked(f.shows(id, has));
    let mut rows = Rows::new();
    if let Some(id) = on {
        rows = rows.item(MenuItem::new("hide", t::library_hide_field(label(id)))).group();
    }
    for id in USUAL {
        rows = rows.item(pick(id, true));
    }
    rows = rows.item(pick(COLLECTIONS, item.collections().any(|c| !c.is_empty()))).group();
    for id in &own {
        rows = rows.item(pick(id, true));
    }
    let mut more = Rows::new();
    for id in OTHERS.iter().filter(|id| !own.contains(id)) {
        more = more.item(pick(id, false));
    }
    rows = rows.item(MenuItem::new("more", t::library_more_fields()).submenu(more.done())).group();
    for (id, _) in KNOWN {
        rows = rows.item(pick(id, false));
    }
    rows = rows.group();
    for id in PARTS {
        rows = rows.item(pick(id, true));
    }
    let rows = rows.group().item_if(*f != Fields::default(), MenuItem::new("reset", t::library_reset_fields())).done();
    let has: Vec<String> = own.iter().map(ToString::to_string).collect();
    let filed = item.collections().any(|c| !c.is_empty());
    let on = on.map(str::to_string);
    crate::own_menu::open(s, t::library_choose_fields(), rows, at, move |s, picked, _| {
        let f = &mut s.library.fields;
        match (picked, &on) {
            ("reset", _) => *f = Fields::default(),
            ("hide", Some(id)) => f.set(id, false),
            (id, _) => {
                let on = f.shows(id, id == COLLECTIONS && filed || has.iter().any(|h| h == id));
                f.set(id, !on);
            }
        }
        crate::library::save_prefs(s);
    });
}
