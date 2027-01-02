//! What an item holds, wherever it shows (below its row in the table, in the details pane): the
//! icon and the words of a file, a note and an annotation, what opening and copying one does, and
//! its menu.

use super::annotations::{book, list};
use super::backend::remember;
use super::{Failed, ON_DISK, actions, details, errors, icons, notice};
use crate::app::App;
use crate::edit::markup;
use crate::own_menu::{At, Item as MenuItem, Rows};
use crate::tokens;
use lanti_library::color::Shade;
use lanti_library::contents::{self, Contents, File, Note, is_note, last_part};
use lanti_library::{Annotation, FileKind, Json, MarkKind, look};
use reader_i18n::t;
use rune::{Color, Icon, Tx};
use rune_theme_opencode::icons as ic;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

/// One of them.
#[derive(Clone, Copy)]
pub enum What<'a> {
    File(&'a File),
    Note(&'a Note),
    Mark(&'a File, &'a Annotation),
}

/// Which one, to act on later: by its names, for what the item holds may be read again before a pick
/// in a menu.
#[derive(Clone)]
pub struct Part {
    /// The item's folder.
    dir: PathBuf,
    /// The file's or the note's.
    name: String,
    /// The annotation's id.
    mark: Option<String>,
}

impl Part {
    pub fn new(dir: &Path, what: What<'_>) -> Part {
        let (name, mark) = match what {
            What::File(f) => (&f.name, None),
            What::Note(n) => (&n.name, None),
            What::Mark(f, a) => (&f.name, Some(a.id().unwrap_or_default().to_string())),
        };
        Part { dir: dir.to_path_buf(), name: name.clone(), mark }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    fn path(&self) -> PathBuf {
        self.dir.join(&self.name)
    }

    fn of<'a>(&self, held: &'a Contents) -> Option<What<'a>> {
        let Some(f) = held.file(&self.name) else { return held.note(&self.name).map(What::Note) };
        match &self.mark {
            None => Some(What::File(f)),
            Some(id) => f.annotations.iter().find(|a| a.id().unwrap_or_default() == id).map(|a| What::Mark(f, a)),
        }
    }
}

/// What the item in `dir` holds, as it was last read; kept, so that `s` can change meanwhile.
fn held(s: &App, dir: &Path) -> Option<Rc<Contents>> {
    s.library.contents.of(dir).map(Rc::clone)
}

/// An annotation to go to once its PDF shows.
pub struct Going {
    pdf: PathBuf,
    id: Option<String>,
    page: usize,
}

// ---- How they look ----

pub fn file_icon(f: &File) -> &'static Icon {
    if f.folder {
        return &ic::FOLDER;
    }
    let ending = Path::new(&f.name).extension().map_or_default(|e| e.to_string_lossy().to_ascii_lowercase());
    match ending.as_str() {
        "pdf" => &icons::PDF,
        "epub" => &icons::BOOK,
        "html" | "htm" => &ic::GLOBE,
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "tif" | "tiff" | "bmp" | "heic" => &icons::PICTURE,
        "mp4" | "mov" | "m4v" | "mkv" | "webm" | "avi" => &icons::FILM,
        "mp3" | "m4a" | "wav" | "flac" | "ogg" => &icons::SOUND,
        _ => &icons::PAGE,
    }
}

/// A mark's icon: the toolbar's, for those it makes.
pub fn mark_icon(a: &Annotation) -> &'static Icon {
    match a.kind() {
        Some(MarkKind::Highlight) => &markup::HIGHLIGHT,
        Some(MarkKind::Underline) => &markup::UNDERLINE,
        Some(MarkKind::Squiggly) => &markup::SQUIGGLY,
        Some(MarkKind::StrikeOut) => &markup::STRIKE,
        Some(MarkKind::Ink) => &markup::INK,
        Some(MarkKind::Square) => &icons::AREA,
        Some(MarkKind::Circle) => &icons::OVAL,
        Some(MarkKind::Line) if list::is_arrow(a) => &icons::ARROW,
        Some(MarkKind::Line) => &icons::LINE,
        Some(MarkKind::Polygon) => &icons::POLYGON,
        Some(MarkKind::PolyLine) => &icons::POLYLINE,
        Some(MarkKind::Caret) => &icons::CARET,
        Some(MarkKind::FreeText) => &icons::TEXT_BOX,
        Some(MarkKind::Note) | None => &icons::NOTE,
    }
}

