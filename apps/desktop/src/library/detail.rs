//! The details pane (visual.md 7.1): the selected item's title, its fields in two columns, the
//! citation key, tags, files and annotations, with its actions. The title and the
//! entry's fields edit in place: a click puts the field's text in an editor, Return or leaving it
//! writes `ref.bib` at once (no Save), Esc puts it back. Tags are added and taken off here too.

use super::detail_fields::{self, ABSTRACT, TYPE};
use super::{FieldEdit, blank};
use crate::app::App;
use crate::tokens;
use reader_i18n::t;
use lanti_library::Item;
use rune::{El, ScrollSpec, TextEdit, Tx, col, el, icon, row, text, text_input};
use rune_kit::{Button, ButtonVariant, ControlSize, IconButton, IconButtonVariant, Kit, ScrollBar};
use rune_theme_opencode::icons as ic;
use std::borrow::Cow;
use std::path::PathBuf;

/// The citation key's editor.
pub const KEY_FIELD: &str = "library-key-field";
pub const TAG_FIELD: &str = "library-tag-field";
/// The labels' column: wide enough for the longest label in most languages, which wrap past it.
pub(super) const LABEL_W: f32 = 88.0;

/// The selected item's files under `assets/`, listed once per selection and per change to the
/// items (the watcher's re-read of its folder bumps the revision), not on every build of the
/// pane: listing the folder was 78 µs a build for one file, on every keystroke in a field here.
#[derive(Default)]
pub struct Assets {
    /// The item's folder and the items' revision the list was read at.
    at: Option<(PathBuf, u64)>,
    names: Vec<String>,
}

/// Once a frame: the selected item's assets listed again when the selection or the items
/// changed since they were.
pub(super) fn poll(s: &mut App) {
    let st = &mut s.library;
    let rev = st.data_rev;
    let Some(item) = st.selected_item() else { return };
    if st.assets.at.as_ref().is_some_and(|(dir, at)| *at == rev && *dir == item.dir) {
        return;
    }
    let (dir, names) = (item.dir.clone(), item.assets());
    st.assets = Assets { at: Some((dir, rev)), names };
}

/// `item`'s assets: as listed at the last poll when that was for it and the items as they are,
/// else read now (a frame built before the poll caught up).
fn assets<'a>(s: &'a App, item: &Item) -> Cow<'a, [String]> {
    let a = &s.library.assets;
    match &a.at {
        Some((dir, rev)) if *rev == s.library.data_rev && *dir == item.dir => Cow::Borrowed(&a.names),
        _ => Cow::Owned(item.assets()),
    }
}

pub fn panel(s: &App, k: &Kit, dark: bool) -> El {
    let tk = tokens::tokens(dark);
    let pane = col().key("library-detail").role("complementary").label(t::library_details()).w(s.library.panes.detail).h_full().min_h(0.0).fill(tk.bg_surface).border_sides([0.0, 0.0, 0.0, 1.0], tk.border_weak);
    // Several rows selected: how many, and what acts on them all, never one item's details as
    // if they were all of them.
    let many = super::targets(s);
    if many.len() > 1 {
        return pane.child(several(s, &many, k));
    }
    let Some(item) = s.library.selected_item() else {
        let c = &k.c;
        return pane.child(col().w_full().grow(1.0).center().px(24.0).child(text(t::library_select_item().to_string()).font(k.ty.ui).color(c.text_faint).wrap().align(rune::Align::Center)));
    };
    let id = s.library.selected_id().unwrap_or_default().to_string();
    let body = content(s, item, &id, k, dark);
    pane.child(col().key("library-detail-scroll").w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::default()).child(body).scroll_bar(k))
}

