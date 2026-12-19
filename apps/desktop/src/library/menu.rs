//! A row's menu (a right-click, control-click, or the Menu key on the table): Open, Copy citation
//! key, Copy BibTeX, Show in folder, Mark as read (or unread), and last, after a separator in the danger colour, Move to
//! Trash (DESIGN.md: destructive items go last). With several rows selected, the right-clicked
//! one among them, what applies to one item acts on the one under the pointer and Move to Trash on
//! them all.

use crate::app::App;
use crate::own_menu::{At, Item as MenuItem, Rows};
use reader_i18n::t;
use rune_theme_opencode::icons as ic;

/// The menu for the row `id`, at the pointer. A row outside the selection becomes the selection
/// first; one inside keeps it.
pub fn open(s: &mut App, id: &str, at: At) {
    let st = &mut s.library;
    let Some(i) = st.data.as_ref().and_then(|d| d.by_id.get(id).copied()) else { return };
    if !st.table.is_selected(id) {
        st.table.reset_selection();
        st.table.select(id.to_string());
        super::selected(s);
    }
    let st = &s.library;
    let Some(item) = st.data.as_ref().map(|d| &d.lib.items[i]) else { return };
    let many = st.table.selected_len() > 1;
    let has = super::main_attachment(item).is_some();
    // Mark as read or unread, for an attachment whose status the library can keep.
    let status = (has && st.remember.available()).then(|| super::remember::item_hash(s, item)).flatten().map(|h| st.remember.status(&h) == super::remember::Status::Read);
    let rows = Rows::new()
        .item_if(has && !many, MenuItem::new("open", t::library_open()).icon(&ic::FILE_DOCUMENT))
        .group()
        .item_if(!many, MenuItem::new("key", t::library_copy_key()).icon(&ic::COPY))
        .item_if(!many, MenuItem::new("bib", t::library_copy_bibtex()))
        .item_if(!many, MenuItem::new("reveal", super::detail::reveal_words()).icon(&ic::FOLDER))
        .item_if(!many && status.is_some(), MenuItem::new("status", if status == Some(true) { t::library_mark_unread() } else { t::library_mark_read() }).icon(&ic::CIRCLE_CHECK))
        .group()
        .item(MenuItem::new("trash", t::library_move_to_trash()).icon(&ic::TRASH).danger().shortcut_of("library-delete"))
        .done();
    let id = id.to_string();
    crate::own_menu::open(s, t::library_tab(), rows, at, move |s, picked, tx| {
        // The pick acts on the row the menu was for, whatever the cursor did meanwhile.
        if s.library.table.cursor() != Some(id.as_str()) && !s.library.table.is_selected(&id) {
            return;
        }
        match picked {
            "open" => super::open_item(s, i),
            "key" => super::copy_key(s, tx),
            "bib" => super::copy_bibtex(s, tx),
            "reveal" => super::reveal(s, tx),
            "status" => super::toggle_read(s, tx),
            "trash" => super::trash::delete_selected(s, tx),
            _ => {}
        }
    });
}
