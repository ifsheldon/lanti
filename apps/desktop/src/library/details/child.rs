//! What an item holds, in the details pane (visual.md 7.1). Below the item's own fields: its files and
//! its notes, and the annotations on them as cards. And when a row below an item is selected (spec 10),
//! the details of that: a file's first page, its dates and its annotations, a note's words, an
//! annotation. A page is drawn and a note is read on a thread, one at a time, the last one asked for.

use super::{field_menu, reveal_words, shown_fields};
use crate::app::App;
use crate::library::annotations::list;
use crate::library::backend::jobs::Job;
use crate::library::backend::moved::Moved;
use crate::library::field_editor;
use crate::library::parts::{self, Part, What};
use crate::library::table::below;
use crate::library::table::tree::Under;
use crate::library::{ON_DISK, icons};
use crate::tokens;
use lanti_library::columns::Date;
use lanti_library::contents::{self, Contents, File, Note, Stamp, last_part};
use lanti_library::{Annotation, Entry, Item};
use reader_core::{Bitmap, CancelToken, PixelRect, RenderRequest};
use reader_i18n::t;
use rune::{Color, Cursor, El, GrowthSpec, Icon, Pixels, PointerPress, SurfaceFit, TextStyle, Tx, col, el, icon, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, IconButton, IconButtonVariant, Kit};
use rune_theme_opencode::icons as ic;
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// The pane's padding, either side.
const PAD: f32 = 16.0;
/// How tall a page shows at most, for its width: a poster or a receipt is cut at its foot.
const TALLEST: f32 = 1.5;
/// How tall one is taken to be until it is drawn: A4's.
const USUAL: f32 = 1.414;
/// How many of an item's annotations show at first, where there are half as many again: the parts under
/// them stay in reach.
const FIRST: usize = 10;
/// About a card's height, until it has been shown.
const CARD_H: f32 = 88.0;
/// How much of a note shows, in letters; all of it is in its editor.
const WORDS: usize = 10_000;

#[derive(Default)]
pub struct State {
    /// What was read of the row selected last.
    seen: Option<(Look, Seen)>,
    reading: Option<(Look, Job<Read>)>,
    /// The item whose annotations show, however many (its folder).
    pub all: Option<PathBuf>,
}

