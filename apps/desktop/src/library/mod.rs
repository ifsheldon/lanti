//! The library tab: the window's first tab, always there and never closed, showing the current
//! project's items (docs/design/visual.md 7). Everything it knows about projects and items comes
//! from `lanti-library`; this module only keeps what the view needs between frames (which
//! project, the filter, the search, the table's state) and turns presses into the crate's calls.
//!
//! The scan runs on a thread of its own and hands back the library with each item's row already
//! worked out (`lanti_library::listing`), so the window shows at once and the table fills in
//! when the scan lands. Rows are sorted once per sort; a keystroke in the search field only
//! filters the sorted order against each row's folded haystack (spec 13.1: one frame).
//!
//! The other tabs' code sees no document while the library shows: `App::tab` answers `None`, so
//! the page commands, the toolbar and the keymap's document layer stand down as they do with no
//! tab open.

// The library crates' non-default lints (their Cargo.toml; docs/dev/rust.md), for our code in
// this shared app: upstream's modules beside it don't take them.
#![forbid(unsafe_code)]
#![warn(
    clippy::string_slice,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::unreachable,
    clippy::panic,
    clippy::todo,
    clippy::unimplemented,
    clippy::get_unwrap,
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    clippy::cast_lossless,
    clippy::cast_precision_loss,
    clippy::lossy_float_literal,
    clippy::float_cmp,
    clippy::needless_type_cast,
    clippy::unchecked_time_subtraction,
    clippy::let_underscore_must_use,
    clippy::map_err_ignore,
    clippy::significant_drop_tightening,
    clippy::significant_drop_in_scrutinee,
    clippy::rc_mutex,
    clippy::mutex_atomic,
    clippy::redundant_clone,
    clippy::assigning_clones,
    clippy::or_fun_call,
    clippy::format_push_string,
    clippy::cloned_instead_of_copied,
    clippy::clone_on_ref_ptr,
    clippy::implicit_clone,
    clippy::redundant_closure_for_method_calls,
    clippy::iter_over_hash_type,
    clippy::naive_bytecount,
    clippy::string_add,
    clippy::rc_buffer,
    clippy::large_types_passed_by_value,
    clippy::needless_collect,
    clippy::inefficient_to_string,
    clippy::verbose_file_reads,
    clippy::overly_complex_bool_expr,
    clippy::search_is_some,
    clippy::create_dir,
    clippy::filetype_is_file,
    clippy::path_buf_push_overwrite,
    clippy::infinite_loop,
    clippy::mem_forget,
    clippy::dbg_macro,
    clippy::print_stdout,
    clippy::allow_attributes,
    clippy::allow_attributes_without_reason,
    clippy::print_stderr
)]

pub mod annotation_list;
pub mod annotations;
pub mod clip;
pub mod collections;
mod column_drag;
mod columns;
mod complete;
mod detail;
mod detail_fields;
pub mod edit_mode;
mod drop_layer;
mod export;
mod fields;
pub mod first_run;
pub mod ingest;
mod menu;
mod notice;
mod platform;
mod prefs;
mod projects;
pub mod remember;
pub mod shelf;
#[cfg(target_arch = "wasm32")]
pub mod sample;
mod sidebar;
pub mod tools;
mod trash;
mod unread;
pub mod view;
mod watch;
mod why;

pub use fields::{commit_field, commit_key, commit_tag, remove_tag, submit_field};
pub use first_run::user_name;
pub(crate) use projects::use_folder;
pub use projects::{choose_folder, project_menu, project_name, switch, switch_project};

use crate::app::App;
use lanti_library::columns::Column;
use lanti_library::listing::{self, CollectionNode, Listing};
use lanti_library::registry::KnownProject;
use lanti_library::search::Filter;
use lanti_library::{Item, Library, Project};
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
///
/// The shelf's is the second, the same way.
pub fn tab_items<'a>(s: &App, k: &'a rune_kit::Kit, vertical: bool, compact: bool) -> Vec<rune_kit::shell::TabItem<'a, App>> {
    let mut tabs = vec![tab_item(TAB, reader_i18n::t::library_tab(), &rune_theme_opencode::icons::ARCHIVE, shown(s), k, vertical, compact)];
    if ON_DISK {
        tabs.push(tab_item(shelf::TAB, reader_i18n::t::library_shelf_tab(), &shelf::ICON, shelf::shown(s), k, vertical, compact));
    }
    tabs
}

/// Whether the library is a project's folder on disk. A page in the browser has no folder to keep
/// one in: there it is one paper in memory (`sample`), to look at, for the page on the site where
/// the app can be tried (scripts/try.sh). Whatever would write a file isn't offered, and there is
/// no shelf, as nothing remembers what was read.
pub const ON_DISK: bool = !cfg!(target_arch = "wasm32");

