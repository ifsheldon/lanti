//! The reading shelf: the tab beside the library's, what the person comes back to, whichever
//! project it is in. The PDFs opened from outside every project first, then a row for each
//! project, the one read in last at the top: its papers being read, the last opened first, and
//! after them the newest not opened yet. Which papers and in what order is the library's
//! (`lanti_library::shelf`).
//!
//! The open project's papers are at hand. The others are read from disk on a thread each time
//! the shelf comes into view, and stand as they were last seen until that is done.

use super::back::Back;
use super::remember::{self, Status};
use super::{KEEP_SHOWN, detail, view};
use crate::app::App;
use crate::background::Lane;
use crate::own_menu::{At, Item as MenuItem, Rows};
use crate::tokens::{self, Tokens};
use crate::windows::Id;
use lanti_library::listing;
use lanti_library::shelf::{Paper as Known, Shelf, Stage};
use reader_core::Document;
use reader_i18n::t;
use rune::{Align, Color, Cursor, El, Icon, Pixels, PointerPress, SurfaceFit, TextStyle, Tx, col, el, icon, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit, ScrollBar};
use rune_theme_opencode::icons as ic;
use rune::time::Instant;
use std::collections::{BTreeMap, HashMap, HashSet};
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
/// A card: the first page over the title, as a book stands with its cover out. As many in a row
/// as fit.
const CARD: [f32; 2] = [144.0, 238.0];
const PAD: f32 = 12.0;
/// The first page as a card draws it (`recents::THUMB`'s shape).
const COVER: [f32; 2] = [CARD[0] - 2.0 * PAD, 155.0];

#[derive(Default)]
pub struct State {
    /// The shelf is the tab showing, of the two that aren't documents.
    pub on: bool,
    /// What it shows changed since `rows` was made.
    pub stale: bool,
    /// It was showing the last time `poll` looked.
    was: bool,
    rows: Vec<Row>,
    /// `Shared::rev` as last looked.
    seen: u64,
    /// When the other projects were first asked for, until they're in: the rows wait that long for them, up to
    /// [`KEEP_SHOWN`], so the ones at hand aren't pushed down a moment after they show.
    asked: Option<Instant>,
    /// The projects whose row shows every card.
    whole: HashSet<PathBuf>,
}

/// What every window's shelf shows from.
#[derive(Default)]
pub struct Shared {
    /// The projects no window has open, as last read, by root.
    elsewhere: HashMap<PathBuf, Project>,
    reading: Option<Receiver<Vec<Project>>>,
    covers: Covers,
    /// The papers each window's rows have: the first pages kept.
    wanted: BTreeMap<Id, HashSet<PathBuf>>,
    /// Bumped when `elsewhere` was read.
    rev: u64,
}

impl Shared {
    /// Window `id` closed.
    pub(super) fn closed(&mut self, id: Id) {
        self.wanted.remove(&id);
    }
}

impl Back {
    /// First pages that came in, and the other projects once they've been read.
    pub(super) fn pump_shelf(&self) {
        let mut changed = false;
        {
            let mut st = self.shelf.borrow_mut();
            let c = &mut st.covers;
            while let Ok(mut cover) = c.rx.try_recv() {
                cover.px.set(cover.size[0], cover.size[1], std::mem::take(&mut cover.rgba));
                if let Some(at) = c.got.get_mut(&cover.path) {
                    *at = Some(cover);
                    changed = true;
                }
            }
            match st.reading.as_ref().map(Receiver::try_recv) {
                Some(Ok(read)) => {
                    st.elsewhere = read.into_iter().map(|p| (p.root.clone(), p)).collect();
                    st.reading = None;
                    st.rev += 1;
                    changed = true;
                }
                // Its thread is gone without an answer: what is at hand shows.
                Some(Err(std::sync::mpsc::TryRecvError::Disconnected)) => {
                    st.reading = None;
                    st.rev += 1;
                    changed = true;
                }
                Some(Err(std::sync::mpsc::TryRecvError::Empty)) | None => {}
            }
        }
        if changed {
            self.redraw();
        }
    }
}

/// A paper as the shelf shows and opens it, whichever project it's in.
#[derive(Clone, Debug)]
struct Paper {
    /// Its item's folder.
    dir: PathBuf,
    path: PathBuf,
    hash: Option<String>,
    added: Option<String>,
    title: String,
    /// The year and the authors.
    about: String,
}

