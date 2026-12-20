//! The library tab: the window's first tab, always there and never closed, showing the current
//! project's items (docs/lantai/design.md 7). Everything it knows about projects and items comes
//! from `reader-library`; this module only keeps what the view needs between frames (which
//! project, the filter, the search, the table's state) and turns presses into the crate's calls.
//!
//! The scan runs on a thread of its own and hands back the library with each item's row already
//! worked out (`reader_library::listing`), so the window shows at once and the table fills in
//! when the scan lands. Rows are sorted once per sort; a keystroke in the search field only
//! filters the sorted order against each row's folded haystack (spec 13.1: one frame).
//!
//! The other tabs' code sees no document while the library shows: `App::tab` answers `None`, so
//! the page commands, the toolbar and the keymap's document layer stand down as they do with no
//! tab open.

pub mod annotation_list;
pub mod annotations;
mod complete;
mod detail;
mod export;
pub mod first_run;
pub mod ingest;
mod menu;
mod notice;
mod platform;
mod prefs;
pub mod remember;
mod sidebar;
mod trash;
pub mod view;
mod watch;

pub use first_run::user_name;

use crate::app::App;
use reader_library::listing::{self, CollectionNode, Column, Listing};
use reader_library::registry::{KnownProject, Registry};
use reader_library::search::Filter;
use reader_library::{Item, Library, Project};
use rune::{TextEdit, Tx, Waker};
use rune_kit::{SortDir, TableState};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, channel};

/// The library tab's id in the tab strip (a document's is its number).
pub const TAB: &str = "library";

/// The library's tab: pinned first, an icon with its name in the tooltip, never closed. Pinned,
/// the strip keeps it in a partition of its own, so no tab or group is dragged before it; it has
/// no tab menu, so it never joins a group. In the vertical rail, unless folded to icons, its name
/// beside the icon, painted as the documents' are (`chrome::strip`).
pub fn tab_item<'a>(s: &App, k: &'a rune_kit::Kit, vertical: bool, compact: bool) -> rune_kit::shell::TabItem<'a, App> {
    let name = reader_i18n::t::library_tab();
    let item = rune_kit::shell::TabItem::new(TAB, if vertical { "" } else { name }).icon(&rune_theme_opencode::icons::ARCHIVE).pinned(true).closable(false).allow_drop_onto(false);
    if !vertical {
        return item;
    }
    let color = if shown(s) { k.c.text_strong } else { k.c.text_base };
    item.help(name).decorate(move |e, _| {
        let e = e.label(name);
        if compact {
            return e;
        }
        let label = rune::text(name).font(k.ty.ui_compact).color(color).truncate_middle().w_full().a11y_hidden();
        e.child(rune::row().pin(Some(32.0), Some(0.0), Some(26.0), Some(0.0)).center_y().child(label))
    })
}

/// The table's key: its rows are keyed inside it.
pub const TABLE: &str = "library-table";
/// The search field's key (the find shortcut focuses it).
pub const SEARCH: &str = "library-search";

/// What the sidebar picked: everything, a collection (and what's below it), or a tag.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub enum Pick {
    #[default]
    All,
    Collection(String),
    Tag(String),
}

/// Where the current project is.
#[derive(Clone, Debug)]
pub enum Load {
    /// The registry has no project yet: the place for the first-run screen (`view::no_project`).
    NoProject,
    Loading(PathBuf),
    /// The project couldn't be opened: its path and why.
    Failed { path: PathBuf, why: String },
    /// The project's folder isn't there (a drive not mounted, moved away): its path (spec 10.1).
    Missing(PathBuf),
    Ready,
}

/// A loaded project and what its rows show, sorted and indexed.
pub struct Data {
    pub lib: Library,
    /// Per item, in `lib.items`' order.
    pub rows: Vec<Listing>,
    /// The table's row ids: each item's folder relative to the project root (unique, unlike a
    /// key two folders can share by mistake).
    pub ids: Vec<String>,
    pub by_id: HashMap<String, usize>,
    /// Items in the sort's order.
    pub sorted: Vec<usize>,
    pub tree: Vec<CollectionNode>,
    pub tags: Vec<(String, usize)>,
}

/// A field of the selected item being edited in place, and why the last write failed.
pub struct FieldEdit {
    pub item: String,
    pub field: &'static str,
    pub edit: TextEdit,
    pub error: Option<String>,
}

