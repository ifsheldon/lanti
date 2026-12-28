//! The window a list of references is made in: the whole of it, to be read through before it is
//! copied, saved or printed. Its style, its language, and the citations instead of the list.

use super::picker::{self, Why, chip};
use super::rich;
use super::sheet::{self, In, Laid, Read, Source, Tongue, Whole};
use super::slot::Slot;
use super::{Asker, What, languages, printing};
use crate::app::App;
use crate::library::backend::{jobs::Job, undo};
use crate::library::export::Scope;
use crate::library::{annotations, details, errors, go_to, kit, name_of, notice};
use crate::own_menu::{self, At, Item as MenuItem, Rows};
use crate::{files, tokens};
use lanti_library::fsio;
use lanti_styles::Format;
use reader_i18n::t;
use rune::time::Instant;
use rune::{El, GrowthSpec, ScrollSpec, TextStyle, Tx, col, el, icon, row, text};
use rune_kit::{Button, ButtonVariant, Dialog, Kit, ScrollBar, SegmentedControl, Spinner};
use rune_theme_opencode::icons as ic;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

const DIALOG: &str = "library-bibliography";
const WIDTH: f32 = 760.0;
const LANGUAGES: &str = "library-bib-languages";
const SAVE: &str = "library-bib-save";
/// The sidebar menus' row that opens it.
const CREATE: &str = "create-bibliography";

/// How long Copy says that it did.
const SAID: Duration = Duration::from_secs(2);
/// Before this nothing says that the papers are being read (interaction.md: no flash of a placeholder).
const SLOW: Duration = Duration::from_millis(400);

pub struct Window {
    what: What,
    /// The papers, being read from their files.
    reading: Option<Job<Result<Read, String>>>,
    read: Option<Read>,
    since: Instant,
    laid: Slot<(In, What), Laid>,
    /// The address of the page to print, once there is one.
    printing: Option<Job<Result<String, String>>>,
    /// The file being written: the back end has the work, which goes on when this window closes.
    saving: Option<PathBuf>,
    /// Copy was pressed before there was anything to copy.
    copy: bool,
    copied: Option<Instant>,
}

impl Window {
    pub fn busy(&self) -> bool {
        self.reading.is_some() || self.laid.busy() || self.printing.is_some() || self.saving.is_some()
    }

    fn whole(&self) -> Whole {
        match self.what {
            What::List => Whole::List,
            What::Citations => Whole::Citations,
        }
    }
}

fn window_mut(s: &mut App) -> Option<&mut Window> {
    s.library.citing.window.as_mut()
}

pub fn open(s: &mut App, from: Source) {
    let (read, reading) = match from {
        Source::Here(entries) => (Some(Read { entries, left: Vec::new() }), None),
        disk @ Source::Disk(..) => (None, Some(Job::spawn("library-cite", move || disk.read()))),
    };
    s.library.citing.window = Some(Window { what: What::List, reading, read, since: Instant::now(), laid: Slot::default(), printing: None, saving: None, copy: false, copied: None });
    // For the menu of languages.
    if s.library.citing.known.is_none() && s.library.citing.reading.is_none() {
        super::read_known(s);
    }
}

fn close(s: &mut App) {
    s.library.citing.window = None;
}

pub fn poll(s: &mut App, tx: &mut Tx) -> bool {
    if s.library.citing.window.is_none() {
        return false;
    }
    let of = super::now(s);
    let Some(w) = window_mut(s) else { return false };
    let mut changed = w.laid.poll();
    if let Some(since) = w.copied {
        let gone = since.elapsed();
        if gone >= SAID {
            w.copied = None;
            changed = true;
        } else {
            tx.wake_after(SAID.saturating_sub(gone));
        }
    }
    let mut wrong = None;
    if let Some(r) = w.reading.as_ref().and_then(Job::poll) {
        w.reading = None;
        match r.unwrap_or_else(|e| Err(errors::why(&e))) {
            Ok(read) => w.read = Some(read),
            Err(why) => wrong = Some(why),
        }
        changed = true;
    }
    if w.reading.is_some() {
        // The spinner, once it is due: it turns by itself.
        let gone = w.since.elapsed();
        if gone < SLOW {
            tx.wake_after(SLOW.saturating_sub(gone));
        } else {
            changed = true;
        }
    }
    if let Some(read) = &w.read {
        let (entries, what) = (Arc::clone(&read.entries), w.what);
        w.laid.want((of.clone(), what), || move || sheet::laid(&of, &entries, what));
    }
    if let Some(r) = w.printing.as_ref().and_then(Job::poll) {
        w.printing = None;
        changed = true;
        match r.unwrap_or_else(|e| Err(errors::why(&e))) {
            // Not for the log: whoever has the address has the page.
            Ok(url) => wrong = tx.open_url_redacted(&url).err().map(|e| e.to_string()),
            Err(why) => wrong = Some(why),
        }
    }
    let now = w.copy && w.read.is_some();
    if now {
        w.copy = false;
    }
    if let Some(why) = wrong {
        // The pill is under a dialog: the window goes.
        close(s);
        super::failed(s, why);
    } else if now {
        copy(s);
    }
    changed
}