fn content(s: &App, item: &Item, id: &str, k: &Kit, dark: bool) -> El {
    let c = &k.c;
    let tk = tokens::tokens(dark);
    let mut out = col().key("library-detail-body").w_full().px(16.0).py(16.0).gap(16.0);
    let entry = item.bib.as_ref();
    // The title, 17/24 semibold, edited in place as the fields are.
    let title = entry.and_then(lanti_library::Entry::title).unwrap_or_else(|| item.key.clone());
    let title_style = rune::TextStyle::new(17.0, 600.0).lh(24.0);
    out = out.child(match entry {
        Some(_) => editable(s, id, "title", t::library_col_title(), title, title_style, tk.text_strong, k, dark),
        None => text(title).font(title_style).color(tk.text_strong).wrap().w_full(),
    });
    if item.incomplete {
        out = out.child(row().gap(6.0).items_start().child(icon(&ic::PENCIL_LINE, 14.0).color(tk.text_muted).mt(3.0)).child(text(t::library_incomplete_about().to_string()).font(k.ty.ui).color(tk.text_muted).wrap().shrink().min_w(0.0)));
        // Look it up again (it may have been added offline): a running lookup keeps the button,
        // with a spinner (interaction.md: no greyed-out buttons).
        let running = s.library.back.completing.borrow().running(&item.dir);
        let mut again = Button::new(t::library_try_again()).variant(ButtonVariant::Neutral).control_size(ControlSize::Small).on_press(super::complete::start);
        if running {
            again = again.leading(rune_kit::Spinner::new().size(12.0).color(c.icon_muted).build(k));
        }
        out = out.child(row().w_full().child(again.build(k).key("library-complete")));
    }
    // Completed: the key the new data would give, offered (spec 4.1: never applied by itself)
    // until it's taken or dismissed.
    if let Some(key) = super::complete::suggested(s) {
        let rename = Button::new(t::library_rename_to(&key)).variant(ButtonVariant::Neutral).control_size(ControlSize::Small).on_press(super::complete::rename).build(k).key("library-rename-suggested");
        let keep = IconButton::new(&ic::XMARK_SMALL).variant(IconButtonVariant::GhostMuted).control_size(ControlSize::Small).help(t::library_keep_key()).on_press(super::complete::dismiss).build(k).key("library-keep-key");
        out = out.child(row().w_full().gap(4.0).center_y().child(rename).child(keep));
    }
    out = out.child(actions(s, item, k));
    // Files that don't read: what and why, so the item's state is never a mystery.
    for e in &item.errors {
        out = out.child(crate::chrome::inline_error("library-item-error", format!("{}: {}", e.file, super::why::why(&lanti_library::Error { os_error: e.os_error, ..lanti_library::Error::new("io", e.message.clone()).at(item.dir.join(&e.file)) })), k));
    }
    if let Some(e) = entry {
        let f = &s.library.fields;
        let by_hand = blank::by_hand(s, item);
        let mut grid = col().key("library-fields").w_full().gap(4.0);
        // An item being filled in says first what it is, which decides the fields below.
        if by_hand && f.shows(TYPE, true) {
            grid = grid.child(pair(TYPE, &detail_fields::name(TYPE), kind_field(&e.kind, k, dark), k));
        }
        let authors = {
            let a = e.authors();
            let a = if a.is_empty() { e.editors() } else { a };
            a.iter().map(lanti_library::Person::display).collect::<Vec<_>>().join("; ")
        };
        let usual: [(&str, &str, String, bool); 5] = [
            ("author", "author", authors, false),
            ("year", "year", e.year().unwrap_or_default(), false),
            (detail_fields::VENUE, lanti_library::edit::venue_field(e), e.venue().unwrap_or_default(), false),
            ("doi", "doi", e.clean("doi").unwrap_or_default(), true),
            ("url", "url", e.clean("url").unwrap_or_default(), true),
        ];
        for (at, field, value, mono) in usual.into_iter().filter(|(at, ..)| f.shows(at, true)) {
            let font = if mono { k.ty.mono } else { k.ty.ui };
            // A book's publisher or a thesis's school stands there too, by its own name.
            let own = at == detail_fields::VENUE && !matches!(field, "journal" | "journaltitle" | "booktitle");
            let label = detail_fields::name(if own { field } else { at });
            grid = grid.child(pair(at, &label, editable(s, id, field, &label, value, font, tk.text, k, dark), k));
        }
        // The rest of the entry, edited in place too: data, so the names are BibTeX's own.
        for field in f.others(item, by_hand) {
            let label = detail_fields::name(field);
            grid = grid.child(pair(field, &label, editable(s, id, field, &label, e.clean(field).unwrap_or_default(), k.ty.ui, tk.text, k, dark), k));
        }
        // The citation key: monospace, with its copy button.
        if f.shows(detail_fields::KEY, true) {
            let copied = s.library.copied == Some("key");
            let copy = IconButton::new(if copied { &ic::CHECK } else { &ic::COPY })
                .variant(IconButtonVariant::GhostMuted)
                .control_size(ControlSize::Small)
                .help(t::library_copy_key())
                .on_press(super::copy_key)
                .build(k)
                .key("library-copy-key");
            grid = grid.child(pair(detail_fields::KEY, t::library_citation_key(), key_field(s, item, id, copy, k, dark), k));
        }
        // The collections it is in, its own first, then those it is linked in.
        if f.shows(detail_fields::COLLECTIONS, item.collections().any(|c| !c.is_empty())) {
            grid = grid.child(pair(detail_fields::COLLECTIONS, t::library_collections(), super::links::collections(s, item, k), k));
        }
        // What the app knows of the item, to read.
        for (at, column) in detail_fields::KNOWN {
            if at == TYPE && !by_hand && f.shows(at, false) {
                grid = grid.child(pair(at, &detail_fields::name(at), kind_field(&e.kind, k, dark), k));
            } else if at != TYPE && f.shows(at, false) {
                let value = column.text(item, super::remember::store(s).last_read(item));
                // Inset as an editable value is, border and all (`editable`), so its first line meets the label's.
                let value = text(value).font(k.ty.ui.features(crate::chrome::TNUM)).color(tk.text).wrap().w_full().selectable(true);
                grid = grid.child(pair(at, &detail_fields::name(at), col().w_full().min_h(28.0).py(4.0).child(value), k));
            }
        }
        out = out.child(grid);
        if f.shows(ABSTRACT, true)
            && let Some(a) = e.clean(ABSTRACT).filter(|a| !a.trim().is_empty())
        {
            out = out.child(section(ABSTRACT, text(a).font(k.ty.ui).color(tk.text_muted).wrap().w_full().selectable(true), k));
        }
    }
    let f = &s.library.fields;
    if f.shows(detail_fields::TAGS, true) {
        out = out.child(section(detail_fields::TAGS, tags(s, item, k, dark), k));
    }
    if f.shows(detail_fields::FILES, true) {
        out = out.child(section(detail_fields::FILES, files(s, item, k, dark), k));
    }
    if item.annotation_count > 0 && f.shows(detail_fields::ANNOTATIONS, true) {
        out = out.child(text(t::library_annotations(item.annotation_count as u64)).font(k.ty.ui).color(c.text_muted));
    }
    out
}

