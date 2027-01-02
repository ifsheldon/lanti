//! The notes sidebar on a library attachment (spec 5.1, 15): the item's annotations from its
//! file, every kind, in page order, with who made each when it says; the PDF's own after them on
//! their page, marked and read-only; one that couldn't be found again in a new version of the
//! file listed as unlocated and not drawn (spec 5: a person confirms, nothing is guessed). Picked
//! to go to it; its comment edited and it deleted in place; filtered by name once more than one
//! name made them. The same sidebar as the notes list (`edit::notes`), its look and its search
//! field, with rows of the file's.

use crate::library::annotations;
use crate::library::field_editor::{self, Typed};
use super::Own;
use crate::app::App;
use crate::edit::notes;
use crate::palette::folded;
use reader_i18n::t;
use lanti_library::color::Shade;
use lanti_library::{Annotation, Json, MarkKind, look};
use lanti_library_pdf::markup::fractions;
use rune::{El, GrowthSpec, Key, KeyEvent, ScrollSpec, SurfaceFit, TextEdit, TextStyle, Tx, col, el, row, text, text_input};
use rune_kit::{Button, ButtonVariant, ControlSize, IconButton, IconButtonVariant, Kit, ScrollBar, ScrollBarStyle};
use reader_ops::pdf::Ref;
use rune_theme_opencode::icons as ic;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

/// A row: one of the file's annotations, with its page, or one of the PDF's own.
enum Row<'a> {
    File(&'a Annotation, usize),
    Pdf(&'a Own),
}

fn field<'a>(a: &'a Annotation, k: &str) -> Option<&'a str> {
    a.get(k).and_then(Json::as_str)
}

impl Row<'_> {
    fn page(&self) -> usize {
        match self {
            Row::File(_, page) => *page,
            Row::Pdf(o) => o.page,
        }
    }
    fn by(&self) -> Option<&str> {
        match self {
            Row::File(a, _) => field(a, "by"),
            Row::Pdf(o) => o.annot.author.as_deref(),
        }
    }
    fn quote(&self) -> Option<&str> {
        match self {
            Row::File(a, _) => field(a, "quote"),
            Row::Pdf(o) => o.quote.as_deref(),
        }
    }
    fn comment(&self) -> Option<&str> {
        match self {
            Row::File(a, _) => field(a, "comment"),
            Row::Pdf(o) => o.annot.contents.as_deref(),
        }
    }
    fn key(&self) -> String {
        match self {
            Row::File(a, _) => format!("la-{}", a.id().unwrap_or("")),
            Row::Pdf(o) => format!("la-pdf-{}-{}", o.page, o.annot.index),
        }
    }
}

/// The kind in words; one this version doesn't know (a stamp, a video) goes for a note.
fn kind(k: Option<MarkKind>) -> &'static str {
    match k {
        Some(MarkKind::Highlight) => t::markup_highlight(),
        Some(MarkKind::Underline) => t::markup_underline(),
        Some(MarkKind::Squiggly) => t::markup_squiggly(),
        Some(MarkKind::StrikeOut) => t::markup_strike_through(),
        Some(MarkKind::Ink) => t::sign_ink(),
        Some(MarkKind::Square) => t::markup_rectangle(),
        Some(MarkKind::Circle) => t::markup_ellipse(),
        Some(MarkKind::Line) => t::markup_line(),
        Some(MarkKind::Polygon) => t::markup_polygon(),
        Some(MarkKind::PolyLine) => t::markup_polyline(),
        Some(MarkKind::Caret) => t::markup_caret(),
        Some(MarkKind::FreeText) => t::markup_text_box(),
        Some(MarkKind::Note) | None => t::markup_note(),
    }
}

/// The colour's dot, as the swatches show it.
fn dot(a: &Annotation, k: &Kit) -> Option<El> {
    let c = crate::mark_color::dot(fractions(look::color(a, "color")?), look::shade(a) == Shade::Light);
    notes::dot(Some([c.r, c.g, c.b]), k)
}

/// A line with an arrow's head is an arrow.
pub(in crate::library) fn is_arrow(a: &Annotation) -> bool {
    let head = |v: &Json| v.as_str().is_some_and(|e| e.ends_with("arrow"));
    a.kind() == Some(MarkKind::Line) && a.get("ends").and_then(Json::as_array).is_some_and(|e| e.iter().any(head))
}

pub(in crate::library) fn word(a: &Annotation) -> &'static str {
    match a.get("measure").and_then(|m| m.get("kind")).and_then(Json::as_str) {
        Some("length") => t::measure_length(),
        Some("perimeter") => t::measure_perimeter(),
        Some("area") => t::measure_area(),
        Some("count") => t::measure_count(),
        _ if is_arrow(a) => t::markup_arrow(),
        _ => kind(a.kind()),
    }
}

/// A line of the list: a page's name above its annotations, or one of them by its place in the
/// file's or the PDF's.
#[derive(Clone, Copy)]
enum Line {
    Page(usize),
    File(usize),
    Pdf(usize),
}

/// The page each of a book's marks is on ([`annotations::book::pages`]); a PDF's say it themselves.
type Pages = Option<Rc<HashMap<String, usize>>>;