/// How many tabs those are: the documents' come after them in the strip.
pub const PINNED: usize = if ON_DISK { 2 } else { 1 };

/// The id of the one showing, when no document is.
pub fn tab_shown(s: &App) -> Option<&'static str> {
    home(s).then_some(if s.library.shelf.on { shelf::TAB } else { TAB })
}

/// The name of the one showing, or that would with no document open.
pub fn tab_name(s: &App) -> &'static str {
    if s.library.shelf.on { reader_i18n::t::library_shelf_tab() } else { reader_i18n::t::library_tab() }
}

/// A press on the tab `id`: true when it is one of these.
pub fn select_tab(s: &mut App, id: &str) -> bool {
    match id {
        TAB => show(s),
        shelf::TAB => shelf::show(s),
        _ => return false,
    }
    crate::settings::close(s);
    true
}

fn tab_item<'a>(id: &'static str, name: &'static str, icon: &'static rune::Icon, on: bool, k: &'a rune_kit::Kit, vertical: bool, compact: bool) -> rune_kit::shell::TabItem<'a, App> {
    let item = rune_kit::shell::TabItem::new(id, if vertical { "" } else { name }).icon(icon).pinned(true).closable(false).allow_drop_onto(false);
    if !vertical {
        return item;
    }
    let color = if on { k.c.text_strong } else { k.c.text_base };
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
    /// The project couldn't be opened: its path and why, and whether System Settings can help
    /// (`projects::Refused`).
    Failed { path: PathBuf, why: String, settings: bool },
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

impl Data {
    /// The item holding an attachment of these bytes (`hash`, as `lock.toml` records it), and
    /// the file's path, when it is on disk. How an item is known again after its folder was
    /// renamed outside the app (spec 10): a tab on its file follows it there, and so does the
    /// table's selection.
    pub fn attachment_by_hash(&self, hash: &str) -> Option<(usize, PathBuf)> {
        self.lib.items.iter().enumerate().find_map(|(i, it)| it.lock.iter().find(|e| !e.is_asset() && e.hash.as_deref() == Some(hash)).map(|e| (i, it.dir.join(&e.name))).filter(|(_, p)| p.is_file()))
    }
}

/// A field of the selected item being edited in place, and why the last write failed.
pub struct FieldEdit {
    pub item: String,
    pub field: String,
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
    /// A header of the table being dragged to another place.
    column_drag: Option<column_drag::ColumnDrag>,
    /// Indices into `data.rows`, in the order shown.
    pub visible: Vec<usize>,
    /// Each row's place in `visible` (`u32::MAX`: not shown), by index into `data.rows`: what's
    /// selected and shown found without a pass over every shown row ([`targets`]).
    shown_at: Vec<u32>,
    pub sort: (Column, bool),
    /// The reading shelf, the tab beside this one.
    pub shelf: shelf::State,
    /// Which fields the details pane shows.
    pub fields: detail_fields::Fields,
    /// The ranges the date columns are filtered by, in the strip over the table.
    pub ranges: Vec<columns::Range>,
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
    /// The neutral hint pill: what was copied or exported, a duplicate (Add anyway).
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
    /// The item row the layer last named during this drag (`drop_at` as it was), kept through
    /// the hover's end: a drop clears the hover before it lands (`drop_layer::named`).
    pub drop_named: Option<String>,
    /// Files being dragged over the library, and which of its columns the pointer is over: the
    /// layer that says where they'd go (`drop_layer`). `None` with no drag, which costs nothing.
    pub drag: Option<drop_layer::Drag>,
    /// What Copy or Cut took, and a paste under way.
    pub clip: clip::Clip,
    /// A collection's name being typed, and the sidebar collection that has the keyboard.
    pub collections: collections::Collections,
    /// An item to select once its project has been read: one a drop added while the project
    /// was being switched to, or the one a notice's Show is about. Its project, and its folder.
    reveal_after: Option<(PathBuf, PathBuf)>,
    rx: Option<Receiver<Loaded>>,
    /// Bumped per load, so a slow scan of a project switched away from is dropped.
    generation: u64,
    /// Load and keystroke timings for `READER_TRACE`.
    trace: bool,
    /// The scan under way reads the shown project again (a watcher's rescan): what's selected,
    /// picked and being edited stays.
    keep: bool,
    /// When the project being read was asked for: the project shown before stays in view until
    /// it lands or [`KEEP_SHOWN`] passes, then progress shows (interaction.md: keep the current view
    /// up to 150 ms while the next gets ready, never a flash of placeholders).
    pub(crate) asked: Option<rune::time::Instant>,
    /// Bumped whenever the items change (a scan lands, items read again), for what's worked out
    /// from them once per change.
    data_rev: u64,
    /// The selected item's assets, as the details pane lists them.
    assets: detail::Assets,
}

/// How long the project shown before stays in view while the next one is read.
pub(crate) const KEEP_SHOWN: std::time::Duration = std::time::Duration::from_millis(150);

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
    Failed { why: String, settings: bool },
}

