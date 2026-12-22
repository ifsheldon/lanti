//! An item made by hand: empty, of a kind the person picks, its title to type at once. The last
//! resort, for what has no PDF, identifier or record to add it from.
//!
//! While it is being filled in (until the app quits) its details also show its type, to change,
//! and the fields a work of its kind usually has.

use super::ingest;
use crate::app::App;
use crate::own_menu::{At, Item as MenuItem, Rows};
use lanti_library::{Item, kind};
use reader_i18n::t;
use rune::{Icon, Tx};
use std::borrow::Cow;
use std::path::{Path, PathBuf};

/// The toolbar button, which its menu opens under.
pub const BUTTON: &str = "library-new-item";

/// A page with a plus at its corner.
pub static NEW: Icon = Icon {
    name: "library-new-item",
    view: 16.0,
    body: r#"<path d="M7 14.5H3.5a1 1 0 0 1-1-1v-11a1 1 0 0 1 1-1h5l4 4V7.5M8.5 1.5v4h4M11.75 9.5v5M9.25 12h5" fill="none" stroke="currentColor"/>"#,
};

/// The items made by hand since the app started, and the one just made, whose title is to be
/// typed.
#[derive(Default)]
pub struct Blank {
    made: Vec<PathBuf>,
    fresh: Option<PathBuf>,
}

impl Blank {
    pub fn added(&mut self, dir: PathBuf) {
        self.made.push(dir.clone());
        self.fresh = Some(dir);
    }

    pub fn renamed(&mut self, from: &Path, to: &Path) {
        for dir in self.made.iter_mut().filter(|d| *d == from) {
            *dir = to.to_path_buf();
        }
    }
}

/// Whether `item` was made by hand and is still being filled in.
pub fn by_hand(s: &App, item: &Item) -> bool {
    s.library.blank.made.contains(&item.dir)
}

/// A kind of work in words; BibTeX's own name for one that isn't offered.
pub fn name(kind: &str) -> Cow<'_, str> {
    Cow::Borrowed(match kind {
        "article" => t::library_kind_article(),
        "inproceedings" | "conference" => t::library_kind_inproceedings(),
        "book" => t::library_kind_book(),
        "incollection" | "inbook" => t::library_kind_incollection(),
        "phdthesis" => t::library_kind_phdthesis(),
        "mastersthesis" => t::library_kind_mastersthesis(),
        "techreport" | "report" => t::library_kind_techreport(),
        "unpublished" => t::library_kind_unpublished(),
        "misc" => t::library_kind_misc(),
        other => other,
    })
}

pub(super) fn kinds(now: Option<&str>) -> Rows {
    kind::OFFERED.iter().fold(Rows::new(), |rows, k| {
        let item = MenuItem::new(*k, name(k));
        rows.item(match now {
            Some(now) => item.checked(now == *k),
            None => item,
        })
    })
}

/// The toolbar button's menu.
pub fn menu(s: &mut App) {
    crate::own_menu::open(s, t::library_new_item(), kinds(None).done(), At::Under(BUTTON.into()), |s, picked, _| add(s, picked));
}

/// A new item of `kind` in the collection picked.
pub fn add(s: &mut App, kind: &str) {
    if super::can_add(s) {
        ingest::add_blank(s, kind);
    }
}

/// The item just made is in: selected, its details shown and its title ready to type.
pub fn begin(s: &mut App, tx: &mut Tx) {
    let Some(dir) = s.library.blank.fresh.take() else { return };
    ingest::reveal(s, &dir, tx);
    let Some(id) = s.library.selected_item().filter(|i| i.dir == dir).and_then(|_| s.library.selected_id()).map(str::to_string) else { return };
    super::view::show_details(s);
    super::detail::start_edit(s, &id, "title", tx);
}

/// The type's menu in the details pane, under the element with this key.
pub fn kind_menu(s: &mut App, under: &str) {
    let Some(item) = s.library.selected_item() else { return };
    let Some(now) = item.bib.as_ref().map(|e| e.kind.clone()) else { return };
    let dir = item.dir.clone();
    crate::own_menu::open(s, t::library_col_item_type(), kinds(Some(&now)).done(), At::Under(under.into()), move |s, picked, _| match lanti_library::edit::set_kind(&dir, picked) {
        Ok(()) => super::reload_items(s, std::slice::from_ref(&dir)),
        Err(e) => s.library.failed = Some(super::Failed { title: t::library_couldnt_save().to_string(), details: Some(super::why::why_at(&e)), shown: false }),
    });
}
