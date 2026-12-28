//! The details pane (visual.md 7.1): the selected item's title, its fields in two columns, the
//! citation key, tags, files and annotations, with its actions. The title and the
//! entry's fields edit in place: a click puts the field's text in an editor, Return or leaving it
//! writes `ref.bib` at once (no Save), Esc puts it back. Tags are added and taken off here too.

pub mod editing;
pub mod shown_fields;

use shown_fields::{ABSTRACT, REFERENCE, TYPE};
use super::backend::{remember, trash};
use super::field_editor::{self, Typed, all_authors, code, editor, in_place, value_cell, with_error, with_more};
use super::ingest::{by_hand, complete};
use super::table::tagging;
use super::{citing, errors, export, item_type, links, merging, related};
use editing::{Editor, What};
use crate::app::App;
use crate::tokens;
use reader_i18n::t;
use lanti_library::{ErrorKind, Item, bibtex_text};
use rune::{El, ScrollSpec, Tx, col, el, icon, row, text, text_input};
use rune_kit::{Button, ButtonVariant, ControlSize, IconButton, IconButtonVariant, Kit, ScrollBar};
use rune_theme_opencode::icons as ic;
use std::borrow::Cow;
use std::path::{Path, PathBuf};

/// The citation key's editor.
pub const KEY_FIELD: &str = "library-key-field";
pub const TAG_FIELD: &str = "library-tag-field";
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
    let body = content(s, item, k, dark);
    pane.child(col().key("library-detail-scroll").w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::default()).child(body).scroll_bar(k))
}