/// What to read: again when the file is another, or was changed, or a page is to be another width.
#[derive(Clone, PartialEq, Eq)]
struct Look {
    path: PathBuf,
    stamp: Stamp,
    want: Want,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Want {
    /// The first page, so many of the screen's pixels wide.
    Page(u32),
    Words,
}

/// What came of it. A file that doesn't read shows without: opening it says why.
#[derive(Default)]
struct Read {
    pages: Option<usize>,
    /// The first page, and how tall it is for its width.
    picture: Option<(Bitmap, f32)>,
    words: Option<String>,
}

struct Seen {
    pages: Option<usize>,
    picture: Option<(Pixels, f32)>,
    words: Option<String>,
}

impl State {
    /// Its folder is elsewhere, or its file is called something else.
    pub fn follow(&mut self, moved: &Moved) {
        if let Some(dir) = &mut self.all {
            moved.follow(dir);
        }
        if let Some((of, _)) = &mut self.seen {
            moved.follow(&mut of.path);
        }
    }
}

// ---- Reading ----

/// Once a frame: what was read taken in, and what the row selected needs asked for.
pub fn poll(s: &mut App) -> bool {
    let want = look(s);
    let st = &mut s.library.part;
    let landed = st.reading.as_ref().and_then(|(_, job)| job.poll());
    let changed = landed.is_some();
    if let Some(answer) = landed
        && let Some((of, _)) = st.reading.take()
    {
        let Read { pages, picture, words } = answer.unwrap_or_default();
        let picture = picture.map(|(page, tall)| (Pixels::from_rgba(page.width, page.height, page.data), tall));
        st.seen = Some((of, Seen { pages, picture, words }));
    }
    if st.reading.is_none()
        && let Some(want) = want.filter(|want| st.seen.as_ref().is_none_or(|(of, _)| of != want))
    {
        let of = want.clone();
        st.reading = Some((want, Job::spawn("library-details", move || read(&of))));
    }
    changed
}

/// Something is being read (`--settle` waits for it).
pub fn busy(s: &App) -> bool {
    s.library.part.reading.is_some()
}

/// What the row selected needs read, while its details show.
fn look(s: &App) -> Option<Look> {
    if !s.library.panes.detail_open || !crate::library::shown(s) {
        return None;
    }
    let [(under, n)] = below::selected(s)[..] else { return None };
    let (name, stamp, want) = match under.what(n)? {
        What::File(f) if f.on_disk && parts::is_read(&f.name) => (&f.name, f.stamp, Want::Page(pixels(page_w(s) * s.scale.max(1.0)))),
        What::Note(note) => (&note.name, note.stamp, Want::Words),
        What::File(_) | What::Mark(..) => return None,
    };
    Some(Look { path: under.dir.join(name), stamp, want })
}

fn page_w(s: &App) -> f32 {
    s.library.panes.detail - 2.0 * PAD
}

#[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a length on the screen, not below zero")]
fn pixels(v: f32) -> u32 {
    v.round().max(1.0) as u32
}

fn read(of: &Look) -> Read {
    match of.want {
        Want::Page(width) => first_page(&of.path, width).inspect_err(|e| tracing::debug!("no first page for {}: {e}", of.path.display())).unwrap_or_default(),
        Want::Words => Read { words: contents::text(&of.path).ok().map(start), ..Read::default() },
    }
}

#[expect(clippy::cast_precision_loss, reason = "a width on the screen")]
fn first_page(path: &Path, width: u32) -> reader_core::Result<Read> {
    let doc = crate::files::open_document(path, None)?;
    // A book has as many as its text's size makes.
    let mut out = Read { pages: (!doc.capabilities().is_reflowable()).then(|| doc.page_count()), ..Read::default() };
    let size = doc.page_size(0)?;
    if size.w > 0.0 && size.h > 0.0 {
        let (wide, tall) = (width as f32, (size.h / size.w).min(TALLEST));
        let region = PixelRect { x: 0, y: 0, w: width, h: pixels(wide * tall) };
        let page = doc.render(&RenderRequest { region: Some(region), display_list: false, ..RenderRequest::page(0, wide / size.w) }, &CancelToken::new())?;
        out.picture = (page.width > 0 && page.height > 0).then_some((page, tall));
    }
    Ok(out)
}

/// The start of a note: all of nearly every one.
fn start(mut words: String) -> String {
    if let Some((end, _)) = words.char_indices().nth(WORDS) {
        words.truncate(end);
        words.push('…');
    }
    words.truncate(words.trim_end().len());
    words
}

// ---- A row below an item ----

/// The pane's content when rows below an item are selected and no item is, and what it is of.
pub fn body(s: &App, k: &Kit, dark: bool) -> Option<(String, El)> {
    let picked = below::selected(s);
    let [(under, n)] = picked[..] else {
        return (!picked.is_empty()).then(|| {
            let copy = Button::new(t::copy()).variant(ButtonVariant::Neutral).control_size(ControlSize::Small).on_press(below::copy).build(k).key("library-copy-parts");
            let out = col().key("library-detail-parts").w_full().px(PAD).py(PAD).gap(12.0);
            (String::new(), out.child(heading(t::library_parts_selected(picked.len() as u64), k)).child(row().w_full().child(copy)))
        });
    };
    Some((under.id(n).to_string(), one(s, under, n, k, dark)?))
}

fn one(s: &App, under: &Under, n: usize, k: &Kit, dark: bool) -> Option<El> {
    let d = s.library.data.as_ref()?;
    let item = &d.lib.items[d.at(&under.dir)?];
    let (part, title) = (under.part(n)?, heading(item.bib.as_ref().and_then(Entry::title).unwrap_or_else(|| item.key.clone()), k));
    let out = col().key("library-detail-part").w_full().px(PAD).py(PAD).gap(16.0);
    Some(match under.what(n)? {
        What::File(f) => {
            let seen = seen(s, &under.dir.join(&f.name));
            let page = (f.on_disk && parts::is_read(&f.name)).then(|| page(s, seen, &part, dark)).flatten();
            let held = under.contents();
            let marks = held.files.iter().position(|of| of.name == f.name).filter(|_| !f.annotations.is_empty()).map(|file| {
                let marks = (0..f.annotations.len()).map(|at| Line::Mark(file, at)).collect();
                col().w_full().gap(8.0).child(count(f.annotations.len(), k)).child(cards(&under.dir, held, marks, k))
            });
            out.children(page).child(title).children(actions(&part, f, k)).child(facts(file_facts(f, seen.and_then(|seen| seen.pages)), k, dark)).children(marks)
        }
        What::Note(note) => {
            let words = seen(s, &under.dir.join(&note.name)).and_then(|seen| seen.words.as_deref()).filter(|w| !w.is_empty());
            let words = words.map(|w| text(w.to_string()).font(k.ty.ui).color(tokens::tokens(dark).text).wrap_anywhere().w_full().selectable(true).selection_color(k.selection()));
            out.child(title).child(open_and_reveal(&part, true, k)).children(words).child(facts(note_facts(note), k, dark))
        }
        What::Mark(f, a) => out.child(title).children(f.on_disk.then(|| open_and_reveal(&part, false, k))).child(whole(a, k, dark)).child(facts(mark_facts(f, a), k, dark)),
    })
}

/// What was read of the file at `path`; as it was before a change, until it is read again.
fn seen<'a>(s: &'a App, path: &Path) -> Option<&'a Seen> {
    s.library.part.seen.as_ref().filter(|(of, _)| of.path == path).map(|(_, seen)| seen)
}

