//! The entry selected in a reference file: its key, its kind and every field the file has for it,
//! by the file's own names. Each is changed in place: Return or leaving it changes the entry in
//! the file as it is in memory, Esc puts it back; Save writes the file. A blank value takes the
//! field out.

use super::super::detail::{AUTHORS, LABEL_W, all_authors, value_cell, with_error, with_more};
use super::super::{FieldEdit, blank, detail_fields};
use super::{Doc, TABLE, change, commit, doc, doc_mut, find};
use crate::app::App;
use crate::own_menu::{At, Item as MenuItem, Rows};
use crate::tokens;
use lanti_library::Entry;
use reader_i18n::t;
use rune::{El, ScrollSpec, TextEdit, Tx, col, el, icon, row, text, text_input};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit, ScrollBar};
use rune_theme_opencode::icons as ic;

/// The citation key, among the fields.
pub const KEY: &str = ".key";
const KIND: &str = "file-kind";
const ADD: &str = "file-add-field";
/// Fields offered when an entry hasn't got them; any other is typed.
const USUAL: [&str; 16] = ["author", "title", "year", "journal", "booktitle", "publisher", "volume", "number", "pages", "editor", "doi", "url", "isbn", "keywords", "abstract", "note"];

/// A field as the file has it, its LaTeX and all: only what is changed is written, so an accent
/// spelled `{\"u}` is shown that way too, and stays.
fn source(e: &Entry, field: &str) -> String {
    if field == KEY { e.key.clone() } else { e.get(field).map(|v| v.latex().into_owned()).unwrap_or_default() }
}

/// A field's name, as the library's details have it.
pub fn field_label(name: &str) -> String {
    if name == "title" { t::library_col_title().to_string() } else { detail_fields::name(name).into_owned() }
}

/// A value that reads from the left in Arabic too, as its parts would change places: a DOI, pages.
pub fn code(field: &str, words: El) -> El {
    let code = matches!(field, KEY | "doi" | "url" | "eprint" | "pages" | "number" | "volume" | "date" | "isbn" | "issn" | "crossref" | "xref" | "file");
    match crate::i18n::direction() {
        rune::Direction::Rtl if code => words.dir(rune::Direction::Ltr).align(rune::Align::End),
        _ => words,
    }
}

fn field_key(field: &str) -> String {
    format!("file-field-{field}")
}

pub fn panel(s: &App, d: &Doc, k: &Kit, dark: bool) -> El {
    let tk = tokens::tokens(dark);
    let c = &k.c;
    let pane = col().key("file-detail").role("complementary").label(t::library_details()).w(s.library.panes.detail).h_full().min_h(0.0).fill(tk.bg_surface).border_sides([0.0, 0.0, 0.0, 1.0], tk.border_weak);
    let many = d.targets().len();
    let Some((at, e)) = d.selected().and_then(|i| Some((i, d.file()?.entries.get(i)?))) else {
        let words = if many > 1 { t::library_items(many as u64) } else { t::library_select_item().to_string() };
        return pane.child(col().w_full().grow(1.0).center().px(24.0).child(text(words).font(k.ty.ui).color(c.text_faint).wrap().align(rune::Align::Center)));
    };
    let body = col().key(format!("file-entry-{at}")).w_full().px(16.0).py(16.0).gap(16.0).children(here(d, at, k)).child(col().key("file-values").w_full().gap(4.0).child(fields(d, at, e, k)).children(pending(d, k))).child(add(d, k));
    pane.child(col().key("file-detail-scroll").w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::default()).child(body).scroll_bar(k))
}

/// It is in the project shown: a way to it.
fn here(d: &Doc, at: usize, k: &Kit) -> Option<El> {
    let dir = d.here.get(at)?.clone()?;
    let c = &k.c;
    let show = Button::new(t::library_file_show_there()).variant(ButtonVariant::Ghost).control_size(ControlSize::Small).on_press(move |s: &mut App, tx: &mut Tx| super::show_there(s, &dir, tx)).build(k).key("file-show-there");
    Some(row().key("file-here").w_full().gap(6.0).center_y().child(icon(&ic::CHECK_SMALL, 14.0).color(c.icon_muted)).child(text(t::library_file_here().to_string()).font(k.ty.small).color(c.text_muted).wrap().grow(1.0).shrink().min_w(0.0)).child(show))
}