/// The least a mark's colour stands out from what is behind it, as a contrast: yellow on paper is
/// 1.6, and known by its shape.
const STANDS_OUT: f32 = 1.55;

/// A mark's colour, as the app's swatches show it; one that would be lost on the list (black in
/// dark, a pale yellow in light) goes towards the words' ink until it isn't.
pub fn mark_ink(a: &Annotation, dark: bool) -> Color {
    let rgb = look::color(a, "color").or_else(|| Some(a.kind()?.usual_color())).unwrap_or_default();
    let c = crate::mark_color::dot(lanti_library_pdf::markup::fractions(rgb), look::shade(a) == Shade::Light);
    let tk = tokens::tokens(dark);
    let apart = |c: Color| {
        let (a, b) = (c.luminance() + 0.05, tk.bg_surface.luminance() + 0.05);
        if a > b { a / b } else { b / a }
    };
    [0.0, 0.25, 0.5, 0.75].into_iter().map(|by| c.mix(tk.text, by)).find(|c| apart(*c) >= STANDS_OUT).unwrap_or(tk.text)
}

fn field<'a>(a: &'a Annotation, key: &str) -> Option<&'a str> {
    a.get(key).and_then(Json::as_str).map(str::trim).filter(|s| !s.is_empty())
}

/// The words an annotation is on, and what was written about them.
pub fn quote(a: &Annotation) -> Option<&str> {
    field(a, "quote")
}

pub fn comment(a: &Annotation) -> Option<&str> {
    field(a, "comment")
}

/// Its page, from 0; one that names none is on the first.
pub fn page(a: &Annotation) -> usize {
    a.page().and_then(|p| usize::try_from(p.saturating_sub(1)).ok()).unwrap_or(0)
}

/// Where it is, in words: nothing for one in a book, whose pages are as many as its text's size makes.
pub fn place(a: &Annotation) -> Option<String> {
    a.chapter().is_none().then(|| t::page_n(page(a) as u64 + 1))
}

/// Whether `words` can stand in italics: those that have them, Latin, Greek and Cyrillic (and what
/// mathematics is written in). A slanted Chinese, Arabic or Hindi letter is a fault to its readers.
pub fn slants(words: &str) -> bool {
    words.chars().filter(|c| c.is_alphabetic()).all(|c| matches!(u32::from(c), 0..=0x052F | 0x1D00..=0x1FFF | 0x2070..=0x218F | 0x2C60..=0x2C7F | 0xA640..=0xA69F | 0xA720..=0xA7FF | 0xFB00..=0xFB06 | 0x1D400..=0x1D7FF))
}

/// `words` in one line, no longer than one shows.
pub fn line(words: &str) -> String {
    const MOST: usize = 400;
    let mut out = String::new();
    for (n, part) in words.split_whitespace().enumerate() {
        if n > 0 {
            out.push(' ');
        }
        out.push_str(part);
        if out.len() > 4 * MOST {
            break;
        }
    }
    if let Some((end, _)) = out.char_indices().nth(MOST) {
        out.truncate(end);
        out.push('…');
    }
    out
}

/// What a screen reader hears of an annotation.
pub fn label(a: &Annotation) -> String {
    let more = [place(a), quote(a).map(line), comment(a).map(line)];
    more.into_iter().flatten().fold(list::word(a).to_string(), |label, more| t::library_label_with_state(&label, &more))
}

// ---- What is done with one ----

fn failed(s: &mut App, title: String, details: Option<String>) {
    s.library.failed = Some(Failed { title, details, shown: false });
}

/// A file that is read here: a PDF or a book.
pub fn is_read(name: &str) -> bool {
    FileKind::of_name(name).is_some()
}