/// An entry's own field name as a label: `pages` → `Pages`; an initialism in capitals (`ISSN`).
/// BibTeX's names, as `ref.bib` has them, in every language: they're what a person edits there.
pub(super) fn field_label(name: &str) -> String {
    if matches!(name, "issn" | "isbn" | "pmid" | "pmcid" | "lccn" | "mrnumber") {
        return name.to_uppercase();
    }
    let mut c = name.chars();
    c.next().map_or_default(|f| f.to_uppercase().chain(c).collect())
}

/// A field's label and its value side by side (visual.md 7.1: labels muted, values in the text
/// ink). A right-click on the label can hide the field, `id`, or pick others.
fn pair(id: &str, label: &str, value: El, k: &Kit) -> El {
    let c = &k.c;
    // A field's own name is one word however long (`Numberofvolumes`): it breaks where it has to,
    // and never runs into the value.
    let words = field_menu(text(label.to_string()).font(k.ty.ui).color(c.text_muted).wrap_anywhere().w(LABEL_W).py(4.0), id);
    row().w_full().gap(12.0).items_start().child(words).child(col().grow(1.0).shrink().min_w(0.0).child(value))
}

fn section(id: &str, body: El, k: &Kit) -> El {
    let c = &k.c;
    let title = text(detail_fields::name(id).into_owned()).font(k.ty.small_medium).color(c.text_muted).role("heading");
    col().w_full().gap(8.0).child(field_menu(title, id)).child(body)
}

/// `label` with the menu of the pane's fields on a right-click.
fn field_menu(label: El, id: &str) -> El {
    let id = id.to_string();
    label.on_secondary_press(move |s: &mut App, p: rune::PointerPress, _tx: &mut Tx| detail_fields::menu(s, Some(&id), p.into()))
}