fn content(s: &App, item: &Item, k: &Kit, dark: bool) -> El {
    let c = &k.c;
    let tk = tokens::tokens(dark);
    let mut out = col().key("library-detail-body").w_full().px(16.0).py(16.0).gap(16.0);
    let entry = item.bib.as_ref();
    // The title, 17/24 semibold, edited in place as the fields are.
    let title = entry.and_then(lanti_library::Entry::title).unwrap_or_else(|| item.key.clone());
    let title_style = rune::TextStyle::new(17.0, 600.0).lh(24.0);
    out = out.child(match entry {
        Some(_) => editable(s, item, "title", t::library_col_title(), title, title_style, tk.text_strong, k),
        None => text(title).font(title_style).color(tk.text_strong).wrap_anywhere().w_full(),
    });
    if item.incomplete {
        out = out.child(row().gap(6.0).items_start().child(icon(&ic::PENCIL_LINE, 14.0).color(tk.text_muted).mt(3.0)).child(text(t::library_incomplete_about().to_string()).font(k.ty.ui).color(tk.text_muted).wrap().shrink().min_w(0.0)));
        // Look it up again (it may have been added offline): a running lookup keeps the button,
        // with a spinner (interaction.md: no greyed-out buttons).
        let running = s.library.backend.completing.borrow().running(&item.dir);
        let mut again = Button::new(t::library_try_again()).variant(ButtonVariant::Neutral).control_size(ControlSize::Small).on_press(complete::start);
        if running {
            again = again.leading(rune_kit::Spinner::new().size(12.0).color(c.icon_muted).build(k));
        }
        out = out.child(row().w_full().child(again.build(k).key("library-complete")));
    }
    // Completed: the key the new data would give, offered (spec 4.1: never applied by itself)
    // until it's taken or dismissed.
    if let Some(key) = complete::suggested(s) {
        let rename = Button::new(t::library_rename_to(&key)).variant(ButtonVariant::Neutral).control_size(ControlSize::Small).on_press(complete::rename).build(k).key("library-rename-suggested");
        let keep = IconButton::new(&ic::XMARK_SMALL).variant(IconButtonVariant::GhostMuted).control_size(ControlSize::Small).help(t::library_keep_key()).on_press(complete::dismiss).build(k).key("library-keep-key");
        out = out.child(row().w_full().gap(4.0).center_y().child(rename).child(keep));
    }
    let reference = s.library.fields.shows(REFERENCE, true).then(|| citing::entry(s, item, k, dark)).flatten();
    out = out.child(actions(s, item, k)).children(reference);
    // Files that don't read: what and why, so the item's state is never a mystery.
    for e in &item.errors {
        out = out.child(crate::chrome::inline_error("library-item-error", format!("{}: {}", e.file, errors::why(&lanti_library::Error { os_error: e.os_error, ..lanti_library::Error::new(ErrorKind::Io, e.message.clone()).at(item.dir.join(&e.file)) })), k));
    }
    if let Some(e) = entry {
        let f = &s.library.fields;
        let by_hand = by_hand::unfinished(s, item);
        let mut grid = col().key("library-fields").w_full().gap(4.0);
        // An item being filled in says first what it is, which decides the fields below.
        if by_hand && f.shows(TYPE, true) {
            grid = grid.child(pair(TYPE, &shown_fields::name(TYPE), kind_field(e, k, dark), k));
        }
        for (at, field) in usual(e).into_iter().filter(|(at, _)| f.shows(at, true)) {
            let mut more = None;
            let value = match at {
                "author" if s.library.all_authors.as_ref() != Some(&item.dir) && s.library.edits.get(&item.dir, &What::Field(field.to_string())).is_none() => {
                    let (names, rest) = field_editor::first_authors(e);
                    more = rest;
                    names
                }
                _ => bibtex_text::shown(e, field),
            };
            let font = if matches!(at, "doi" | "url") { k.ty.mono } else { k.ty.ui };
            // A book's publisher or a thesis's school stands there too, by its own name.
            let own = at == shown_fields::VENUE && !matches!(field, "journal" | "journaltitle" | "booktitle");
            let label = shown_fields::name(if own { field } else { at });
            let value = editable(s, item, field, &label, value, font, tk.text, k);
            let more = more.map(|n| {
                let dir = item.dir.clone();
                all_authors(n, k).on_press(move |s: &mut App| s.library.all_authors = Some(dir.clone()))
            });
            grid = grid.child(pair(at, &label, with_more(value, more), k));
        }
        // The rest of the entry, edited in place too: data, so the names are BibTeX's own.
        for field in f.others(item, by_hand) {
            let label = shown_fields::name(field);
            grid = grid.child(pair(field, &label, editable(s, item, field, &label, bibtex_text::shown(e, field), k.ty.ui, tk.text, k), k));
        }
        // The citation key: monospace, with its copy button.
        if f.shows(shown_fields::KEY, true) {
            let copied = s.library.copied == Some("key");
            let copy = IconButton::new(if copied { &ic::CHECK } else { &ic::COPY })
                .variant(IconButtonVariant::GhostMuted)
                .control_size(ControlSize::Small)
                .help(t::library_copy_key())
                .on_press(super::copy_key)
                .build(k)
                .key("library-copy-key");
            grid = grid.child(pair(shown_fields::KEY, t::library_citation_key(), key_field(s, item, copy, k, dark), k));
        }
        // The collections it is in, its own first, then those it is linked in.
        if f.shows(shown_fields::COLLECTIONS, item.collections().any(|c| !c.is_empty())) {
            grid = grid.child(pair(shown_fields::COLLECTIONS, t::library_collections(), links::collections(s, item, k), k));
        }
        // What the app knows of the item, to read.
        for (at, column) in shown_fields::KNOWN {
            if at == TYPE && !by_hand && f.shows(at, false) {
                grid = grid.child(pair(at, &shown_fields::name(at), kind_field(e, k, dark), k));
            } else if at != TYPE && f.shows(at, false) {
                let value = column.text(item, remember::store(s).last_read(item));
                // Inset as an editable value is, border and all (`editable`), so its first line meets the label's.
                let value = text(value).font(k.ty.ui.features(crate::chrome::TNUM)).color(tk.text).wrap_anywhere().w_full().selectable(true).selection_color(k.selection());
                grid = grid.child(pair(at, &shown_fields::name(at), col().w_full().min_h(28.0).py(4.0).child(value), k));
            }
        }
        out = out.child(grid);
        let words = bibtex_text::shown(e, ABSTRACT);
        if f.shows(ABSTRACT, true) && (super::ON_DISK || !words.is_empty()) {
            out = out.child(section(ABSTRACT, abstract_of(s, item, words, tk.text_muted, k), k));
        }
    }
    let f = &s.library.fields;
    if f.shows(shown_fields::TAGS, true) {
        out = out.child(section(shown_fields::TAGS, tags(s, item, k, dark), k));
    }
    if f.shows(shown_fields::FILES, true) {
        out = out.child(section(shown_fields::FILES, files(s, item, k, dark), k));
    }
    if item.annotation_count > 0 && f.shows(shown_fields::ANNOTATIONS, true) {
        out = out.child(text(t::library_annotations(item.annotation_count as u64)).font(k.ty.ui).color(c.text_muted));
    }
    if related::has(s, item) && f.shows(shown_fields::RELATED, true) {
        out = out.child(section(shown_fields::RELATED, related::section(s, item, k), k));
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

/// A field's label and its value. A right-click on the label can hide the field, `id`, or pick
/// others.
fn pair(id: &str, label: &str, value: El, k: &Kit) -> El {
    field_editor::pair(field_menu(field_editor::label(label, k), id), value)
}

fn section(id: &str, body: El, k: &Kit) -> El {
    let c = &k.c;
    let title = text(shown_fields::name(id).into_owned()).font(k.ty.small_medium).color(c.text_muted).role("heading");
    col().w_full().gap(8.0).child(field_menu(title, id)).child(body)
}

/// `label` with the menu of the pane's fields on a right-click.
pub(super) fn field_menu(label: El, id: &str) -> El {
    let id = id.to_string();
    label.on_secondary_press(move |s: &mut App, p: rune::PointerPress, _tx: &mut Tx| shown_fields::menu(s, Some(&id), p.into()))
}

/// The fields every item has here, in order: each by its name in the choice of fields, and the
/// entry's field it is.
fn usual(e: &lanti_library::Entry) -> [(&'static str, &'static str); 5] {
    [("author", "author"), ("year", "year"), (shown_fields::VENUE, lanti_library::edit::venue_field(e)), ("doi", "doi"), ("url", "url")]
}

/// Several items selected: their count, then Copy BibTeX, Copy citation keys, the reading
/// status and Move to Trash, each acting on them all.
fn several(s: &App, items: &[&Item], k: &Kit) -> El {
    let n = items.len();
    let c = &k.c;
    let small = |b: Button| b.variant(ButtonVariant::Neutral).control_size(ControlSize::Small);
    let bib = small(Button::new(t::library_copy_bibtex())).on_press(super::copy_bibtex).build(k).key("library-copy-bib");
    let keys = small(Button::new(t::library_copy_keys())).on_press(super::copy_key).build(k).key("library-copy-keys");
    let cite = super::ON_DISK.then(|| small(Button::new(t::library_copy_bibliography())).on_press(citing::copy_bibliography).build(k).key("library-copy-references"));
    let export = Button::new(t::export())
        .label_with(|font, ink| row().gap(2.0).center_y().child(text(t::export()).font(font).color(ink)).child(icon(&ic::CHEVRON_DOWN, 12.0).color(ink)))
        .variant(ButtonVariant::Neutral)
        .control_size(ControlSize::Small)
        .expanded(crate::own_menu::open_under(s, export::BUTTON))
        .on_press(|s: &mut App| export::menu_under(s))
        .build(k)
        .key(export::BUTTON);
    // Read once every one of them is; else marking reads them all.
    let status = remember::all_read(s, items).map(|read| {
        small(Button::new(if read { t::library_mark_unread() } else { t::library_mark_read() })).icon(if read { &UNREAD } else { &READ }).on_press(super::toggle_read).build(k).key("library-read")
    });
    let tags = super::ON_DISK.then(|| small(Button::new(t::library_edit_tags())).expanded(s.library.tagging.is_some()).on_press(|s: &mut App, tx: &mut Tx| tagging::open(s, tagging::Place::Button, tx)).build(k).key(tagging::BUTTON));
    let again = items.iter().any(|i| i.incomplete).then(|| small(Button::new(t::library_look_up_again())).on_press(complete::start).build(k).key("library-complete"));
    let o = related::offers(s, items);
    let relate = [(o.relate, t::library_relate(), "library-relate", true), (o.unrelate, t::library_unrelate(), "library-unrelate", false)];
    let relate = relate.into_iter().filter(|(offered, ..)| *offered).map(|(_, words, key, on)| small(Button::new(words)).on_press(move |s: &mut App| related::relate(s, on)).build(k).key(key));
    let merge = merging::offers(items).map(|n| small(Button::new(t::library_merge(n as u64))).on_press(merging::open).build(k).key("library-merge-open"));
    // The items themselves, as the row menu's; another project's are never this one's to delete.
    let trash = items.iter().any(|i| !i.outside).then(|| Button::new(trash::words::MOVE.text()).variant(ButtonVariant::Ghost).control_size(ControlSize::Small).icon(&ic::TRASH).on_press(trash::trash_targets).build(k).key("library-trash"));
    col()
        .key("library-detail-many")
        .w_full()
        .px(16.0)
        .py(16.0)
        .gap(12.0)
        .child(text(t::library_selected_count(n as u64)).font(rune::TextStyle::new(17.0, 600.0).lh(24.0)).color(c.text_strong))
        .child(row().w_full().gap(8.0).flex_wrap().child(bib).child(keys).children(cite).child(export).children(tags).children(status).children(again).children(relate).children(merge))
        .children(trash.map(|t| row().w_full().child(t)))
}

/// Open, copy BibTeX, the reading status, Show in folder and which fields show.
fn actions(s: &App, item: &Item, k: &Kit) -> El {
    let has = item.main_on_disk().is_some();
    let open = has.then(|| Button::new(t::library_open()).variant(ButtonVariant::Submit).control_size(ControlSize::Small).icon(&ic::FILE_DOCUMENT).on_press(super::open_selected).build(k).key("library-open"));
    let add = (super::ON_DISK && !item.outside && item.wants_pdf()).then(|| Button::new(t::library_add_pdf()).variant(ButtonVariant::Neutral).control_size(ControlSize::Small).icon(&ic::PLUS).on_press(super::ingest::pick_pdf).build(k).key("library-add-pdf"));
    let bib = Button::new(t::library_copy_bibtex()).variant(ButtonVariant::Neutral).control_size(ControlSize::Small).on_press(super::copy_bibtex).build(k).key("library-copy-bib");
    let status = read_toggle(s, item, k);
    let reveal = IconButton::new(&ic::FOLDER).variant(IconButtonVariant::GhostMuted).control_size(ControlSize::Small).help(reveal_words()).on_press(super::reveal).build(k).key("library-reveal");
    let choose = IconButton::new(&ic::OUTLINE_SLIDERS)
        .variant(IconButtonVariant::GhostMuted)
        .control_size(ControlSize::Small)
        .help(t::library_choose_fields())
        .expanded(crate::own_menu::open_under(s, "library-choose-fields"))
        .on_press(|s: &mut App| shown_fields::menu(s, None, crate::own_menu::At::Under("library-choose-fields".into())))
        .build(k)
        .key("library-choose-fields");
    row().w_full().gap(8.0).center_y().children(open).children(add).child(bib).child(el().grow(1.0)).child(row().gap(4.0).children(status).children(super::ON_DISK.then_some(reveal)).child(choose))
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
    use super::backend::remember::Status;
    if !remember::store(s).available() || item.attachments().iter().all(|a| !a.on_disk) {
        return None;
    }
    let (icon, colour, state, action) = match remember::item_status(s, item)? {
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
fn key_field(s: &App, item: &Item, copy: El, k: &Kit, dark: bool) -> El {
    let tk = tokens::tokens(dark);
    if let Some(f) = s.library.edits.get(&item.dir, &What::Key) {
        let input = text_input(&f.edit, k.ty.mono).key(KEY_FIELD).single_line().label(t::library_rename_key());
        return in_place(editor(input, f, Editor { item: item.dir.clone(), what: What::Key }, k), "library-key-error", f, k);
    }
    let words = code(shown_fields::KEY, text(item.key.clone()).font(k.ty.mono).color(tk.text).truncate());
    // Another project's is renamed there: here only links to it would follow.
    if !super::ON_DISK || item.outside {
        return row().w_full().min_h(28.0).gap(4.0).center_y().child(words.grow(1.0).shrink().min_w(0.0)).child(copy);
    }
    let dir = item.dir.clone();
    let key = value_cell("library-v-key", t::library_rename_key(), item.key.clone(), words, k.ty.mono, k)
        .shrink()
        .min_w(0.0)
        .help(t::library_rename_key())
        .on_press(move |s: &mut App, tx: &mut Tx| {
            let Some(key) = item_in(s, &dir).map(|i| i.key.clone()) else { return };
            s.library.edits.open(&dir, What::Key, Typed::selected(key));
            tx.focus_when_shown(KEY_FIELD, false);
        });
    row().w_full().gap(4.0).center_y().child(key).child(copy)
}

fn item_in<'a>(s: &'a App, dir: &Path) -> Option<&'a Item> {
    let d = s.library.data.as_ref()?;
    Some(&d.lib.items[d.at(dir)?])
}

/// A field's value, which a click turns into its editor, with the same words: what BibTeX needs around
/// them is the library's to write (`edit::typed`). Return or leaving it writes it, Esc goes back. A
/// write that fails keeps the editor open with what was typed and says why under it (interaction.md:
/// errors).
#[expect(clippy::too_many_arguments, reason = "a view builder: each argument is a part of the field as drawn, and a struct for them would be built at one call")]
fn editable(s: &App, item: &Item, field: &str, label: &str, shown: String, font: rune::TextStyle, ink: rune::Color, k: &Kit) -> El {
    let c = &k.c;
    let what = What::Field(field.to_string());
    if let Some(f) = s.library.edits.get(&item.dir, &what) {
        // Long fields wrap as they read (Return still writes them); short ones are one line.
        let input = text_input(&f.edit, font).key(field_key(field)).label(label.to_string());
        let input = if matches!(field, "title" | "author" | "editor" | "journal" | "booktitle" | "keywords" | "note" | ABSTRACT) { input } else { input.single_line() };
        // Without a title the item goes by its key, which the empty field still says.
        let input = if field == "title" { input.placeholder(shown, c.text_faint) } else { input };
        return in_place(editor(input, f, Editor { item: item.dir.clone(), what }, k), &format!("library-field-error-{field}"), f, k);
    }
    // An empty field is blank space, not a dash: the outline and pencil on hover and focus say
    // it can be filled (`value_cell`), and a screen reader hears "Empty".
    // Between words where there are any; a DOI, a URL or one endless word has none.
    let value = code(field, text(shown.clone()).font(font).color(ink).wrap_anywhere());
    if !super::ON_DISK {
        return row().w_full().min_h(28.0).py(4.0).items_start().child(value.selectable(true).selection_color(k.selection()).grow(1.0).shrink().min_w(0.0));
    }
    let (dir, name) = (item.dir.clone(), field.to_string());
    value_cell(format!("library-v-{field}"), label, shown, value, font, k).on_press(move |s: &mut App, tx: &mut Tx| start_edit(s, &dir, &name, tx))
}

pub(super) fn start_edit(s: &mut App, item: &Path, field: &str, tx: &mut Tx) {
    let Some(e) = item_in(s, item).and_then(|i| i.bib.as_ref()) else { return };
    let words = bibtex_text::shown(e, field);
    s.library.edits.open(item, What::Field(field.to_string()), Typed::selected(words));
    tx.focus_when_shown(field_key(field), false);
}

/// The editor's key: each field its own, so that focus can go from one to the next.
fn field_key(field: &str) -> String {
    format!("library-field-{field}")
}

/// The field after `now` of the item in `item`, or before it (`back`), as they stand in the pane.
pub(super) fn beside(s: &App, item: &Path, now: &str, back: bool) -> Option<String> {
    let item = item_in(s, item)?;
    let f = &s.library.fields;
    let mut all = vec!["title"];
    all.extend(usual(item.bib.as_ref()?).into_iter().filter(|(at, _)| f.shows(at, true)).map(|(_, field)| field));
    all.extend(f.others(item, by_hand::unfinished(s, item)));
    if f.shows(ABSTRACT, true) {
        all.push(ABSTRACT);
    }
    field_editor::beside(&all, now, back).map(str::to_string)
}

/// The type, which a press changes from a menu.
fn kind_field(e: &lanti_library::Entry, k: &Kit, dark: bool) -> El {
    const KIND: &str = "library-v-type";
    let tk = tokens::tokens(dark);
    let words = item_type::name(lanti_library::ItemType::of(e)).to_string();
    if !super::ON_DISK {
        return row().w_full().min_h(28.0).py(4.0).child(text(words).font(k.ty.ui).color(tk.text).wrap());
    }
    let value = text(words.clone()).font(k.ty.ui).color(tk.text).wrap();
    value_cell(KIND, t::library_col_item_type(), words, value, k.ty.ui, k).on_press(|s: &mut App| by_hand::kind_menu(s, KIND))
}

/// The button that adds to a part of the pane.
pub(super) fn adder(key: &'static str, words: &str, k: &Kit) -> El {
    let c = &k.c;
    row()
        .key(key)
        .role("button")
        .label(words)
        .focusable(true)
        .h(24.0)
        .px(6.0)
        .gap(4.0)
        .center_y()
        .radius(4.0)
        .hover(c.hover)
        .child(icon(&ic::PLUS_SMALL, 12.0).color(c.icon_muted))
        .child(text(words).font(rune::TextStyle::new(12.0, 400.0).lh(16.0)).color(c.text_muted))
}

/// The abstract: its words, which a press edits as a field's; none yet, the button that adds them.
fn abstract_of(s: &App, item: &Item, words: String, ink: rune::Color, k: &Kit) -> El {
    if words.is_empty() && super::ON_DISK && s.library.edits.get(&item.dir, &What::Field(ABSTRACT.to_string())).is_none() {
        let dir = item.dir.clone();
        let add = adder("library-add-abstract", t::library_add_abstract(), k).ml(-6.0).on_press(move |s: &mut App, tx: &mut Tx| start_edit(s, &dir, ABSTRACT, tx));
        return row().child(add);
    }
    // Its text where the heading's gap leaves it, the cell's own inset aside.
    editable(s, item, ABSTRACT, t::library_abstract(), words, k.ty.ui, ink, k).mt(-4.0)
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
            .on_press(move |s: &mut App, _tx: &mut Tx| editing::remove_tag(s, &tg)));
        wrap = wrap.child(row().key(format!("tag-{tag}")).h(24.0).pl(8.0).pr(if remove.is_some() { 4.0 } else { 8.0 }).gap(2.0).center_y().radius(4.0).fill(tk.hover()).child(text(tag.clone()).font(chip_font).color(tk.text)).children(remove));
    }
    if !super::ON_DISK {
        return wrap;
    }
    let dir = item.dir.clone();
    match s.library.edits.get(&item.dir, &What::Tag) {
        Some(e) => {
            let input = text_input(&e.edit, chip_font).key(TAG_FIELD).single_line().label(t::library_add_tag()).placeholder(t::library_add_tag().to_string(), c.text_faint);
            // As tall as the chips beside it.
            let input = editor(input, e, Editor { item: dir, what: What::Tag }, k).w(120.0).h(24.0).py(4.0).radius(4.0);
            with_error(wrap.child(input), "library-tag-error", e, k)
        }
        None => {
            // After the tags; by itself, where they would begin.
            let add = adder("library-add-tag", t::library_add_tag(), k).ml(if item.tags.is_empty() { -6.0 } else { 0.0 }).on_press(move |s: &mut App, tx: &mut Tx| {
                s.library.edits.open(&dir, What::Tag, Typed::default());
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
