//! What a window keeps of the library: which project, what narrows it, the rows that show, and
//! what each part of the view has open.

use super::{Data, TABLE, annotations, back, blank, collections, column_drag, columns, detail, detail_fields, drop_layer, exchange, export, fields, first_run, ingest, links, notice, prefs, reffile, remember, row_drag, shelf, tour, trace, trash};
use crate::windows;
use lanti_library::{Item, whereabouts};
use lanti_library::columns::Column;
use lanti_library::listing;
use lanti_library::registry::KnownProject;
use lanti_library::search::Filter;
use rune::TextEdit;
use rune_kit::{SortDir, TableState};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::rc::Rc;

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
            Pick::Collection(c) => Some(collections::parts(c)),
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
    pub(super) known_rev: u64,
    pub current: Option<PathBuf>,
    pub load: Load,
    /// The project's items as they are now (`Back::shown`, at `data_rev`), kept while the next
    /// project is read (`stale`).
    pub data: Option<Rc<Data>>,
    /// Its items in the sort's order.
    pub(super) sorted: Vec<usize>,
    pub pick: Pick,
    pub search: TextEdit,
    pub table: TableState,
    /// A header of the table being dragged to another place.
    pub(super) column_drag: Option<column_drag::ColumnDrag>,
    /// Indices into `data.rows`, in the order shown.
    pub visible: Vec<usize>,
    /// Each row's place in `visible` (`u32::MAX`: not shown), by index into `data.rows`: what's
    /// selected and shown found without a pass over every shown row ([`targets`]).
    pub(super) shown_at: Vec<u32>,
    pub sort: (Column, bool),
    /// The reading shelf, the tab beside this one.
    pub shelf: shelf::State,
    /// What the tabs showing the library's PDFs were last looked at for.
    pub(super) tabs: annotations::Followed,
    pub(super) counted: tour::Counted,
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
    pub(super) trash_seen: u64,
    /// The neutral hint pill: what was copied or exported, a duplicate (Add anyway).
    pub(super) notice: Option<notice::Notice>,
    /// The sidebar's and the details pane's widths, and whether each shows.
    pub panes: prefs::Panes,
    /// This window's tabs on attachments, whose places are remembered, and its search.
    pub reading: remember::Reading,
    /// Export BibTeX… writing the project's `.bib`.
    pub(super) exporting: export::Exporting,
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
    pub(super) explaining: Option<links::Explaining>,
    /// An item to select once its project has been read: one a drop added while the project
    /// was being switched to, or the one a notice's Show is about. Its project, and its folder.
    pub(super) reveal_after: Option<(PathBuf, PathBuf)>,
    /// When the project being read was asked for: the project shown before stays in view until
    /// it lands or [`KEEP_SHOWN`] passes, then progress shows (interaction.md: keep the current view
    /// up to 150 ms while the next gets ready, never a flash of placeholders).
    pub(crate) asked: Option<rune::time::Instant>,
    /// The revision of the items shown: another whenever they change (a scan lands, items read
    /// again), for what's worked out from them once per change.
    pub(super) data_rev: u64,
    /// The row [`State::picked`] last gave, and the revision it was of.
    known: Option<(u64, Rc<Picked>)>,
    /// `Back::drawn` as last drawn.
    pub(super) drawn: u64,
    /// The selected item's assets, as the details pane lists them.
    pub(super) assets: detail::Assets,
}

/// How long the project shown before stays in view while the next one is read.
pub(crate) const KEEP_SHOWN: std::time::Duration = std::time::Duration::from_millis(150);

/// The row the details pane shows ([`State::picked`]): its id, its item's folder, and the hash of
/// each of its attachments with every place in the project that has those bytes.
pub(super) struct Picked {
    pub(super) id: String,
    pub(super) dir: PathBuf,
    pub(super) hashes: Vec<(String, Vec<PathBuf>)>,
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
            known: None,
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
    pub(super) fn take_projects(&mut self) -> bool {
        let rev = self.back.known_rev();
        if std::mem::replace(&mut self.known_rev, rev) == rev {
            return false;
        }
        let known = self.back.known();
        (self.projects, self.global) = (known.projects, known.global);
        self.shelf.stale = true;
        true
    }

    /// The row the details pane shows, picked alone, and where its attachments' bytes are: if its
    /// folder goes (renamed outside, `lib rename`), the one new place that has them is where it
    /// went, as for a tab (`whereabouts`). Asked every frame: worked out when the row or the items
    /// are others.
    fn picked(&mut self) -> Option<Rc<Picked>> {
        let d = self.data.as_ref()?;
        let id = self.table.cursor().filter(|_| self.table.selected_len() <= 1)?;
        if let Some((rev, p)) = &self.known
            && *rev == self.data_rev
            && p.id == id
        {
            return Some(Rc::clone(p));
        }
        let it = &d.lib.items[*d.by_id.get(id)?];
        let hashes = it.lock.iter().filter(|e| !e.is_asset()).filter_map(|e| e.hash.as_ref()).map(|h| (h.clone(), whereabouts::copies(&d.lib, h))).collect();
        let p = Rc::new(Picked { id: id.to_string(), dir: it.dir.clone(), hashes });
        self.known = Some((self.data_rev, Rc::clone(&p)));
        Some(p)
    }

    /// An item's folder `from` is `to` now: what is being typed in it goes on there.
    pub(super) fn moved(&mut self, from: &Path, to: &Path) {
        self.edits.moved(from, to);
        self.blank.renamed(from, to);
    }

    /// The row selected was the item in `from`, `to` now: its new row is.
    pub(super) fn follow_row(&mut self, from: &Path, to: &Path) {
        let (Some(old), Some(new)) = (self.row_at(from), self.row_at(to)) else { return };
        if self.table.selected_len() < 2 && self.table.cursor() == Some(old.as_str()) {
            self.table.reset_selection();
            self.table.select(new);
        }
    }

    /// The table's row id of an item of the shown project in the folder `dir`, there or not.
    pub(super) fn row_at(&self, dir: &Path) -> Option<String> {
        let rel = dir.strip_prefix(&self.data.as_ref()?.lib.project.root).ok()?;
        Some(rel.iter().map(|p| p.to_string_lossy()).collect::<Vec<_>>().join("/"))
    }

    /// Lets go of the items shown, so that a change to them is made in place when no other
    /// window shows them (a copy of 5,000 is a few ms); [`take_in`] takes them again.
    pub(super) fn let_go(&mut self) -> Option<Rc<Picked>> {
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
    pub(super) fn refilter(&mut self) {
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

    pub(super) fn resort(&mut self) {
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