fn pair(field: Option<&str>, label: String, value: El, k: &Kit) -> El {
    let words = text(label).font(k.ty.ui).color(k.c.text_muted).wrap_anywhere().w(LABEL_W).py(4.0);
    let line = row().w_full().gap(12.0).items_start().child(words).child(col().grow(1.0).shrink().min_w(0.0).child(value));
    let Some(name) = field.map(str::to_string) else { return line };
    line.key(format!("file-row-{name}")).on_secondary_press(move |s: &mut App, p: rune::PointerPress, _tx: &mut Tx| field_menu(s, name.clone(), p.into()))
}

fn fields(d: &Doc, at: usize, e: &Entry, k: &Kit) -> El {
    let kind = pair(None, t::library_col_item_type().to_string(), kind(e, k), k);
    let key = pair(None, t::library_citation_key().to_string(), value(d, KEY, t::library_citation_key().to_string(), source(e, KEY), k), k);
    let rest = e.fields.iter().map(|f| {
        let (label, mut shown, mut more) = (field_label(&f.name), source(e, &f.name), None);
        if f.name == "author" && d.all_authors != Some(at) && d.field.as_ref().is_none_or(|f| f.field != "author") {
            let names = lanti_library::names::split(&shown);
            if names.len() > AUTHORS {
                let n = names.len();
                shown = names.into_iter().take(AUTHORS).collect::<Vec<_>>().join(" and ");
                more = Some(all_authors(n, k).on_press(move |s: &mut App| {
                    if let Some(d) = doc_mut(s) {
                        d.all_authors = Some(at);
                    }
                }));
            }
        }
        pair(Some(&f.name), label.clone(), with_more(value(d, &f.name, label, shown, k), more), k)
    });
    col().key("file-fields").w_full().gap(4.0).child(key).child(kind).children(rest)
}

fn kind(e: &Entry, k: &Kit) -> El {
    let words = blank::name(&e.kind).into_owned();
    let now = e.kind.clone();
    let value = text(words.clone()).font(k.ty.ui).color(k.c.text_base).wrap().grow(1.0).shrink().min_w(0.0);
    value_cell(KIND, t::library_col_item_type(), words, value, k.ty.ui, k)
        .on_press(move |s: &mut App| {
            if !commit(s) {
                return;
            }
            crate::own_menu::open(s, t::library_col_item_type(), blank::kinds(Some(&now)).done(), At::Under(KIND.into()), |s, picked, _| {
                let Some((id, at)) = doc(s).and_then(|d| Some((d.id, d.selected()?))) else { return };
                if let Err(why) = change(s, id, |f| f.with_kind(at, picked)) {
                    super::failed(s, t::library_couldnt_save().to_string(), why);
                }
            });
        })
}

/// A field's value, and its editor once pressed.
fn value(d: &Doc, field: &str, label: String, shown: String, k: &Kit) -> El {
    let c = &k.c;
    let font = if matches!(field, KEY | "doi" | "url") { k.ty.mono } else { k.ty.ui };
    if let Some(f) = d.field.as_ref().filter(|f| f.field == field && Doc::row(&f.item) == d.selected()) {
        let input = text_input(&f.edit, font).key(field_key(field));
        let input = if field == KEY { input.single_line() } else { input };
        let input = editor(input.label(label), f.error.is_some(), k)
            .on_edit(|s: &mut App| editing(s, |d| d.field.as_mut()))
            .on_submit(|s: &mut App, tx: &mut Tx| {
                if commit(s) {
                    tx.focus(TABLE, false);
                }
            })
            .on_input_key(|s: &mut App, ev: &rune::KeyEvent, tx: &mut Tx| match ev.key {
                rune::Key::Tab if !ev.mods.cmd && !ev.mods.alt && !ev.mods.ctrl => next(s, ev.mods.shift, tx),
                rune::Key::Escape => {
                    if let Some(d) = doc_mut(s) {
                        d.field = None;
                    }
                    tx.focus(TABLE, false);
                    true
                }
                _ => false,
            });
        let own = field.to_string();
        let input = input.on_focus_change(move |s: &mut App, on: bool, _tx: &mut Tx| {
            // Tab may have opened the next one already.
            if !on && doc(s).and_then(|d| d.field.as_ref()).is_some_and(|f| f.field == own) {
                commit(s);
            }
        });
        return with_error(input, "file-field-error", f.error.as_ref(), k).ml(-6.0);
    }
    let spoken = if shown.is_empty() { t::library_field_empty().to_string() } else { shown.clone() };
    let words = code(field, text(shown).font(font).color(c.text_base).wrap_anywhere()).grow(1.0).shrink().min_w(0.0);
    let name = field.to_string();
    value_cell(format!("file-v-{field}"), &label, spoken, words, font, k).on_press(move |s: &mut App, tx: &mut Tx| start(s, &name, tx))
}