fn page_of(a: &Annotation, pages: &Pages) -> usize {
    match pages {
        Some(pages) => a.id().and_then(|id| pages.get(id)).copied().unwrap_or(0),
        None => usize::try_from(a.page().unwrap_or(1).saturating_sub(1)).unwrap_or(usize::MAX),
    }
}

impl Line {
    fn row<'a>(self, list: &'a [Annotation], own: &'a [Own], pages: &Pages) -> Option<Row<'a>> {
        match self {
            Line::Page(_) => None,
            Line::File(n) => list.get(n).map(|a| Row::File(a, page_of(a, pages))),
            Line::Pdf(n) => own.get(n).map(Row::Pdf),
        }
    }
}

/// The lines the list shows: by page, the file's annotations first (in its order), then the PDF's
/// own; the search and the name filter applied.
fn lines(s: &App, list: &[Annotation], own: &[Own], pages: &Pages, filter: Option<&str>) -> Vec<Line> {
    let query = folded(s.edit.nt.query.text.trim());
    let shows = |r: &Row| filter.is_none_or(|f| r.by() == Some(f)) && (query.is_empty() || [r.quote(), r.comment(), r.by()].into_iter().flatten().any(|w| folded(w).contains(&query)));
    let all = (0..list.len()).map(Line::File).chain((0..own.len()).map(Line::Pdf));
    let mut rows: Vec<(usize, Line)> = all.filter_map(|l| l.row(list, own, pages).filter(shows).map(|r| (r.page(), l))).collect();
    rows.sort_by_key(|(page, l)| (*page, matches!(l, Line::Pdf(_))));
    let mut out = Vec::with_capacity(rows.len());
    let mut last = None;
    for (page, l) in rows {
        if last.replace(page) != Some(page) {
            out.push(Line::Page(page));
        }
        out.push(l);
    }
    out
}

/// The lines and what they are of, as the list was made: its rows are built later, as they come
/// into view.
struct Shown {
    lines: Vec<Line>,
    list: Rc<[Annotation]>,
    own: Arc<[Own]>,
    pages: Pages,
    drawn: HashMap<Rc<str>, (usize, Ref)>,
}

impl Shown {
    fn key(&self, n: usize) -> String {
        match self.lines.get(n) {
            Some(Line::Page(page)) => format!("notes-p{page}"),
            l => l.and_then(|l| l.row(&self.list, &self.own, &self.pages)).map_or_else(String::new, |r| r.key()),
        }
    }
}

/// About a row's height, until it has been shown.
const ROW_H: f32 = 60.0;

/// The names annotations were made by, each once, in order of appearance.
fn names<'a>(list: &'a [Annotation], own: &'a [Own]) -> Vec<&'a str> {
    let mut out: Vec<&str> = Vec::new();
    for n in list.iter().filter_map(|a| field(a, "by")).chain(own.iter().filter_map(|o| o.annot.author.as_deref())) {
        if !out.contains(&n) {
            out.push(n);
        }
    }
    out
}

fn tab_mode(s: &mut App) -> Option<&mut annotations::Mode> {
    let i = s.active;
    s.tabs.get_mut(i)?.edit.library.as_mut()
}

/// Go to a row's annotation: a drawn one picked, as a click on it would; one not drawn
/// (unlocated) or the PDF's own shown at its page without being picked.
pub(in crate::library) fn go(s: &mut App, id: Option<String>, page: usize, top: Option<f32>) {
    let i = s.active;
    commit(s, i);
    if let Some((page, r)) = id.as_deref().and_then(|id| annotations::drawn_as(s, i, id))
        && let Some(index) = s.tabs[i].edit.editor.as_ref().and_then(|e| reader_ops::edit::annots::place(&e.doc, page, r))
    {
        notes::select(s, page, index);
        return;
    }
    s.edit.mk.picked = None;
    let (viewport, scale) = (s.viewport, s.scale);
    if let Some(tab) = s.tab_mut() {
        tab.view.go_to(page, top, viewport, scale);
    }
    crate::tiles::sync(s);
    s.mark_dirty();
}

/// A comment being typed. Each tab has its own, beside the annotation it belongs to: a tab can stop
/// showing without its field hearing of it (Ctrl+Tab), and the words must not land on whatever
/// shows then.
pub struct Typing {
    id: String,
    typed: Typed,
}

impl Typing {
    pub fn composing(&self) -> bool {
        self.typed.edit.is_composing()
    }
}

fn start_edit(s: &mut App, id: String, words: String) {
    commit(s, s.active);
    // One that couldn't be written keeps its field, with its words.
    if let Some(m) = tab_mode(s).filter(|m| m.typing.is_none()) {
        m.typing = Some(Typing { id, typed: Typed::new(words) });
    }
    notes::focus_field(s);
}

/// The words being typed in the tab showing.
fn being_typed(s: &mut App) -> Option<&mut Typed> {
    tab_mode(s)?.typing.as_mut().map(|t| &mut t.typed)
}