/// Settings ▸ General ▸ Library: the name, the recognition switch, where a drop on another
/// project leaves the library. Then the command line and the agents' skill.
pub fn settings(s: &App, k: &rune_kit::Kit) -> rune::El {
    rune::col().w_full().gap(24.0).child(first_run::settings(s, k)).child(tools::settings(k))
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
    *WAKER.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(w);
}

/// Wake the window from another thread (a scan landing, the watcher, ingest's worker).
pub(crate) fn wake() {
    if let Some(w) = WAKER.lock().unwrap_or_else(std::sync::PoisonError::into_inner).as_ref() {
        w();
    }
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
        columns::show_only(&mut table, &p.shown);
        table.set_column_order(p.order);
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
            shown_at: Vec::new(),
            column_drag: None,
            sort,
            fields: p.fields,
            shelf: shelf::State::default(),
            ranges: Vec::new(),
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
            drop_named: None,
            drag: None,
            clip: clip::Clip::default(),
            collections: collections::Collections::default(),
            reveal_after: None,
            rx: None,
            generation: 0,
            trace,
            keep: false,
            asked: None,
            data_rev: 0,
            assets: detail::Assets::default(),
        };
        #[cfg(target_arch = "wasm32")]
        s.show_sample(false);
        s.read_registry();
        let start = p.project.filter(|p| s.projects.iter().any(|k| &k.path == p)).or_else(|| s.global.clone()).or_else(|| s.projects.first().map(|k| k.path.clone()));
        if let Some(path) = start {
            s.open(path);
        }
        s
    }

    /// Start reading the project at `path` on a thread. The project shown before stays in view
    /// (nothing acts on it) until the new one lands or [`KEEP_SHOWN`] passes (`stale`).
    pub fn open(&mut self, path: PathBuf) {
        self.current = Some(path.clone());
        self.load = Load::Loading(path.clone());
        self.asked = Some(rune::time::Instant::now());
        self.pick = Pick::All;
        self.ranges.clear();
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
        let (failed, at) = (tx.clone(), path.clone());
        let spawned = crate::background::spawn("library-scan", move || {
            let t0 = rune::time::now();
            let result = read_project(&path, sort);
            let ms = t0.elapsed().as_secs_f64() * 1000.0;
            // Not sent: a newer read (or another project) took this one's place.
            if tx.send(Loaded { generation, path, result, ms }).is_ok() {
                wake();
            }
        });
        // No thread to read it on: said as the project not opening, never a table that waits.
        if let Err(e) = spawned
            && failed.send(Loaded { generation, path: at, result: Err(Unread::Failed { why: e.to_string(), settings: false }), ms: 0.0 }).is_ok()
        {
            wake();
        }
    }

    /// The project shown is the one being read's predecessor, kept in view for a moment: nothing
    /// is added to it or deleted from it.
    pub fn stale(&self) -> bool {
        matches!(self.load, Load::Loading(_)) && self.data.is_some()
    }

    /// The item the details pane shows and its one-item actions act on, its index in
    /// `data.rows`: the cursor's row while it shows, else the one selected row that shows. A row
    /// the search or the sidebar hides is never it (spec 10, as `targets`): the pane shows its
    /// empty state, and the selection stays for when the row shows again.
    pub fn selected(&self) -> Option<usize> {
        let d = self.data.as_ref()?;
        let shown = |i: &usize| self.shown_at.get(*i).is_some_and(|&at| at != u32::MAX);
        if let Some(i) = self.table.cursor().and_then(|id| d.by_id.get(id).copied()).filter(shown) {
            return Some(i);
        }
        let mut picked = self.table.selected().filter_map(|id| d.by_id.get(id).copied()).filter(shown);
        let one = picked.next()?;
        picked.next().is_none().then_some(one)
    }

    /// The table's row id of [`Self::selected`].
    pub fn selected_id(&self) -> Option<&str> {
        Some(self.data.as_ref()?.ids[self.selected()?].as_str())
    }

    pub fn selected_item(&self) -> Option<&Item> {
        Some(&self.data.as_ref()?.lib.items[self.selected()?])
    }

    /// The rows the sidebar's pick and the search leave, in the sort's order.
    fn refilter(&mut self) {
        let Some(d) = &self.data else {
            self.visible.clear();
            self.shown_at.clear();
            return;
        };
        let t0 = rune::time::now();
        let words = lanti_library::search::query_words(&self.search.text);
        let mut filter = Filter { dates: self.ranges.iter().filter_map(columns::Range::filter).collect(), ..Filter::default() };
        match &self.pick {
            Pick::All => {}
            Pick::Collection(c) => filter.collection = Some(c.clone()),
            Pick::Tag(t) => filter.tags.push(t.clone()),
        }
        let last_read = |it: &Item| self.remember.last_read(it);
        // Items Delete moved out of view stay out until their Undo's time is up: a set lookup per
        // row, none when nothing is (a linear search per row was 548 ms after Delete on 5,000).
        let gone = (!self.trash.is_empty()).then_some(&self.trash);
        self.visible = d.sorted.iter().copied().filter(|&i| filter.matches(&d.lib.items[i], last_read) && lanti_library::search::hay_matches(&d.rows[i].hay, &words) && gone.is_none_or(|g| !g.hides(&d.lib.items[i].dir))).collect();
        self.shown_at.clear();
        self.shown_at.resize(d.rows.len(), u32::MAX);
        for (at, &i) in self.visible.iter().enumerate() {
            // Past u32::MAX rows (never), a row reads as not shown.
            self.shown_at[i] = u32::try_from(at).unwrap_or(u32::MAX);
        }
        self.trash.recount(d, self.data_rev);
        if self.trace {
            trace(format_args!("library filtered {} of {} in {:.2} ms", self.visible.len(), d.rows.len(), t0.elapsed().as_secs_f64() * 1000.0));
        }
    }

    fn resort(&mut self) {
        if let Some(d) = &mut self.data {
            d.sorted = listing::sorted(&d.lib.items, &d.rows, self.sort.0, self.sort.1, |it| self.remember.last_read(it));
        }
        self.refilter();
    }

    /// When a paper was last opened changed (or came in from the store): the list again if it's
    /// sorted or filtered by it.
    pub(super) fn reads_changed(&mut self) {
        self.shelf.stale = true;
        if self.sort.0 == Column::LastRead || self.ranges.iter().any(|r| r.column == Column::LastRead) {
            self.resort();
        }
    }
}

