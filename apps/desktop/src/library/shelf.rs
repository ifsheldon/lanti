//! The reading shelf: the tab beside the library's, what the person comes back to. The paper
//! last read with where they left off, the others being read, the newest not opened yet, and
//! the PDFs opened from outside the project, with what upstream's start screen starts besides.
//! Which papers and in what order is the library's (`lanti_library::shelf`).

use super::remember::{self, Status};
use super::{Data, detail, view};
use crate::app::App;
use crate::background::Lane;
use crate::own_menu::{At, Item as MenuItem, Rows};
use crate::tokens::{self, Tokens};
use lanti_library::shelf::{Shelf, Stage};
use reader_core::Document;
use reader_i18n::t;
use rune::{Align, Color, Cursor, El, Icon, Pixels, PointerPress, SurfaceFit, TextStyle, Tx, col, el, icon, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit, ScrollBar};
use rune_theme_opencode::icons as ic;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};

/// The shelf's id in the tab strip.
pub const TAB: &str = "shelf";

/// Books on a shelf (the theme has none).
pub static ICON: Icon = Icon {
    name: "reading-shelf",
    view: 16.0,
    body: r#"<path d="M3 3H5.5V11.5H3V3ZM5.5 4.5H8V11.5H5.5V4.5ZM9.4 4.1L11.7 3.4L14 11L11.7 11.7L9.4 4.1ZM2 13.5H14" fill="none" stroke="currentColor" stroke-linecap="square" stroke-linejoin="round"/>"#,
};

/// The content's widest, and the gap between cards.
const CONTENT_W: f32 = 1080.0;
const GAP: f32 = 12.0;
/// A card's narrowest: as many columns as fit, three at most.
const CARD_MIN: f32 = 280.0;
/// The first page as a card draws it, and as the one last read does (`recents::THUMB`'s shape).
const SMALL: [f32; 2] = [56.0, 72.0];
const LARGE: [f32; 2] = [112.0, 145.0];

#[derive(Default)]
pub struct State {
    /// The shelf is the tab showing, of the two that aren't documents.
    pub on: bool,
    /// What it shows changed since `lists` was made.
    pub stale: bool,
    lists: Shelf,
    covers: Covers,
}

// ---- The first pages ----

/// A paper's first page and how many it has. Drawn on a worker, once: kept in the cache's
/// `covers` folder under the file's content hash (`<hash>.<pages>.png`), which an attachment never changes.
struct Covers {
    lane: Option<Lane<Job>>,
    tx: Sender<Cover>,
    rx: Receiver<Cover>,
    got: HashMap<PathBuf, Option<Cover>>,
}

struct Job {
    path: PathBuf,
    hash: Option<String>,
}

struct Cover {
    path: PathBuf,
    pages: usize,
    size: [u32; 2],
    rgba: Vec<u8>,
    px: Pixels,
    /// The same for the small cards: drawn from the large one, a line of text falls between the
    /// samples and the page reads as noise.
    small: Pixels,
}

/// `rgba` at half its size, each pixel the mean of the four it covers.
fn halved([w, h]: [u32; 2], rgba: &[u8]) -> ([u32; 2], Vec<u8>) {
    let (w, h, to) = (w as usize, h as usize, [w / 2, h / 2]);
    let mut out = Vec::with_capacity(to[0] as usize * to[1] as usize * 4);
    for y in 0..h / 2 {
        for x in 0..w / 2 {
            for c in 0..4 {
                let at = |dx: usize, dy: usize| u32::from(rgba[((y * 2 + dy) * w + x * 2 + dx) * 4 + c]);
                out.push(u8::try_from((at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1) + 2) / 4).unwrap_or(u8::MAX));
            }
        }
    }
    (to, out)
}

/// The most first pages kept on disk; the oldest go past it.
const KEPT: usize = 300;

impl Default for Covers {
    fn default() -> Self {
        let (tx, rx) = channel();
        Covers { lane: None, tx, rx, got: HashMap::new() }
    }
}