fn editor(input: El, wrong: bool, k: &Kit) -> El {
    let c = &k.c;
    input.wrap_anywhere().w_full().px(6.0).py(3.0).radius(k.radius.md).fill(c.bg_base).border(1.0, if wrong { c.danger.fg } else { c.border_focus }).color(c.text_base).caret(c.text_base, k.selection())
}

/// The editor's text; the library's search field stands in for the frame after it has gone.
fn editing(s: &mut App, which: fn(&mut Doc) -> Option<&mut FieldEdit>) -> &mut TextEdit {
    let at = super::shown_id(s).and_then(|id| s.library.files.open.iter().position(|d| d.id == id));
    let library = &mut s.library;
    match at.and_then(|i| library.files.open.get_mut(i)).and_then(which) {
        Some(f) => &mut f.edit,
        None => &mut library.search,
    }
}

fn start(s: &mut App, field: &str, tx: &mut Tx) {
    if !commit(s) {
        return;
    }
    let Some(d) = doc_mut(s) else { return };
    let Some((at, e)) = d.selected().and_then(|i| Some((i, d.file()?.entries.get(i)?))) else { return };
    let words = source(e, field);
    let mut edit = TextEdit::new(&words);
    edit.set_selection(0, words.len());
    d.field = Some(FieldEdit { item: Doc::row_id(at), field: field.to_string(), edit, error: None });
    tx.focus_when_shown(field_key(field), false);
}

/// Tab: the field written, and the one after it (`back`: before) opened. False at either end.
fn next(s: &mut App, back: bool, tx: &mut Tx) -> bool {
    let Some(d) = doc(s) else { return false };
    let Some(now) = d.field.as_ref().map(|f| f.field.as_str()) else { return false };
    let Some(e) = d.selected().and_then(|i| d.file()?.entries.get(i)) else { return false };
    let all: Vec<&str> = std::iter::once(KEY).chain(e.fields.iter().map(|f| f.name.as_str())).collect();
    let Some(at) = all.iter().position(|n| *n == now) else { return false };
    let to = if back { at.checked_sub(1) } else { Some(at + 1) };
    let Some(to) = to.and_then(|i| all.get(i)).map(ToString::to_string) else { return false };
    if commit(s) {
        start(s, &to, tx);
    }
    true
}

/// What is being typed in tab `id` goes into the entry. False, with why under it, when it can't.
pub fn commit_in(s: &mut App, id: u64) -> bool {
    let Some(d) = find(s, id) else { return true };
    d.adding = None;
    let Some(f) = &d.field else { return true };
    let (field, typed) = (f.field.clone(), f.edit.text.trim().to_string());
    let Some((at, e)) = Doc::row(&f.item).and_then(|i| Some((i, d.file()?.entries.get(i)?))) else {
        d.field = None;
        return true;
    };
    let was = source(e, &field);
    let has = e.get(&field).is_some();
    let done = match () {
        // Typed text is taken without the blanks around it: those the file has aren't a change.
        () if typed == was.trim() => Ok(()),
        () if field == KEY && !lanti_library::key::is_valid(&typed) => Err(super::super::why::not_a_key(&typed)),
        () if field == KEY => change(s, id, |f| f.rekeyed(&[(at, typed)])),
        () if typed.is_empty() && has => change(s, id, |f| f.without_field(at, &field)),
        () if typed.is_empty() => Ok(()),
        () => change(s, id, |f| f.with_field(at, &field, &typed)),
    };
    let Some(d) = find(s, id) else { return true };
    match done {
        Ok(()) => {
            d.field = None;
            true
        }
        Err(why) => {
            if let Some(f) = &mut d.field {
                f.error = Some(why);
            }
            false
        }
    }
}