/// The project at `path` read whole: on the scan's thread. A folder the system keeps the app out
/// of is said to be that, not missing.
fn read_project(path: &Path, sort: (Column, bool)) -> Result<Data, Unread> {
    let there = match std::fs::metadata(path) {
        Ok(m) => m.is_dir(),
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => true,
        Err(_) => false,
    };
    if !there {
        return Err(Unread::Missing);
    }
    let project = Project::open(path, crate::brand::PROJECT_FILE).map_err(|e| match projects::Refused::new(&e, path) {
        Some(r) => Unread::Failed { why: r.words, settings: r.settings },
        None => Unread::Failed { why: why::why(&e), settings: false },
    })?;
    Ok(build(lanti_library::scan::scan(&project), sort))
}

/// The rows, ids, sort, tree and tags of a scanned project: on the scan's thread.
fn build(lib: Library, sort: (Column, bool)) -> Data {
    let rows: Vec<Listing> = lanti_library::scan::par_map(&lib.items, listing::listing);
    let ids: Vec<String> = lib.items.iter().map(Item::rel_dir).collect();
    let by_id = ids.iter().enumerate().map(|(i, id)| (id.clone(), i)).collect();
    // By when it was last read, it's sorted again as it lands (`landed`): only the app knows it.
    let sorted = listing::sorted(&lib.items, &rows, sort.0, sort.1, |_| None);
    let tree = listing::collection_tree(&lib.items, &lib.collections);
    let tags = listing::tag_counts(&lib.items);
    Data { lib, rows, ids, by_id, sorted, tree, tags }
}

/// Whether the library or the shelf is the tab showing: picked, or no document is open.
pub fn home(s: &App) -> bool {
    s.library.shown || s.tabs.is_empty()
}

/// Paste with no text field focused: into the library where it (or the shelf) shows, else onto
/// the document's page (`edit::text_box`, `edit::picture`), which isn't edited while a paper is being read.
pub fn paste(s: &mut App, content: &rune::ClipboardContent, tx: &mut Tx) {
    if home(s) {
        ingest::paste(s, content, tx);
    } else {
        crate::edit::text_box::on_paste(s, content, tx);
    }
}

/// Whether the library is the tab showing.
pub fn shown(s: &App) -> bool {
    home(s) && !s.library.shelf.on
}