impl Covers {
    fn ask(&mut self, path: PathBuf, hash: Option<String>) {
        if self.got.contains_key(&path) {
            return;
        }
        if self.lane.is_none() {
            let dir = crate::app::app_dirs().map(|d| d.cache().join("covers"));
            let tx = self.tx.clone();
            let mut on_disk = dir.as_deref().map(sweep).unwrap_or_default();
            self.lane = Lane::new("shelf-covers", move |job| {
                if let Some(c) = cover(dir.as_deref(), &mut on_disk, job)
                    && tx.send(c).is_ok()
                {
                    crate::boot::wake();
                }
                true
            })
            .ok();
        }
        if let Some(lane) = &self.lane {
            lane.send(Job { path: path.clone(), hash });
            self.got.insert(path, None);
        }
    }

    fn of(&self, path: &Path) -> Option<&Cover> {
        self.got.get(path)?.as_ref()
    }
}

/// What the folder holds, by hash: its pages. The oldest past [`KEPT`] are removed.
fn sweep(dir: &Path) -> HashMap<String, usize> {
    let mut files: Vec<_> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().into_string().ok()?;
            let (hash, pages) = name.strip_suffix(".png")?.split_once('.')?;
            Some((e.metadata().ok()?.modified().ok()?, hash.to_string(), pages.parse::<usize>().ok()?, e.path()))
        })
        .collect();
    files.sort_by_key(|f| std::cmp::Reverse(f.0));
    for f in files.iter().skip(KEPT) {
        // One that stays is tried again next time.
        std::fs::remove_file(&f.3).unwrap_or_default();
    }
    files.truncate(KEPT);
    files.into_iter().map(|(_, hash, pages, _)| (hash, pages)).collect()
}

fn cover(dir: Option<&Path>, on_disk: &mut HashMap<String, usize>, job: Job) -> Option<Cover> {
    let hash = job.hash.as_deref().map(|h| h.trim_start_matches("blake3:")).filter(|h| h.bytes().all(|b| b.is_ascii_hexdigit()));
    let file = |hash: &str, pages: usize| dir.map(|d| d.join(format!("{hash}.{pages}.png")));
    if let Some(hash) = hash
        && let Some(&pages) = on_disk.get(hash)
        && let Some((w, h, rgba)) = file(hash, pages).and_then(|f| std::fs::read(f).ok()).and_then(|b| crate::recents::decode(&b))
    {
        return Some(Cover { path: job.path, pages, size: [w, h], rgba, px: Pixels::new(), small: Pixels::new() });
    }
    let doc = Document::open(&job.path).inspect_err(|e| tracing::debug!("no first page for {}: {e}", job.path.display())).ok()?;
    let pages = doc.page_count();
    let (w, h, rgba) = crate::recents::render(&doc)?;
    // An encrypted paper's first page isn't left unencrypted in the cache (`recents`).
    if let (Some(hash), false) = (hash, doc.is_encrypted())
        && let (Some(dir), Some(file), Some(png)) = (dir, file(hash, pages), crate::recents::encode(w, h, &rgba))
        && reader_core::private::dir(dir).and_then(|()| reader_core::private::write(&file, &png)).is_ok()
    {
        on_disk.insert(hash.to_string(), pages);
    }
    Some(Cover { path: job.path, pages, size: [w, h], rgba, px: Pixels::new(), small: Pixels::new() })
}

// ---- What's on it ----

/// Whether the shelf is the tab showing.
pub fn shown(s: &App) -> bool {
    super::home(s) && s.library.shelf.on
}

pub fn show(s: &mut App) {
    super::show(s);
    s.library.shelf.on = true;
    s.library.shelf.stale = true;
}

/// Once a frame: first pages that came in, and the lists again when what they show changed.
pub fn poll(s: &mut App) -> bool {
    let mut changed = false;
    let c = &mut s.library.shelf.covers;
    while let Ok(mut cover) = c.rx.try_recv() {
        let (size, small) = halved(cover.size, &cover.rgba);
        cover.small.set(size[0], size[1], small);
        cover.px.set(cover.size[0], cover.size[1], std::mem::take(&mut cover.rgba));
        if let Some(at) = c.got.get_mut(&cover.path) {
            *at = Some(cover);
            changed = true;
        }
    }
    if shown(s) && s.library.shelf.stale {
        refresh(s);
        changed = true;
    }
    changed
}