/// Several items selected: their count, then Copy BibTeX, Copy citation keys, the reading
/// status and Move to Trash, each acting on them all.
fn several(s: &App, items: &[&Item], k: &Kit) -> El {
    let n = items.len();
    let c = &k.c;
    let small = |b: Button| b.variant(ButtonVariant::Neutral).control_size(ControlSize::Small);
    let bib = small(Button::new(t::library_copy_bibtex())).on_press(super::copy_bibtex).build(k).key("library-copy-bib");
    let keys = small(Button::new(t::library_copy_keys())).on_press(super::copy_key).build(k).key("library-copy-keys");
    // Read once every one of them is; else marking reads them all.
    let statuses: Vec<_> = items.iter().filter_map(|i| super::remember::item_status(s, i)).collect();
    let status = (!statuses.is_empty()).then(|| {
        let read = statuses.iter().all(|st| *st == super::remember::Status::Read);
        small(Button::new(if read { t::library_mark_unread() } else { t::library_mark_read() })).icon(if read { &UNREAD } else { &READ }).on_press(super::toggle_read).build(k).key("library-read")
    });
    // The items themselves, as the row menu's; another project's are never this one's to delete.
    let trash = items.iter().any(|i| !i.outside).then(|| Button::new(t::library_move_to_trash()).variant(ButtonVariant::Ghost).control_size(ControlSize::Small).icon(&ic::TRASH).on_press(super::trash::trash_targets).build(k).key("library-trash"));
    col()
        .key("library-detail-many")
        .w_full()
        .px(16.0)
        .py(16.0)
        .gap(12.0)
        .child(text(t::library_selected_count(n as u64)).font(rune::TextStyle::new(17.0, 600.0).lh(24.0)).color(c.text_strong))
        .child(row().w_full().gap(8.0).flex_wrap().child(bib).child(keys).children(status))
        .children(trash.map(|t| row().w_full().child(t)))
}

/// Open, copy BibTeX, the reading status, Show in folder and which fields show.
fn actions(s: &App, item: &Item, k: &Kit) -> El {
    let has = super::main_attachment(item).is_some();
    let open = has.then(|| Button::new(t::library_open()).variant(ButtonVariant::Submit).control_size(ControlSize::Small).icon(&ic::FILE_DOCUMENT).on_press(super::open_selected).build(k).key("library-open"));
    let bib = Button::new(t::library_copy_bibtex()).variant(ButtonVariant::Neutral).control_size(ControlSize::Small).on_press(super::copy_bibtex).build(k).key("library-copy-bib");
    let status = read_toggle(s, item, k);
    let reveal = IconButton::new(&ic::FOLDER).variant(IconButtonVariant::GhostMuted).control_size(ControlSize::Small).help(reveal_words()).on_press(super::reveal).build(k).key("library-reveal");
    let choose = IconButton::new(&ic::OUTLINE_SLIDERS)
        .variant(IconButtonVariant::GhostMuted)
        .control_size(ControlSize::Small)
        .help(t::library_choose_fields())
        .expanded(crate::own_menu::open_under(s, "library-choose-fields"))
        .on_press(|s: &mut App| detail_fields::menu(s, None, crate::own_menu::At::Under("library-choose-fields".into())))
        .build(k)
        .key("library-choose-fields");
    row().w_full().gap(8.0).center_y().children(open).child(bib).child(el().grow(1.0)).child(row().gap(4.0).children(status).children(super::ON_DISK.then_some(reveal)).child(choose))
}

