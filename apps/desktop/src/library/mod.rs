//! The library tab: the window's first tab, always there and never closed, showing the current
//! project's items (docs/design/visual.md 7). Everything it knows about projects and items comes
//! from `lanti-library`; this module only keeps what the view needs between frames (which
//! project, the filter, the search, the table's state) and turns presses into the crate's calls.
//!
//! What is read, watched and queued is the back end's (`back::Back`), one for every window; a
//! window's [`State`] is what it shows of it. The scan runs on a thread of its own and hands back
//! the library with each item's row already worked out (`lanti_library::index`), so the window shows at once and the table fills in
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
pub mod areas;
pub mod back;
pub mod blank;
pub mod clip;
pub mod collections;
mod column_drag;
mod columns;
mod complete;
#[cfg(not(target_arch = "wasm32"))]
pub mod connector;
#[cfg_attr(not(feature = "fs"), path = "../off/library_default_files.rs")]
pub mod default_files;
mod detail;
mod detail_fields;
pub mod edit_mode;
mod drop_layer;
pub mod exchange;
mod export;
mod fields;
pub mod first_run;
mod follow;
#[cfg_attr(target_arch = "wasm32", path = "../off/library_import.rs")]
mod import;
pub mod ingest;
mod jobs;
mod links;
mod menu;
mod moves;
mod network;
mod notice;
mod platform;
mod prefs;
mod projects;
pub mod reffile;
pub mod remember;
#[cfg(not(target_arch = "wasm32"))]
pub mod resident;
pub mod row_drag;
pub mod shelf;
#[cfg(target_arch = "wasm32")]
pub mod sample;
mod sidebar;
pub mod titles;
pub mod tools;
pub mod tour;
mod trash;
mod unread;
pub mod view;
mod watch;
pub mod welcome;
mod why;

pub use first_run::user_name;
pub(crate) use projects::use_folder;
pub use projects::{choose_folder, project_menu, project_name, switch, switch_project};

use crate::app::App;
use crate::windows::{self, wake};
use lanti_library::columns::Column;
use lanti_library::index::Index as Data;
use lanti_library::listing;
use lanti_library::registry::KnownProject;
use lanti_library::search::Filter;
use lanti_library::Item;
use rune::{TextEdit, Tx};
use rune_kit::{SortDir, TableState};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::rc::Rc;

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
    tabs.extend(reffile::tab_items(s, k, vertical, compact));
    tabs
}

/// Whether the library is a project's folder on disk. A page in the browser has no folder to keep
/// one in: there it is one paper in memory (`sample`), to look at, for the page on the site where
/// the app can be tried (scripts/try.sh). Whatever would write a file isn't offered, and there is
/// no shelf, as nothing remembers what was read.
pub const ON_DISK: bool = !cfg!(target_arch = "wasm32");

/// How many tabs those are.
const PINNED: usize = if ON_DISK { 2 } else { 1 };

/// How many tabs come before the documents' in the strip: the pinned ones and the reference
/// files' (`reffile`).
pub fn before_documents(s: &App) -> usize {
    PINNED + reffile::count(s)
}

/// A tab dragged from `from` to `to`, places in the strip: each kind moves among its own.
pub fn move_tab(s: &mut App, from: usize, to: usize) {
    let ours = before_documents(s);
    match from {
        _ if from >= ours => s.move_tab(from - ours, to.max(ours) - ours),
        _ if from >= PINNED => reffile::move_tab(s, from - PINNED, to.clamp(PINNED, ours - 1) - PINNED),
        _ => {}
    }
}

/// The id of the one showing, when no document is.
pub fn tab_shown(s: &App) -> Option<String> {
    home(s).then(|| reffile::tab_shown(s).unwrap_or_else(|| if s.library.shelf.on { shelf::TAB } else { TAB }.to_string()))
}

/// The name of the one showing, or that would with no document open.
pub fn tab_name(s: &App) -> String {
    reffile::tab_name(s).unwrap_or_else(|| if s.library.shelf.on { reader_i18n::t::library_shelf_tab() } else { reader_i18n::t::library_tab() }.to_string())
}

/// The name of the project it shows.
pub fn shown_project(s: &App) -> Option<String> {
    let root = s.library.current.as_ref()?;
    s.library.projects.iter().find(|p| &p.path == root).map(projects::project_name)
}