fn heading(words: String, k: &Kit) -> El {
    text(words).font(TextStyle::new(17.0, 600.0).lh(24.0)).color(k.c.text_strong).wrap_anywhere().w_full()
}

/// How many annotations there are, over them.
fn count(n: usize, k: &Kit) -> El {
    text(t::library_annotations(n as u64)).font(k.ty.small_medium).color(k.c.text_muted).role("heading")
}

/// The first page on its paper, white in both appearances as the pages are; a press opens the file. Its
/// place is kept while it is drawn; one that can't be has none.
fn page(s: &App, seen: Option<&Seen>, part: &Part, dark: bool) -> Option<El> {
    if seen.is_some_and(|seen| seen.picture.is_none()) {
        return None;
    }
    let w = page_w(s);
    let (px, tall) = seen.and_then(|seen| seen.picture.as_ref()).map_or((None, USUAL), |(px, tall)| (Some(px), *tall));
    let h = (w * tall).round();
    let edge = (!dark).then(|| el().absolute(0.0, 0.0).size(w, h).radius(4.0).border(1.0, Color::BLACK.alpha(0.10)));
    let part = part.clone();
    let paper = el().key("library-page").size(w, h).radius(4.0).fill(Color::WHITE).clip_rounded(4.0).a11y_hidden().cursor(Cursor::Pointer);
    Some(paper.children(px.map(|px| el().size(w, h).pixels_fit(px, SurfaceFit::Fill))).children(edge).on_press(move |s: &mut App, tx: &mut Tx| parts::open(s, &part, tx)))
}