/// The comment being typed in tab `i`, written. False when it can't be, with why said: the field
/// keeps the words.
fn commit(s: &mut App, i: usize) -> bool {
    let Some(m) = s.tabs.get_mut(i).and_then(|t| t.edit.library.as_mut()) else { return true };
    let Some(mut t) = m.typing.take() else { return true };
    if !t.typed.changed() || annotations::set_comment(s, i, &t.id, &t.typed.edit.text) {
        return true;
    }
    // Said over the page, as every failure of an annotation's is.
    t.typed.fail(s.edit.error.clone().unwrap_or_default());
    if let Some(m) = s.tabs.get_mut(i).and_then(|t| t.edit.library.as_mut()) {
        if m.shown.error.is_some() || m.shown.list.iter().any(|a| a.id() == Some(t.id.as_str())) {
            m.typing = Some(t);
        } else {
            // Deleted by someone else meanwhile: there is nothing left for the words to belong to.
            annotations::give_back(s, t.typed.words());
        }
    }
    false
}

/// [`commit`], before tab `i` closes or goes on as a copy: false to stay. Words that couldn't be written keep it open
/// once, for the person to see why and copy them; asked again with the same words, it goes.
pub fn leave(s: &mut App, i: usize) -> bool {
    if commit(s, i) {
        return true;
    }
    let Some(t) = s.tabs.get_mut(i).and_then(|t| t.edit.library.as_mut()?.typing.as_mut()) else { return false };
    if t.typed.may_go() {
        return true;
    }
    s.edit.nt.open = true;
    s.activate(i);
    false
}

/// The comment being typed in tab `i` couldn't be written, and why was said.
fn refused(s: &App, i: usize) -> bool {
    s.tabs.get(i).and_then(|t| t.edit.library.as_ref()?.typing.as_ref()).is_some_and(|t| t.typed.error().is_some())
}

/// What is typed in every tab, written. What can't be stays in its field, which stays with its tab:
/// behind another tab it isn't tried again, or what went wrong is said over a paper it isn't about.
pub fn commit_all(s: &mut App) {
    crate::library::catch_up(s);
    for i in 0..s.tabs.len() {
        if i == s.active || !refused(s, i) {
            commit(s, i);
        }
    }
}

/// [`leave`] for every tab, before the window closes.
pub fn leave_all(s: &mut App) -> bool {
    (0..s.tabs.len()).all(|i| leave(s, i))
}

/// A comment is typed and not written yet.
#[cfg(any(test, feature = "updates"))]
pub fn has_uncommitted(s: &App) -> bool {
    s.tabs.iter().filter_map(|t| t.edit.library.as_ref()?.typing.as_ref()).any(|t| t.typed.changed())
}

/// Once a frame: a comment being typed whose field no longer shows (another tab, the library, the
/// list put away) is written. One that couldn't be waits there for the tab to show again.
pub fn poll(s: &mut App) -> bool {
    let away = crate::library::home(s) || !s.edit.nt.open;
    let mut changed = false;
    for i in 0..s.tabs.len() {
        let typing = s.tabs[i].edit.library.as_ref().is_some_and(|m| m.typing.is_some());
        if (away || i != s.active) && typing && !refused(s, i) {
            commit(s, i);
            changed = true;
        }
    }
    changed
}

