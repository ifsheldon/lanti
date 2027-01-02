//! A row's menu (a right-click, control-click, or the Menu key on the table), in groups that every
//! menu here has in the same order, a line between (spec 10): opening it, reading it, sorting it,
//! citing it, taking it away. What makes sense for one item isn't offered for several; the rest
//! acts on all those selected, the right-clicked one among them. Last come Remove from the
//! collection picked and, in the danger colour, Move to Trash, which is the item itself whatever is
//! picked, as it says (interaction.md: destructive items go last).

use crate::library::annotations::exchange;
use super::tagging;
use crate::library::backend::{remember, trash};
use crate::library::{citing, clip, details, export, ingest, links, merging, related};
use crate::app::App;
use crate::own_menu::{At, Item as MenuItem, Rows};
use reader_i18n::t;
use rune_theme_opencode::icons as ic;

/// The menu of the list where there's no row: what adds to it, and selecting all of it.
pub fn open_blank(s: &mut App, at: At) {
    if !crate::library::can_add(s) {
        return;
    }
    let (paste, link) = (clip::can_paste(s), clip::can_paste_link(s));
    let any = !s.library.visible.is_empty();
    let rows = Rows::new()
        // Items cut or copied here, which the clipboard's own content isn't (`clip`).
        .item_if(paste, MenuItem::new("paste", t::paste()).shortcut_of("library-paste"))
        .item_if(link, MenuItem::new("paste-link", t::library_paste_link()).shortcut_of("library-paste-link"))
        .item(MenuItem::new("import", t::library_import_clipboard()).icon(&ic::ARROW_DOWN_TO_LINE))
        .item(MenuItem::new("add", t::library_add()).icon(&ic::PLUS))
        .group()
        .item_if(any, MenuItem::new("all", t::select_all()))
        .done();
    crate::own_menu::open(s, t::library_tab(), rows, at, |s, picked, tx| match picked {
        "paste" => clip::paste_command(s, tx),
        "paste-link" => clip::paste_link_command(s, tx),
        "import" => tx.read_clipboard(|s: &mut App, content, _tx| ingest::import(s, content)),
        "add" => ingest::open_field(s, tx),
        "all" => {
            // As the keyboard does it: Rune's `TableState::select` leaves one row selected, the last.
            tx.focus(crate::library::TABLE, false);
            tx.send_key(rune::KeyEvent { key: rune::Key::Command('a'), mods: rune::Mods { cmd: true, ..rune::Mods::default() } });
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
        crate::library::selected(s);
    }
    let st = &s.library;
    let Some(item) = st.data.as_ref().map(|d| &d.lib.items[i]) else { return };
    let targets = crate::library::targets(s);
    let many = targets.len() > 1;
    let out_of = links::can_take_out(s, &targets);
    // What the Delete key does here, its shortcut on the row that says so: links go, by "Remove
    // from" or, where that isn't offered (a link below the collection picked, another project's
    // item among all of them), by "Remove these links"; items themselves go to the trash.
    let picked = st.pick.parts().unwrap_or_default();
    let links = targets.iter().filter(|i| i.is_linked_in(&picked)).count();
    let (all_links, ours) = (links == targets.len(), targets.iter().any(|i| !i.outside));
    let on_delete = |row: MenuItem, it: bool| if it { row.shortcut_of("library-delete") } else { row };
    let has = item.main_on_disk().is_some();
    let pdf = exchange::Paper::of(item).is_some_and(|p| p.is_pdf());
    // Mark as read or unread, for attachments whose status the library can keep: with several,
    // unread unless every one is read.
    let status = (many || has).then(|| remember::all_read(s, &targets)).flatten();
    // What an item with nothing to read is opened by: the file first, or its page.
    let bare = !many && !item.outside && item.is_bare() && crate::library::ON_DISK;
    let page = (!many).then(|| crate::library::web_page(item)).flatten();
    let incomplete = targets.iter().any(|i| i.incomplete);
    let [(relate, relate_row), (unrelate, unrelate_row)] = related::rows(related::offers(s, &targets));
    let merge = merging::offers(&targets);
    let rows = Rows::new()
        .item_if(has && !many, MenuItem::new("open", t::library_open()).icon(&ic::FILE_DOCUMENT))
        .item_if(bare, MenuItem::new("add-pdf", t::library_add_pdf()).icon(&ic::PLUS))
        .item_if(page.is_some(), MenuItem::new("browser", t::media_open_in_browser()).icon(&ic::OUTLINE_GLOBE))
        .item_if(!many && crate::library::ON_DISK, MenuItem::new("reveal", details::reveal_words()).icon(&ic::FOLDER))
        .group()
        .item_if(status.is_some(), MenuItem::new("status", if status == Some(true) { t::library_mark_unread() } else { t::library_mark_read() }).icon(if status == Some(true) { &details::UNREAD } else { &details::READ }))
        .item_if(has && !many && crate::library::ON_DISK, MenuItem::new("annotations", t::library_annotation_list()).submenu(
            Rows::new()
                .item(MenuItem::new("marked", t::library_export_marked_menu()))
                .item_if(pdf, MenuItem::new("xfdf", t::library_export_xfdf_menu()))
                .group()
                .item_if(pdf, MenuItem::new("import", t::library_import_annotations()))
                .done(),
        ))
        .group()
        .item_if(crate::library::ON_DISK, MenuItem::new("cut", reader_i18n::t::cut()).shortcut_of("library-cut"))
        .item_if(crate::library::ON_DISK, MenuItem::new("copy", reader_i18n::t::copy()).shortcut_of("library-copy"))
        .item_if(crate::library::ON_DISK, links::add_to(s, &targets))
        .item_if(crate::library::ON_DISK, MenuItem::new("tags", t::library_edit_tags()))
        .item_if(incomplete && crate::library::ON_DISK, MenuItem::new("complete", t::library_look_up_again()).icon(&ic::REFRESH))
        .group()
        .item(MenuItem::new("key", if many { t::library_copy_keys() } else { t::library_copy_key() }).icon(&ic::COPY))
        // What is copied most, so not in the menu under it, though that makes five of the group (spec 10).
        .item(MenuItem::new("bib", t::library_copy_bibtex()))
        .item_if(crate::library::ON_DISK, MenuItem::new("copy-as", t::library_copy_as()).submenu(
            Rows::new()
                .item(MenuItem::new("references", t::library_bib_list()).shortcut_of("library-copy-bibliography"))
                .item(MenuItem::new("citation", t::library_bib_citations()).shortcut_of("library-copy-citation"))
                .done(),
        ))
        .item_if(crate::library::ON_DISK, citing::scope_row())
        .item(export::menu())
        .group()
        .item_if(relate, relate_row)
        .item_if(unrelate, unrelate_row)
        .item_if(merge.is_some(), MenuItem::new("merge", t::library_merge(merge.unwrap_or_default() as u64)))
        .group()
        .item_if(crate::library::ON_DISK && all_links && out_of.is_none(), on_delete(MenuItem::new("unlink", t::library_remove_links()), true))
        .item_if(out_of.is_some(), on_delete(MenuItem::new("take-out", t::library_take_out(out_of.unwrap_or_default())), all_links))
        .item_if(crate::library::ON_DISK && ours, on_delete(MenuItem::new("trash", trash::words::MOVE.text()).icon(&ic::TRASH).danger(), links == 0))
        .done();
    let id = id.to_string();
    let place = if let At::Point(x, y) = at { tagging::Place::At(x, y) } else { tagging::Place::Button };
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
                    crate::library::open_item(s, i, tx);
                }
            }
            "add-pdf" => ingest::pick_pdf(s, tx),
            "browser" => {
                if let Some(page) = &page {
                    crate::open_url::open(page, s.trace);
                }
            }
            "complete" => ingest::complete::start(s, tx),
            "link-new" => links::link_to_new(s, tx),
            "tags" => tagging::open(s, place, tx),
            "merge" => merging::open(s, tx),
            "relate" => related::relate(s, true),
            "unrelate" => related::relate(s, false),
            "cut" => clip::cut_selection(s, tx),
            "copy" => clip::copy_selection(s, tx),
            "key" => crate::library::copy_key(s, tx),
            "bib" => crate::library::copy_bibtex(s, tx),
            "references" => citing::copy_bibliography(s, tx),
            "citation" => citing::copy_citation(s, tx),
            "reveal" => crate::library::reveal(s, tx),
            "marked" => exchange::marked(s, tx),
            "xfdf" => exchange::export(s, tx),
            "import" => exchange::import(s, tx),
            "status" => crate::library::toggle_read(s, tx),
            "take-out" => links::take_out(s),
            "unlink" => {
                let items = trash::targets(s);
                trash::delete(s, &items, true, tx);
            }
            "trash" => trash::trash_targets(s, tx),
            _ => {
                if let Some(path) = picked.strip_prefix("link:") {
                    links::link_to(s, path);
                } else if !citing::picked(s, picked, export::selection) {
                    export::pick(s, picked, export::selection, tx);
                }
            }
        }
    });
}