/// An action that failed (open, copy), shown as an error pill until closed.
pub struct Failed {
    pub title: String,
    pub details: Option<String>,
    pub shown: bool,
}

pub struct State {
    /// The library tab picked over the documents' (with none open it shows anyway: `shown`).
    pub shown: bool,
    /// The projects the registry knows, the global one first.
    pub projects: Vec<KnownProject>,
    pub global: Option<PathBuf>,
    pub current: Option<PathBuf>,
    pub load: Load,
    pub data: Option<Data>,
    pub pick: Pick,
    pub search: TextEdit,
    pub table: TableState,
    /// Indices into `data.rows`, in the order shown.
    pub visible: Vec<usize>,
    pub sort: (Column, bool),
    /// Collections folded in the sidebar, by path.
    pub folded: HashSet<String>,
    pub field: Option<FieldEdit>,
    /// The tag being typed, and why the last add failed.
    pub tag: Option<(TextEdit, Option<String>)>,
    pub failed: Option<Failed>,
    /// The citation key or BibTeX just copied: its button shows a check until the selection moves.
    pub copied: Option<&'static str>,
    /// Papers coming in: the queue, its rows "recognising…", what came of them.
    pub ingest: ingest::Queue,
    /// The first-run screen's fields, and Settings' name field.
    pub first: first_run::Form,
    /// The project's reference directories watched for changes made elsewhere.
    watch: watch::Watch,
    /// Items moved out of view by Delete, still on disk until their Undo's time is up.
    pub trash: trash::Pending,
    /// The neutral hint pill: what Delete did (Undo), a duplicate (Add anyway).
    notice: Option<notice::Notice>,
    /// The citation key being renamed in the details pane, and why the last try failed.
    pub key_edit: Option<FieldEdit>,
    /// The sidebar's and the details pane's widths, and whether each shows.
    pub panes: prefs::Panes,
    /// What's remembered outside the project: reading places and status, recent searches.
    pub remember: remember::Remember,
    /// An incomplete item being looked up again (Try again).
    pub completing: complete::Completing,
    /// Export BibTeX… writing the project's `.bib`.
    exporting: export::Exporting,
    /// Where files being dragged over the library would go: a collection's row or an item's.
    pub drop_at: Option<String>,
    rx: Option<Receiver<Loaded>>,
    /// Bumped per load, so a slow scan of a project switched away from is dropped.
    generation: u64,
    /// Load and keystroke timings for `READER_TRACE`.
    trace: bool,
    /// The scan under way reads the shown project again (a watcher's rescan): what's selected,
    /// picked and being edited stays.
    keep: bool,
}

struct Loaded {
    generation: u64,
    path: PathBuf,
    result: Result<Data, Unread>,
    ms: f64,
}

/// Why a project wasn't read.
enum Unread {
    /// Its folder isn't there.
    Missing,
    Failed(String),
}

/// Settings ▸ General ▸ Library: the name and the recognition switch.
pub fn settings(s: &App, k: &rune_kit::Kit) -> rune::El {
    first_run::settings(s, k)
}

/// The window closing: the places of library attachments kept; Deletes still waiting on their
/// Undo go to the trash now.
pub fn on_quit(s: &mut App) {
    // The trash first: what it forgets goes out with the remembered state's last flush.
    trash::on_quit(s);
    remember::quit(s);
}

/// A tab is opening a file (`App::open_path`): a library attachment's place, as remembered.
pub fn opening(s: &mut App) {
    remember::opening(s);
}

/// Tab `i` is closing: a library attachment's place kept.
pub fn closing(s: &mut App, i: usize) {
    remember::closing(s, i);
}

/// Wakes the window when a scan lands (set once Rune hands the app its waker).
static WAKER: Mutex<Option<Waker>> = Mutex::new(None);

pub fn set_waker(w: Waker) {
    *WAKER.lock().unwrap_or_else(|e| e.into_inner()) = Some(w);
}

/// Wake the window from another thread (a scan landing, the watcher, ingest's worker).
pub(crate) fn wake() {
    if let Some(w) = WAKER.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        w();
    }
}

fn registry_path() -> Option<PathBuf> {
    reader_library::dirs::app_config_dir(crate::brand::BUNDLE_ID).map(|d| d.join("projects.toml"))
}

impl Default for State {
    fn default() -> State {
        State::new()
    }
}