/// A list is saved, or isn't: said in the window it was asked for in, or, closed, in another.
pub fn saved(s: &mut App) -> bool {
    let backend = &s.library.backend;
    let Some((_, r)) = backend.citing.borrow_mut().poll(s.library.me, &backend.windows) else { return false };
    // What was asked for is done, or the pill is under a dialog: the window goes either way.
    if window_mut(s).is_some_and(|w| w.saving.is_some()) {
        close(s);
    }
    match r.unwrap_or_else(|e| Err(errors::why(&e))) {
        Ok(path) => notice::show(s, t::library_cite_saved(name_of(&path)), None),
        Err(why) => super::failed(s, why),
    }
    true
}

pub fn copied(s: &mut App) {
    if let Some(w) = window_mut(s) {
        w.copied = Some(Instant::now());
    }
}

// ---- What the buttons do ----

fn copy(s: &mut App) {
    let Some(w) = window_mut(s) else { return };
    match &w.read {
        Some(read) => {
            let (entries, whole) = (Arc::clone(&read.entries), w.whole());
            super::copy(s, Source::Here(entries), whole, Asker::Window);
        }
        None => w.copy = true,
    }
}

/// What writes the list whole, on a thread; HTML as a page, which `print` has print itself.
fn whole_text(s: &App, format: Format, print: bool) -> Option<impl FnOnce() -> Result<String, String> + Send + 'static> {
    let of = super::now(s);
    let w = s.library.citing.window.as_ref()?;
    let (entries, whole) = (Arc::clone(&w.read.as_ref()?.entries), w.whole());
    Some(move || {
        let style = of.find()?;
        let (words, _) = sheet::text(&of, &style, &entries, whole, format)?;
        let lang = style.locale.as_deref().unwrap_or(&of.lang);
        Ok(if format == Format::Html { lanti_styles::render::page(&style.title, &words, lang, print) } else { words })
    })
}

/// Writes the list to `path`. Closing the window doesn't end it, and quitting waits for it.
fn save(s: &mut App, format: Format, path: PathBuf) {
    let Some(text) = whole_text(s, format, false) else { return };
    if let Some(w) = window_mut(s) {
        w.saving = Some(path.clone());
    }
    let job = Job::spawn("library-cite", move || {
        // Never over a library attachment (spec 4.6), as every save the app makes.
        annotations::guard(&path).map_err(|e| e.to_string())?;
        fsio::save(&path, text()?.as_bytes()).map_err(|e| errors::why(&e))?;
        Ok(path)
    });
    s.library.backend.citing.borrow_mut().add(s.library.me, t::library_couldnt_cite(), job);
}

/// The formats a list is saved in: its name, and the extension, which is the menu's id too.
const FORMATS: [(Format, &str, &str); 3] = [(Format::Rtf, "RTF", "rtf"), (Format::Html, "HTML", "html"), (Format::Markdown, "Markdown", "md")];

fn save_menu(s: &mut App) {
    let rows = FORMATS.iter().fold(Rows::new(), |r, (_, name, ext)| r.item(MenuItem::new(*ext, format!("{name}…")))).done();
    own_menu::open(s, t::library_cite_save(), rows, At::Under(SAVE.into()), |s, picked, tx| {
        let Some((format, name, ext)) = FORMATS.into_iter().find(|(.., ext)| *ext == picked) else { return };
        let Some(dir) = s.library.data.as_ref().map(|d| d.lib.project.root.clone()) else { return };
        let title = t::library_bib_create().to_owned();
        let options = rune::FileDialogOptions { title, directory: Some(dir), file_name: Some(format!("{}.{ext}", t::library_bib_list())), ..Default::default() }.filter(name, &[ext]);
        files::ask_save(tx, options, move |s, to, _tx| save(s, format, files::path_of(&to)));
    });
}

/// Printing is the browser's: it lays out a page of text and has every system's print dialog.
fn print(s: &mut App) {
    let Some(text) = whole_text(s, Format::Html, true) else { return };
    if let Some(w) = window_mut(s) {
        w.printing = Some(Job::spawn("library-cite", move || printing::serve(text()?).map_err(|e| e.to_string())));
    }
}

