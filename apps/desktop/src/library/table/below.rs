//! The rows below an item (`tree` has which there are): how a file, a note and an annotation look
//! there, and what the keys, a double click and a right click do with one. What acts on items asks
//! `targets`, which knows items alone: with only such rows selected it stands down.

use super::tree::{self, Under};
use super::{CELL_PAD, columns, items, rows};
use crate::app::App;
use crate::library::annotations::list;
use crate::library::parts::{self, Part, What};
use crate::library::{clip, icons, item_type, table};
use crate::own_menu::At;
use crate::tokens;
use lanti_library::Annotation;
use lanti_library::columns::{Column, Date};
use lanti_library::contents::last_part;
use reader_i18n::t;
use rune::{Color, El, Icon, Tx, el, icon, row, text};
use rune_kit::{Cell, Kit, TableRowNesting};
use std::path::Path;

/// How far in each level is: its icons are below the words of the row it is under.
pub const INDENT: f32 = item_type::MARK + 8.0;
/// What the table puts before a cell that nests: its chevron's place, and the gap after it.
pub const CHEVRON_W: f32 = 16.0 + 4.0;
/// Where an item's row has its unread dot: the icons are as far from the chevrons in every row.
const LEAD: f32 = 6.0 + 4.0;

/// How row `i` nests; `wide`, an annotation goes over every column.
pub fn nesting(s: &App, i: usize, wide: bool) -> TableRowNesting {
    let first = rows::pending(s).len();
    i.checked_sub(first).map_or_else(|| TableRowNesting::leaf(0), |i| tree::nesting(&s.library, i, first, wide))
}

// ---- How they look ----

/// Row `n` below `under` in the column `col`; an annotation has `room` points for its words.
pub fn cell(under: &Under, n: usize, col: &str, room: f32, k: &Kit, dark: bool) -> Cell {
    let tk = tokens::tokens(dark);
    let Some(what) = under.what(n) else { return Cell::text("") };
    let stamp = match what {
        What::Mark(_, a) => return if col == "title" { mark(a, room, k, dark) } else { Cell::text("") },
        What::File(f) if col == "title" => {
            let (ink, faint) = if f.on_disk { (tk.text, tk.text_muted) } else { (tk.text_faint, tk.text_faint) };
            let name = last_part(&f.name);
            let words = text(name.to_string()).font(k.ty.ui).color(ink).truncate().help_when_truncated(name.to_string()).shrink().min_w(0.0);
            let gone = (!f.on_disk).then(t::library_not_on_disk);
            let label = gone.map_or_else(|| name.to_string(), |gone| t::library_label_with_state(name, gone));
            return Cell::el(line(parts::file_icon(f), faint).child(words).children(gone.map(|gone| text(gone).font(k.ty.small).color(tk.text_faint)))).label(label);
        }
        What::Note(note) if col == "title" => {
            // The words are the note's first; its file's name on hover.
            let words = text(note.title.clone()).font(k.ty.ui).color(tk.text).truncate().help(note.name.clone()).shrink().min_w(0.0);
            return Cell::el(line(&icons::NOTE, tk.text_muted).child(words)).label(note.title.clone());
        }
        What::File(f) if col == Column::Annotations.id() && !f.annotations.is_empty() => return Cell::text(f.annotations.len().to_string()).color(tk.text_muted),
        What::File(f) => f.stamp,
        What::Note(note) => note.stamp,
    };
    let secs = match Column::from_id(col) {
        Some(Column::Added) => stamp.added,
        Some(Column::Modified) => stamp.modified,
        _ => None,
    };
    Cell::text(secs.and_then(Date::local).map_or_default(Date::text)).color(tk.text_muted)
}

fn line(mark: &'static Icon, ink: Color) -> El {
    row().gap(8.0).center_y().w_full().shrink().min_w(0.0).pl(LEAD).child(icon(mark, item_type::MARK).color(ink))
}

/// An annotation: its icon in its colour, the words it is on, what was written about them, its page.
fn mark(a: &Annotation, room: f32, k: &Kit, dark: bool) -> Cell {
    let tk = tokens::tokens(dark);
    let word = list::word(a);
    let page = t::page_n(parts::page(a) as u64 + 1);
    let (quote, comment) = (parts::quote(a).map(parts::line), parts::comment(a).map(parts::line));
    let small = k.ty.small.features(crate::chrome::TNUM);
    let quote = quote.map(|q| {
        let font = if parts::slants(&q) { k.ty.ui.italic() } else { k.ty.ui };
        (t::library_quoted(&q), font)
    });
    let gone = a.unlocated().then(t::library_annotation_unlocated);
    // The comment is what the person wrote: beside a long quote it keeps two fifths of the line.
    let ends = 8.0 + [Some(page.as_str()), gone].into_iter().flatten().map(|w| columns::measure(w, small) + 8.0).sum::<f32>();
    let left = (room - LEAD - item_type::MARK - 8.0 - ends).max(0.0);
    let taken = quote.as_ref().map_or(0.0, |(q, font)| columns::measure(q, *font) + 8.0);
    let most = (left - taken).max(left * 0.4);
    let bare = (quote.is_none() && comment.is_none()).then_some(word);
    let mut e = line(parts::mark_icon(a), parts::mark_ink(a, dark))
        .max_w(room)
        .children(quote.map(|(q, font)| text(q).font(font).color(tk.text).truncate().shrink().min_w(0.0)))
        .children(comment.map(|c| text(c).font(k.ty.ui).color(tk.text_muted).truncate().max_w(most)))
        .children(bare.map(|w| text(w).font(k.ty.ui).color(tk.text_muted)));
    if let Some(gone) = gone {
        e = e.child(text(gone).font(small).color(k.c.danger.fg));
    }
    Cell::el(e.child(el().grow(1.0)).child(text(page).font(small).color(tk.text_faint))).label(parts::label(a))
}