impl State {
    /// The library as the window opens, its project's scan started. It shows while no document
    /// is open (`shown`), so a launch with files to open goes straight to them.
    pub fn new() -> State {
        let trace = std::env::var_os(crate::brand::env_var("TRACE")).is_some();
        let p = prefs::load();
        let mut table = TableState::new().key(TABLE).multi_select(true);
        for (id, w) in &p.widths {
            table.set_column_width(id.clone(), *w);
        }
        let sort = (p.sort, p.descending);
        table.set_sort(sort.0.id(), if sort.1 { SortDir::Descending } else { SortDir::Ascending });
        let mut s = State {
            shown: false,
            projects: Vec::new(),
            global: None,
            current: None,
            load: Load::NoProject,
            data: None,
            pick: Pick::All,
            search: TextEdit::new(""),
            table,
            visible: Vec::new(),
            sort,
            folded: HashSet::new(),
            field: None,
            tag: None,
            failed: None,
            copied: None,
            ingest: ingest::Queue::default(),
            first: first_run::Form::default(),
            watch: watch::Watch::default(),
            trash: trash::Pending::default(),
            notice: None,
            key_edit: None,
            panes: p.panes,
            remember: remember::Remember::default(),
            completing: complete::Completing::default(),
            exporting: export::Exporting::default(),
            drop_at: None,
            rx: None,
            generation: 0,
            trace,
            keep: false,
        };
        s.read_registry();
        let start = p.project.filter(|p| s.projects.iter().any(|k| &k.path == p)).or_else(|| s.global.clone()).or_else(|| s.projects.first().map(|k| k.path.clone()));
        if let Some(path) = start {
            s.open(path);
        }
        s
    }

    /// The registry again: the projects, global first.
    fn read_registry(&mut self) {
        let reg = registry_path().map(|p| Registry::load(&p));
        let (mut projects, global) = match reg {
            Some(Ok(r)) => (r.projects(), r.global()),
            Some(Err(e)) => {
                tracing::warn!("the project registry doesn't read: {e}");
                (Vec::new(), None)
            }
            None => (Vec::new(), None),
        };
        if let Some(g) = &global {
            if let Some(i) = projects.iter().position(|p| &p.path == g) {
                let p = projects.remove(i);
                projects.insert(0, p);
            } else {
                projects.insert(0, KnownProject { path: g.clone(), name: None });
            }
        }
        (self.projects, self.global) = (projects, global);
    }

    /// Start reading the project at `path` on a thread; the table empties until it lands.
    pub fn open(&mut self, path: PathBuf) {
        self.current = Some(path.clone());
        self.load = Load::Loading(path.clone());
        self.data = None;
        self.visible.clear();
        self.pick = Pick::All;
        self.field = None;
        self.tag = None;
        self.key_edit = None;
        self.table.reset_selection();
        self.scan(path, false);
    }

    /// Read the shown project again on a thread (the watcher saw more than a few items change):
    /// the table stays as it is until the new one lands.
    pub fn rescan(&mut self) {
        if let (Some(path), Load::Ready) = (self.current.clone(), &self.load) {
            self.scan(path, true);
        }
    }

    pub fn rescanning(&self) -> bool {
        self.keep && self.rx.is_some()
    }

    fn scan(&mut self, path: PathBuf, keep: bool) {
        self.generation += 1;
        self.keep = keep;
        let generation = self.generation;
        let (tx, rx) = channel();
        self.rx = Some(rx);
        let sort = self.sort;
        let _ = crate::background::spawn("library-scan", move || {
            let t0 = rune::time::now();
            let result = if path.is_dir() { Project::open(&path, crate::brand::PROJECT_FILE).map(|p| build(reader_library::scan::scan(&p), sort)).map_err(|e| Unread::Failed(e.message.clone())) } else { Err(Unread::Missing) };
            let ms = t0.elapsed().as_secs_f64() * 1000.0;
            let _ = tx.send(Loaded { generation, path, result, ms });
            wake();
        });
    }

    pub fn ready(&self) -> Option<&Data> {
        self.data.as_ref()
    }

    /// The selected item's index in `data.rows`.
    pub fn selected(&self) -> Option<usize> {
        let d = self.data.as_ref()?;
        self.table.cursor().and_then(|id| d.by_id.get(id).copied())
    }

    pub fn selected_item(&self) -> Option<&Item> {
        Some(&self.data.as_ref()?.lib.items[self.selected()?])
    }