/// To the library tab.
pub fn show(s: &mut App) {
    s.library.shelf.on = false;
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
    // What was typed in a field or the tag box is written, as leaving it for another row does;
    // a write that fails keeps the editor and its words for when the library shows again.
    let _ = commit_field(s);
    fields::add_typed_tag(s);
    if s.library.tag.as_ref().is_some_and(|(_, err)| err.is_none()) {
        s.library.tag = None;
    }
    s.reveal_tab = true;
    crate::tiles::sync(s);
    true
}

/// Ctrl+Tab and Ctrl+Shift+Tab through the library and the shelf too, the first two tabs. True
/// when it moved.
pub fn step_tab(s: &mut App, forward: bool) -> bool {
    let n = s.tabs.len();
    if n == 0 {
        return false;
    }
    if s.library.shown {
        if ON_DISK && forward != s.library.shelf.on {
            s.library.shelf.on = forward;
            s.library.shelf.stale = true;
            return true;
        }
        let to = if forward { 0 } else { n - 1 };
        if to == s.active {
            leave(s);
        } else {
            s.activate(to);
        }
        return true;
    }
    if (forward && s.active + 1 == n) || (!forward && s.active == 0) {
        if forward || !ON_DISK { show(s) } else { shelf::show(s) }
        return true;
    }
    false
}

/// A scan is under way (for `--settle`, which waits for the table to fill).
pub fn loading(s: &App) -> bool {
    s.library.rx.is_some() || s.library.clip.busy()
}

/// The scan landing, the watcher's changes, ingest's results and Undo's time: once a frame.
pub fn poll(s: &mut App, tx: &mut Tx) -> bool {
    let mut changed = landed(s);
    if changed {
        ingest::reveal_waiting(s, tx);
    }
    changed |= stale(s, tx);
    changed |= remember::poll(s, tx);
    changed |= shelf::poll(s, tx);
    changed |= complete::poll(s);
    changed |= export::poll(s);
    changed |= watch::poll(s, tx);
    changed |= ingest::poll(s, tx);
    changed |= trash::poll(s, tx);
    changed |= clip::poll(s);
    changed |= tools::poll(s);
    changed |= notice::poll(s, tx);
    detail::poll(s);
    changed
}

/// The project shown before a switch, past [`KEEP_SHOWN`] with the next not in yet, goes: the
/// table shows progress instead.
fn stale(s: &mut App, tx: &mut Tx) -> bool {
    let st = &mut s.library;
    let Some(at) = st.asked.filter(|_| matches!(st.load, Load::Loading(_))) else { return false };
    let since = at.elapsed();
    if since < KEEP_SHOWN {
        tx.wake_after(KEEP_SHOWN.saturating_sub(since));
        return false;
    }
    if st.data.is_none() {
        return false;
    }
    st.data = None;
    st.visible.clear();
    st.shown_at.clear();
    true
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
                trace(format_args!("{:>7.1} ms library {}: {} items in {:.1} ms", crate::app::process_ms(), if keep { "read again" } else { "scanned" }, d.rows.len(), l.ms));
            }
            st.data = Some(d);
            st.data_rev += 1;
            st.load = Load::Ready;
            st.refilter();
            st.reads_changed();
            // Items an add finished while this project was being read (a drop on it from another
            // project): the scan may have run before they were written.
            let added = st.ingest.added_here();
            reload_items(s, &added);
            watch::start(s);
            annotations::check_moved(s);
        }
        Err(Unread::Missing) => {
            st.data = None;
            st.load = Load::Missing(l.path);
            watch::stop(s);
        }
        Err(Unread::Failed { why, settings }) => {
            st.data = None;
            st.load = Load::Failed { path: l.path, why, settings };
            watch::stop(s);
        }
    }
    true
}

/// Read again the items whose folders changed (the watcher, an edit here, ingest): each one read
/// again in place, one that's gone dropped, a new one (a folder with `ref.bib` the project didn't
/// have) added; the rows, sort, tree and tags made again. What's selected and the scroll stay:
/// rows are keyed by their folder.
pub fn reload_items(s: &mut App, dirs: &[PathBuf]) {
    let Some(d) = s.library.data.as_ref().filter(|_| !dirs.is_empty()) else { return };
    let read = read_items(&d.lib.project, dirs);
    apply_read(s, read);
}

/// An item folder read again: its item and row, or `None` when it isn't one (any more).
pub(super) type ReadItem = (PathBuf, Option<(Item, Listing)>);