/// `drawn`: what [`annotations::drawn_all`] gives for the tab, worked out once for the list.
fn row_el(s: &App, r: &Row, drawn: &HashMap<Rc<str>, (usize, Ref)>, k: &Kit) -> El {
    let c = &k.c;
    let (page, key) = (r.page(), r.key());
    let id = match r {
        Row::File(a, _) => a.id().map(str::to_string),
        Row::Pdf(_) => None,
    };
    let mode = annotations::mode(s, s.active);
    let typing = mode.and_then(|m| m.typing.as_ref()).filter(|t| id.as_ref() == Some(&t.id));
    let (dot_el, kind_word) = match r {
        Row::File(a, _) => (dot(a, k), word(a)),
        Row::Pdf(o) => (notes::dot(o.annot.color, k), kind(MarkKind::of_subtype(&o.annot.subtype))),
    };
    let mut meta = row().w_full().gap(6.0).center_y().children(dot_el).child(text(kind_word).font(k.ty.small).color(c.text_faint));
    // What sets it apart: the PDF's own, or not found in this version of the file.
    let mark = match r {
        Row::Pdf(_) => Some(t::library_annotation_from_pdf()),
        Row::File(a, _) if a.unlocated() => Some(t::library_annotation_unlocated()),
        Row::File(..) => None,
    };
    if let Some(m) = mark {
        meta = meta.child(text(m).font(k.ty.small).color(if matches!(r, Row::File(..)) { c.danger.fg } else { c.text_muted }));
    }
    meta = meta.child(el().grow(1.0));
    let date = match r {
        Row::File(a, _) => field(a, "modified").or_else(|| field(a, "created")).map(notes::day),
        Row::Pdf(o) => o.annot.modified.as_deref().map(notes::day),
    };
    let by = [r.by().map(str::to_string), date].into_iter().flatten().collect::<Vec<_>>().join(" · ");
    if !by.is_empty() {
        meta = meta.child(text(by).font(k.ty.small).color(c.text_faint).truncate().shrink());
    }
    // Delete in the picked row's head, as the notes list has it; in one not drawn (nothing to
    // pick) always.
    let drawn = id.as_deref().and_then(|id| drawn.get(id).copied());
    let picked = drawn.is_some() && drawn == s.edit.mk.picked;
    if let Some(id) = id.clone().filter(|_| typing.is_none() && (picked || drawn.is_none())) {
        let delete = move |s: &mut App| {
            let i = s.active;
            annotations::remove(s, i, &id);
        };
        meta = meta.child(IconButton::new(&ic::TRASH).variant(IconButtonVariant::GhostMuted).control_size(ControlSize::Small).help(t::pages_delete()).on_press(delete).build(k).key(format!("{key}-delete")));
    }
    let words = r.comment().unwrap_or("").to_string();
    let mut e = col().key(key).role("option").label(if words.is_empty() { kind_word.to_string() } else { words.clone() }).w_full().px(8.0).py(7.0).gap(3.0).radius(k.radius.md).focusable(true).child(meta);
    if let Some(q) = r.quote() {
        e = e.child(text(q.to_string()).font(k.ty.small).color(c.text_muted).w_full().min_w(0.0).wrap_anywhere().max_lines(2));
    }
    if let Row::File(a, _) = r
        && let Some((px, [w, h])) = mode.and_then(|m| m.areas.of(a))
    {
        e = e.child(el().size(w, h).radius(k.radius.sm).border(1.0, c.border_base).pixels_fit(&px, SurfaceFit::Fill).a11y_hidden());
    }
    if let Some(typing) = typing {
        let (tab, id) = (s.tabs[s.active].id, typing.id.clone());
        // As the notes list's own (`edit::notes`): a long word breaks, a long note scrolls in its box.
        let input = field_editor::typing(text_input(&typing.typed.edit, k.ty.ui), being_typed)
            .key("note-row-text")
            .autofocus()
            .placeholder(t::markup_note().to_string(), c.text_faint)
            .w_full()
            .min_w(0.0)
            .min_h(48.0)
            .pl(6.0)
            .pr(ScrollBarStyle::from_kit(k).strip())
            .py(4.0)
            .wrap_anywhere()
            .color(c.text_base)
            .caret(c.text_base, k.selection())
            .return_inserts_newline(true)
            .on_submit(|s: &mut App, _tx: &mut Tx| {
                commit(s, s.active);
            })
            .on_focus_change(move |s: &mut App, on: bool, _tx: &mut Tx| {
                // Heard late (its tab gone behind, another comment opened), it is about this one still.
                if !on
                    && let Some(i) = s.tabs.iter().position(|t| t.id == tab)
                    && annotations::mode(s, i).and_then(|m| m.typing.as_ref()).is_some_and(|t| t.id == id)
                {
                    commit(s, i);
                }
            });
        let scroll = col()
            .key("note-row-scroll")
            .w_full()
            .shrink()
            .min_w(0.0)
            .min_h(48.0)
            .max_h(12.0 * k.ty.ui.line_px() + 8.0)
            .scroll(ScrollSpec::default())
            .scroll_edge_fade(12.0)
            .scroll_margin(4.0)
            .child(input);
        let field = col().key("note-row-field").role("textbox").w_full().min_w(0.0).radius(k.radius.sm).fill(c.bg_base).border(1.0, c.border_focus).clip_rounded(k.radius.sm);
        e = e.child(field.child(scroll.scroll_bar(k)));
        return e.fill(c.pressed);
    }
    if !words.is_empty() {
        e = e.child(text(words.clone()).font(k.ty.ui).color(c.text_base).w_full().min_w(0.0).wrap_anywhere().max_lines(4));
    }
    let top = match r {
        Row::Pdf(o) => Some(o.annot.rect[1]),
        Row::File(..) => None,
    };
    let Some(id) = id else {
        return k.interactive(e.hover_group()).on_press(move |s: &mut App| go(s, None, page, top));
    };
    let e = if picked { e.fill(c.pressed) } else { e };
    let (id_p, id_d, id_k, id_x, w_d, w_k) = (id.clone(), id.clone(), id.clone(), id, words.clone(), words);
    k.interactive(e.hover_group())
        .on_press(move |s: &mut App| {
            // A double click's second press comes after its double press opened the field.
            if tab_mode(s).and_then(|m| m.typing.as_ref()).is_none_or(|t| t.id != id_p) {
                go(s, Some(id_p.clone()), page, None);
            }
        })
        .on_double_press(move |s: &mut App| start_edit(s, id_d.clone(), w_d.clone()))
        .on_key(move |s: &mut App, ev: &KeyEvent, _tx: &mut Tx| match ev.key {
            Key::Enter => {
                start_edit(s, id_k.clone(), w_k.clone());
                true
            }
            Key::Backspace | Key::Delete => {
                let i = s.active;
                annotations::remove(s, i, &id_x);
                true
            }
            _ => false,
        })
}