fn field_menu(s: &mut App, field: String, at: At) {
    if !commit(s) {
        return;
    }
    let rows = Rows::new().item(MenuItem::new("remove", t::library_file_remove_field(field_label(&field))).icon(&ic::TRASH)).done();
    crate::own_menu::open(s, field_label(&field), rows, at, move |s, _, _| {
        let Some((id, at)) = doc(s).and_then(|d| Some((d.id, d.selected()?))) else { return };
        if let Err(why) = change(s, id, |f| f.without_field(at, &field)) {
            super::failed(s, t::library_couldnt_save().to_string(), why);
        }
    });
}

/// Add field: the usual ones it hasn't got, or any name typed.
fn add(d: &Doc, k: &Kit) -> El {
    let Some(f) = &d.adding else {
        let button = Button::new(t::library_file_add_field()).variant(ButtonVariant::GhostMuted).control_size(ControlSize::Small).icon(&ic::PLUS_SMALL).on_press(|s: &mut App, _: &mut Tx| add_menu(s)).build(k).key(ADD);
        return row().w_full().child(button).child(el().grow(1.0));
    };
    let input = editor(text_input(&f.edit, k.ty.ui).key(field_key(".new")).single_line().label(t::library_file_field_name()).placeholder(t::library_file_field_name().to_string(), k.c.text_faint), f.error.is_some(), k)
        .on_edit(|s: &mut App| editing(s, |d| d.adding.as_mut()))
        .on_submit(|s: &mut App, tx: &mut Tx| {
            let Some(name) = doc(s).and_then(|d| d.adding.as_ref()).map(|f| f.edit.text.trim().to_ascii_lowercase()) else { return };
            if name.starts_with(|c: char| c.is_ascii_alphabetic()) && name.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_')) {
                start(s, &name, tx);
            } else if let Some(f) = doc_mut(s).and_then(|d| d.adding.as_mut()) {
                f.error = Some(t::library_file_field_name_wrong().to_string());
            }
        })
        .on_input_key(|s: &mut App, ev: &rune::KeyEvent, tx: &mut Tx| {
            if ev.key != rune::Key::Escape {
                return false;
            }
            if let Some(d) = doc_mut(s) {
                d.adding = None;
            }
            tx.focus(TABLE, false);
            true
        });
    with_error(input, "file-field-error", f.error.as_ref(), k)
}

/// The field just named, before it has a value: it is in the file once something is typed.
fn pending(d: &Doc, k: &Kit) -> Option<El> {
    let (f, e) = (d.field.as_ref()?, d.selected().and_then(|i| d.file()?.entries.get(i))?);
    let new = f.field != KEY && e.get(&f.field).is_none();
    new.then(|| pair(None, field_label(&f.field), value(d, &f.field, field_label(&f.field), String::new(), k), k))
}

fn add_menu(s: &mut App) {
    if !commit(s) {
        return;
    }
    let Some(d) = doc(s) else { return };
    let Some(e) = d.selected().and_then(|i| d.file()?.entries.get(i)) else { return };
    let rows = USUAL.into_iter().filter(|n| e.get(n).is_none()).fold(Rows::new(), |r, n| r.item(MenuItem::new(n, field_label(n))));
    let rows = rows.group().item(MenuItem::new(".other", t::library_file_other_field())).done();
    crate::own_menu::open(s, t::library_file_add_field(), rows, At::Under(ADD.into()), |s, picked, tx| {
        if picked != ".other" {
            return start(s, picked, tx);
        }
        if let Some(d) = doc_mut(s) {
            d.adding = Some(FieldEdit { item: String::new(), field: String::new(), edit: TextEdit::new(""), error: None });
            tx.focus_when_shown(field_key(".new"), false);
        }
    });
}