/// "Add it": to the item, its year open for typing.
fn add_year(s: &mut App, key: &str, tx: &mut Tx) {
    let Some(d) = &s.library.data else { return };
    let Some(dir) = d.lib.items.iter().find(|i| i.key == key).map(|i| i.dir.clone()) else { return };
    let root = d.lib.project.root.clone();
    close(s);
    go_to(s, &root, &dir, tx);
    kit::show_details(s);
    details::start_edit(s, &dir, "year", tx);
}

fn pick_language(s: &mut App, picked: &str, _tx: &mut Tx) {
    let of = super::now(s);
    if of.lang != picked {
        super::choose(s, &of.style, Some(picked), Why::Here);
    }
}

/// What the menus of a collection, and of all of them, offer.
pub fn scope_row() -> MenuItem {
    MenuItem::new(CREATE, t::library_create_bibliography())
}

/// Whether `picked` is [`scope_row`], which it then does.
pub fn picked(s: &mut App, picked: &str, scope: impl FnOnce(&App) -> Scope) -> bool {
    let is = picked == CREATE;
    if is {
        let scope = scope(s);
        super::create_of(s, scope);
    }
    is
}

// ---- Drawing ----

fn entry_font() -> TextStyle {
    TextStyle::new(13.0, 400.0).lh(20.0)
}

/// An entry; under one that has no year, that, and the way to add it.
fn line_of(s: &App, n: usize, numbers: f32, k: &Kit) -> Option<El> {
    let laid = s.library.citing.window.as_ref()?.laid.last()?.as_ref().ok()?;
    let line = laid.lines.get(n)?;
    let tk = tokens::tokens(k.dark);
    let bare = laid.no_year.get(line.item).copied().unwrap_or_default();
    let missing = bare.then(|| {
        let key = laid.keys.get(line.item).cloned().unwrap_or_default();
        let small = TextStyle::new(12.0, 400.0).lh(16.0);
        let add = text(t::library_cite_add_year().to_owned())
            .key(format!("library-bib-year-{n}"))
            .role("button")
            .focusable(true)
            .font(small)
            .color(k.c.text_accent)
            .on_press(move |s: &mut App, tx: &mut Tx| add_year(s, &key, tx));
        let indent = if line.number.is_some() { numbers + 8.0 } else { 0.0 };
        row().pt(4.0).pl(indent).gap(6.0).center_y().child(icon(&ic::WARNING, 14.0).color(tk.warning)).child(text(t::library_cite_no_year().to_owned()).font(small).color(tk.warning)).child(add)
    });
    Some(col().w_full().pb(8.0).child(line.el(numbers, laid.hanging, entry_font(), tk.text_strong, k)).children(missing))
}

fn body(w: &Window, side: f32, k: &Kit) -> El {
    let tk = tokens::tokens(k.dark);
    let ground = col().key("library-bib-body").w_full().grow(1.0).min_h(0.0).fill(tk.bg_surface).border_sides([1.0, 0.0, 1.0, 0.0], tk.border_weak);
    let instead = |words: String| row().padding(side).child(text(words).font(k.ty.ui).color(tk.text_muted).wrap().shrink().min_w(0.0));
    let laid = match w.laid.now().or_else(|| w.laid.last()) {
        Some(Err(why)) => return ground.child(instead(super::unusable(why))),
        // Why there is nothing, where it would be: the numbers under it alone say too little.
        Some(Ok(l)) if l.lines.is_empty() => {
            let unread = w.read.as_ref().is_some_and(|r| !r.left.is_empty());
            return ground.child(instead(if !l.skipped.is_empty() {
                sheet::skipped(&l.skipped)
            } else if unread {
                t::library_cite_nothing().to_owned()
            } else {
                t::library_nothing_here_title().to_owned()
            }));
        }
        Some(Ok(l)) => l,
        None if w.since.elapsed() >= SLOW => return ground.center().child(Spinner::new().size(16.0).color(crate::chrome::progress(k, k.c.icon_muted)).build(k)),
        None => return ground,
    };
    let numbers = rich::numbers(&laid.lines, entry_font());
    let dark = k.dark;
    let rows = col().w_full().growth(GrowthSpec::default()).virtual_rows(laid.lines.len(), 48.0, |_: &App, n| format!("library-bib-line-{n}").into(), move |s: &App, n| line_of(s, n, numbers, crate::chrome::kit(dark)).unwrap_or_else(el));
    let list = col().key("library-bib-lines").role("document").label(t::library_bib_list()).focusable(true).focus_ring(0.0, 0.0, rune::Color::TRANSPARENT).w_full().grow(1.0).min_h(0.0).px(side).py(20.0).selection_group(true).scroll(ScrollSpec::default()).child(rows);
    ground.child(list.scroll_bar(k))
}

