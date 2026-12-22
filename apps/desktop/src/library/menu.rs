//! A row's menu (a right-click, control-click, or the Menu key on the table): Open, Cut, Copy
//! (`clip`), Copy citation key, Copy BibTeX, Show in folder, Mark as read (or unread), and last, after a separator in the danger colour, Move to
//! Trash (interaction.md: destructive items go last). With several rows selected, the right-clicked
//! one among them, the copies, the reading status and Move to Trash act on them all; Open and
//! Show in folder, which make sense for one, aren't offered.

use crate::app::App;
use crate::own_menu::{At, Item as MenuItem, Rows};
use reader_i18n::t;
use rune_theme_opencode::icons as ic;

/// The menu of the list where there's no row: what adds to it, and selecting all of it.
pub fn open_blank(s: &mut App, at: At) {
    if !super::can_add(s) {
        return;
    }
    let paste = super::clip::can_paste(s);
    let any = !s.library.visible.is_empty();
    let rows = Rows::new()
        // Items cut or copied here, which the clipboard's own content isn't (`clip`).
        .item_if(paste, MenuItem::new("paste", t::paste()).shortcut_of("library-paste"))
        .item(MenuItem::new("import", t::library_import_clipboard()).icon(&ic::ARROW_DOWN_TO_LINE))
        .item(MenuItem::new("add", t::library_add()).icon(&ic::PLUS))
        .group()
        .item_if(any, MenuItem::new("all", t::select_all()))
        .done();
    crate::own_menu::open(s, t::library_tab(), rows, at, |s, picked, tx| match picked {
        "paste" => super::clip::paste_command(s, tx),
        "import" => tx.read_clipboard(|s: &mut App, content, _tx| super::ingest::import(s, content)),
        "add" => super::ingest::open_field(s, tx),
        "all" => {
            let st = &mut s.library;
            let Some(d) = &st.data else { return };
            st.table.reset_selection();
            for &i in &st.visible {
                st.table.select(d.ids[i].clone());
            }
            super::selected(s);
        }
        _ => {}
    });
}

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
    let many = super::targets(s).len() > 1;
    let has = super::main_attachment(item).is_some();
    // Mark as read or unread, for attachments whose status the library can keep: with several,
    // unread unless every one is read.
    let statuses: Vec<_> = if many { super::targets(s).into_iter().filter_map(|it| super::remember::item_status(s, it)).collect() } else { has.then(|| super::remember::item_status(s, item)).flatten().into_iter().collect() };
    let status = (!statuses.is_empty()).then(|| statuses.iter().all(|st| *st == super::remember::Status::Read));
    let rows = Rows::new()
        .item_if(has && !many, MenuItem::new("open", t::library_open()).icon(&ic::FILE_DOCUMENT))
        .group()
        .item_if(super::ON_DISK, MenuItem::new("cut", reader_i18n::t::cut()).shortcut_of("library-cut"))
        .item_if(super::ON_DISK, MenuItem::new("copy", reader_i18n::t::copy()).shortcut_of("library-copy"))
        .group()
        .item(MenuItem::new("key", if many { t::library_copy_keys() } else { t::library_copy_key() }).icon(&ic::COPY))
        .item(MenuItem::new("bib", t::library_copy_bibtex()))
        .item_if(has && !many && super::ON_DISK, MenuItem::new("annotations", t::library_annotation_list()).submenu(
            Rows::new()
                .item(MenuItem::new("marked", t::library_export_marked_menu()))
                .item(MenuItem::new("xfdf", t::library_export_xfdf_menu()))
                .group()
                .item(MenuItem::new("import", t::library_import_annotations()))
                .done(),
        ))
        .item_if(!many && super::ON_DISK, MenuItem::new("reveal", super::detail::reveal_words()).icon(&ic::FOLDER))
        .item_if(status.is_some(), MenuItem::new("status", if status == Some(true) { t::library_mark_unread() } else { t::library_mark_read() }).icon(if status == Some(true) { &super::detail::UNREAD } else { &super::detail::READ }))
        .group()
        .item_if(super::ON_DISK, MenuItem::new("trash", t::library_move_to_trash()).icon(&ic::TRASH).danger().shortcut_of("library-delete"))
        .done();
    let id = id.to_string();
    crate::own_menu::open(s, t::library_tab(), rows, at, move |s, picked, tx| {
        // The pick acts on the row the menu was for, whatever the cursor did meanwhile.
        if s.library.table.cursor() != Some(id.as_str()) && !s.library.table.is_selected(&id) {
            return;
        }
        match picked {
            // By the row's id, not its index then: the watcher may have taken an item before it
            // out of the list while the menu was open.
            "open" => {
                if let Some(i) = s.library.data.as_ref().and_then(|d| d.by_id.get(&id).copied()) {
                    super::open_item(s, i, tx);
                }
            }
            "cut" => super::clip::cut_selection(s, tx),
            "copy" => super::clip::copy_selection(s, tx),
            "key" => super::copy_key(s, tx),
            "bib" => super::copy_bibtex(s, tx),
            "reveal" => super::reveal(s, tx),
            "marked" => super::exchange::marked(s, tx),
            "xfdf" => super::exchange::export(s, tx),
            "import" => super::exchange::import(s, tx),
            "status" => super::toggle_read(s, tx),
            "trash" => {
                let items = super::trash::targets(s);
                super::trash::delete(s, items, tx);
            }
            _ => {}
        }
    });
}