fn refresh(s: &mut App) {
    s.library.shelf.stale = false;
    let Some(d) = &s.library.data else {
        s.library.shelf.lists = Shelf::default();
        return;
    };
    let stage = |it: &lanti_library::Item| {
        if s.library.trash.hides(&it.dir) {
            return None;
        }
        Some(match remember::item_status(s, it)? {
            Status::Unread => Stage::Unread,
            Status::Reading => Stage::Reading,
            Status::Read => Stage::Read,
        })
    };
    let lists = lanti_library::shelf::shelf(&d.lib.items, stage, |it| s.library.remember.last_read(it));
    let asked: Vec<(PathBuf, Option<String>)> =
        lists.reading.iter().chain(&lists.next).filter_map(|&i| super::main_attachment(&d.lib.items[i]).map(|p| (p, remember::item_hash(s, &d.lib.items[i])))).collect();
    let st = &mut s.library.shelf;
    st.lists = lists;
    st.covers.got.retain(|p, _| asked.iter().any(|(a, _)| a == p));
    for (path, hash) in asked {
        st.covers.ask(path, hash);
    }
}

// ---- The view ----

pub fn body(s: &App, k: &Kit, dark: bool, width: f32) -> El {
    let tk = tokens::tokens(dark);
    let room = width - 2.0 * crate::chrome::INSET;
    let pad = if room < 720.0 { 24.0 } else { 32.0 };
    let w = (room - 2.0 * pad).min(CONTENT_W);
    let mut page = col().w(w).gap(32.0).py(pad);
    let lists = &s.library.shelf.lists;
    let data = s.library.data.as_ref();
    if let Some((d, &first)) = data.zip(lists.reading.first()) {
        let rest: Vec<El> = lists.reading.iter().skip(1).map(|&i| paper_card(s, d, i, true, tk, k)).collect();
        page = page.child(section(t::library_shelf_continue(), col().w_full().gap(GAP).child(latest(s, d, first, tk, k)).children((!rest.is_empty()).then(|| grid(rest, w))), k));
    }
    if let Some(d) = data.filter(|_| !lists.next.is_empty()) {
        page = page.child(section(t::library_shelf_next(), grid(lists.next.iter().map(|&i| paper_card(s, d, i, false, tk, k)).collect(), w), k));
    }
    let pdfs: Vec<El> = s.recent.iter().filter(|p| super::annotations::attachment_of(p).is_none()).enumerate().map(|(i, p)| pdf_card(s, i, p, tk, k)).collect();
    if lists.reading.is_empty() && lists.next.is_empty() {
        page = page.child(nothing(tk, k));
    }
    page = page.child(section(t::library_shelf_pdfs(), grid(pdfs.into_iter().chain([open_tile(s, tk, k)]).collect(), w), k));
    let scroll = col().key("shelf-scroll").w_full().grow(1.0).min_h(0.0).fill(tk.bg_surface).scroll(rune::ScrollSpec::default()).child(col().w_full().items_center().child(page)).scroll_bar(k);
    view::frame(col().w_full().h_full().child(toolbar(s, k)).child(scroll), k, false)
}

/// The project whose papers these are, and what starts a PDF of its own.
fn toolbar(s: &App, k: &Kit) -> El {
    let c = &k.c;
    let quiet = |key: &'static str, words: &str, i: &'static Icon, f: fn(&mut App, &mut Tx)| Button::new(words.to_string()).variant(ButtonVariant::GhostMuted).control_size(ControlSize::Small).icon(i).on_press(f).build(k).key(key);
    let scan = cfg!(feature = "scanner").then(|| quiet("shelf-scan", t::start_scan(), &crate::tools::SCANNER, crate::scan::new_document));
    let project = s.library.data.as_ref().map(|d| d.lib.project.display_name());
    row()
        .key("shelf-toolbar")
        .role("toolbar")
        .w_full()
        .h(crate::chrome::TOOLBAR_H)
        .px(8.0)
        .gap(4.0)
        .center_y()
        .border_sides([0.0, 0.0, 1.0, 0.0], c.border_weak)
        .children(project.map(|p| row().gap(6.0).px(8.0).center_y().min_w(0.0).shrink().child(icon(&ic::ARCHIVE, 16.0).color(c.icon_muted)).child(text(p).font(k.ty.ui).color(c.text_muted).truncate().min_w(0.0).shrink())))
        .child(el().grow(1.0))
        .child(quiet("shelf-blank", t::start_new_blank(), &crate::tools::BLANK_PAGE, |s, _| crate::start::new_blank(s)))
        .child(quiet("shelf-merge", t::merge_pdfs(), &crate::tools::SPLIT_PAGES, crate::edit::split_merge::open_merge))
        .children(scan)
        .child(Button::new(t::open().to_string()).variant(ButtonVariant::Neutral).control_size(ControlSize::Small).icon(&ic::OPEN_FILE).on_press(|_: &mut App, tx: &mut Tx| crate::commands::open_dialog(tx)).build(k).key("shelf-open"))
}