struct Project {
    root: PathBuf,
    papers: Vec<Paper>,
}

/// One project's row.
struct Row {
    root: PathBuf,
    name: String,
    cards: Vec<Card>,
}

struct Card {
    paper: Paper,
    /// Being read; else not opened yet.
    reading: bool,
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
        return Some(Cover { path: job.path, pages, size: [w, h], rgba, px: Pixels::new() });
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
    Some(Cover { path: job.path, pages, size: [w, h], rgba, px: Pixels::new() })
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

/// Once a frame (after `Back::pump`): the other projects asked for when the shelf comes into view,
/// and the rows again when what they show changed.
pub fn poll(s: &mut App, tx: &mut Tx) -> bool {
    let mut changed = false;
    let on = shown(s);
    if on && !std::mem::replace(&mut s.library.shelf.was, on) {
        look(s);
        s.library.shelf.stale = true;
    }
    let rev = s.library.back.shelf.borrow().rev;
    let st = &mut s.library.shelf;
    st.was = on;
    if std::mem::replace(&mut st.seen, rev) != rev {
        (st.asked, st.stale) = (None, true);
    }
    if on && let Some(at) = st.asked {
        let left = KEEP_SHOWN.saturating_sub(at.elapsed());
        if left.is_zero() {
            st.asked = None;
            changed = true;
        } else {
            tx.wake_after(left);
        }
    }
    if on && s.library.shelf.stale {
        refresh(s);
        changed = true;
    }
    changed
}

/// The open project's root, when its papers are at hand.
fn open_root(s: &App) -> Option<&Path> {
    s.library.data.as_ref().filter(|_| !s.library.stale()).map(|d| d.lib.project.root.as_path())
}

/// Reads every project no window has open again, on a thread.
fn look(s: &mut App) {
    let back = std::rc::Rc::clone(&s.library.back);
    let mut st = back.shelf.borrow_mut();
    if st.reading.is_some() {
        return;
    }
    let roots: Vec<PathBuf> = s.library.projects.iter().filter(|p| back.data(&p.path).is_none()).map(|p| p.path.clone()).collect();
    if roots.is_empty() {
        st.elsewhere.clear();
        return;
    }
    let (tx, rx) = channel();
    let spawned = crate::background::spawn("shelf-projects", move || {
        let read = roots.into_iter().filter_map(read_project).collect();
        // Not sent: the app is quitting.
        if tx.send(read).is_ok() {
            super::wake();
        }
    });
    match spawned {
        Ok(_) => {
            if st.elsewhere.is_empty() {
                s.library.shelf.asked = Some(Instant::now());
            }
            st.reading = Some(rx);
        }
        Err(e) => tracing::warn!("couldn't read the other projects for the shelf: {e}"),
    }
}

/// One that doesn't open (moved away, a drive not connected) has no row: the library's own view
/// of it says why.
fn read_project(root: PathBuf) -> Option<Project> {
    let project = lanti_library::Project::open(&root, crate::brand::PROJECT_FILE).inspect_err(|e| tracing::debug!("no shelf row for {}: {e}", root.display())).ok()?;
    let items = lanti_library::scan::scan(&project).items;
    let on_disk: Vec<&lanti_library::Item> = lanti_library::shelf::on_disk(&items).map(|(_, it)| it).collect();
    let papers = lanti_library::scan::par_map(&on_disk, |it| paper_of(it, &listing::listing(it), lock_hash(it))).into_iter().flatten().collect();
    Some(Project { root, papers })
}

fn lock_hash(item: &lanti_library::Item) -> Option<String> {
    let main = item.main_attachment()?;
    item.lock.iter().find(|e| e.name == main)?.hash.clone()
}

fn paper_of(item: &lanti_library::Item, r: &listing::Listing, hash: Option<String>) -> Option<Paper> {
    Some(Paper { dir: item.dir.clone(), path: super::main_attachment(item)?, hash, added: item.added.clone(), title: r.title.clone(), about: meta(&[&r.year, &r.authors]) })
}

/// The rows again, from the open project's items and the others' as last read.
fn refresh(s: &mut App) {
    s.library.shelf.stale = false;
    let stage = |st: Status| match st {
        Status::Unread => Stage::Unread,
        Status::Reading => Stage::Reading,
        Status::Read => Stage::Read,
    };
    let back = std::rc::Rc::clone(&s.library.back);
    // A project some window has open, as it is now; the others as last read.
    let open: HashMap<&Path, std::rc::Rc<super::Data>> = s.library.projects.iter().filter_map(|k| Some((k.path.as_path(), back.data(&k.path)?))).collect();
    let mut sh = back.shelf.borrow_mut();
    let rows: Vec<Row> = {
        // When the store first saw each of the others decides what is unread there.
        for p in s.library.projects.iter().filter(|k| !open.contains_key(k.path.as_path())).filter_map(|k| sh.elsewhere.get(&k.path)) {
            back.remember.borrow_mut().first_seen(&p.root, || p.papers.iter().filter_map(|p| lanti_library::time::parse_utc(p.added.as_deref()?)).max().unwrap_or(0));
        }
        let (r, trash) = (back.remember.borrow(), back.trash.borrow());
        let known: Vec<(PathBuf, String)> = s.library.projects.iter().map(|p| (p.path.clone(), super::project_name(p))).collect();
        let mut shelves: Vec<((PathBuf, String), Shelf)> = Vec::new();
        for (root, name) in known {
            let made = if let Some(d) = open.get(root.as_path()) {
                let known = lanti_library::shelf::on_disk(&d.lib.items).filter(|(_, it)| !trash.hides(&it.dir)).map(|(index, it)| Known {
                    index,
                    stage: r.hash_of(it).and_then(|h| r.status(&root, h, it.added.as_deref())).map(stage),
                    last_read: r.last_read(it),
                    added: it.added.as_deref(),
                });
                lanti_library::shelf::shelf(known)
            } else if let Some(p) = sh.elsewhere.get(&root) {
                let known = p.papers.iter().enumerate().map(|(index, p)| {
                    let hash = p.hash.as_deref();
                    Known { index, stage: hash.and_then(|h| r.status(&root, h, p.added.as_deref())).map(stage), last_read: hash.and_then(|h| r.opened_at(h)), added: p.added.as_deref() }
                });
                lanti_library::shelf::shelf(known)
            } else {
                continue;
            };
            shelves.push(((root, name), made));
        }
        lanti_library::shelf::stand(shelves)
            .into_iter()
            .map(|((root, name), made)| {
                let paper = |i: usize| match open.get(root.as_path()) {
                    Some(d) => paper_of(&d.lib.items[i], &d.rows[i], r.hash_of(&d.lib.items[i]).map(str::to_string)),
                    None => sh.elsewhere.get(&root).and_then(|p| p.papers.get(i)).cloned(),
                };
                let cards = [(true, &made.reading), (false, &made.next)].into_iter().flat_map(|(reading, l)| l.iter().map(move |&i| (reading, i))).filter_map(|(reading, i)| Some(Card { paper: paper(i)?, reading })).collect();
                Row { root, name, cards }
            })
            .collect()
    };
    let st = &mut s.library.shelf;
    sh.wanted.insert(s.library.me, rows.iter().flat_map(|r| r.cards.iter().map(|c| c.paper.path.clone())).collect());
    let Shared { covers, wanted, .. } = &mut *sh;
    covers.got.retain(|p, _| wanted.values().any(|w| w.contains(p)));
    // A row's first pages as far as the widest one shows, or all of them once it's opened out.
    for r in &rows {
        let n = if st.whole.contains(&r.root) { r.cards.len() } else { fits(CONTENT_W) };
        for c in r.cards.iter().take(n) {
            covers.ask(c.paper.path.clone(), c.paper.hash.clone());
        }
    }
    st.rows = rows;
}

// ---- The view ----

/// How many cards a row `w` wide has room for.
fn fits(w: f32) -> usize {
    let n = ((w + GAP) / (CARD[0] + GAP)).floor().clamp(1.0, 64.0);
    (1..=64).take_while(|&i: &u16| f32::from(i) <= n).count()
}

pub fn body(s: &App, k: &Kit, dark: bool, width: f32) -> El {
    let tk = tokens::tokens(dark);
    let room = width - 2.0 * crate::chrome::INSET;
    let pad = if room < 720.0 { 24.0 } else { 32.0 };
    let w = (room - 2.0 * pad).min(CONTENT_W);
    let mut page = col().w(w).gap(32.0).py(pad);
    let st = &s.library.shelf;
    let pdfs: Vec<El> = s.recent.iter().filter(|p| super::annotations::attachment_of(p).is_none() && !super::reffile::named(p)).enumerate().map(|(i, p)| pdf_card(s, i, p, tk, k)).collect();
    let any = !pdfs.is_empty();
    let tile = open_tile(s, tk, k);
    if any {
        // The place for another at the end, whatever the row leaves out.
        let shown = pdfs.into_iter().take(fits(w).saturating_sub(1).max(1));
        page = page.child(section("shelf-pdfs".into(), text(t::library_shelf_pdfs().to_string()).font(k.ty.small_medium).color(k.c.text_muted).role("heading"), cards(shown.chain([tile.clone()]).collect()), None));
    }
    if st.asked.is_none() {
        page = page.children(st.rows.iter().map(|r| project_row(s, r, w, tk, k)));
        if st.rows.is_empty() {
            page = page.child(nothing(tk, k));
        }
    }
    if !any {
        page = page.child(cards(vec![tile]).key("shelf-open-row"));
    }
    let scroll = col().key("shelf-scroll").w_full().grow(1.0).min_h(0.0).fill(tk.bg_surface).scroll(rune::ScrollSpec::default()).child(col().w_full().items_center().child(page)).scroll_bar(k);
    view::frame(col().w_full().h_full().child(toolbar(k)).child(scroll), k, false)
}

/// What starts a PDF of its own.
fn toolbar(k: &Kit) -> El {
    let c = &k.c;
    let quiet = |key: &'static str, words: &str, i: &'static Icon, f: fn(&mut App, &mut Tx)| Button::new(words.to_string()).variant(ButtonVariant::GhostMuted).control_size(ControlSize::Small).icon(i).on_press(f).build(k).key(key);
    let scan = cfg!(feature = "scanner").then(|| quiet("shelf-scan", t::start_scan(), &crate::tools::SCANNER, crate::scan::new_document));
    row()
        .key("shelf-toolbar")
        .role("toolbar")
        .w_full()
        .h(crate::chrome::TOOLBAR_H)
        .px(8.0)
        .gap(4.0)
        .center_y()
        .border_sides([0.0, 0.0, 1.0, 0.0], c.border_weak)
        .child(el().grow(1.0))
        .child(quiet("shelf-blank", t::start_new_blank(), &crate::tools::BLANK_PAGE, |s, _| crate::start::new_blank(s)))
        .child(quiet("shelf-merge", t::merge_pdfs(), &crate::tools::SPLIT_PAGES, crate::edit::split_merge::open_merge))
        .children(scan)
        .child(Button::new(t::open().to_string()).variant(ButtonVariant::Neutral).control_size(ControlSize::Small).icon(&ic::OPEN_FILE).on_press(|_: &mut App, tx: &mut Tx| crate::commands::open_dialog(tx)).build(k).key("shelf-open"))
}

/// A row under its heading, what acts on it at the heading's end.
fn section(key: String, heading: El, body: El, end: Option<El>) -> El {
    col().key(key).w_full().gap(8.0).child(row().w_full().h(24.0).center_y().child(heading).child(el().grow(1.0)).children(end)).child(body)
}

/// Cards side by side; more lines of them only when there are more than the row has room for.
fn cards(cards: Vec<El>) -> El {
    row().w_full().gaps(GAP, GAP).flex_wrap().directional_focus().children(cards)
}

/// A project: its name, which goes to it in the library, and its papers.
fn project_row(s: &App, r: &Row, w: f32, tk: &Tokens, k: &Kit) -> El {
    let whole = s.library.shelf.whole.contains(&r.root);
    let n = if whole { r.cards.len() } else { fits(w) };
    let root = r.root.clone();
    let name = Button::new(r.name.clone())
        .variant(ButtonVariant::GhostMuted)
        .control_size(ControlSize::Small)
        .icon(&ic::ARCHIVE)
        .on_press(move |s: &mut App, _: &mut Tx| {
            super::show(s);
            super::switch(s, root.clone());
        })
        .build(k)
        .key(format!("shelf-project-{}", r.root.display()))
        // The button's own inset out of the way: its words line up with the cards.
        .ml(-8.0);
    let root = r.root.clone();
    let more = (whole && r.cards.len() > fits(w) || r.cards.len() > n).then(|| {
        Button::new(if whole { t::collapse() } else { t::show_all() }.to_string())
            .variant(ButtonVariant::GhostMuted)
            .control_size(ControlSize::Small)
            .on_press(move |s: &mut App, _: &mut Tx| {
                let st = &mut s.library.shelf;
                if !st.whole.remove(&root) {
                    st.whole.insert(root.clone());
                }
                st.stale = true;
            })
            .build(k)
            .key(format!("shelf-all-{}", r.root.display()))
    });
    section(format!("shelf-row-{}", r.root.display()), name, cards(r.cards.iter().take(n).map(|c| paper_card(s, &r.root, c, tk, k)).collect()), more)
}

/// A first page on its paper, white in both appearances as the pages are.
fn paper_px(px: Option<&Pixels>, dark: bool) -> El {
    let [w, h] = COVER;
    let edge = (!dark).then(|| el().absolute(0.0, 0.0).size(w, h).radius(4.0).border(1.0, Color::BLACK.alpha(0.10)));
    el().size(w, h).radius(4.0).fill(Color::WHITE).clip_rounded(4.0).a11y_hidden().children(px.map(|px| el().size(w, h).pixels_fit(px, SurfaceFit::Fill))).children(edge)
}

/// What every card is: a raised surface that opens something.
fn card(key: String, name: String, tk: &Tokens, k: &Kit) -> El {
    col()
        .key(key)
        .role("button")
        .label(name)
        .size(CARD[0], CARD[1])
        .padding(PAD)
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
fn place(s: &App, p: &Paper) -> Option<(usize, Option<usize>)> {
    let pages = s.library.back.shelf.borrow().covers.of(&p.path).map(|c| c.pages);
    let page = remember::store(s).page(p.hash.as_deref()?)? as usize + 1;
    Some((pages.map_or(page, |n| page.min(n.max(1))), pages))
}

/// How far that is: the accent's, over a groove.
fn progress((page, pages): (usize, Option<usize>), w: f32, tk: &Tokens) -> El {
    let count = |n: usize| f32::from(u16::try_from(n).unwrap_or(u16::MAX));
    let part = pages.map_or(0.0, |n| (count(page) / count(n.max(1))).min(1.0));
    row().w(w).h(4.0).radius(2.0).fill(tk.text_strong.alpha(0.08)).a11y_hidden().child(el().w((w * part).max(4.0)).h(4.0).radius(2.0).fill(tk.accent))
}

/// A paper: its first page, its title, and how far it has been read, or whose it is when it
/// hasn't been opened yet.
fn paper_card(s: &App, root: &Path, c: &Card, tk: &Tokens, k: &Kit) -> El {
    let p = &c.paper;
    let shared = s.library.back.shelf.borrow();
    let cover = shared.covers.of(&p.path);
    let small = k.ty.small.features(crate::chrome::TNUM);
    let at = place(s, p).filter(|_| c.reading);
    let foot = match at {
        Some(at) => {
            let words = at.1.map_or_else(|| t::library_shelf_page(at.0), |n| [at.0, n].map(|n| n.to_string()).join(" / "));
            row().w_full().gap(8.0).center_y().child(progress(at, 48.0, tk)).child(text(words).font(small).color(tk.text_muted).dir(rune::Direction::Ltr).truncate().min_w(0.0).shrink())
        }
        None => text(p.about.clone()).font(small).color(tk.text_muted).truncate().w_full(),
    };
    let read = remember::store(s).opened_at(p.hash.as_deref().unwrap_or_default()).filter(|_| c.reading).and_then(|at| lanti_library::columns::Date::parse(&lanti_library::time::format_utc(at))).map(|d| t::library_shelf_last_read(d.text()));
    let words: Vec<String> = [Some(p.title.clone()).filter(|t| !t.is_empty()), Some(p.about.clone()).filter(|t| !t.is_empty()), at.and_then(|(page, n)| Some(t::library_shelf_page_of(page, n?))), read].into_iter().flatten().collect();
    let words = words.join("\n");
    let (root, paper) = (root.to_path_buf(), p.clone());
    let (menu_root, menu_paper) = (root.clone(), p.clone());
    card(format!("shelf-{}", p.dir.display()), p.title.clone(), tk, k)
        .on_press(move |s: &mut App, tx: &mut Tx| open(s, &root, &paper, tx))
        .on_secondary_press(move |s: &mut App, press: PointerPress, _tx: &mut Tx| menu(s, &menu_root, &menu_paper, press.into()))
        .help(words)
        .children(standing(paper_px(cover.map(|c| &c.px), k.dark), text(p.title.clone()).max_lines(2).wrap(), foot, tk, k))
}

/// A card's parts, top to bottom.
fn standing(page: El, title: El, foot: El, tk: &Tokens, k: &Kit) -> [El; 4] {
    [page, title.font(k.ty.small_medium).color(tk.text_strong).w_full().pt(8.0), el().grow(1.0), foot]
}

/// A PDF from outside every project, as upstream's start screen knows it (`recents`).
fn pdf_card(s: &App, i: usize, path: &Path, tk: &Tokens, k: &Kit) -> El {
    let name = path.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let folder = path.parent().and_then(Path::file_name).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let about = match s.recents.meta.get(path).and_then(|m| m.pages) {
        Some(n) => t::start_recent_detail(&folder, n),
        None => folder,
    };
    let open = path.to_path_buf();
    card(format!("shelf-pdf-{i}"), name.clone(), tk, k)
        .on_press(move |s: &mut App| s.open_path(open.clone()))
        .help(path.display().to_string())
        .children(standing(paper_px(s.recents.thumb(path), k.dark), text(name).max_lines(2).wrap_anywhere(), text(about).font(k.ty.small).color(tk.text_muted).truncate().w_full(), tk, k))
}

/// Where another PDF goes: a press opens the file dialog, a drop anywhere on the shelf opens it.
fn open_tile(s: &App, tk: &Tokens, k: &Kit) -> El {
    col()
        .key("shelf-drop")
        .role("button")
        .label(t::open_a_pdf())
        .size(CARD[0], CARD[1])
        .px(PAD)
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
        .child(text(t::start_drop_pdfs()).font(k.ty.small).color(tk.text_muted).wrap().align(Align::Center))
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

/// The paper's item in the open project, when that is the project it's in: found by its folder,
/// as the project may have been read again since.
fn item_at(s: &App, root: &Path, p: &Paper) -> Option<usize> {
    open_root(s).filter(|o| *o == root)?;
    s.library.data.as_ref()?.lib.items.iter().position(|it| it.dir == p.dir)
}

fn open(s: &mut App, root: &Path, p: &Paper, tx: &mut Tx) {
    match item_at(s, root, p) {
        Some(i) => super::open_item(s, i, tx),
        None => {
            s.open_path(p.path.clone());
            tx.blur();
        }
    }
}

fn menu(s: &mut App, root: &Path, p: &Paper, at: At) {
    let unread = p.hash.as_deref().and_then(|h| remember::store(s).status(root, h, p.added.as_deref())) == Some(Status::Unread);
    let rows = Rows::new()
        .item(MenuItem::new("open", t::library_open()).icon(&ic::FILE_DOCUMENT))
        .item(MenuItem::new("show", t::library_shelf_show()).icon(&ic::ARCHIVE))
        .item(MenuItem::new("reveal", detail::reveal_words()).icon(&ic::FOLDER))
        .group()
        // Off the shelf either way: read, or back among what waits.
        .item(MenuItem::new("read", t::library_mark_read()).icon(&detail::READ))
        .item_if(!unread, MenuItem::new("unread", t::library_mark_unread()).icon(&detail::UNREAD))
        .done();
    let (root, p) = (root.to_path_buf(), p.clone());
    crate::own_menu::open(s, t::library_shelf_tab(), rows, at, move |s, picked, tx| match picked {
        "open" => open(s, &root, &p, tx),
        "show" => {
            super::show(s);
            if open_root(s) == Some(root.as_path()) {
                super::ingest::reveal(s, &p.dir, tx);
            } else {
                super::switch(s, root.clone());
                // Picked once the project has been read (`ingest::reveal_waiting`).
                s.library.reveal_after = Some((root.clone(), p.dir.clone()));
            }
        }
        "reveal" => super::reveal_path(s, &p.path, tx),
        "read" | "unread" => {
            if let Some(hash) = &p.hash {
                remember::set_status(s, hash, if picked == "read" { Status::Read } else { Status::Unread });
            }
        }
        _ => {}
    });
}