    /// The rows the sidebar's pick and the search leave, in the sort's order.
    fn refilter(&mut self) {
        let Some(d) = &self.data else {
            self.visible.clear();
            return;
        };
        let t0 = rune::time::now();
        let words = reader_library::search::query_words(&self.search.text);
        let filter = match &self.pick {
            Pick::All => None,
            Pick::Collection(c) => Some(Filter { collection: Some(c.clone()), ..Filter::default() }),
            Pick::Tag(t) => Some(Filter { tags: vec![t.clone()], ..Filter::default() }),
        };
        // Items Delete moved out of view stay out until their Undo's time is up.
        let gone = &self.trash;
        self.visible = d.sorted.iter().copied().filter(|&i| filter.as_ref().is_none_or(|f| f.matches(&d.lib.items[i])) && reader_library::search::hay_matches(&d.rows[i].hay, &words) && !gone.hides(&d.lib.items[i].dir)).collect();
        if self.trace {
            eprintln!("trace: library filtered {} of {} in {:.2} ms", self.visible.len(), d.rows.len(), t0.elapsed().as_secs_f64() * 1000.0);
        }
    }

    fn resort(&mut self) {
        if let Some(d) = &mut self.data {
            d.sorted = listing::sorted(&d.rows, self.sort.0, self.sort.1);
        }
        self.refilter();
    }
}

/// The rows, ids, sort, tree and tags of a scanned project: on the scan's thread.
fn build(lib: Library, sort: (Column, bool)) -> Data {
    let rows: Vec<Listing> = reader_library::scan::par_map(&lib.items, listing::listing);
    let ids: Vec<String> = lib.items.iter().map(Item::rel_dir).collect();
    let by_id = ids.iter().enumerate().map(|(i, id)| (id.clone(), i)).collect();
    let sorted = listing::sorted(&rows, sort.0, sort.1);
    let tree = listing::collection_tree(&lib.items, &lib.collections);
    let tags = listing::tag_counts(&lib.items);
    Data { lib, rows, ids, by_id, sorted, tree, tags }
}

/// Whether the library is the tab showing: picked, or no document is open.
pub fn shown(s: &App) -> bool {
    s.library.shown || s.tabs.is_empty()
}

/// To the library tab.
pub fn show(s: &mut App) {
    if !s.library.shown {
        s.library.shown = true;
        s.search_open = false;
        s.goto_open = false;
    }
}

/// Away from the library, to the document tab `App::activate` or an open goes to: true when
/// the library was showing.
pub fn leave(s: &mut App) -> bool {
    if !s.library.shown {
        return false;
    }
    s.library.shown = false;
    s.library.field = None;
    s.library.tag = None;
    s.reveal_tab = true;
    crate::tiles::sync(s);
    true
}

/// Ctrl+Tab and Ctrl+Shift+Tab through the library too: it's the first tab. True when it moved.
pub fn step_tab(s: &mut App, forward: bool) -> bool {
    let n = s.tabs.len();
    if n == 0 {
        return false;
    }
    if s.library.shown {
        let to = if forward { 0 } else { n - 1 };
        if to == s.active {
            leave(s);
        } else {
            s.activate(to);
        }
        return true;
    }
    if (forward && s.active + 1 == n) || (!forward && s.active == 0) {
        show(s);
        return true;
    }
    false
}

/// A scan is under way (for `--settle`, which waits for the table to fill).
pub fn loading(s: &App) -> bool {
    s.library.rx.is_some()
}

/// The scan landing, the watcher's changes, ingest's results and Undo's time: once a frame.
pub fn poll(s: &mut App, tx: &mut Tx) -> bool {
    let mut changed = landed(s);
    changed |= remember::poll(s, tx);
    changed |= complete::poll(s);
    changed |= export::poll(s);
    changed |= watch::poll(s, tx);
    changed |= ingest::poll(s, tx);
    changed |= trash::poll(s, tx);
    changed |= notice::poll(s, tx);
    changed
}

fn landed(s: &mut App) -> bool {
    let Some(rx) = &s.library.rx else { return false };
    let Ok(l) = rx.try_recv() else { return false };
    let st = &mut s.library;
    st.rx = None;
    if l.generation != st.generation {
        return false;
    }
    let keep = std::mem::take(&mut st.keep);
    match l.result {
        Ok(d) => {
            if st.trace {
                eprintln!("trace: {:>7.1} ms library {}: {} items in {:.1} ms", crate::app::process_ms(), if keep { "read again" } else { "scanned" }, d.rows.len(), l.ms);
            }
            st.data = Some(d);
            st.load = Load::Ready;
            st.refilter();
            watch::start(s);
        }
        Err(Unread::Missing) => {
            st.data = None;
            st.load = Load::Missing(l.path);
            watch::stop(s);
        }
        Err(Unread::Failed(why)) => {
            st.data = None;
            st.load = Load::Failed { path: l.path, why };
            watch::stop(s);
        }
    }
    true
}