fn section(title: &str, body: El, k: &Kit) -> El {
    col().w_full().gap(8.0).child(text(title.to_string()).font(k.ty.small_medium).color(k.c.text_muted).role("heading")).child(body)
}

/// `cards` in as many columns as `w` has room for.
fn grid(cards: Vec<El>, w: f32) -> El {
    let fits = ((w + GAP) / (CARD_MIN + GAP)).floor().clamp(1.0, 3.0);
    let each = ((w - GAP * (fits - 1.0)) / fits).floor();
    // `flex_wrap` by the cards' own width: whole columns, the last row's as wide as the others'.
    row().w_full().gaps(GAP, GAP).flex_wrap().directional_focus().children(cards.into_iter().map(|c| c.w(each)))
}

/// A first page on its paper, white in both appearances as the pages are.
fn paper(px: Option<&Pixels>, [w, h]: [f32; 2], dark: bool) -> El {
    let edge = (!dark).then(|| el().absolute(0.0, 0.0).size(w, h).radius(4.0).border(1.0, Color::BLACK.alpha(0.10)));
    el().size(w, h).radius(4.0).fill(Color::WHITE).clip_rounded(4.0).a11y_hidden().children(px.map(|px| el().size(w, h).pixels_fit(px, SurfaceFit::Fill))).children(edge)
}

/// What every card is: a raised surface that opens something.
fn card(key: String, name: String, tk: &Tokens, k: &Kit) -> El {
    row()
        .key(key)
        .role("button")
        .label(name)
        .cursor(Cursor::Pointer)
        .focusable(true)
        .press_on_return()
        .focus_ring(2.0, 2.0, k.c.border_focus)
        .radius(8.0)
        .fill(tk.bg_raised)
        .border(1.0, tk.border_weak)
        .hover_border(tk.border_strong)
}

fn meta(parts: &[&str]) -> String {
    parts.iter().filter(|p| !p.is_empty()).copied().collect::<Vec<_>>().join(" · ")
}

/// Where the person is in a paper: the page (from 1) and, once its first page is drawn, how many.
fn place(s: &App, d: &Data, i: usize) -> Option<(usize, Option<usize>)> {
    let item = &d.lib.items[i];
    let pages = s.library.shelf.covers.of(&super::main_attachment(item)?).map(|c| c.pages);
    let page = s.library.remember.page(item)? as usize + 1;
    Some((pages.map_or(page, |n| page.min(n.max(1))), pages))
}

fn place_words((page, pages): (usize, Option<usize>)) -> String {
    match pages {
        Some(n) => t::library_shelf_page_of(page, n),
        None => t::library_shelf_page(page),
    }
}

/// How far that is: the accent's, over a groove.
fn progress((page, pages): (usize, Option<usize>), w: f32, tk: &Tokens) -> El {
    let count = |n: usize| f32::from(u16::try_from(n).unwrap_or(u16::MAX));
    let part = pages.map_or(0.0, |n| (count(page) / count(n.max(1))).min(1.0));
    row().w(w).h(4.0).radius(2.0).fill(tk.text_strong.alpha(0.08)).a11y_hidden().child(el().w((w * part).max(4.0)).h(4.0).radius(2.0).fill(tk.accent))
}