/// The sidebar on the right for a library attachment, in the notes list's place.
pub fn sidebar(s: &App, k: &Kit) -> Option<El> {
    let c = &k.c;
    let i = s.active;
    let m = annotations::mode(s, i)?;
    let read = annotations::own(s, i);
    let own = read.clone().unwrap_or_default();
    let all = names(&m.shown.list, &own);
    let filter = m.filter.as_deref().filter(|f| all.contains(f));
    let pages = annotations::book::pages(s, i);
    let shown = lines(s, &m.shown.list, &own, &pages, filter);
    let count = m.shown.list.len() + own.len();
    let close = IconButton::new(&ic::SIDEBAR).variant(IconButtonVariant::GhostMuted).help(t::close()).shortcut(crate::keymap::label("notes")).on_press(notes::toggle).build(k).key("notes-close");
    let head = row()
        .key("notes-head")
        .w_full()
        .h(40.0)
        .pl(10.0)
        .pr(4.0)
        .gap(6.0)
        .center_y()
        .child(text(t::library_annotation_list()).font(TextStyle { weight: 600.0, ..k.ty.ui }).color(c.text_base))
        .children((count > 0).then(|| text(count.to_string()).font(k.ty.ui.features(crate::chrome::TNUM)).color(c.text_faint)))
        .child(el().grow(1.0))
        .child(close);
    let mut side = col().key("notes").role("complementary").label(t::library_annotation_list()).w(crate::chrome::SIDEBAR_W).h_full().min_h(0.0).child(head);
    // The file couldn't be read: said where its annotations would be, and nothing is written.
    if let Some(e) = &m.shown.error {
        let words = if m.shown.gone { e.clone() } else { t::library_couldnt_read_annotations(e) };
        side = side.child(text(words).font(k.ty.small).color(c.danger.fg).wrap().px(12.0).pb(8.0));
    }
    if count > 0 {
        side = side.child(
            row().key("notes-search-row").w_full().px(8.0).pb(6.0).child(
                text_input(&s.edit.nt.query, k.ty.ui)
                    .key("notes-search")
                    .single_line()
                    .label(t::search_notes())
                    .placeholder(t::search_notes().to_string(), c.text_faint)
                    .w_full()
                    .h(28.0)
                    .px(8.0)
                    .py(4.0)
                    .radius(k.radius.md)
                    .fill(c.bg_base)
                    .border(1.0, c.border_base)
                    .color(c.text_base)
                    .caret(c.text_base, k.selection())
                    .on_edit(|s: &mut App| &mut s.edit.nt.query),
            ),
        );
    }
    // By name, once more than one made them: everyone, then each name.
    if all.len() > 1 {
        let chip = |label: String, pick: Option<String>, on: bool, key: String| {
            let b = Button::new(label).variant(if on { ButtonVariant::Outline } else { ButtonVariant::Ghost }).control_size(ControlSize::Small).on_press(move |s: &mut App| {
                if let Some(m) = tab_mode(s) {
                    m.filter.clone_from(&pick);
                }
            });
            b.build(k).key(key)
        };
        let mut chips = row().key("lib-names").w_full().px(8.0).pb(6.0).gaps(4.0, 4.0).flex_wrap().child(chip(t::library_annotation_everyone().to_string(), None, filter.is_none(), "lib-name-all".into()));
        for (n, name) in all.iter().enumerate() {
            chips = chips.child(chip(name.to_string(), Some(name.to_string()), filter == Some(*name), format!("lib-name-{n}")));
        }
        side = side.child(chips);
    }
    let empty = |words: String, button: El| col().key("notes-empty").w_full().grow(1.0).center().gap(10.0).px(16.0).child(text(words).font(k.ty.ui).color(c.text_muted).wrap().align(rune::Align::Center)).child(button);
    // The file can't be read: its error is all there is to say (adding would be refused). Or the
    // PDF's own aren't read yet: whether there are none is known in a moment.
    if count == 0 && (m.shown.error.is_some() || read.is_none()) {
        return Some(side);
    }
    if count == 0 {
        let add = Button::new(t::markup_highlight()).on_press(|s: &mut App| crate::edit::markup::command(s, crate::edit::markup::Tool::Highlight)).build(k).key("notes-add");
        return Some(side.child(empty(t::library_annotation_list_empty().to_string(), add)));
    }
    if shown.is_empty() {
        let clear = Button::new(t::clear_search()).variant(ButtonVariant::Ghost).control_size(ControlSize::Regular).on_press(|s: &mut App| {
            s.edit.nt.query = TextEdit::default();
            if let Some(m) = tab_mode(s) {
                m.filter = None;
            }
        });
        return Some(side.child(empty(t::notes_no_match(s.edit.nt.query.text.trim()), clear.build(k).key("notes-clear"))));
    }
    // Only the rows in view are built: a paper can have thousands of marks, and the panel is made
    // anew at every change of what the window shows (13.5 ms with 2,000).
    let (dark, count) = (k.dark, shown.len());
    let of = Rc::new(Shown { lines: shown, list: Rc::clone(&m.shown.list), own, pages, drawn: annotations::drawn_all(s, i) });
    let keys = Rc::clone(&of);
    let rows = col().w_full().growth(GrowthSpec::default()).virtual_rows(count, ROW_H, move |_: &App, n| keys.key(n).into(), move |s: &App, n| {
        let k = crate::chrome::kit(dark);
        match of.lines.get(n) {
            Some(Line::Page(page)) => text(t::page_n(*page as u64 + 1)).key(of.key(n)).font(TextStyle { weight: 600.0, ..k.ty.small }).color(k.c.text_faint).pl(8.0).pt(10.0).pb(4.0),
            Some(l) => l.row(&of.list, &of.own, &of.pages).map_or_else(el, |r| row_el(s, &r, &of.drawn, k)),
            None => el(),
        }
    });
    let list = col().key("notes-list").role("listbox").label(t::library_annotation_list()).focus_group().w_full().grow(1.0).min_h(0.0).px(8.0).pb(8.0).scroll(ScrollSpec::default()).child(rows);
    Some(side.child(list.scroll_bar(k)))
}