/// Read again the items whose folders changed (the watcher, an edit here, ingest): each one read
/// again in place (`Library::reload_item`), one that's gone dropped, a new one (a folder with
/// `ref.bib` the project didn't have) added; the rows, sort, tree and tags made again. What's
/// selected and the scroll stay: rows are keyed by their folder.
pub fn reload_items(s: &mut App, dirs: &[PathBuf]) {
    let st = &mut s.library;
    let Some(d) = &mut st.data else { return };
    let mut moved = false;
    for dir in dirs {
        match d.lib.items.iter().position(|it| &it.dir == dir) {
            Some(i) => {
                if d.lib.reload_item(dir) {
                    d.rows[i] = listing::listing(&d.lib.items[i]);
                } else {
                    d.rows.remove(i);
                    d.ids.remove(i);
                    moved = true;
                }
            }
            None => {
                if !dir.join(reader_library::item::BIB_FILE).is_file() {
                    continue;
                }
                let Some((refs, collection)) = place(&d.lib.project, dir) else { continue };
                let item = Item::load(dir, &refs, collection.clone());
                if !collection.is_empty() && !d.lib.collections.contains(&collection) {
                    d.lib.collections.push(collection);
                    d.lib.collections.sort();
                }
                d.rows.push(listing::listing(&item));
                d.ids.push(item.rel_dir());
                d.lib.items.push(item);
                moved = true;
            }
        }
    }
    if moved {
        d.by_id = d.ids.iter().enumerate().map(|(i, id)| (id.clone(), i)).collect();
    }
    d.tree = listing::collection_tree(&d.lib.items, &d.lib.collections);
    d.tags = listing::tag_counts(&d.lib.items);
    if let Pick::Tag(t) = &st.pick
        && !d.tags.iter().any(|(x, _)| x == t)
    {
        st.pick = Pick::All;
    }
    st.resort();
}

/// An item folder's reference directory (by its name in the project file) and collection.
fn place(p: &Project, dir: &Path) -> Option<(String, Vec<String>)> {
    let (refs, root) = p.refs_dirs().into_iter().find(|(_, r)| dir.starts_with(r))?;
    let rel = dir.strip_prefix(&root).ok()?;
    let mut parts: Vec<String> = rel.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
    parts.pop()?;
    Some((refs, parts))
}

/// The project at `path` becomes the current one.
pub fn switch(s: &mut App, path: PathBuf) {
    if s.library.current.as_ref() == Some(&path) && !matches!(s.library.load, Load::Failed { .. } | Load::Missing(_)) {
        return;
    }
    // What was put in the trash goes now; what was waiting to be added stays out of the new one.
    trash::flush(s);
    ingest::cancel(s);
    watch::stop(s);
    s.library.open(path);
    save_prefs(s);
}

/// The table's sort changed (a header click).
pub fn sort_by(s: &mut App, column: &str, dir: SortDir) {
    let Some(c) = Column::from_id(column) else { return };
    s.library.sort = (c, dir == SortDir::Descending);
    s.library.resort();
    save_prefs(s);
}

pub fn pick(s: &mut App, p: Pick) {
    if s.library.pick != p {
        s.library.pick = p;
        s.library.refilter();
    }
}

pub fn search_changed(s: &mut App) {
    s.library.refilter();
    remember::search_changed(s);
}

/// The cursor moved to another item: what was being edited there goes, the copied mark too.
pub fn selected(s: &mut App) {
    let id = s.library.table.cursor().map(str::to_string);
    if s.library.field.as_ref().is_some_and(|f| Some(&f.item) != id.as_ref()) {
        s.library.field = None;
    }
    s.library.tag = None;
    s.library.copied = None;
    // An item picked from what the search found: the search was used.
    if id.is_some() && !s.library.search.text.trim().is_empty() {
        remember::record_search(s);
    }
}

pub fn save_prefs(s: &App) {
    let st = &s.library;
    let widths = Column::ALL.iter().filter_map(|c| st.table.column_width(c.id()).map(|w| (c.id().to_string(), w))).collect();
    prefs::save(&prefs::Prefs { sort: st.sort.0, descending: st.sort.1, widths, project: st.current.clone(), panes: st.panes });
}