/// Read item folders of the project `p` from disk with the scan's rules
/// (`lanti_library::scan::load_items`): on any thread (the watcher's reads run on one), the
/// table taking them with [`apply_read`].
pub(super) fn read_items(p: &Project, dirs: &[PathBuf]) -> Vec<ReadItem> {
    lanti_library::scan::load_items(p, dirs)
        .into_iter()
        .map(|(dir, item)| {
            let read = item.map(|item| {
                let row = listing::listing(&item);
                (item, row)
            });
            (dir, read)
        })
        .collect()
}

/// Items read again ([`read_items`]) into the table: changed in place, gone, or new.
pub(super) fn apply_read(s: &mut App, read: Vec<ReadItem>) {
    let st = &mut s.library;
    let Some(d) = &mut st.data else { return };
    st.data_rev += 1;
    // The row the details pane shows, picked alone, and its attachments' hashes: if its folder
    // goes (renamed outside, `lib rename`), the item that has one of them now is the same one.
    let shown = st.table.cursor().filter(|_| st.table.selected_len() <= 1).and_then(|id| {
        let it = &d.lib.items[*d.by_id.get(id)?];
        Some((id.to_string(), it.lock.iter().filter(|e| !e.is_asset()).filter_map(|e| e.hash.clone()).collect::<Vec<_>>()))
    });
    let mut moved = false;
    // Found by their row id rather than compared with every item's folder: 300 folders read
    // again took 24.9 ms on the UI thread on 5,000 items that way. Rows that go are marked and
    // taken out together after, so the indices `by_id` holds stay right meanwhile.
    let refs = d.lib.project.refs_dirs();
    let mut gone: Vec<bool> = Vec::new();
    for (dir, item) in read {
        match (row_of(d, &refs, &dir), item) {
            (Some(i), Some((item, row))) => {
                d.lib.items[i] = item;
                d.rows[i] = row;
                if let Some(g) = gone.get_mut(i) {
                    *g = false;
                }
            }
            (Some(i), None) => {
                if gone.is_empty() {
                    gone.resize(d.lib.items.len(), false);
                }
                gone[i] = true;
                moved = true;
            }
            (None, Some((item, row))) => {
                if !item.collection.is_empty() && !d.lib.collections.contains(&item.collection) {
                    d.lib.collections.push(item.collection.clone());
                    d.lib.collections.sort();
                }
                let id = item.rel_dir();
                d.by_id.insert(id.clone(), d.lib.items.len());
                d.rows.push(row);
                d.ids.push(id);
                d.lib.items.push(item);
                moved = true;
            }
            (None, None) => {}
        }
    }
    if gone.contains(&true) {
        drop_gone(&mut d.lib.items, &gone);
        drop_gone(&mut d.rows, &gone);
        drop_gone(&mut d.ids, &gone);
        d.by_id = d.ids.iter().enumerate().map(|(i, id)| (id.clone(), i)).collect();
    }
    if moved
        && let Some((old, hashes)) = shown
        && !d.by_id.contains_key(&old)
        && let Some(i) = hashes.iter().find_map(|h| d.attachment_by_hash(h)).map(|(i, _)| i)
    {
        let id = d.ids[i].clone();
        if let Some(f) = st.field.as_mut().filter(|f| f.item == old) {
            f.item.clone_from(&id);
        }
        st.table.select(id);
    }
    d.tree = listing::collection_tree(&d.lib.items, &d.lib.collections);
    d.tags = listing::tag_counts(&d.lib.items);
    if let Pick::Tag(t) = &st.pick
        && !d.tags.iter().any(|(x, _)| x == t)
    {
        st.pick = Pick::All;
    }
    st.resort();
    // A tab on an item whose folder went (renamed outside the app) follows it, or says so.
    annotations::check_moved(s);
}

/// `v` without the entries `gone` marks (in order; those past its end stay).
fn drop_gone<T>(v: &mut Vec<T>, gone: &[bool]) {
    let mut at = 0;
    v.retain(|_| {
        at += 1;
        !gone.get(at - 1).copied().unwrap_or(false)
    });
}

/// The row of the item in the folder `dir`, by its row id ([`Item::rel_dir`]: the reference
/// directory as the project names it, then the folders below it), checked against the item's
/// folder. Every reference directory `dir` is below is tried: one may hold another.
fn row_of(d: &Data, refs: &[(String, PathBuf)], dir: &std::path::Path) -> Option<usize> {
    refs.iter().find_map(|(name, root)| {
        let rel = dir.strip_prefix(root).ok()?;
        let mut id = name.clone();
        for part in rel.components() {
            let std::path::Component::Normal(p) = part else { return None };
            id.push('/');
            id.push_str(&p.to_string_lossy());
        }
        d.by_id.get(&id).copied().filter(|&i| d.lib.items.get(i).is_some_and(|it| it.dir == dir))
    })
}