/// How many annotations the toolbar's Notes button counts on a library attachment.
pub fn count(s: &App) -> Option<usize> {
    let i = s.active;
    let m = annotations::mode(s, i)?;
    Some(m.shown.list.len() + annotations::own(s, i).map_or(0, |o| o.len()))
}

#[cfg(all(test, feature = "fs"))]
#[expect(clippy::unwrap_used, clippy::let_underscore_must_use, reason = "a test stops where something fails, and may leave its folder")]
mod tests {
    use crate::library::annotations::{drawn_as, mode, ops};
    use super::*;
    use crate::edit::apply;
    use lanti_library::AnnotationFile;
    use lanti_library::item::ANNOTATION_FILE;
    use reader_ops::edit::Op;
    use reader_ops::edit::annots::{Markup, Shape};
    use std::path::{Path, PathBuf};

    /// A project of its own with papers `a` and `b`: its folder, and their PDFs.
    fn project(name: &str) -> (PathBuf, [PathBuf; 2]) {
        let root = std::env::temp_dir().join(format!("lanti-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let papers = ["a", "b"].map(|key| {
            let dir = root.join("refs").join(key);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("ref.bib"), format!("@misc{{{key},\n  title = {{{key}}}\n}}\n")).unwrap();
            std::fs::write(dir.join(format!("{key}.pdf")), reader_ops::edit::blank_pdf(200.0, 300.0)).unwrap();
            dir.join(format!("{key}.pdf"))
        });
        std::fs::write(root.join(crate::brand::PROJECT_FILE), "").unwrap();
        (root, papers)
    }

    fn note(s: &mut App, y: f64, words: &str) {
        let markup = Markup { shape: Shape::Note([50.0, y]), color: [1.0, 0.9, 0.2], opacity: 1.0, contents: Some(words.into()), ..Default::default() };
        assert!(apply(s, Op::AddMarkup { page: 0, markup, id: words.into(), date: "2026-12-22T00:00:00Z".into() }).is_some(), "{:?}", s.edit.error);
    }

    /// The ids and comments tab `i` has, in the file's order.
    fn listed(s: &App, i: usize) -> Vec<(String, String)> {
        mode(s, i).unwrap().shown.list.iter().map(|a| (a.id().unwrap().to_string(), field(a, "comment").unwrap_or_default().to_string())).collect()
    }

    fn comments(paper: &Path) -> Vec<String> {
        let file = AnnotationFile::parse(&std::fs::read_to_string(paper.with_file_name(ANNOTATION_FILE)).unwrap()).unwrap();
        file.annotations.iter().map(|a| field(a, "comment").unwrap_or_default().to_string()).collect()
    }

    /// A comment being typed when another tab is shown, or its own is closed, goes into its own
    /// annotation, and into no other paper's.
    #[test]
    fn a_comment_typed_goes_into_its_own_annotation() {
        let (root, [a, b]) = project("comment-typed");
        let mut s = crate::app::init_headless();
        s.tabs.clear();
        for p in [&a, &b] {
            s.open_path(p.clone());
            note(&mut s, 50.0, "as it was");
        }
        let typed = |s: &mut App, words: &str| {
            s.activate(0);
            let (id, was) = listed(s, 0).remove(0);
            start_edit(s, id, was);
            super::being_typed(s).unwrap().edit = TextEdit::new(words);
        };
        typed(&mut s, "one");
        s.activate(1);
        poll(&mut s);
        assert_eq!((comments(&a), comments(&b)), (vec!["one".to_string()], vec!["as it was".to_string()]));
        typed(&mut s, "two");
        s.close_tab(0);
        assert_eq!((comments(&a), comments(&b)), (vec!["two".to_string()], vec!["as it was".to_string()]));
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The words being typed for an annotation deleted meanwhile are given back with why.
    #[test]
    fn a_comment_with_nowhere_to_go_is_given_back() {
        let (root, [path, _]) = project("comment-given-back");
        let mut s = crate::app::init_headless();
        s.tabs.clear();
        s.open_path(path);
        note(&mut s, 50.0, "as it was");
        let (id, was) = listed(&s, 0).remove(0);
        start_edit(&mut s, id.clone(), was);
        super::being_typed(&mut s).unwrap().edit = TextEdit::new("a long thought");
        annotations::remove(&mut s, 0, &id);
        commit(&mut s, 0);
        assert!(s.edit.error.as_ref().is_some_and(|e| e.ends_with("\na long thought")), "{:?}", s.edit.error);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The words typed in a note's bubble in a book are written when its text is set anew: closed while it
    /// is being laid out, and open in another window as that takes the new pages up.
    #[test]
    fn a_note_typed_in_a_book_set_anew_is_kept() {
        use crate::edit::markup;
        let (root, [pdf, _]) = project("book-note");
        let path = pdf.with_extension("epub");
        let page = |body: &str| format!("<html xmlns=\"http://www.w3.org/1999/xhtml\" xmlns:epub=\"http://www.idpf.org/2007/ops\"><head><title>t</title></head><body>{body}</body></html>");
        let files = [
            ("mimetype", "application/epub+zip".to_string()),
            ("META-INF/container.xml", "<container version=\"1.0\" xmlns=\"urn:oasis:names:tc:opendocument:xmlns:container\"><rootfiles><rootfile full-path=\"c.opf\" media-type=\"application/oebps-package+xml\"/></rootfiles></container>".to_string()),
            ("c.opf", "<package xmlns=\"http://www.idpf.org/2007/opf\" version=\"3.0\"><metadata/><manifest><item id=\"n\" href=\"n.xhtml\" media-type=\"application/xhtml+xml\" properties=\"nav\"/><item id=\"a\" href=\"a.xhtml\" media-type=\"application/xhtml+xml\"/></manifest><spine><itemref idref=\"a\"/></spine></package>".to_string()),
            ("n.xhtml", page("<nav epub:type=\"toc\"><ol><li><a href=\"a.xhtml\">One</a></li></ol></nav>")),
            ("a.xhtml", page("<p>A few words that are to be marked.</p>")),
        ];
        std::fs::write(&path, reader_export::images::bundle_zip(&files.map(|(name, text)| (name.to_string(), text.into_bytes()))).unwrap()).unwrap();
        let note_on = |s: &mut App, from: usize, words: &str| {
            let at = |index| reader_core::TextPos::new(0, index);
            s.tabs[0].view.selection = Some(reader_core::Selection { anchor_start: at(from), anchor_end: at(from), focus: at(from + 5), granularity: reader_core::Granularity::Char });
            markup::command(s, markup::Tool::Note);
            assert!(markup::bubble_open(s), "{:?}", s.edit.error);
            s.edit.mk.note = TextEdit::new(words);
        };
        crate::config::with_test("version = 1\n", || {
            let mut a = crate::app::init_headless();
            a.tabs.clear();
            a.open_path(path.clone());
            crate::documents::poll(&mut a);
            let mut b = crate::app::beside(&a);
            b.open_path(path.clone());
            crate::documents::poll(&mut b);
            note_on(&mut b, 12, "in the other");
            crate::documents::poll(&mut a);
            note_on(&mut a, 0, "in this one");
            crate::book_style::step_size(&mut a, 1);
            markup::close_bubble(&mut a);
            assert_eq!(comments(&path), ["in this one", ""], "{:?}", a.edit.error);
            while !crate::book_style::poll(&mut a) {
                std::thread::yield_now();
            }
            crate::documents::poll(&mut a);
            crate::documents::poll(&mut b);
            assert_eq!(comments(&path), ["in this one", "in the other"], "{:?}", b.edit.error);
            // The last mark made here, deleted there, can be made again on the same words.
            let highlight = |s: &mut App| {
                let at = |index| reader_core::TextPos::new(0, index);
                s.tabs[0].view.selection = Some(reader_core::Selection { anchor_start: at(24), anchor_end: at(24), focus: at(28), granularity: reader_core::Granularity::Char });
                markup::command(s, markup::Tool::Highlight);
            };
            highlight(&mut a);
            assert_eq!(comments(&path).len(), 3, "{:?}", a.edit.error);
            crate::documents::poll(&mut b);
            let id = listed(&b, 0).last().unwrap().0.clone();
            let drawn = drawn_as(&b, 0, &id).unwrap();
            apply(&mut b, Op::DeleteAnnots { items: vec![drawn] });
            assert_eq!(comments(&path).len(), 2, "{:?}", b.edit.error);
            crate::documents::poll(&mut a);
            highlight(&mut a);
            assert_eq!(comments(&path).len(), 3, "{:?}", a.edit.error);
        });
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Marks picked are the ones deleted: made in another window, and with another program's
    /// change to the file taken in between them.
    #[test]
    fn the_marks_picked_are_the_ones_deleted() {
        let (root, [path, _]) = project("marks-picked");
        let mut a = crate::app::init_headless();
        a.tabs.clear();
        a.open_path(path.clone());
        crate::documents::poll(&mut a);
        let mut b = crate::app::beside(&a);
        b.open_path(path.clone());
        crate::documents::poll(&mut b);
        for (y, words) in [(50.0, "1"), (90.0, "2"), (130.0, "3"), (170.0, "4")] {
            note(&mut a, y, words);
        }
        crate::documents::poll(&mut b);
        let items = listed(&b, 0)[..2].iter().map(|(id, _)| drawn_as(&b, 0, id).unwrap()).collect();
        // Taken in with the first deletion, which draws the rest again as other objects.
        let file = path.with_file_name(ANNOTATION_FILE);
        std::fs::write(&file, std::fs::read_to_string(&file).unwrap().replace("\"comment\": \"4\"", "\"comment\": \"four\"")).unwrap();
        apply(&mut b, Op::DeleteAnnots { items });
        assert_eq!(comments(&path), ["3", "four"], "{:?}", b.edit.error);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A page turned or taken back, in this window or another, keeps its marks where they were on it.
    #[test]
    fn marks_turn_with_their_page() {
        let (root, [path, _]) = project("marks-turn");
        let mut a = crate::app::init_headless();
        a.tabs.clear();
        a.open_path(path.clone());
        let markup = Markup { shape: Shape::Square([20.0, 30.0, 80.0, 50.0]), color: [1.0, 0.9, 0.2], opacity: 1.0, ..Default::default() };
        apply(&mut a, Op::AddMarkup { page: 0, markup, id: "box".into(), date: "2026-12-22T00:00:00Z".into() }).unwrap();
        // The middle of the mark, as shares of the page's width and height.
        let at = |s: &App| {
            let doc = s.tabs[0].doc.as_ref().unwrap();
            let (size, r) = (doc.page_sizes()[0], doc.annots(0)[0].rect);
            [f32::midpoint(r[0], r[2]) / size.w, f32::midpoint(r[1], r[3]) / size.h]
        };
        let is = |s: &App, want: [f32; 2]| assert!(at(s).iter().zip(want).all(|(a, b)| (a - b).abs() < 0.01), "{:?} {want:?}", at(s));
        let [x, y] = at(&a);
        let turned = [1.0 - y, x];
        // Alone first: the file's first mark, which nothing drew again since it was made.
        apply(&mut a, Op::Rotate { pages: vec![0], degrees: 90, absolute: false }).unwrap();
        annotations::poll(&mut a);
        is(&a, turned);
        crate::edit::undo(&mut a);
        annotations::poll(&mut a);
        is(&a, [x, y]);
        let mut b = crate::app::beside(&a);
        b.open_path(path);
        let settle = |s: &mut App, other: &mut App| {
            annotations::poll(s);
            crate::documents::poll(s);
            crate::documents::poll(other);
            annotations::poll(other);
        };
        apply(&mut b, Op::Rotate { pages: vec![0], degrees: 90, absolute: false }).unwrap();
        settle(&mut b, &mut a);
        is(&a, turned);
        is(&b, turned);
        crate::edit::undo(&mut b);
        settle(&mut b, &mut a);
        is(&a, [x, y]);
        is(&b, [x, y]);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A page replaced by another file's shows the marks of the one it stands for, in place.
    #[test]
    fn a_replaced_page_keeps_its_marks() {
        let (root, [path, other]) = project("marks-replaced");
        let mut s = crate::app::init_headless();
        s.tabs.clear();
        s.open_path(path);
        note(&mut s, 50.0, "here");
        let place = |s: &App| s.tabs[0].doc.as_ref().unwrap().annots(0).iter().map(|a| a.rect).collect::<Vec<_>>();
        let was = place(&s);
        assert_eq!(was.len(), 1);
        let source = std::sync::Arc::new(reader_ops::edit::source(crate::files::bytes(&other).unwrap().into(), None, None, 1).unwrap());
        let source = s.tabs[0].edit.editor.as_mut().unwrap().doc.add_source(source);
        apply(&mut s, Op::ReplacePages { source, mappings: vec![(0, 0)], append_unmatched: false, id: "r".into(), date: "2026-12-26T00:00:00Z".into() }).unwrap();
        annotations::poll(&mut s);
        assert_eq!(place(&s), was);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Every measurement on a page follows a scale set on it, whatever their order in the file, as
    /// one step to undo; undoing a later measurement leaves the scale; one that can't be written
    /// isn't set.
    #[test]
    fn a_page_follows_its_scale() {
        use reader_core::measure::{MeasureData, MeasureKind, Scale, Unit};
        let (root, [path, _]) = project("marks-scale");
        let file = path.with_file_name(ANNOTATION_FILE);
        let lines: Vec<String> = [40, 90, 60, 80]
            .iter()
            .map(|y| format!(r#"{{ "id": "m{y}", "file": "a.pdf", "page": 1, "kind": "line", "line": [20, {y}, 92, {y}], "measure": {{ "kind": "length", "unit": "in" }}, "comment": "1.00 in" }}"#))
            .collect();
        std::fs::write(&file, format!("{{ \"version\": 1, \"annotations\": [{}] }}", lines.join(","))).unwrap();
        let mut s = crate::app::init_headless();
        s.tabs.clear();
        s.open_path(path.clone());
        annotations::poll(&mut s);
        let scale = |per_point| Scale { units_per_pt: per_point, unit: Unit::M, ratio_label: String::new() };
        let set = |s: &mut App, per_point| apply(s, Op::SetPageScale { pages: vec![0], scale: Some(scale(per_point)), date: "2026-12-26T00:00:00Z".into() });
        let was = comments(&path);
        set(&mut s, 0.5).unwrap();
        let scaled = comments(&path);
        assert!(scaled.iter().all(|c| c.starts_with("36")), "{scaled:?}");
        assert!(ops::undo(&mut s));
        assert_eq!((comments(&path), ops::can_undo(&s)), (was, false));
        assert!(ops::redo(&mut s));
        assert_eq!(comments(&path), scaled);
        let line = Shape::Line { from: [20.0, 20.0], to: [92.0, 20.0], start_end: Default::default(), end_end: Default::default() };
        let measure = MeasureData { kind: MeasureKind::Length, unit: Unit::M, scale: Some(scale(0.5)), depth: None, label: None, count_index: None };
        let markup = Markup { shape: line, opacity: 1.0, measure: Some(measure), ..Default::default() };
        apply(&mut s, Op::AddMarkup { page: 0, markup, id: "n".into(), date: "2026-12-26T00:00:00Z".into() }).unwrap();
        assert!(ops::undo(&mut s));
        assert_eq!(ops::page_scale(&s, 0), Some(Some(scale(0.5))));
        std::fs::write(&file, "{").unwrap();
        assert!(set(&mut s, 2.0).is_none());
        assert_eq!(ops::page_scale(&s, 0), Some(Some(scale(0.5))));
        let _ = std::fs::remove_dir_all(&root);
    }
}