/// How much room the words of an annotation have in the table, `table_w` wide: `wide`, all of it but
/// what comes before them, so that the page is in view however wide the columns are together.
pub fn room(s: &App, wide: bool, table_w: f32) -> f32 {
    let of = if wide { table_w } else { s.library.table.laid_out_width("title").unwrap_or(table_w) };
    (of - 2.0 * CELL_PAD - 2.0 * INDENT - CHEVRON_W).max(0.0)
}

/// Row `n` below `under`: what is dropped on it goes to the item, as on the item's own row.
pub fn row_el(s: &App, under: &Under, n: usize, e: El, dark: bool) -> El {
    let id = under.id(n).to_string();
    let e = table::filled(e, s.library.table.is_selected(&id), dark);
    let item = s.library.data.as_ref().and_then(|d| Some(&d.lib.items[*d.by_id.get(&under.id)?]));
    let e = if item.is_some_and(|item| clip::dims(s, item)) { e.opacity(items::CUT) } else { e };
    items::takes_files(e, under.id.clone()).on_secondary_press(move |s: &mut App, p: rune::PointerPress, _tx: &mut Tx| open_menu(s, &id, p.into()))
}

// ---- What is done with them ----

/// The chevron of row `id`, or Right and Left on it. What closes over the row the keys are on has
/// them itself.
pub fn toggle(s: &mut App, id: &str, open: bool) {
    let st = &mut s.library;
    let Some(d) = &st.data else { return };
    let at = match st.tree.find(id) {
        Some((under, n, _)) => match under.what(n) {
            Some(What::File(f)) => (under.dir.clone(), Some(f.name.clone())),
            _ => return,
        },
        None => match d.by_id.get(id) {
            Some(&i) => (d.lib.items[i].dir.clone(), None),
            None => return,
        },
    };
    let (dir, file) = at;
    let root = d.lib.project.root.clone();
    st.tree.set(&root, &dir, file.as_deref(), open);
    if !open && st.table.cursor().is_some_and(|c| tree::is_under(c, id)) {
        st.table.reset_selection();
        st.table.select(id.to_string());
    }
    st.lay_below();
}

/// The row below an item that the keys are on, while it shows.
pub fn at_cursor(s: &App) -> Option<(&Under, usize)> {
    let (under, n, _) = s.library.tree.find(s.library.table.cursor()?)?;
    Some((under, n))
}

/// The file or note `name` of the item in `dir` selected, the item open for it, so that the details
/// are its own.
pub fn go_to(s: &mut App, dir: &Path, name: &str, tx: &mut Tx) {
    let st = &mut s.library;
    let Some(d) = &st.data else { return };
    let Some(ix) = d.at(dir) else { return };
    let (root, id) = (d.lib.project.root.clone(), tree::below(&d.ids[ix], name));
    st.tree.set(&root, dir, None, true);
    st.lay_below();
    if s.library.tree.find(&id).is_some() {
        table::go_to(&mut s.library.table, id, tx);
        rows::selected(s);
    }
}

/// Return, or a double click, on the row `id`.
pub fn open(s: &mut App, id: &str, tx: &mut Tx) {
    if let Some(part) = s.library.tree.find(id).and_then(|(under, n, _)| under.part(n)) {
        parts::open(s, &part, tx);
    }
}

/// Those selected, as the list has them; none while an item is selected too, which the commands are
/// about then.
pub fn selected(s: &App) -> Vec<(&Under, usize)> {
    let st = &s.library;
    if !crate::library::targets(s).is_empty() {
        return Vec::new();
    }
    let mut found: Vec<_> = st.table.selected().filter_map(|id| st.tree.find(id)).collect();
    found.sort_unstable_by_key(|(.., at)| *at);
    found.into_iter().map(|(under, n, _)| (&**under, n)).collect()
}

/// ⌘C with only such rows selected.
pub fn copy(s: &mut App, tx: &mut Tx) {
    let parts: Vec<Part> = selected(s).into_iter().filter_map(|(under, n)| under.part(n)).collect();
    if !parts.is_empty() {
        parts::copy(s, &parts, tx);
    }
}

/// The menu of the row `id`, at the pointer, or of all of those selected, when it is one of them.
fn open_menu(s: &mut App, id: &str, at: At) {
    let st = &mut s.library;
    if !st.table.is_selected(id) {
        st.table.reset_selection();
        st.table.select(id.to_string());
        rows::selected(s);
    }
    let all: Vec<Part> = selected(s).into_iter().filter_map(|(under, n)| under.part(n)).collect();
    // Selected with items, which ⌘C is about: the menu is of this one alone.
    let keys = !all.is_empty();
    let parts = if keys { all } else { s.library.tree.find(id).and_then(|(under, n, _)| under.part(n)).into_iter().collect() };
    if !parts.is_empty() {
        parts::menu(s, parts, at, keys);
    }
}