/// The find shortcut in the library: the search field.
pub fn focus_search(_s: &mut App, tx: &mut Tx) {
    tx.focus(SEARCH, true);
    tx.select_all_text(SEARCH);
}

/// The item's main attachment on disk: `<key>.pdf`, else the first PDF it has.
pub fn main_attachment(item: &Item) -> Option<PathBuf> {
    let a = item.attachments();
    a.iter().find(|a| a.primary && a.on_disk).or_else(|| a.iter().find(|a| a.on_disk && a.name.to_ascii_lowercase().ends_with(".pdf"))).map(|a| item.dir.join(&a.name))
}

/// Open the item's main attachment in a tab, or say why it can't be.
pub fn open_item(s: &mut App, index: usize, tx: &mut Tx) {
    let Some(item) = s.library.data.as_ref().and_then(|d| d.lib.items.get(index)) else { return };
    match main_attachment(item) {
        Some(path) => {
            remember::record_search(s);
            s.open_path(path);
            // The keys go to the document, as for one opened any other way: the table (or the
            // field) that had them is gone, and the runtime would hand focus to the next stop,
            // the tab strip's +, ring and tooltip showing.
            tx.blur();
        }
        None => {
            let title = if item.attachments().is_empty() { reader_i18n::t::library_no_attachment() } else { reader_i18n::t::library_attachment_missing() };
            s.library.failed = Some(Failed { title: title.to_string(), details: None, shown: false });
        }
    }
}

/// Open the selected item's attachment (the table's Return, the details pane's button).
pub fn open_selected(s: &mut App, tx: &mut Tx) {
    if let Some(i) = s.library.selected() {
        open_item(s, i, tx);
    }
}

pub fn has_selection(s: &App) -> bool {
    s.library.shown && s.library.selected().is_some()
}

/// Move to Trash can run: the library shows with rows selected and nothing being edited.
pub fn can_delete(s: &App) -> bool {
    let st = &s.library;
    shown(s) && st.data.is_some() && !s.settings.open && st.field.is_none() && st.key_edit.is_none() && st.tag.is_none() && st.ingest.field.is_none() && (st.table.selected_len() > 0 || st.selected().is_some())
}

/// Add to library…: the library shows a project.
pub fn can_add(s: &App) -> bool {
    shown(s) && s.library.data.is_some()
}

pub fn delete_selected(s: &mut App, tx: &mut Tx) {
    trash::delete_selected(s, tx);
}

pub fn add_command(s: &mut App, tx: &mut Tx) {
    ingest::open_field(s, tx);
}

/// The items the selection's actions act on: the rows selected, else the one the cursor is on,
/// in the table's order.
pub fn targets(s: &App) -> Vec<&Item> {
    let st = &s.library;
    let Some(d) = &st.data else { return Vec::new() };
    let picked: Vec<&Item> = st.visible.iter().filter(|&&i| st.table.is_selected(&d.ids[i])).map(|&i| &d.lib.items[i]).collect();
    if picked.is_empty() { st.selected_item().into_iter().collect() } else { picked }
}

/// Mark the selected items read, or unread once they all are (the details pane, the row's menu).
pub fn toggle_read(s: &mut App, _tx: &mut Tx) {
    use remember::Status;
    let known: Vec<(String, Status)> = targets(s).into_iter().filter_map(|it| Some((remember::item_hash(s, it)?, remember::item_status(s, it)?))).collect();
    let to = if !known.is_empty() && known.iter().all(|(_, st)| *st == Status::Read) { Status::Unread } else { Status::Read };
    for (hash, _) in known {
        remember::set_status(s, &hash, to);
    }
}

/// The selected items' citation keys, joined by commas as `\cite{}` takes them; a confirmation
/// pill says so (DESIGN.md: a confirmation is a neutral hint pill).
pub fn copy_key(s: &mut App, tx: &mut Tx) {
    let keys: Vec<String> = targets(s).iter().map(|i| i.key.clone()).collect();
    if keys.is_empty() {
        return;
    }
    tx.copy(keys.join(","));
    s.library.copied = Some("key");
    notice::show(s, reader_i18n::t::library_copied_keys(keys.len() as u64), None);
}