/// What can be done with a file: one that is read here opened, any other shown where it is.
fn actions(part: &Part, f: &File, k: &Kit) -> Option<El> {
    if !f.on_disk {
        return Some(text(t::library_not_on_disk()).font(k.ty.ui).color(k.c.text_muted));
    }
    if parts::is_read(&f.name) {
        return Some(open_and_reveal(part, true, k));
    }
    ON_DISK.then(|| {
        let part = part.clone();
        let show = Button::new(reveal_words()).variant(ButtonVariant::Neutral).control_size(ControlSize::Small).icon(&ic::FOLDER);
        row().w_full().child(show.on_press(move |s: &mut App, tx: &mut Tx| parts::reveal(s, &part, tx)).build(k).key("library-reveal"))
    })
}

fn open_and_reveal(part: &Part, reveal: bool, k: &Kit) -> El {
    let (open, shown) = (part.clone(), part.clone());
    let open = Button::new(t::library_open()).variant(ButtonVariant::Submit).control_size(ControlSize::Small).icon(&ic::FILE_DOCUMENT).on_press(move |s: &mut App, tx: &mut Tx| parts::open(s, &open, tx)).build(k).key("library-open");
    let show = IconButton::new(&ic::FOLDER).variant(IconButtonVariant::GhostMuted).control_size(ControlSize::Small).help(reveal_words()).on_press(move |s: &mut App, tx: &mut Tx| parts::reveal(s, &shown, tx));
    row().w_full().center_y().child(open).child(el().grow(1.0)).children((reveal && ON_DISK).then(|| show.build(k).key("library-reveal")))
}