/// A double click, or Return: the file, the note in its editor, or the file where the annotation is.
pub fn open(s: &mut App, part: &Part, tx: &mut Tx) {
    let Some(held) = held(s, &part.dir) else { return };
    match part.of(&held) {
        Some(What::File(f)) => open_file(s, &part.dir, f, tx),
        Some(What::Note(_)) => open_note(s, &part.path(), tx),
        Some(What::Mark(f, a)) => open_mark(s, &part.dir, f, a, tx),
        None => {}
    }
}

/// A file or a note where it is, in the system's file manager.
pub fn reveal(s: &mut App, part: &Part, tx: &mut Tx) {
    actions::reveal_path(s, &part.path(), tx);
}

/// A file of the item in `dir`: one that is read here in a tab, anything else shown where it is. Never opened with
/// what the system would: a project can be someone else's, and carry a program.
fn open_file(s: &mut App, dir: &Path, f: &File, tx: &mut Tx) {
    let main = |i: &usize| s.library.data.as_ref().is_some_and(|d| d.lib.items[*i].main_attachment() == Some(f.name.as_str()));
    let item = s.library.data.as_ref().and_then(|d| d.at(dir)).filter(main);
    if let Some(i) = item {
        actions::open_item(s, i, tx);
    } else if !f.on_disk {
        failed(s, t::library_attachment_missing().to_string(), None);
    } else if is_read(&f.name) {
        remember::record_search(s);
        s.open_path(dir.join(&f.name));
        // The keys go to the document (`actions::open_item`).
        tx.blur();
    } else {
        actions::reveal_path(s, &dir.join(&f.name), tx);
    }
}

/// The note at `path`, in the system's editor: only when what the path leads to is a note itself, and
/// not a program under a note's name.
fn open_note(s: &mut App, path: &Path, tx: &mut Tx) {
    let Some(real) = path.canonicalize().ok().filter(|p| p.is_file() && p.to_str().is_some_and(is_note)) else {
        return actions::reveal_path(s, path, tx);
    };
    if let Err(why) = tx.open_path(&real) {
        failed(s, t::cant_open(super::name_of(path)), Some(why.to_string()));
    }
}

/// The file `f` of the item in `dir`, at `a`.
fn open_mark(s: &mut App, dir: &Path, f: &File, a: &Annotation, tx: &mut Tx) {
    open_file(s, dir, f, tx);
    if f.on_disk {
        let pdf = dir.join(&f.name);
        s.library.going = Some(Going { pdf: pdf.canonicalize().unwrap_or(pdf), id: a.id().map(str::to_string), page: page(a) });
    }
}

/// What Copy takes of one: the words an annotation is on and what was written about them, a note's
/// words, where a file is.
fn words(s: &App, part: &Part) -> Result<String, Failed> {
    let held = held(s, &part.dir);
    Ok(match held.as_ref().and_then(|held| part.of(held)) {
        Some(What::Mark(_, a)) => {
            let both: Vec<&str> = [quote(a), comment(a)].into_iter().flatten().collect();
            if both.is_empty() { list::word(a).to_string() } else { both.join("\n\n") }
        }
        Some(What::File(_)) => part.path().display().to_string(),
        Some(What::Note(_)) => {
            let failed = |e| Failed { title: t::library_file_couldnt_open(last_part(&part.name)), details: Some(errors::why(&e)), shown: false };
            contents::text(&part.path()).map_err(failed)?.trim_end().to_string()
        }
        None => String::new(),
    })
}

/// Copy, of `parts` together.
pub fn copy(s: &mut App, parts: &[Part], tx: &mut Tx) {
    let is_file = |p: &Part| held(s, &p.dir).is_some_and(|held| matches!(p.of(&held), Some(What::File(_))));
    let paths = parts.iter().all(is_file);
    let all: Result<Vec<String>, Failed> = parts.iter().map(|p| words(s, p)).collect();
    match all {
        Ok(all) => copied(s, all.join(if paths { "\n" } else { "\n\n" }), paths, tx),
        Err(failed) => s.library.failed = Some(failed),
    }
}