pub fn dialog(s: &App, w: &Window, k: &Kit, layer: &mut Vec<El>, window_w: f32) {
    let tk = tokens::tokens(k.dark);
    let laid = w.laid.last().and_then(|r| r.as_ref().ok());
    let narrow = window_w < 640.0;
    let side = if narrow { 16.0 } else { 24.0 };
    let title = text(t::library_bib_create().to_owned()).role("heading").font(TextStyle::new(17.0, 600.0).lh(24.0)).color(tk.text_strong);

    let named = match w.laid.last() {
        Some(Ok(l)) => l.title.clone(),
        // The name it was asked for by: it has no other.
        Some(Err(_)) => super::now(s).style,
        None => String::new(),
    };
    let style = chip(named, false).on_press(|s: &mut App, tx: &mut Tx| picker::open(s, Why::Here, tx)).build(k).key("library-bib-style");
    let tongue = laid.filter(|l| l.tongue == Tongue::Free).map(|_| {
        let now = super::now(s).lang;
        chip(languages::name(&now).to_owned(), own_menu::open_under(s, LANGUAGES)).on_press(move |s: &mut App| picker::languages_menu(s, LANGUAGES, &now, pick_language)).build(k).key(LANGUAGES)
    });
    let what = SegmentedControl::new(&[t::library_bib_list(), t::library_bib_citations()], Some(usize::from(w.what == What::Citations))).width(None).fit().label(t::library_bib_create()).on_pick(|s: &mut App, i, _tx: &mut Tx| {
        if let Some(w) = window_mut(s) {
            w.what = if i == 1 { What::Citations } else { What::List };
            w.copied = None;
        }
    });
    let chips = row().gap(8.0).center_y().child(style).children(tongue);
    // A long name beside long words fits the widest dialog alone.
    let choices = if window_w < WIDTH + 32.0 { col().w_full().gap(12.0).child(chips) } else { row().w_full().gap(8.0).center_y().child(chips).child(el().grow(1.0)) };
    let choices = choices.px(side).pb(16.0).child(what.build(k));

    let counts = laid.map(|l| {
        let bare = l.lines.iter().filter(|line| l.no_year.get(line.item).copied().unwrap_or_default()).count();
        let mut words = vec![t::library_items(l.lines.len() as u64)];
        if bare > 0 {
            words.push(t::library_cite_without_year(bare as u64));
        }
        if let Some(r) = w.read.as_ref().filter(|r| !r.left.is_empty()) {
            words.push(sheet::unread(&r.left));
        }
        // With no line at all it stands in the middle.
        if !l.skipped.is_empty() && !l.lines.is_empty() {
            words.push(sheet::skipped(&l.skipped));
        }
        text(words.join(" · ")).role("status").font(k.ty.small.features(crate::chrome::TNUM)).color(tk.text_muted).wrap().shrink().min_w(0.0)
    });
    let ready = laid.is_some_and(|l| !l.lines.is_empty());
    // Copy has the keyboard from the start, and a button that is off can't: pressed before the papers
    // are there, it waits for them.
    let waits = w.laid.last().is_none();
    let print = Button::new(t::print()).variant(ButtonVariant::Ghost).disabled(!ready).on_press(print).build(k).key("library-bib-print");
    let save = Button::new(t::library_cite_save())
        .label_with(|font, ink| row().gap(4.0).center_y().child(text(t::library_cite_save().to_owned()).font(font).color(ink)).child(icon(&ic::CHEVRON_DOWN, 12.0).color(ink)))
        .variant(ButtonVariant::Neutral)
        .disabled(!ready)
        .expanded(own_menu::open_under(s, SAVE))
        .on_press(save_menu)
        .build(k)
        .key(SAVE);
    let done = w.copied.is_some();
    let copy = Button::new(if done { t::library_cite_copied() } else { t::copy() }).variant(ButtonVariant::Submit).icon(if done { &ic::CHECK } else { &ic::COPY }).disabled(!ready && !waits).on_press(copy).build(k).key("library-bib-copy").default_button().autofocus();
    let foot = row().w_full().gap(8.0).center_y().px(side).py(12.0).child(row().grow(1.0).shrink().min_w(0.0).children(counts)).child(print).child(save).child(copy);

    let head = row().w_full().px(side).pt(20.0).pb(12.0).child(title);
    // What can be undone, the project's style perhaps, over the list's foot.
    let undone = crate::chrome::pills(&[], undo::pills(s, k), 72.0, k);
    let all = col().w_full().grow(1.0).min_h(0.0).child(head).child(choices).child(body(w, side, k)).child(foot).children(undone);
    Dialog::new(DIALOG, t::library_bib_create()).header(false).close_button(false).width(WIDTH.min(window_w - 32.0)).height(if narrow { 660.0 } else { 640.0 }).open(true).on_close(close).child(all).build(k, layer);
}