/// The table's sort changed (a header click).
pub fn sort_by(s: &mut App, column: &str, dir: SortDir) {
    let Some(c) = Column::from_id(column) else { return };
    let dir = columns::sort_dir(&mut s.library, c, dir);
    s.library.sort = (c, dir == SortDir::Descending);
    s.library.resort();
    save_prefs(s);
}

pub fn pick(s: &mut App, p: Pick) {
    if s.library.pick != p {
        let was = s.library.selected();
        s.library.pick = p;
        s.library.refilter();
        filtered(s, was);
    }
}

pub fn search_changed(s: &mut App) {
    let was = s.library.selected();
    s.library.refilter();
    filtered(s, was);
    remember::search_changed(s);
}

/// The search or the sidebar's pick changed which rows show. When the item the details pane
/// showed (`was`) is hidden now, what was typed in its field or tag box is written first, as
/// moving to another row does, and the pane goes to its empty state.
fn filtered(s: &mut App, was: Option<usize>) {
    if was.is_none() || s.library.selected() == was {
        return;
    }
    // A write that fails keeps the editor and its words for when the row shows again.
    let _ = commit_field(s);
    fields::add_typed_tag(s);
    if s.library.tag.as_ref().is_some_and(|(_, err)| err.is_none()) {
        s.library.tag = None;
    }
}

/// The cursor moved to another item: what was being edited there goes, the copied mark too.
pub fn selected(s: &mut App) {
    let st = &mut s.library;
    let cursor = st.table.cursor();
    st.field.take_if(|f| cursor != Some(f.item.as_str()));
    st.tag = None;
    st.copied = None;
    // An item picked from what the search found: the search was used.
    if cursor.is_some() && !st.search.text.trim().is_empty() {
        remember::record_search(s);
    }
}

pub fn save_prefs(s: &App) {
    let st = &s.library;
    let widths = Column::ALL.iter().filter_map(|c| st.table.column_width(c.id()).map(|w| (c.id().to_string(), w))).collect();
    let shown = Column::ALL.into_iter().filter(|c| !st.table.is_column_hidden(c.id())).collect();
    prefs::save(&prefs::Prefs { sort: st.sort.0, descending: st.sort.1, widths, shown, order: st.table.column_order().to_vec(), fields: st.fields.clone(), project: st.current.clone(), panes: st.panes });
}

/// The find shortcut in the library: the search field.
pub fn focus_search(_s: &mut App, tx: &mut Tx) {
    tx.focus(SEARCH, true);
    tx.select_all_text(SEARCH);
}

/// The item's main attachment (`Item::main_attachment`) as a path, when it is on disk.
pub fn main_attachment(item: &Item) -> Option<PathBuf> {
    item.main_attachment().filter(|n| item.files.iter().any(|f| f == n)).map(|n| item.dir.join(n))
}