/// The paper last read, larger, with the shelf's one button in the accent.
fn latest(s: &App, d: &Data, i: usize, tk: &Tokens, k: &Kit) -> El {
    let (r, item) = (&d.rows[i], &d.lib.items[i]);
    let cover = super::main_attachment(item).and_then(|p| s.library.shelf.covers.of(&p));
    let at = place(s, d, i);
    let small = k.ty.small.features(crate::chrome::TNUM);
    let read = Some(lanti_library::columns::Column::LastRead.text(item, s.library.remember.last_read(item))).filter(|t| !t.is_empty()).map(t::library_shelf_last_read);
    let words = at.map(place_words).into_iter().chain(read).collect::<Vec<_>>();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let about = col()
        .grow(1.0)
        .min_w(0.0)
        .h(LARGE[1])
        .child(text(r.title.clone()).font(TextStyle::new(17.0, 600.0).lh(24.0)).color(tk.text_strong).wrap().max_lines(2))
        .child(text(meta(&[&r.year, &r.venue, &r.authors])).font(k.ty.ui).color(tk.text_muted).truncate().w_full().pt(4.0))
        .child(el().grow(1.0))
        .children(at.map(|at| progress(at, 280.0, tk)))
        .child(
            row().w_full().gap(12.0).center_y().pt(8.0).child(text(meta(&words)).font(small).color(tk.text_muted).truncate().min_w(0.0).shrink().grow(1.0)).child(
                Button::new(t::library_open()).variant(ButtonVariant::Submit).control_size(ControlSize::Large).icon(&ic::FILE_DOCUMENT).on_press(open(d, i)).build(k).key("shelf-continue"),
            ),
        );
    with_menu(card("shelf-latest".into(), r.title.clone(), tk, k), d, i).w_full().padding(16.0).gap(16.0).child(paper(cover.map(|c| &c.px), LARGE, k.dark)).child(about)
}

/// A paper: its first page, its title, whose it is and, when it's being read, how far.
fn paper_card(s: &App, d: &Data, i: usize, reading: bool, tk: &Tokens, k: &Kit) -> El {
    let (r, item) = (&d.rows[i], &d.lib.items[i]);
    let cover = super::main_attachment(item).and_then(|p| s.library.shelf.covers.of(&p));
    let at = place(s, d, i).filter(|_| reading);
    let small = k.ty.small.features(crate::chrome::TNUM);
    let foot = at.map(|at| {
        let words = at.1.map_or_else(|| place_words(at), |n| format!("{} / {n}", at.0));
        row().gap(8.0).center_y().child(progress(at, 96.0, tk)).child(text(words).font(small).color(tk.text_muted).dir(rune::Direction::Ltr))
    });
    let card = with_menu(card(format!("shelf-{}", d.ids[i]), r.title.clone(), tk, k), d, i);
    small_card(card, paper(cover.map(|c| &c.small), SMALL, k.dark), text(r.title.clone()).max_lines(2).wrap(), meta(&[&r.year, &r.authors]), foot, tk, k)
}

fn small_card(card: El, page: El, title: El, about: String, foot: Option<El>, tk: &Tokens, k: &Kit) -> El {
    let words = col()
        .grow(1.0)
        .min_w(0.0)
        .h(SMALL[1])
        .child(title.font(view::title_font(k)).color(tk.text_strong))
        .child(text(about).font(k.ty.small).color(tk.text_muted).truncate().w_full().pt(2.0))
        .child(el().grow(1.0))
        .children(foot);
    card.padding(12.0).gap(12.0).child(page).child(words)
}

/// A PDF from outside the project, as upstream's start screen knows it (`recents`).
fn pdf_card(s: &App, i: usize, path: &Path, tk: &Tokens, k: &Kit) -> El {
    let name = path.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let folder = path.parent().and_then(Path::file_name).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let about = match s.recents.meta.get(path).and_then(|m| m.pages) {
        Some(n) => t::start_recent_detail(&folder, n),
        None => folder,
    };
    let open = path.to_path_buf();
    let card = card(format!("shelf-pdf-{i}"), name.clone(), tk, k).on_press(move |s: &mut App| s.open_path(open.clone()));
    small_card(card, paper(s.recents.thumb(path), SMALL, k.dark), text(name).max_lines(2).wrap_anywhere(), about, None, tk, k)
}