type Facts = Vec<(&'static str, String)>;

fn dates(stamp: Stamp) -> impl Iterator<Item = (&'static str, String)> {
    let day = |secs: Option<i64>| secs.and_then(Date::local).map(Date::text);
    [(t::library_col_added(), day(stamp.added)), (t::library_col_modified(), day(stamp.modified))].into_iter().filter_map(|(label, day)| Some((label, day?)))
}

fn file_facts(f: &File, pages: Option<usize>) -> Facts {
    let mut out = vec![(t::hf_chip_filename(), last_part(&f.name).to_string())];
    out.extend(pages.map(|n| (t::library_page_count(), n.to_string())));
    out.extend(dates(f.stamp));
    out.extend(f.stamp.size.map(|n| (t::meta_size(), reader_i18n::size(n))));
    out
}

fn note_facts(note: &Note) -> Facts {
    let mut out = vec![(t::hf_chip_filename(), last_part(&note.name).to_string())];
    out.extend(dates(note.stamp));
    out
}

fn mark_facts(f: &File, a: &Annotation) -> Facts {
    let field = |key: &str| a.get(key).and_then(lanti_library::Json::as_str).filter(|v| !v.is_empty());
    let mut out = vec![(t::hf_chip_filename(), last_part(&f.name).to_string())];
    out.extend(field("by").map(|by| (t::meta_author(), by.to_string())));
    out.extend([(t::library_col_added(), "created"), (t::library_col_modified(), "modified")].into_iter().filter_map(|(label, key)| Some((label, Date::of_time(field(key)?)?.text()))));
    out
}

/// What is known of it, as the item's fields are laid out.
fn facts(all: Facts, k: &Kit, dark: bool) -> El {
    let font = k.ty.ui.features(crate::chrome::TNUM);
    let one = |(label, value): (&str, String)| {
        let value = text(value).font(font).color(tokens::tokens(dark).text).wrap_anywhere().w_full().selectable(true).selection_color(k.selection());
        field_editor::pair(field_editor::label(label, k), col().w_full().min_h(28.0).py(4.0).child(value))
    };
    col().w_full().gap(4.0).children(all.into_iter().map(one))
}

// ---- Annotations as cards ----

/// A line of the cards: a file's name, over those on it where an item has several files with any, or
/// one of them; by their places in [`Contents`].
#[derive(Clone, Copy)]
pub enum Line {
    File(usize),
    Mark(usize, usize),
}

/// Only those in view are built: a paper can have hundreds.
fn cards(dir: &Path, held: &Rc<Contents>, lines: Vec<Line>, k: &Kit) -> El {
    let (dir, held, last, dark) = (dir.to_path_buf(), Rc::clone(held), lines.len().saturating_sub(1), k.dark);
    col().w_full().growth(GrowthSpec::default()).virtual_rows(lines.len(), CARD_H, |_: &App, n| format!("library-card-{n}").into(), move |_: &App, n| {
        let k = crate::chrome::kit(dark);
        let line = lines.get(n).and_then(|line| match *line {
            Line::File(file) => Some(text(last_part(&held.files.get(file)?.name).to_string()).font(k.ty.small).color(k.c.text_faint).truncate().w_full()),
            Line::Mark(file, at) => {
                let f = held.files.get(file)?;
                let a = f.annotations.get(at)?;
                Some(card(Part::new(&dir, What::Mark(f, a)), a, k, dark))
            }
        });
        col().w_full().pb(if n < last { 8.0 } else { 0.0 }).children(line)
    })
}

/// A press goes to it in the PDF; the menu is its row's.
fn card(part: Part, a: &Annotation, k: &Kit, dark: bool) -> El {
    let tk = tokens::tokens(dark);
    let words = |w: &str, ink: Color| text(parts::line(w)).font(k.ty.ui).color(ink).wrap_anywhere().w_full();
    let of = part.clone();
    col()
        .role("button")
        .label(parts::label(a))
        .w_full()
        .px(12.0)
        .py(10.0)
        .gap(6.0)
        .cursor(Cursor::Pointer)
        .focusable(true)
        .press_on_return()
        .focus_ring(2.0, 2.0, k.c.border_focus)
        .radius(8.0)
        .fill(tk.bg_raised)
        .border(1.0, tk.border_weak)
        .hover_border(tk.border_strong)
        .on_press(move |s: &mut App, tx: &mut Tx| parts::open(s, &part, tx))
        .on_secondary_press(move |s: &mut App, p: PointerPress, _tx: &mut Tx| parts::menu(s, vec![of.clone()], p.into(), false))
        .child(head(a, k, dark))
        .children(parts::quote(a).map(|q| bar(words(q, tk.text).max_lines(6), a, dark)))
        .children(parts::comment(a).map(|c| words(c, tk.text_muted).max_lines(6)))
}

/// The annotation selected, whole, its words to be selected.
fn whole(a: &Annotation, k: &Kit, dark: bool) -> El {
    let tk = tokens::tokens(dark);
    let words = |w: &str, ink: Color| text(w.to_string()).font(k.ty.ui).color(ink).wrap_anywhere().w_full().selectable(true).selection_color(k.selection());
    col().w_full().gap(8.0).child(head(a, k, dark)).children(parts::quote(a).map(|q| bar(words(q, tk.text), a, dark))).children(parts::comment(a).map(|c| words(c, tk.text)))
}

/// What it is, in its colour, and where.
fn head(a: &Annotation, k: &Kit, dark: bool) -> El {
    let small = k.ty.small.features(crate::chrome::TNUM);
    let gone = a.unlocated().then(|| text(t::library_annotation_unlocated()).font(small).color(k.c.danger.fg));
    row()
        .w_full()
        .gap(8.0)
        .center_y()
        .child(icon(parts::mark_icon(a), 16.0).color(parts::mark_ink(a, dark)))
        .child(text(list::word(a)).font(k.ty.small_medium).color(k.c.text_muted).truncate().shrink().min_w(0.0))
        .children(gone)
        .child(el().grow(1.0))
        .children(parts::place(a).map(|page| text(page).font(small).color(k.c.text_faint)))
}

/// `words`, with the annotation's colour down their side, as a quotation has.
fn bar(words: El, a: &Annotation, dark: bool) -> El {
    col().w_full().pl(10.0).border_sides([0.0, 0.0, 0.0, 3.0], parts::mark_ink(a, dark)).child(words)
}

// ---- In the item's details ----

/// The item's files and notes; until they are read, the attachments its scan found.
pub fn files(s: &App, item: &Item, k: &Kit, dark: bool) -> El {
    let tk = tokens::tokens(dark);
    let held = s.library.contents.of(&item.dir).map_or_else(|| Rc::new(Contents::scanned(item)), Rc::clone);
    if held.is_empty() {
        return text(t::library_no_files()).font(k.ty.ui).color(tk.text_faint);
    }
    let files = held.files.iter().map(|f| {
        let (ink, faint) = if f.on_disk { (tk.text, tk.text_muted) } else { (tk.text_faint, tk.text_faint) };
        let gone = (!f.on_disk).then(t::library_not_on_disk);
        let row = held_row(last_part(&f.name), gone, (parts::file_icon(f), faint), ink, Part::new(&item.dir, What::File(f)), k);
        let part = Part::new(&item.dir, What::File(f));
        row.on_press(move |s: &mut App, tx: &mut Tx| parts::open(s, &part, tx))
    });
    // A note's words are in the details of its row.
    let notes = held.notes.iter().map(|n| {
        let (dir, name) = (item.dir.clone(), n.name.clone());
        let row = held_row(&n.title, None, (&icons::NOTE, tk.text_muted), tk.text, Part::new(&item.dir, What::Note(n)), k);
        row.on_press(move |s: &mut App, tx: &mut Tx| below::go_to(s, &dir, &name, tx))
    });
    col().key("library-files").w_full().children(files).children(notes)
}

fn held_row(words: &str, gone: Option<&str>, (mark, faint): (&'static Icon, Color), ink: Color, part: Part, k: &Kit) -> El {
    row()
        .key(format!("library-held-{}", part.name()))
        .role("button")
        .label(gone.map_or_else(|| words.to_string(), |gone| t::library_label_with_state(words, gone)))
        .h(28.0)
        .mx(-6.0)
        .px(6.0)
        .gap(8.0)
        .center_y()
        .radius(k.radius.md)
        .cursor(Cursor::Pointer)
        .focusable(true)
        .press_on_return()
        .hover(k.c.hover)
        .on_secondary_press(move |s: &mut App, p: PointerPress, _tx: &mut Tx| parts::menu(s, vec![part.clone()], p.into(), false))
        .child(icon(mark, 16.0).color(faint))
        .child(text(words.to_string()).font(k.ty.ui).color(ink).truncate().help_when_truncated(words.to_string()).shrink().min_w(0.0).grow(1.0))
        .children(gone.map(|gone| text(gone.to_string()).font(k.ty.small).color(k.c.text_faint)))
}

/// The item's annotations, how many first; the first of them, until all are asked for.
pub fn annotations(s: &App, item: &Item, k: &Kit) -> El {
    let out = col().w_full().gap(8.0).child(field_menu(count(item.annotation_count, k), shown_fields::ANNOTATIONS));
    let Some(held) = s.library.contents.of(&item.dir) else { return out };
    let several = held.files.iter().filter(|f| !f.annotations.is_empty()).count() > 1;
    let mut lines = Vec::new();
    for (file, f) in held.files.iter().enumerate().filter(|(_, f)| !f.annotations.is_empty()) {
        lines.extend(several.then_some(Line::File(file)));
        lines.extend((0..f.annotations.len()).map(|at| Line::Mark(file, at)));
    }
    let more = lines.len() > FIRST + FIRST / 2 && s.library.part.all.as_ref() != Some(&item.dir);
    if more {
        lines.truncate(FIRST);
    }
    let dir = item.dir.clone();
    let all = more.then(|| Button::new(t::show_all()).variant(ButtonVariant::Ghost).control_size(ControlSize::Small).on_press(move |s: &mut App| s.library.part.all = Some(dir.clone())).build(k).key("library-all-annotations"));
    // Its words where the cards begin.
    out.child(cards(&item.dir, held, lines, k)).children(all.map(|all| row().ml(-10.0).child(all)))
}