/// The selected items' `ref.bib` as they are on disk, a blank line between.
pub fn copy_bibtex(s: &mut App, tx: &mut Tx) {
    let read: Result<Vec<String>, String> = targets(s).iter().map(|i| i.read_bib().map(|(text, _)| text.trim_end().to_string()).map_err(|e| format!("{}: {e}", i.key))).collect();
    match read {
        Ok(texts) if !texts.is_empty() => {
            tx.copy(texts.join("\n\n") + "\n");
            s.library.copied = Some("bib");
            notice::show(s, reader_i18n::t::library_copied_bibtex(texts.len() as u64), None);
        }
        Ok(_) => {}
        Err(e) => s.library.failed = Some(Failed { title: reader_i18n::t::library_couldnt_copy_bibtex().to_string(), details: Some(e), shown: false }),
    }
}

/// Export BibTeX…: the project's `.bib`, where the person chooses (`lib bib -o`).
pub fn export_bib(s: &mut App, tx: &mut Tx) {
    show(s);
    export::start(s, tx);
}

pub fn reveal(s: &mut App, tx: &mut Tx) {
    if let Some(item) = s.library.selected_item() {
        let dir = item.dir.clone();
        if let Err(e) = tx.reveal_path(&dir) {
            s.library.failed = Some(Failed { title: reader_i18n::t::library_couldnt_reveal().to_string(), details: Some(e.to_string()), shown: false });
        }
    }
}

/// The project switcher's menu: the projects, then adding one.
pub fn project_menu(s: &mut App, _tx: &mut Tx) {
    use crate::own_menu::{At, Item as MenuItem, Rows};
    let st = &s.library;
    let mut rows = Rows::new();
    for (i, p) in st.projects.iter().enumerate() {
        let name = project_name(p);
        let mut it = MenuItem::new(format!("p{i}"), name).checked(st.current.as_ref() == Some(&p.path));
        if st.global.as_ref() == Some(&p.path) {
            it = it.description(reader_i18n::t::library_global_project());
        }
        rows = rows.item(it);
    }
    let rows = rows.group().item(MenuItem::new("add", reader_i18n::t::library_add_project()).icon(&rune_theme_opencode::icons::FOLDER_ADD_LEFT)).item_if(st.data.is_some(), MenuItem::new("export", reader_i18n::t::library_export_bib())).done();
    let paths: Vec<PathBuf> = st.projects.iter().map(|p| p.path.clone()).collect();
    crate::own_menu::open(s, reader_i18n::t::library_switch_project(), rows, At::Under("library-projects".into()), move |s, picked, tx| {
        if picked == "add" {
            choose_folder(s, tx, false);
        } else if picked == "export" {
            export::start(s, tx);
        } else if let Some(p) = picked.strip_prefix('p').and_then(|n| n.parse::<usize>().ok()).and_then(|i| paths.get(i)) {
            switch(s, p.clone());
        }
    });
}

/// How the switcher names a project: the registry's name, the marker's, else the folder's.
pub fn project_name(p: &KnownProject) -> String {
    p.name.clone().unwrap_or_else(|| p.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| p.path.display().to_string()))
}

/// The switcher's command: its menu, under the switcher.
pub fn switch_project(s: &mut App, tx: &mut Tx) {
    show(s);
    project_menu(s, tx);
}

/// Choose a folder: a project already (its marker there) is added; any other folder becomes one
/// (`lib init`'s plan). The first project, or `global`, becomes the global one.
pub fn choose_folder(_s: &mut App, tx: &mut Tx, global: bool) {
    let options = rune::FileDialogOptions { title: reader_i18n::t::library_choose_folder_title().into(), ..Default::default() };
    tx.open_folder(options, move |s: &mut App, result, _tx| {
        let Ok(Some(dir)) = result else { return };
        if let Err(e) = use_folder(&dir, global) {
            s.library.failed = Some(Failed { title: reader_i18n::t::library_couldnt_add_project().to_string(), details: Some(e.to_string()), shown: false });
            return;
        }
        s.library.read_registry();
        let dir = std::path::absolute(&dir).unwrap_or(dir);
        switch(s, dir);
    });
}

/// Take `dir` as a project, making one there unless it is one, and add it to the registry: as
/// the global project when asked, or when it's the first.
pub(crate) fn use_folder(dir: &Path, global: bool) -> reader_library::Result<()> {
    let marker = crate::brand::PROJECT_FILE;
    if !dir.join(marker).is_file() {
        reader_library::project::plan_init(dir, marker, &reader_library::project::InitOptions::default())?.apply()?;
    }
    let path = registry_path().ok_or_else(|| reader_library::Error::new("io", "no config folder"))?;
    let mut reg = Registry::load(&path)?;
    if global || reg.global().is_none() {
        reg.set_global(dir)?;
    } else {
        reg.add(dir, None)?;
    }
    reg.save()
}