/// Open the item's main attachment in a tab, or say why it can't be.
pub fn open_item(s: &mut App, index: usize, tx: &mut Tx) {
    let Some(item) = s.library.data.as_ref().and_then(|d| d.lib.items.get(index)) else { return };
    match main_attachment(item) {
        Some(path) => {
            remember::record_search(s);
            #[cfg(target_arch = "wasm32")]
            crate::pwa::call("paperOpened", &[]);
            s.open_path(path);
            // The keys go to the document, as for one opened any other way: the table (or the
            // field) that had them is gone, and the runtime would hand focus to the next stop,
            // the tab strip's +, ring and tooltip showing.
            tx.blur();
        }
        // Only a file of another kind (added though nothing recognised it): shown where it is.
        // Never opened with what the system would: a shared project could carry a program.
        None if item.main_attachment().is_none() && !item.files.is_empty() => reveal(s, tx),
        #[cfg(target_arch = "wasm32")]
        None if sample::wait() => {}
        None => {
            let title = if item.main_attachment().is_none() { reader_i18n::t::library_no_attachment() } else { reader_i18n::t::library_attachment_missing() };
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
    s.library.shown && !s.library.shelf.on && s.library.selected().is_some()
}

/// Move to Trash can run: the library shows with rows selected, or the keyboard on a sidebar
/// collection, and nothing being edited.
pub fn can_delete(s: &App) -> bool {
    let st = &s.library;
    ON_DISK && shown(s) && st.data.is_some() && !st.stale() && !s.settings.open && st.field.is_none() && st.key_edit.is_none() && st.tag.is_none() && st.ingest.field.is_none() && st.collections.naming.is_none() && (st.table.selected_len() > 0 || st.selected().is_some() || st.collections.focused.is_some())
}

/// Add to library…: the library shows a project.
pub fn can_add(s: &App) -> bool {
    ON_DISK && shown(s) && s.library.data.is_some() && !s.library.stale()
}

pub fn delete_selected(s: &mut App, tx: &mut Tx) {
    trash::delete_selected(s, tx);
}

/// Ctrl/Cmd+Z in the library: the latest Delete still within its Undo time put back.
pub fn undo_delete(s: &mut App, tx: &mut Tx) {
    trash::undo(s, tx);
}

pub fn can_undo_delete(s: &App) -> bool {
    trash::can_undo(s)
}

pub fn add_command(s: &mut App, tx: &mut Tx) {
    ingest::open_field(s, tx);
}

/// The items the selection's actions act on (the details pane, the copies, the reading status,
/// Delete): the rows selected that show, else the one the cursor is on if it shows, in the
/// table's order. Never a row the search or the sidebar hides: after Ctrl+A and a search, what
/// the person can see is what they act on.
pub fn targets(s: &App) -> Vec<&Item> {
    let st = &s.library;
    let Some(d) = &st.data else { return Vec::new() };
    let shown = |i: &usize| st.shown_at.get(*i).is_some_and(|&at| at != u32::MAX);
    // Few selected (the usual one or two): looked up by id and put in the table's order, instead
    // of asking about every shown row (0.45 ms a cursor move on 5,000 rows).
    let picked: Vec<&Item> = if st.table.selected_len() * 4 < st.visible.len() {
        let mut at: Vec<usize> = st.table.selected().filter_map(|id| d.by_id.get(id).copied()).filter(shown).collect();
        at.sort_unstable_by_key(|&i| st.shown_at[i]);
        at.into_iter().map(|i| &d.lib.items[i]).collect()
    } else {
        st.visible.iter().filter(|&&i| st.table.is_selected(&d.ids[i])).map(|&i| &d.lib.items[i]).collect()
    };
    if !picked.is_empty() {
        return picked;
    }
    st.selected().filter(shown).map(|i| &d.lib.items[i]).into_iter().collect()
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
/// pill says so (interaction.md: a confirmation is a neutral hint pill).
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
    let read: Result<Vec<String>, String> = targets(s).iter().map(|i| bib_text(i).map_err(|e| format!("{}: {e}", i.key))).collect();
    match read {
        Ok(texts) if !texts.is_empty() => {
            let mut text = texts.join("\n\n");
            text.push('\n');
            tx.copy(text);
            s.library.copied = Some("bib");
            notice::show(s, reader_i18n::t::library_copied_bibtex(texts.len() as u64), None);
        }
        Ok(_) => {}
        Err(e) => s.library.failed = Some(Failed { title: reader_i18n::t::library_couldnt_copy_bibtex().to_string(), details: Some(e), shown: false }),
    }
}

/// The item's `ref.bib` as it is on disk, or its entry written out where there's no disk.
fn bib_text(item: &Item) -> lanti_library::Result<String> {
    let text = match &item.bib {
        Some(e) if !ON_DISK => e.to_canonical(),
        _ => item.read_bib()?.0,
    };
    Ok(text.trim_end().to_string())
}

/// Export BibTeX…: the project's `.bib`, where the person chooses (`lib bib -o`).
pub fn export_bib(s: &mut App, tx: &mut Tx) {
    show(s);
    export::start(s, tx);
}

/// Show in Finder: inside the item's folder with its paper selected, not the folder selected in
/// its parent. An item with no attachment on disk shows its `ref.bib`, and one without that the
/// folder itself.
pub fn reveal(s: &mut App, tx: &mut Tx) {
    if let Some(path) = s.library.selected_item().map(paper_path) {
        reveal_path(s, &path, tx);
    }
}

/// What Show in folder selects: the paper's file, else another of the item's, else `ref.bib`.
fn paper_path(item: &Item) -> PathBuf {
    let bib = item.dir.join(lanti_library::item::BIB_FILE);
    let file = main_attachment(item).or_else(|| item.files.first().map(|f| item.dir.join(f))).filter(|p| p.is_file()).or_else(|| bib.is_file().then_some(bib));
    file.unwrap_or_else(|| item.dir.clone())
}

fn reveal_path(s: &mut App, path: &std::path::Path, tx: &mut Tx) {
    if let Err(e) = tx.reveal_path(path) {
        s.library.failed = Some(Failed { title: reader_i18n::t::library_couldnt_reveal().to_string(), details: Some(e.to_string()), shown: false });
    }
}

/// A `READER_TRACE` line: on stderr with upstream's, where the timings are read.
#[expect(clippy::print_stderr, reason = "READER_TRACE's lines go to stderr, as upstream's do: that is where they are read")]
fn trace(line: std::fmt::Arguments<'_>) {
    eprintln!("trace: {line}");
}