/// A press on the tab `id`: true when it is one of these.
pub fn select_tab(s: &mut App, id: &str) -> bool {
    match id {
        TAB => show(s),
        shelf::TAB => shelf::show(s),
        _ => return reffile::select_tab(s, id),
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

impl Pick {
    /// The collection picked, as its folders' names.
    pub fn parts(&self) -> Option<Vec<String>> {
        match self {
            Pick::Collection(c) => Some(c.split('/').map(str::to_string).collect()),
            _ => None,
        }
    }
}

/// Where the current project is.
#[derive(Clone, Debug)]
pub enum Load {
    /// The registry has no project yet: the place for the welcome (`view::no_project`).
    NoProject,
    Loading(PathBuf),
    /// The project couldn't be opened: its path and why, and whether System Settings can help
    /// (`projects::Refused`).
    Failed { path: PathBuf, why: String, settings: bool },
    /// The project's folder isn't there (a drive not mounted, moved away): its path (spec 10.1).
    Missing(PathBuf),
    Ready,
}

/// A field of a reference file's entry being edited in place (`reffile`), and why the last write
/// failed. An item's are [`fields::Editing`].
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
    /// What every window's library shares.
    pub back: Rc<back::Back>,
    /// This window.
    pub me: windows::Id,
    /// The library tab picked over the documents' (with none open it shows anyway: `shown`).
    pub shown: bool,
    /// The projects the registry knows, the global one first (`Back::known`, at `known_rev`).
    pub projects: Vec<KnownProject>,
    pub global: Option<PathBuf>,
    known_rev: u64,
    pub current: Option<PathBuf>,
    pub load: Load,
    /// The project's items as they are now (`Back::shown`, at `data_rev`), kept while the next
    /// project is read (`stale`).
    pub data: Option<Rc<Data>>,
    /// Its items in the sort's order.
    sorted: Vec<usize>,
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
    /// What the tabs showing the library's PDFs were last looked at for.
    tabs: annotations::Followed,
    counted: tour::Counted,
    pub files: reffile::State,
    /// Which fields the details pane shows.
    pub fields: detail_fields::Fields,
    /// The ranges the date columns are filtered by, in the strip over the table.
    pub ranges: Vec<columns::Range>,
    /// Collections folded in the sidebar, by path.
    pub folded: HashSet<String>,
    /// What is being typed in the details pane.
    pub edits: fields::Edits,
    pub failed: Option<Failed>,
    /// The citation key or BibTeX just copied: its button shows a check until the selection moves.
    pub copied: Option<&'static str>,
    /// Papers coming in: their rows "recognising…", what came of those added here.
    pub ingest: ingest::Adds,
    /// Items made by hand, being filled in.
    pub blank: blank::Blank,
    /// The welcome's fields, and Settings' name field.
    pub first: first_run::Form,
    /// How many items a Delete keeps out of view, and the deletes' revision they and the rows
    /// were worked out at.
    pub out: trash::Counts,
    trash_seen: u64,
    /// The neutral hint pill: what was copied or exported, a duplicate (Add anyway).
    notice: Option<notice::Notice>,
    /// The sidebar's and the details pane's widths, and whether each shows.
    pub panes: prefs::Panes,
    /// This window's tabs on attachments, whose places are remembered, and its search.
    pub reading: remember::Reading,
    /// Export BibTeX… writing the project's `.bib`.
    exporting: export::Exporting,
    /// Annotations going out to other programs or coming in.
    pub exchange: exchange::Exchange,
    /// Where files being dragged over the library would go: a collection's row or an item's.
    pub drop_at: Option<String>,
    /// The item row the layer last named during this drag (`drop_at` as it was), kept through
    /// the hover's end: a drop clears the hover before it lands (`drop_layer::named`).
    pub drop_named: Option<String>,
    /// Files being dragged over the library, and which of its columns the pointer is over: the
    /// layer that says where they'd go (`drop_layer`). `None` with no drag, which costs nothing.
    pub drag: Option<drop_layer::Drag>,
    /// A collection's name being typed, and the sidebar collection that has the keyboard.
    pub collections: collections::Collections,
    /// Rows of the table being dragged, and what they are over (`row_drag`).
    pub row_drag: Option<row_drag::RowDrag>,
    /// A copy or a link waiting for the dialog that says what it is (`links::explain`).
    explaining: Option<links::Explaining>,
    /// An item to select once its project has been read: one a drop added while the project
    /// was being switched to, or the one a notice's Show is about. Its project, and its folder.
    reveal_after: Option<(PathBuf, PathBuf)>,
    /// When the project being read was asked for: the project shown before stays in view until
    /// it lands or [`KEEP_SHOWN`] passes, then progress shows (interaction.md: keep the current view
    /// up to 150 ms while the next gets ready, never a flash of placeholders).
    pub(crate) asked: Option<rune::time::Instant>,
    /// The revision of the items shown: another whenever they change (a scan lands, items read
    /// again), for what's worked out from them once per change.
    data_rev: u64,
    /// `Back::drawn` as last drawn.
    drawn: u64,
    /// The selected item's assets, as the details pane lists them.
    assets: detail::Assets,
}

/// How long the project shown before stays in view while the next one is read.
pub(crate) const KEEP_SHOWN: std::time::Duration = std::time::Duration::from_millis(150);

/// Settings ▸ General: the Library section, the command line and the agents' skill, and what may
/// use the network.
pub fn settings(s: &App, k: &rune_kit::Kit) -> rune::El {
    rune::col().w_full().gap(24.0).child(first_run::settings(s, k)).child(tools::settings(k)).child(network::settings(k))
}

/// Closing the window or quitting (`how`) waits: for words in the details pane that can't be
/// written, or a question about a reference file.
pub fn holds(s: &mut App, how: crate::edit::Closing) -> bool {
    fields::holds(s, how) || reffile::holds(s, how)
}

/// The app quitting: what is being typed written, the places of library attachments kept; Deletes still waiting on their Undo
/// go to the trash now.
pub fn on_quit(s: &mut App) {
    fields::settle_all(s);
    // Items on their way first: what is deleted next may be in the folders they are moving to.
    s.library.back.quit_moves();
    // The trash before the rest: what it forgets goes out with the remembered state's last flush.
    trash::on_quit(&s.library.back);
    import::on_quit(&s.library.back);
    remember::quit(s);
}

/// The window closed: what is being typed in it written, the places of its library attachments kept.
pub fn on_close(s: &mut App) {
    fields::settle_all(s);
    remember::quit(s);
    annotations::window_closed(s.id);
}

/// A tab is opening a file (`App::open_path`): a library attachment's place, as remembered.
pub fn opening(s: &mut App) {
    remember::opening(s);
}

/// Tab `i` is closing: a library attachment's place kept.
pub fn closing(s: &mut App, i: usize) {
    remember::closing(s, i);
}

/// The row the details pane shows ([`State::picked`]): its id, its item's folder and the hashes
/// of its attachments.
struct Picked {
    id: String,
    dir: PathBuf,
    hashes: Vec<String>,
}

impl State {
    /// The library as window `me` opens, its project's scan started. It shows while no document
    /// is open (`shown`), so a launch with files to open goes straight to them.
    pub fn new(back: Rc<back::Back>, me: windows::Id) -> State {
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
            back,
            me,
            shown: false,
            projects: Vec::new(),
            global: None,
            known_rev: 0,
            current: None,
            load: Load::NoProject,
            data: None,
            sorted: Vec::new(),
            pick: Pick::All,
            search: TextEdit::new(""),
            table,
            visible: Vec::new(),
            shown_at: Vec::new(),
            column_drag: None,
            sort,
            fields: p.fields,
            shelf: shelf::State::default(),
            tabs: annotations::Followed::default(),
            counted: tour::Counted::default(),
            files: reffile::State::default(),
            ranges: Vec::new(),
            folded: HashSet::new(),
            edits: fields::Edits::default(),
            failed: None,
            copied: None,
            ingest: ingest::Adds::default(),
            first: first_run::Form::default(),
            out: trash::Counts::default(),
            trash_seen: 0,
            notice: None,
            blank: blank::Blank::default(),
            panes: p.panes,
            reading: remember::Reading::default(),
            exporting: export::Exporting::default(),
            exchange: exchange::Exchange::default(),
            drop_at: None,
            drop_named: None,
            drag: None,
            collections: collections::Collections::default(),
            row_drag: None,
            explaining: None,
            reveal_after: None,
            asked: None,
            data_rev: 0,
            drawn: 0,
            assets: detail::Assets::default(),
        };
        #[cfg(target_arch = "wasm32")]
        s.show_sample(false);
        s.take_projects();
        let start = p.project.filter(|p| s.projects.iter().any(|k| &k.path == p)).or_else(|| s.global.clone()).or_else(|| s.projects.first().map(|k| k.path.clone()));
        if let Some(path) = start {
            s.open(path);
        }
        s
    }

    /// The project at `path` becomes the one shown. The one before stays in view (nothing acts
    /// on it) until the new one is in or [`KEEP_SHOWN`] passes (`stale`).
    pub fn open(&mut self, path: PathBuf) {
        self.current = Some(path.clone());
        self.load = Load::Loading(path.clone());
        self.asked = Some(rune::time::Instant::now());
        self.pick = Pick::All;
        self.ranges.clear();
        self.table.reset_selection();
        self.back.look(self.me, &path);
    }

    /// Read the shown project again on a thread: the table stays as it is until it's in.
    pub fn rescan(&self) {
        if let Some(root) = &self.current {
            self.back.rescan(root);
        }
    }

    /// The projects as the registry has them now, when they changed.
    fn take_projects(&mut self) -> bool {
        let rev = self.back.known_rev();
        if std::mem::replace(&mut self.known_rev, rev) == rev {
            return false;
        }
        let known = self.back.known();
        (self.projects, self.global) = (known.projects, known.global);
        self.shelf.stale = true;
        true
    }

    /// The row the details pane shows, picked alone, and its attachments' hashes: if its folder
    /// goes (renamed outside, `lib rename`), the item that has one of them now is the same one.
    fn picked(&self) -> Option<Picked> {
        let d = self.data.as_ref()?;
        let id = self.table.cursor().filter(|_| self.table.selected_len() <= 1)?;
        let it = &d.lib.items[*d.by_id.get(id)?];
        Some(Picked { id: id.to_string(), dir: it.dir.clone(), hashes: it.lock.iter().filter(|e| !e.is_asset()).filter_map(|e| e.hash.clone()).collect() })
    }

    /// An item's folder `from` is `to` now: what is being typed in it goes on there.
    fn moved(&mut self, from: &Path, to: &Path) {
        self.edits.moved(from, to);
        self.blank.renamed(from, to);
    }

    /// The row selected was the item in `from`, `to` now: its new row is.
    fn follow_row(&mut self, from: &Path, to: &Path) {
        let Some(d) = &self.data else { return };
        let row = |dir: &Path| dir.strip_prefix(&d.lib.project.root).ok().map(|r| r.iter().map(|p| p.to_string_lossy()).collect::<Vec<_>>().join("/"));
        let (Some(old), Some(new)) = (row(from), row(to)) else { return };
        if self.table.selected_len() < 2 && self.table.cursor() == Some(old.as_str()) {
            self.table.reset_selection();
            self.table.select(new);
        }
    }

    /// Lets go of the items shown, so that a change to them is made in place when no other
    /// window shows them (a copy of 5,000 is a few ms); [`take_in`] takes them again.
    fn let_go(&mut self) -> Option<Picked> {
        let picked = self.picked();
        if self.current.as_ref().is_some_and(|root| self.back.rev_of(root) == Some(self.data_rev)) {
            self.data = None;
        }
        picked
    }

    /// The project shown is the one being read's predecessor, kept in view for a moment: nothing
    /// is added to it or deleted from it. Nor while the welcome is over it.
    pub fn stale(&self) -> bool {
        (matches!(self.load, Load::Loading(_)) || self.first.at.is_some()) && self.data.is_some()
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
        let Some(d) = self.data.clone() else {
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
        let (r, trash) = (self.back.remember.borrow(), self.back.trash.borrow());
        let last_read = |it: &Item| r.last_read(it);
        // Items Delete moved out of view stay out until their Undo's time is up: a set lookup per
        // row, none when nothing is (a linear search per row was 548 ms after Delete on 5,000).
        let gone = (!trash.is_empty()).then_some(&*trash);
        // Under a pending Delete of one collection, an item still in view elsewhere isn't in the
        // one picked any more, when that collection was all that put it there.
        let within = self.pick.parts().unwrap_or_default();
        let root = &d.lib.project.root;
        self.visible = self.sorted.iter().copied().filter(|&i| filter.matches(&d.lib.items[i], last_read) && lanti_library::search::hay_matches(&d.rows[i].hay, &words) && gone.is_none_or(|g| !g.hides(&d.lib.items[i].dir)) && !trash.leaves(root, &d.lib.items[i], &within)).collect();
        self.shown_at.clear();
        self.shown_at.resize(d.rows.len(), u32::MAX);
        for (at, &i) in self.visible.iter().enumerate() {
            // Past u32::MAX rows (never), a row reads as not shown.
            self.shown_at[i] = u32::try_from(at).unwrap_or(u32::MAX);
        }
        trash::recount(&trash, &mut self.out, &d, self.data_rev);
        if self.back.trace {
            trace(format_args!("library filtered {} of {} in {:.2} ms", self.visible.len(), d.rows.len(), t0.elapsed().as_secs_f64() * 1000.0));
        }
    }

    fn resort(&mut self) {
        if let Some(d) = &self.data {
            let r = self.back.remember.borrow();
            self.sorted = listing::sorted(&d.lib.items, &d.rows, self.sort.0, self.sort.1, |it| r.last_read(it));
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
    home(s) && !s.library.shelf.on && s.library.files.on.is_none()
}

/// To the library tab.
pub fn show(s: &mut App) {
    reffile::put_away(s);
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
    reffile::put_away(s);
    s.library.shown = false;
    s.reveal_tab = true;
    crate::tiles::sync(s);
    true
}

/// Ctrl+Tab and Ctrl+Shift+Tab through the library and the shelf too, and the reference files, the tabs
/// before the documents'. True when it moved.
pub fn step_tab(s: &mut App, forward: bool) -> bool {
    let ours = before_documents(s);
    let all = ours + s.tabs.len();
    let at = match reffile::shown_at(s) {
        Some(i) => PINNED + i,
        None if home(s) => usize::from(s.library.shelf.on),
        None => ours + s.active,
    };
    let to = if forward { (at + 1) % all } else { (at + all - 1) % all };
    match to {
        0 => show(s),
        _ if to < PINNED => shelf::show(s),
        _ if to < ours => reffile::show_at(s, to - PINNED),
        _ if at >= ours => return false,
        _ if to - ours == s.active => {
            leave(s);
        }
        _ => s.activate(to - ours),
    }
    true
}

/// A scan is under way (for `--settle`, which waits for the table to fill).
pub fn loading(s: &App) -> bool {
    s.library.current.as_ref().is_some_and(|root| s.library.back.scanning(root)) || s.library.back.moves.borrow().busy() || reffile::loading(s)
}

/// Once a frame: what the back end finished, taken in and said here, and Undo's time.
pub fn poll(s: &mut App, tx: &mut Tx) -> bool {
    let picked = s.library.let_go();
    if let Some(due) = s.library.back.pump() {
        tx.wake_after(due);
    }
    let drawn = s.library.back.drawn();
    let mut changed = std::mem::replace(&mut s.library.drawn, drawn) != drawn;
    s.library.take_projects();
    let landed = take_in(s, picked);
    changed |= landed;
    s.library.hidden_changed();
    s.library.take_rows();
    if landed {
        ingest::reveal_waiting(s, tx);
    }
    changed |= heard(s, tx);
    fields::settle_edits(s);
    changed |= ingest::leave(s, tx);
    changed |= stale(s, tx);
    changed |= remember::poll(s, tx);
    changed |= shelf::poll(s, tx);
    changed |= export::poll(s);
    changed |= exchange::poll(s);
    changed |= reffile::poll(s, tx);
    changed |= tour::poll(s);
    changed |= tools::poll(s);
    changed |= default_files::news();
    changed |= notice::poll(s, tx);
    detail::poll(s);
    #[cfg(not(target_arch = "wasm32"))]
    {
        connector::follow(s);
        changed |= connector::show(s, tx);
    }
    changed
}

/// What the back end has for this window, said or done.
fn heard(s: &mut App, tx: &mut Tx) -> bool {
    use back::News;
    let news = s.library.back.news(s.library.me);
    if news.is_empty() {
        return false;
    }
    for n in news {
        match n {
            News::Failed(f) => s.library.failed = Some(f),
            News::Notice(words, action) => notice::show(s, words, action),
            News::Added(d) => ingest::landed(s, *d, tx),
            News::Left(l) => ingest::left_out(s, *l),
            News::Again(job) => ingest::after_trash(s, *job),
            News::Go(todo) => moves::start(s, *todo),
            News::Keyed(k, r) => fields::keyed(s, &k, r, tx),
            News::Named(n, r) => collections::named(s, &n, r, tx),
            News::Renamed(from, to, moves) => {
                s.library.moved(&from, &to);
                s.library.follow_row(&from, &to);
                annotations::moved(s, &from, &to, &moves);
            }
            News::Moved(moves) => {
                for (from, to) in &moves {
                    s.library.moved(from, to);
                }
                annotations::follow(s, &moves);
            }
            News::Trashed(dirs) => {
                s.library.edits.trashed(&dirs);
                annotations::trashed(s, &dirs);
            }
        }
    }
    ingest::settle(s, tx);
    true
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
    st.data_rev = 0;
    st.visible.clear();
    st.shown_at.clear();
    true
}

/// The shown project's items as they are now, when they aren't the ones shown: read for the first
/// time, read again, changed here or in another window. What's selected and the scroll stay: rows
/// are keyed by their folder. `picked`: what [`State::let_go`] gave.
fn take_in(s: &mut App, picked: Option<Picked>) -> bool {
    let st = &mut s.library;
    let Some((data, load, rev)) = st.current.as_ref().and_then(|root| st.back.shown(root)) else { return false };
    let first = matches!(st.load, Load::Loading(_));
    if rev == st.data_rev && !first {
        st.data = data;
        return false;
    }
    (st.data, st.load, st.data_rev) = (data, load, rev);
    if let Some(d) = st.data.clone() {
        if let Some(old) = picked.filter(|p| !first && !d.by_id.contains_key(&p.id))
            && let Some(i) = old.hashes.iter().find_map(|h| d.attachment_by_hash(h)).map(|(i, _)| i)
        {
            st.moved(&old.dir, &d.lib.items[i].dir);
            st.table.select(d.ids[i].clone());
        }
        if let Pick::Tag(t) = &st.pick
            && !d.tags.iter().any(|(x, _)| x == t)
        {
            st.pick = Pick::All;
        }
    }
    st.shelf.stale = true;
    st.resort();
    true
}

/// Read again the items of the shown project whose folders an edit here changed, in every window
/// that shows them.
pub fn reload_items(s: &mut App, dirs: &[PathBuf]) {
    let Some(root) = s.library.data.as_ref().map(|d| d.lib.project.root.clone()) else { return };
    let picked = s.library.let_go();
    s.library.back.reload(&root, dirs);
    take_in(s, picked);
}

/// The list starts at its top again: sorted another way, another collection's or tag's, or what a
/// search found. Kept on
/// the row it was at, as when the list is read again, a list turned round looks as if nothing had
/// happened, and a collection opens somewhere in its middle.
fn to_top(s: &App, tx: &mut Tx) {
    if !s.library.visible.is_empty() {
        // Not `TableState::reveal`, which selects the row too.
        tx.scroll_into_view_in(TABLE, view::row_id(s, 0).into_owned());
    }
}

/// The table's sort changed (a header click).
pub fn sort_by(s: &mut App, column: &str, dir: SortDir, tx: &mut Tx) {
    let Some(c) = Column::from_id(column) else { return };
    let dir = columns::sort_dir(&mut s.library, c, dir);
    s.library.sort = (c, dir == SortDir::Descending);
    s.library.resort();
    to_top(s, tx);
    save_prefs(s);
}

pub fn pick(s: &mut App, p: Pick, tx: &mut Tx) {
    if s.library.pick != p {
        s.library.pick = p;
        s.library.refilter();
        to_top(s, tx);
    }
}

pub fn search_changed(s: &mut App, tx: &mut Tx) {
    narrowed(s, tx);
    remember::search_changed(s);
}

/// The search or a range of dates changed: the list starts at the top of what is found. With
/// neither left it is at the item that is selected, which was found that way, if there is one.
fn narrowed(s: &mut App, tx: &mut Tx) {
    s.library.refilter();
    let st = &s.library;
    let all = st.search.text.trim().is_empty() && st.ranges.iter().all(|r| r.filter().is_none());
    match st.data.as_ref().zip(st.selected()).filter(|_| all) {
        Some((d, i)) => tx.scroll_into_view_in(TABLE, d.ids[i].clone()),
        None => to_top(s, tx),
    }
}

/// The cursor moved to another item: the copied mark goes. (What was being typed in the one
/// before is written as it goes out of view, `fields::settle_edits`.)
pub fn selected(s: &mut App) {
    let st = &mut s.library;
    let cursor = st.table.cursor();
    st.copied = None;
    // An item picked from what the search found: the search was used.
    if cursor.is_some() && !st.search.text.trim().is_empty() {
        remember::record_search(s);
    }
}

/// The person came to this window, with several open: the next launch starts with its project.
pub fn came_forward(s: &App) {
    if s.shared.windows.count() > 1 {
        save_prefs(s);
    }
}

pub fn save_prefs(s: &App) {
    let st = &s.library;
    let widths = Column::ALL.iter().filter_map(|c| st.table.column_width(c.id()).map(|w| (c.id().to_string(), w))).collect();
    let shown = Column::ALL.into_iter().filter(|c| !st.table.is_column_hidden(c.id())).collect();
    prefs::save(&prefs::Prefs { sort: st.sort.0, descending: st.sort.1, widths, shown, order: st.table.column_order().to_vec(), fields: st.fields.clone(), project: st.current.clone(), panes: st.panes });
}

/// The find shortcut in the library: the search field.
/// There is a search field to go to: the library's, or a reference file's.
pub fn searchable(s: &App) -> bool {
    shown(s) || reffile::shown(s)
}

pub fn focus_search(s: &mut App, tx: &mut Tx) {
    if reffile::shown(s) {
        return reffile::focus_search(s, tx);
    }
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
    s.library.shown && !s.library.shelf.on && s.library.files.on.is_none() && welcome::up(s).is_none() && s.library.selected().is_some() && s.library.explaining.is_none()
}

/// Move to Trash can run: the library shows with rows selected, or the keyboard on a sidebar
/// collection, and nothing being edited.
pub fn can_delete(s: &App) -> bool {
    let st = &s.library;
    ON_DISK && shown(s) && st.data.is_some() && !st.stale() && !s.settings.open && st.explaining.is_none() && !fields::editing(s) && st.ingest.field.is_none() && st.collections.naming.is_none() && (st.table.selected_len() > 0 || st.selected().is_some() || st.collections.focused.is_some())
}

/// Add to library…: the library shows a project.
pub fn can_add(s: &App) -> bool {
    ON_DISK && shown(s) && s.library.data.is_some() && !s.library.stale() && s.library.explaining.is_none()
}

pub fn delete_selected(s: &mut App, tx: &mut Tx) {
    trash::delete_selected(s, tx);
}

/// Ctrl/Cmd+Z in the library: the latest Delete still within its Undo time put back.
pub fn undo_delete(s: &mut App, tx: &mut Tx) {
    // Taken out of a collection, its notice still there: that's what was done last.
    if !notice::undo(s, tx) {
        trash::undo(s, tx);
    }
}

pub fn can_undo_delete(s: &App) -> bool {
    trash::can_undo(s) || (shown(s) && notice::can_undo(s))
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
            let words = reader_i18n::t::library_copied_bibtex(texts.len() as u64);
            let words = match tour::copied() {
                // No space after Chinese's and Japanese's full stop, which is as wide as one.
                Some(last) => format!("{words}{}{last}", if words.ends_with('。') { "" } else { " " }),
                None => words,
            };
            notice::show(s, words, None);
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

/// Import from Zotero…: a Zotero library copied into the project shown.
pub fn import_zotero(s: &mut App, tx: &mut Tx) {
    import::start(s, tx);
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
