//! An item made by hand: empty, of a type the person picks, its title to type at once. The last
//! resort, for what has no PDF, identifier or record to add it from.
//!
//! While it is being filled in (until the app quits) its details also show its type, to change,
//! and the fields a work of its type usually has.

use crate::library::backend::moved;
use crate::library::details::{self, editing};
use crate::library::{ingest, item_type, kit};
use crate::app::App;
use crate::own_menu::At;
use lanti_library::{Entry, Item, ItemType, bibtex_item};
use reader_i18n::t;
use rune::{Icon, Tx};
use std::borrow::Cow;
use std::path::PathBuf;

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
pub struct ByHand {
    made: Vec<PathBuf>,
    fresh: Option<PathBuf>,
}

impl ByHand {
    pub fn added(&mut self, dir: PathBuf) {
        self.made.push(dir.clone());
        self.fresh = Some(dir);
    }

    pub fn follow(&mut self, moved: &moved::Moved) {
        self.made.iter_mut().chain(&mut self.fresh).for_each(|dir| moved.follow(dir));
    }
}

/// Whether `item` was made by hand and is still being filled in.
pub fn unfinished(s: &App, item: &Item) -> bool {
    s.library.by_hand.made.contains(&item.dir)
}

/// What a BibTeX entry type is called where that is all there is to go by; its own name for one
/// that is neither BibTeX's nor BibLaTeX's.
pub fn name(kind: &str) -> Cow<'_, str> {
    let known = kind == "misc" || bibtex_item::zotero_type(kind).is_some();
    Cow::Borrowed(if known { item_type::name(ItemType::of(&Entry::new(kind, ""))) } else { kind })
}

/// The toolbar button's menu.
pub fn menu(s: &mut App) {
    crate::own_menu::open(s, t::library_new_item(), item_type::rows(None).done(), At::Under(BUTTON.into()), |s, picked, _| {
        if let Some(ty) = ItemType::from_id(picked) {
            add(s, ty);
        }
    });
}

/// A new item of type `ty` in the collection picked.
fn add(s: &mut App, ty: ItemType) {
    if crate::library::can_add(s) {
        ingest::add_blank(s, ty);
    }
}

/// The command for the `n`th type ([`item_type::command`]).
pub fn add_command(s: &mut App, n: u8) {
    add(s, item_type::command(n).0);
}

/// The item just made is in: selected, its details shown and its title ready to type. Not when
/// the person is no longer where they made it (`free`): it is just there.
pub fn begin(s: &mut App, free: bool, tx: &mut Tx) {
    let Some(dir) = s.library.by_hand.fresh.take().filter(|_| free) else { return };
    ingest::reveal(s, &dir, tx);
    if s.library.selected_item().is_none_or(|i| i.dir != dir) {
        return;
    }
    kit::show_details(s);
    details::start_edit(s, &dir, "title", tx);
}

/// The type's menu in the details pane, under the element with this key.
pub fn kind_menu(s: &mut App, under: &str) {
    let Some(item) = s.library.selected_item() else { return };
    let Some(now) = item.bib.as_ref().map(ItemType::of) else { return };
    let dir = item.dir.clone();
    crate::own_menu::open(s, t::library_col_item_type(), item_type::rows(Some(now)).done(), At::Under(under.into()), move |s, picked, _| {
        let Some(ty) = ItemType::from_id(picked) else { return };
        let done = lanti_library::edit::set_type(&dir, ty);
        editing::edited(s, &dir, done);
    });
}