/// One of an annotation's words copied: those it is on, or its comment.
fn copy_of_mark(s: &mut App, part: &Part, which: fn(&Annotation) -> Option<&str>, tx: &mut Tx) {
    let words = held(s, &part.dir).and_then(|held| match part.of(&held)? {
        What::Mark(_, a) => which(a).map(str::to_string),
        What::File(_) | What::Note(_) => None,
    });
    copied(s, words.unwrap_or_default(), false, tx);
}

fn copied(s: &mut App, words: String, paths: bool, tx: &mut Tx) {
    if !words.is_empty() {
        tx.copy(words);
        notice::show(s, if paths { t::library_copied_path() } else { t::library_copied_text() }.to_string(), None);
    }
}

/// The menu of one, or of several together. `keys`: they are what is selected, so ⌘C takes them too.
pub fn menu(s: &mut App, parts: Vec<Part>, at: At, keys: bool) {
    let plain = |id: &str, words: &'static str| MenuItem::new(id, words).icon(&ic::COPY);
    let copy_as = |id: &str, words: &'static str| if keys { plain(id, words).shortcut_of("library-copy") } else { plain(id, words) };
    let [part] = &parts[..] else {
        let rows = Rows::new().item(copy_as("copy", t::copy()));
        return crate::own_menu::open(s, t::library_tab(), rows.done(), at, move |s, _, tx| copy(s, &parts, tx));
    };
    let Some(held) = held(s, &part.dir) else { return };
    let Some(what) = part.of(&held) else { return };
    let open_it = MenuItem::new("open", t::library_open()).icon(&ic::FILE_DOCUMENT);
    let show = MenuItem::new("reveal", details::reveal_words()).icon(&ic::FOLDER);
    let (name, rows) = match what {
        What::File(f) => {
            let rows = Rows::new().item_if(f.on_disk && is_read(&f.name), open_it).item_if(f.on_disk && ON_DISK, show);
            (last_part(&f.name), rows.group().item_if(ON_DISK, copy_as("copy", t::library_copy_path())))
        }
        What::Note(note) => (note.title.as_str(), Rows::new().item(open_it).item(show).group().item(copy_as("copy", t::library_copy_text()))),
        What::Mark(f, a) => {
            let (quote, comment) = (quote(a).is_some(), comment(a).is_some());
            // The shortcut takes both: it stands where that is the one there is.
            let one = |id: &str, words: &'static str| if quote && comment { plain(id, words) } else { copy_as(id, words) };
            let rows = Rows::new().item_if(f.on_disk, open_it).group();
            (list::word(a), rows.item_if(quote, one("quote", t::library_copy_text())).item_if(comment, one("comment", t::library_copy_comment())))
        }
    };
    let (name, part) = (name.to_string(), part.clone());
    crate::own_menu::open(s, name, rows.done(), at, move |s, picked, tx| {
        match picked {
            "open" => open(s, &part, tx),
            "reveal" => reveal(s, &part, tx),
            "copy" => copy(s, std::slice::from_ref(&part), tx),
            "quote" => copy_of_mark(s, &part, quote, tx),
            "comment" => copy_of_mark(s, &part, comment, tx),
            _ => {}
        }
    });
}

/// Once a frame: the annotation picked gone to, when its PDF is there. Forgotten when that didn't open,
/// or the person is elsewhere by then.
pub fn poll(s: &mut App, tx: &mut Tx) -> bool {
    let Some(going) = &s.library.going else { return false };
    let Some(tab) = s.tabs.get(s.active).filter(|t| !super::home(s) && t.path == going.pdf && t.error.is_none()) else {
        s.library.going = None;
        return false;
    };
    // Being read, or its password asked for: the window wakes when it is in.
    if tab.doc.is_none() {
        return false;
    }
    if !tab.view.placed {
        tx.wake_after(Duration::from_millis(16));
        return false;
    }
    // A book's are on its pages once those are all known.
    if book::waits(s, s.active) {
        return false;
    }
    if let Some(g) = s.library.going.take() {
        let in_book = g.id.as_ref().and_then(|id| book::pages(s, s.active)?.get(id).copied());
        list::go(s, g.id, in_book.unwrap_or(g.page), None);
    }
    true
}