/// Where another PDF goes: a press opens the file dialog, a drop anywhere on the shelf opens it.
fn open_tile(s: &App, tk: &Tokens, k: &Kit) -> El {
    row()
        .key("shelf-drop")
        .role("button")
        .label(t::open_a_pdf())
        .h(SMALL[1] + 24.0)
        .px(16.0)
        .gap(8.0)
        .center()
        .radius(8.0)
        .border(1.0, if s.drop_hover { k.c.border_focus } else { tk.border_strong })
        .border_dash(4.0, 3.0)
        .hover_fill(tk.hover())
        .cursor(Cursor::Pointer)
        .focusable(true)
        .press_on_return()
        .focus_ring(2.0, 2.0, k.c.border_focus)
        .on_press(|_: &mut App, tx: &mut Tx| crate::commands::open_dialog(tx))
        .child(icon(&ic::DOWNLOAD, 16.0).color(k.c.icon_muted))
        .child(text(t::start_drop_pdfs()).font(k.ty.ui).color(tk.text_muted).wrap().min_w(0.0).shrink())
}

/// No paper to go back to or on to.
fn nothing(tk: &Tokens, k: &Kit) -> El {
    col()
        .w_full()
        .items_center()
        .gap(8.0)
        .py(32.0)
        .child(text(t::library_shelf_empty_title()).font(TextStyle::new(20.0, 600.0).lh(28.0)).color(tk.text_strong).wrap().align(Align::Center))
        .child(text(t::library_shelf_empty()).font(k.ty.ui).color(tk.text_muted).wrap().align(Align::Center).max_w(420.0))
        .child(Button::new(t::library_go_to()).variant(ButtonVariant::Neutral).on_press(|s: &mut App| super::show(s)).build(k).key("shelf-to-library").mt(8.0))
}

// ---- What a card does ----

/// Opens the item by its id: the project may have been read again since.
fn open(d: &Data, i: usize) -> impl Fn(&mut App, &mut Tx) + 'static {
    let id = d.ids[i].clone();
    move |s, tx| {
        if let Some(i) = s.library.data.as_ref().and_then(|d| d.by_id.get(&id).copied()) {
            super::open_item(s, i, tx);
        }
    }
}

fn with_menu(card: El, d: &Data, i: usize) -> El {
    let id = d.ids[i].clone();
    card.on_press(open(d, i)).on_secondary_press(move |s: &mut App, p: PointerPress, _tx: &mut Tx| menu(s, &id, p.into()))
}

fn menu(s: &mut App, id: &str, at: At) {
    let Some(item) = s.library.data.as_ref().and_then(|d| Some(&d.lib.items[*d.by_id.get(id)?])) else { return };
    let (dir, hash) = (item.dir.clone(), remember::item_hash(s, item));
    let unread = remember::item_status(s, item) == Some(Status::Unread);
    let rows = Rows::new()
        .item(MenuItem::new("open", t::library_open()).icon(&ic::FILE_DOCUMENT))
        .item(MenuItem::new("show", t::library_shelf_show()).icon(&ic::ARCHIVE))
        .item(MenuItem::new("reveal", detail::reveal_words()).icon(&ic::FOLDER))
        .group()
        // Off the shelf either way: read, or back among what waits.
        .item(MenuItem::new("read", t::library_mark_read()).icon(&detail::READ))
        .item_if(!unread, MenuItem::new("unread", t::library_mark_unread()).icon(&detail::UNREAD))
        .done();
    let id = id.to_string();
    crate::own_menu::open(s, t::library_shelf_tab(), rows, at, move |s, picked, tx| match picked {
        "open" => {
            if let Some(i) = s.library.data.as_ref().and_then(|d| d.by_id.get(&id).copied()) {
                super::open_item(s, i, tx);
            }
        }
        "show" => {
            super::show(s);
            super::ingest::reveal(s, &dir, tx);
        }
        "reveal" => {
            if let Some(path) = s.library.data.as_ref().and_then(|d| d.by_id.get(&id).map(|&i| super::paper_path(&d.lib.items[i]))) {
                super::reveal_path(s, &path, tx);
            }
        }
        "read" | "unread" => {
            if let Some(hash) = &hash {
                remember::set_status(s, hash, if picked == "read" { Status::Read } else { Status::Unread });
            }
        }
        _ => {}
    });
}