/// The reading status as a mark, a different shape for each so a press visibly changes it: an
/// empty ring, one half full, a full disc with its check cut out.
pub(super) static UNREAD: rune::Icon = rune::Icon { name: "library-unread", view: 16.0, body: r#"<circle cx="8" cy="8" r="5.75" fill="none" stroke="currentColor" stroke-width="1.25"/>"# };
static READING: rune::Icon = rune::Icon { name: "library-reading", view: 16.0, body: r#"<circle cx="8" cy="8" r="5.75" fill="none" stroke="currentColor" stroke-width="1.25"/><path d="M8 4.25a3.75 3.75 0 0 1 0 7.5z" fill="currentColor"/>"# };
pub(super) static READ: rune::Icon = rune::Icon { name: "library-read", view: 16.0, body: r#"<path fill-rule="evenodd" d="M8 1.6a6.4 6.4 0 1 0 0 12.8a6.4 6.4 0 0 0 0-12.8zM4.8 8.2L5.9 7.1L7.2 8.4L10.2 5.2L11.3 6.25L7.25 10.6z" fill="currentColor"/>"# };

/// Whether the paper is read, as its mark (green once it is), and the press that marks it read
/// or unread again: the tooltip says both. Only for an attachment the library can remember (one
/// it knows the hash of).
fn read_toggle(s: &App, item: &Item, k: &Kit) -> Option<El> {
    use super::remember::Status;
    if !super::remember::store(s).available() || item.attachments().iter().all(|a| !a.on_disk) {
        return None;
    }
    let (icon, colour, state, action) = match super::remember::item_status(s, item)? {
        Status::Unread => (&UNREAD, k.c.icon_muted, t::library_unread(), t::library_mark_read()),
        Status::Reading => (&READING, k.c.icon_muted, t::library_reading(), t::library_mark_read()),
        Status::Read => (&READ, k.c.success.fg, t::library_read(), t::library_mark_unread()),
    };
    let mark = rune::icon(icon, 16.0).color(colour);
    Some(IconButton::from_el(mark).variant(IconButtonVariant::GhostMuted).control_size(ControlSize::Small).help(format!("{state} · {action}")).on_press(super::toggle_read).build(k).key("library-read"))
}

/// What showing a file is called on this system, as the tab's menu says it.
pub(super) fn reveal_words() -> &'static str {
    match () {
        _ if cfg!(target_os = "macos") => t::reveal_finder(),
        _ if cfg!(target_os = "windows") => t::reveal_explorer(),
        _ => t::reveal_folder(),
    }
}

/// The citation key, monospace with its copy button; a click renames it (spec 4.1: the folder,
/// the files named after it, `ref.bib`, `lock.toml` and the annotations at once), Return does it,
/// Esc goes back. A key that can't be had says why under the field.
fn key_field(s: &App, item: &Item, id: &str, copy: El, k: &Kit, dark: bool) -> El {
    let c = &k.c;
    let tk = tokens::tokens(dark);
    if let Some(f) = s.library.key_edit.as_ref().filter(|f| f.item == id) {
        let input = text_input(&f.edit, k.ty.mono)
            .key(KEY_FIELD)
            .single_line()
            .label(t::library_rename_key())
            .w_full()
            .px(6.0)
            .py(3.0)
            .radius(k.radius.md)
            .fill(c.bg_base)
            .border(1.0, if f.error.is_some() { c.danger.fg } else { c.border_focus })
            .color(c.text_base)
            .caret(c.text_base, k.selection())
            .on_edit(|s: &mut App| match &mut s.library.key_edit {
                Some(f) => &mut f.edit,
                None => &mut s.library.search,
            })
            .on_input_change(|s: &mut App, _tx: &mut Tx| {
                if let Some(f) = &mut s.library.key_edit {
                    f.error = None;
                }
            })
            .on_submit(super::commit_key)
            .on_input_key(|s: &mut App, ev: &rune::KeyEvent, tx: &mut Tx| {
                if ev.key == rune::Key::Escape {
                    s.library.key_edit = None;
                    tx.focus(super::TABLE, false);
                    return true;
                }
                false
            })
            .on_focus_change(|s: &mut App, on: bool, _tx: &mut Tx| {
                // Leaving it unchanged closes it; a changed key waits for Return or Esc, since a
                // rename moves the folder.
                if !on && s.library.key_edit.as_ref().is_some_and(|f| f.error.is_none() && s.library.selected_item().is_some_and(|i| i.key == f.edit.text.trim())) {
                    s.library.key_edit = None;
                }
            });
        let mut e = col().w_full().gap(4.0).ml(-6.0).child(input);
        if let Some(err) = &f.error {
            e = e.child(crate::chrome::inline_error("library-key-error", err.clone(), k));
        }
        return e;
    }
    // Another project's is renamed there: here only links to it would follow.
    if !super::ON_DISK || item.outside {
        return row().w_full().min_h(28.0).gap(4.0).center_y().child(text(item.key.clone()).font(k.ty.mono).color(tk.text).truncate().grow(1.0).shrink().min_w(0.0)).child(copy);
    }
    let item_id = id.to_string();
    let key = row()
        .key("library-v-key")
        .role("button")
        .label(t::library_rename_key())
        .description(item.key.clone())
        .focusable(true)
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .min_h(28.0)
        .px(6.0)
        .ml(-6.0)
        .py(4.0)
        .radius(k.radius.md)
        .help(t::library_rename_key())
        .child(text(item.key.clone()).font(k.ty.mono).color(tk.text).truncate().grow(1.0).shrink().min_w(0.0))
        .on_press(move |s: &mut App, tx: &mut Tx| {
            let Some(key) = s.library.data.as_ref().and_then(|d| d.by_id.get(&item_id).map(|&i| d.lib.items[i].key.clone())) else { return };
            let mut edit = TextEdit::new(&key);
            edit.set_selection(0, key.len());
            s.library.key_edit = Some(FieldEdit { item: item_id.clone(), field: "key".to_string(), edit, error: None });
            tx.focus_when_shown(KEY_FIELD, false);
        });
    row().w_full().gap(4.0).center_y().child(editable_look(key, k.ty.mono, dark)).child(copy)
}

/// A field's value, which a click turns into its editor: the field's BibTeX text (accents as
/// characters), Return or leaving it writes it, Esc goes back. A write that fails keeps the
/// editor open with what was typed and says why under it (interaction.md: errors).
#[expect(clippy::too_many_arguments, reason = "a view builder: each argument is a part of the field as drawn, and a struct for them would be built at one call")]
fn editable(s: &App, id: &str, field: &str, label: &str, shown: String, font: rune::TextStyle, ink: rune::Color, k: &Kit, dark: bool) -> El {
    let c = &k.c;
    if let Some(f) = s.library.field.as_ref().filter(|f| f.item == id && f.field == field) {
        let own = field.to_string();
        // Long fields wrap as they read (Return still writes them); short ones are one line.
        let input = text_input(&f.edit, font).key(field_key(field));
        let input = if matches!(field, "title" | "author" | "editor" | "journal" | "booktitle" | "keywords" | "note") { input } else { input.single_line() };
        // Without a title the item goes by its key, which the empty field still says.
        let input = if field == "title" { input.placeholder(shown, c.text_faint) } else { input };
        let input = input
            .label(label.to_string())
            .w_full()
            .px(6.0)
            .py(3.0)
            .radius(k.radius.md)
            .fill(c.bg_base)
            .border(1.0, if f.error.is_some() { c.danger.fg } else { c.border_focus })
            .color(c.text_base)
            .caret(c.text_base, k.selection())
            .on_edit(|s: &mut App| match &mut s.library.field {
                Some(f) => &mut f.edit,
                None => &mut s.library.search,
            })
            .on_submit(super::submit_field)
            .on_input_key(|s: &mut App, ev: &rune::KeyEvent, tx: &mut Tx| {
                if ev.key == rune::Key::Tab && !ev.mods.cmd && !ev.mods.alt && !ev.mods.ctrl {
                    return next_field(s, ev.mods.shift, tx);
                }
                if ev.key == rune::Key::Escape {
                    s.library.field = None;
                    tx.focus(super::TABLE, false);
                    return true;
                }
                false
            })
            .on_focus_change(move |s: &mut App, on: bool, _tx: &mut Tx| {
                // Tab may have opened the next one already (`next_field`).
                if !on && s.library.field.as_ref().is_some_and(|f| f.field == own) {
                    let _ = super::commit_field(s);
                }
            });
        let mut e = col().w_full().gap(4.0).ml(-6.0).child(input);
        if let Some(err) = &f.error {
            e = e.child(crate::chrome::inline_error("library-field-error", err.clone(), k));
        }
        return e;
    }
    // An empty field is blank space, not a dash: the outline and pencil on hover and focus say
    // it can be filled (`editable_look`), and a screen reader hears "Empty".
    let spoken = if shown.is_empty() { t::library_field_empty().to_string() } else { shown.clone() };
    let value = match () {
        _ if shown.is_empty() => el().grow(1.0),
        // A DOI or URL has no spaces to wrap at.
        _ if font.family == rune::Family::Mono => text(shown).font(font).color(ink).wrap_anywhere().grow(1.0).shrink().min_w(0.0),
        _ => text(shown).font(font).color(ink).wrap().grow(1.0).shrink().min_w(0.0),
    };
    if !super::ON_DISK {
        return row().w_full().min_h(28.0).py(4.0).items_start().child(value.selectable(true));
    }
    let (item_id, name) = (id.to_string(), field.to_string());
    let cell = row()
        .key(format!("library-v-{field}"))
        .role("button")
        .label(label.to_string())
        .description(spoken)
        .focusable(true)
        .w_full()
        .min_h(28.0)
        .px(6.0)
        .ml(-6.0)
        .py(4.0)
        .radius(k.radius.md)
        .child(value)
        .on_press(move |s: &mut App, tx: &mut Tx| start_edit(s, &item_id, &name, tx));
    editable_look(cell, font, dark)
}

/// What says a value edits in place, the same on every editable field, empty or not: under the
/// pointer, a hairline outline in a field's own outline colour (`border-strong`), so the cell
/// reads as the field it turns into; under keyboard focus, the kit's focus ring in its place, as
/// every control here has. Either way a pencil shows at the cell's right end. No hover fill
/// with the outline: the two together read as a greyed-out field. The pencil's room is kept at
/// rest too, so a long DOI or title never reflows when it shows (an overlay would cover the
/// value's last characters instead). All of it lands at once (interaction.md: hover).
pub(super) fn editable_look(cell: El, font: rune::TextStyle, dark: bool) -> El {
    let tk = tokens::tokens(dark);
    let lh = if font.line_height > 0.0 { font.line_height } else { font.size * 1.25 };
    // On the first line, centred on it, however many lines the value wraps to.
    let pencil = icon(&ic::PENCIL_LINE, 14.0).color(tk.text_faint).mt((lh - 14.0) / 2.0).group_opacity(0.0, 1.0);
    cell.items_start().gap(4.0).border(1.0, rune::Color::TRANSPARENT).hover_border(tk.border_strong).hover_group().child(pencil)
}

pub(super) fn start_edit(s: &mut App, id: &str, field: &str, tx: &mut Tx) {
    let Some(e) = s.library.data.as_ref().and_then(|d| d.by_id.get(id).map(|&i| &d.lib.items[i])).and_then(|i| i.bib.as_ref()) else { return };
    let source = lanti_library::edit::field_source(e, field);
    let mut edit = TextEdit::new(&source);
    edit.set_selection(0, source.len());
    s.library.field = Some(FieldEdit { item: id.to_string(), field: field.to_string(), edit, error: None });
    tx.focus_when_shown(field_key(field), false);
}

/// The editor's key: each field its own, so that focus can go from one to the next.
fn field_key(field: &str) -> String {
    format!("library-field-{field}")
}

/// Tab in a field: written, and the one after it (`back`: before it) opened in its place, so
/// that an item is filled in without the pointer. False at either end, where Tab goes on to
/// whatever control is next.
fn next_field(s: &mut App, back: bool, tx: &mut Tx) -> bool {
    let Some((id, now)) = s.library.field.as_ref().map(|f| (f.item.clone(), f.field.clone())) else { return false };
    let next = {
        let Some(item) = s.library.selected_item() else { return false };
        let Some(e) = item.bib.as_ref() else { return false };
        let f = &s.library.fields;
        let usual = [("author", "author"), ("year", "year"), (detail_fields::VENUE, lanti_library::edit::venue_field(e)), ("doi", "doi"), ("url", "url")];
        let mut all = vec!["title"];
        all.extend(usual.into_iter().filter(|(at, _)| f.shows(at, true)).map(|(_, field)| field));
        all.extend(f.others(item, blank::by_hand(s, item)));
        let Some(at) = all.iter().position(|n| *n == now) else { return false };
        let to = if back { at.checked_sub(1) } else { Some(at + 1) };
        to.and_then(|i| all.get(i)).map(ToString::to_string)
    };
    let Some(next) = next else { return false };
    // A write that fails keeps the field, with why under it.
    if super::commit_field(s) {
        start_edit(s, &id, &next, tx);
    }
    true
}

/// The kind of work, which a press changes from a menu.
fn kind_field(kind: &str, k: &Kit, dark: bool) -> El {
    const KIND: &str = "library-v-type";
    let tk = tokens::tokens(dark);
    let words = blank::name(kind).into_owned();
    if !super::ON_DISK {
        return row().w_full().min_h(28.0).py(4.0).child(text(words).font(k.ty.ui).color(tk.text).wrap());
    }
    let cell = row()
        .key(KIND)
        .role("button")
        .label(t::library_col_item_type())
        .description(words.clone())
        .focusable(true)
        .w_full()
        .min_h(28.0)
        .px(6.0)
        .ml(-6.0)
        .py(4.0)
        .radius(k.radius.md)
        .child(text(words).font(k.ty.ui).color(tk.text).wrap().grow(1.0).shrink().min_w(0.0))
        .on_press(|s: &mut App| blank::kind_menu(s, KIND));
    editable_look(cell, k.ty.ui, dark)
}

/// The tags as chips, each with its ×, and Add tag.
fn tags(s: &App, item: &Item, k: &Kit, dark: bool) -> El {
    let c = &k.c;
    let tk = tokens::tokens(dark);
    let chip_font = rune::TextStyle::new(12.0, 400.0).lh(16.0);
    let mut wrap = row().key("library-tags").w_full().flex_wrap().gap(4.0).center_y();
    for tag in &item.tags {
        let tg = tag.clone();
        let remove = super::ON_DISK.then(|| row()
            .key("x")
            .size(16.0, 16.0)
            .center()
            .radius(4.0)
            .role("button")
            .label(t::library_remove_tag(tag))
            .focusable(true)
            .hover(tk.pressed())
            .child(icon(&ic::XMARK_SMALL, 12.0).color(c.icon_muted))
            .on_press(move |s: &mut App, _tx: &mut Tx| super::remove_tag(s, &tg)));
        wrap = wrap.child(row().key(format!("tag-{tag}")).h(24.0).pl(8.0).pr(if remove.is_some() { 4.0 } else { 8.0 }).gap(2.0).center_y().radius(4.0).fill(tk.hover()).child(text(tag.clone()).font(chip_font).color(tk.text)).children(remove));
    }
    if !super::ON_DISK {
        return wrap;
    }
    match &s.library.tag {
        Some((edit, err)) => {
            let input = text_input(edit, chip_font)
                .key(TAG_FIELD)
                .single_line()
                .label(t::library_add_tag())
                .placeholder(t::library_add_tag().to_string(), c.text_faint)
                .w(120.0)
                .h(24.0)
                .px(6.0)
                .py(4.0)
                .radius(4.0)
                .fill(c.bg_base)
                .border(1.0, if err.is_some() { c.danger.fg } else { c.border_focus })
                .color(c.text_base)
                .caret(c.text_base, k.selection())
                .on_edit(|s: &mut App| match &mut s.library.tag {
                    Some((e, _)) => e,
                    None => &mut s.library.search,
                })
                .on_submit(super::commit_tag)
                .on_input_key(|s: &mut App, ev: &rune::KeyEvent, _tx: &mut Tx| {
                    if ev.key == rune::Key::Escape {
                        s.library.tag = None;
                        return true;
                    }
                    false
                })
                .on_focus_change(|s: &mut App, on: bool, _tx: &mut Tx| {
                    // Leaving an empty field closes it; one with text keeps it for a second try.
                    if !on && s.library.tag.as_ref().is_some_and(|(e, err)| e.text.trim().is_empty() && err.is_none()) {
                        s.library.tag = None;
                    }
                });
            wrap = wrap.child(input);
            let mut out = col().w_full().gap(4.0).child(wrap);
            if let Some(err) = err {
                out = out.child(crate::chrome::inline_error("library-tag-error", err.clone(), k));
            }
            out
        }
        None => {
            let add = row()
                .key("library-add-tag")
                .role("button")
                .label(t::library_add_tag())
                .focusable(true)
                .h(24.0)
                .px(6.0)
                .gap(4.0)
                .center_y()
                .radius(4.0)
                .hover(tk.hover())
                .child(icon(&ic::PLUS_SMALL, 12.0).color(c.icon_muted))
                .child(text(t::library_add_tag().to_string()).font(chip_font).color(tk.text_muted))
                .on_press(|s: &mut App, tx: &mut Tx| {
                    s.library.tag = Some((TextEdit::new(""), None));
                    tx.focus_when_shown(TAG_FIELD, false);
                });
            wrap.child(add)
        }
    }
}

/// The attachments (on disk or not) and the tracked assets.
fn files(s: &App, item: &Item, k: &Kit, dark: bool) -> El {
    let tk = tokens::tokens(dark);
    let mut list = col().key("library-files").w_full().gap(2.0);
    let attachments = item.attachments();
    let assets = assets(s, item);
    if attachments.is_empty() && assets.is_empty() {
        return text(t::library_no_files().to_string()).font(k.ty.ui).color(tk.text_faint);
    }
    for a in attachments {
        let ink = if a.on_disk { tk.text } else { tk.text_faint };
        let mut r = row().w_full().h(24.0).gap(8.0).center_y().child(icon(&ic::FILE_DOCUMENT, 14.0).color(if a.on_disk { tk.text_muted } else { tk.text_faint })).child(text(a.name.clone()).font(k.ty.ui).color(ink).truncate().help_when_truncated(a.name.clone()).shrink().min_w(0.0).grow(1.0));
        if !a.on_disk {
            r = r.child(text(t::library_not_on_disk().to_string()).font(k.ty.small).color(tk.text_faint));
        }
        list = list.child(r);
    }
    for name in assets.iter() {
        list = list.child(row().w_full().h(24.0).gap(8.0).center_y().child(icon(&ic::FOLDER, 14.0).color(tk.text_muted)).child(text(name.clone()).font(k.ty.ui).color(tk.text).truncate().help_when_truncated(name.clone()).shrink().min_w(0.0)));
    }
    list
}