/// Write one item's field and reload its row; the editor stays open with the text on failure.
pub fn commit_field(s: &mut App) {
    let Some(f) = &s.library.field else { return };
    let Some(d) = &s.library.data else { return };
    let Some(&i) = d.by_id.get(&f.item) else {
        s.library.field = None;
        return;
    };
    let dir = d.lib.items[i].dir.clone();
    match reader_library::edit::set_field(&dir, f.field, &f.edit.text) {
        Ok(()) => {
            s.library.field = None;
            reload_items(s, &[dir]);
        }
        Err(e) => {
            tracing::warn!("couldn't write {}: {e}", dir.display());
            let words = if e.code == "invalid_argument" { reader_i18n::t::library_braces() } else { reader_i18n::t::library_couldnt_save() };
            if let Some(f) = &mut s.library.field {
                f.error = Some(words.to_string());
            }
        }
    }
}

/// Rename the selected item's citation key to what's typed (`reader_library::rename`), and keep
/// it selected under its new name; a key that can't be had says why under the field.
pub fn commit_key(s: &mut App, tx: &mut Tx) {
    use reader_i18n::t;
    let Some(f) = &s.library.key_edit else { return };
    let Some(d) = &s.library.data else { return };
    let Some(&i) = d.by_id.get(&f.item) else {
        s.library.key_edit = None;
        return;
    };
    let old = d.lib.items[i].key.clone();
    let new = f.edit.text.trim().to_string();
    if new == old {
        s.library.key_edit = None;
        tx.focus(TABLE, false);
        return;
    }
    let r = reader_library::rename::plan(&d.lib, &old, &new).and_then(|p| p.apply().map(|()| p));
    match r {
        Ok(p) => {
            s.library.key_edit = None;
            if let Some(root) = s.library.data.as_ref().map(|d| d.lib.project.root.clone()) {
                remember::renamed(s, &root, &old, &new);
            }
            reload_items(s, &[p.from.clone(), p.to.clone()]);
            let st = &mut s.library;
            if let Some(id) = st.data.as_ref().and_then(|d| d.lib.items.iter().position(|it| it.dir == p.to).map(|i| d.ids[i].clone())) {
                st.table.reset_selection();
                st.table.select(id.clone());
                st.table.reveal(id, tx);
            }
            selected(s);
            tx.focus(TABLE, false);
        }
        Err(e) => {
            tracing::warn!("couldn't rename {old} to {new}: {e}");
            let words = match e.code {
                "invalid_key" => t::library_key_invalid().to_string(),
                "key_exists" => t::library_key_taken(&new),
                _ => e.message.clone(),
            };
            if let Some(f) = &mut s.library.key_edit {
                f.error = Some(words);
            }
        }
    }
}

/// Add the typed tag to the selected item.
pub fn commit_tag(s: &mut App, tx: &mut Tx) {
    let Some((edit, _)) = &s.library.tag else { return };
    let tag = edit.text.trim().to_string();
    if tag.is_empty() {
        s.library.tag = None;
        return;
    }
    let Some(dir) = s.library.selected_item().map(|i| i.dir.clone()) else { return };
    match reader_library::edit::add_tag(&dir, &tag) {
        Ok(()) => {
            reload_items(s, &[dir]);
            // Ready for another.
            s.library.tag = Some((TextEdit::new(""), None));
            tx.focus_when_shown(detail::TAG_FIELD, false);
        }
        Err(e) => {
            tracing::warn!("couldn't write {}: {e}", dir.display());
            if let Some((_, err)) = &mut s.library.tag {
                *err = Some(reader_i18n::t::library_couldnt_save().to_string());
            }
        }
    }
}

pub fn remove_tag(s: &mut App, tag: &str) {
    let Some(dir) = s.library.selected_item().map(|i| i.dir.clone()) else { return };
    match reader_library::edit::remove_tag(&dir, tag) {
        Ok(()) => reload_items(s, &[dir]),
        Err(e) => s.library.failed = Some(Failed { title: reader_i18n::t::library_couldnt_save().to_string(), details: Some(e.to_string()), shown: false }),
    }
}
