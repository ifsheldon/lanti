//! What a window keeps of the library: which project, what narrows it, the rows that show, and
//! what each part of the view has open.

use super::annotations::{self, exchange};
use super::backend::{self, remember, trash};
use super::details::{self, editing, shown_fields};
use super::first_run::{self, tour};
use super::ingest::{self, by_hand, folder};
use super::sidebar::{collections, tags};
use super::table::{column_drag, columns, filters, relating, row_drag, tagging, tree};
use super::{Data, TABLE, citing, contents, drop_layer, export, links, merging, notice, parts, prefs, reffile, related, shelf, tabs, trace, without};
use crate::windows;
use lanti_library::{Collection, Item};
use lanti_library::columns::Column;
use lanti_library::listing::{self, Sort};
use lanti_library::registry::KnownProject;
use lanti_library::search::Filter;
use rune::TextEdit;
use rune_kit::{SortDir, TableState};
use std::collections::{BTreeMap, HashSet};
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
    pub fn parts(&self) -> Option<Collection> {
        self.collection().map(collections::parts)
    }

    /// The same, as the sidebar has it (`a/b`).
    pub fn collection(&self) -> Option<&str> {
        match self {
            Pick::Collection(c) => Some(c),
            _ => None,
        }
    }
}

/// Where the current project is.
#[derive(Clone, Debug)]
pub enum Load {
    /// The registry has no project yet: the place for the welcome (`view::no_project`).
    NoProject,
    Loading,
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
    pub(super) backend: Rc<backend::Backend>,
    /// This window.
    pub(super) me: windows::Id,
    /// Which of our tabs shows.
    pub(super) strip: tabs::Strip,
    /// The projects the registry knows, the global one first (`Backend::known`, at `known_rev`).
    pub(super) projects: Vec<KnownProject>,
    pub(super) global: Option<PathBuf>,
    pub(super) known_rev: u64,
    pub(super) current: Option<PathBuf>,
    pub(super) load: Load,
    /// The project's items as they are now (`Backend::shown`, at `data_rev`), kept while the next
    /// project is read (`stale`).
    pub(super) data: Option<Rc<Data>>,
    /// Its items in the sort's order.
    pub(super) sorted: Vec<usize>,
    pub(super) pick: Pick,
    pub(super) search: TextEdit,
    pub(super) table: TableState,
    /// A header of the table being dragged to another place.
    pub(super) column_drag: Option<column_drag::ColumnDrag>,
    /// Indices into `data.rows`, in the order shown.
    pub(super) visible: Vec<usize>,
    /// Each row's place in `visible` (`u32::MAX`: not shown), by index into `data.rows`: what's
    /// selected and shown found without a pass over every shown row ([`targets`]).
    pub(super) shown_at: Vec<u32>,
    /// The rows open and what is below them (`tree`); what those items hold, and the one in the
    /// details pane; an annotation picked there, to go to once its PDF shows.
    pub(super) tree: tree::Tree,
    pub(super) contents: contents::Cache,
    pub(super) going: Option<parts::Going>,
    pub(super) sort: Sort,
    /// The reading shelf, the tab beside this one.
    pub(super) shelf: shelf::State,
    /// What the tabs showing the library's PDFs were last looked at for.
    pub(super) tabs: annotations::Followed,
    pub(super) counted: tour::Counted,
    pub(super) files: reffile::State,
    /// Which fields the details pane shows.
    pub(super) fields: shown_fields::Fields,
    /// What the strip over the table filters by.
    pub(super) filters: filters::Filters,
    /// Collections folded in the sidebar, by path, of each project (its root).
    pub(super) folded: BTreeMap<PathBuf, HashSet<String>>,
    /// What is being typed in the details pane.
    pub(super) edits: editing::Edits,
    pub(super) failed: Option<Failed>,
    /// The citation key or BibTeX just copied: its button shows a check until the selection moves.
    pub(super) copied: Option<&'static str>,
    /// The item (its folder) whose authors all show in the details, however many (`details::AUTHORS`).
    pub(super) all_authors: Option<PathBuf>,
    /// A question of the library's is open, as the last view had it (`view::layers`): the keys are
    /// its own (`keymap::Layer::Dialog`).
    pub(super) asks: std::cell::Cell<bool>,
    /// Papers coming in: their rows "recognising…", what came of those added here.
    pub(super) ingest: ingest::Adds,
    /// A folder of PDFs being imported, until they are the queue's.
    pub(super) folder: Option<folder::Import>,
    /// Items made by hand, being filled in.
    pub(super) by_hand: by_hand::ByHand,
    /// The welcome's fields, and Settings' name field.
    pub(super) first: first_run::Form,
    /// How many items a Delete keeps out of view, and the deletes' revision they and the rows
    /// were worked out at.
    pub(super) out: trash::Counts,
    pub(super) trash_seen: u64,
    /// The neutral hint pill: what was copied or exported, a duplicate (Add anyway).
    pub(super) notice: Option<notice::Notice>,
    /// The sidebar's and the details pane's widths, and whether each shows.
    pub(super) panes: prefs::Panes,
    /// This window's tabs on attachments, whose places are remembered, and its search.
    pub(super) reading: remember::Reading,
    /// Annotations going out to other programs or coming in.
    pub(super) exchange: exchange::Exchange,
    /// Where files being dragged over the library would go: a collection's row or an item's.
    pub(super) drop_at: Option<String>,
    /// The item row the layer last named during this drag (`drop_at` as it was), kept through
    /// the hover's end: a drop clears the hover before it lands (`drop_layer::named`).
    pub(super) drop_named: Option<String>,
    /// Files being dragged over the library, and which of its columns the pointer is over: the
    /// layer that says where they'd go (`drop_layer`). `None` with no drag, which costs nothing.
    pub(super) drag: Option<drop_layer::Drag>,
    /// A collection's name being typed, and the sidebar collection that has the keyboard.
    pub(super) collections: collections::Collections,
    /// A tag's new name being typed in the sidebar.
    pub(super) tags: tags::Tags,
    /// The list of tags open for the items selected (`tagging`).
    pub(super) tagging: Option<tagging::Tagging>,
    /// The list open to relate the item selected to others (`relating`), those it is related to, and
    /// what the project relates that it hasn't got.
    pub(super) relating: Option<relating::Relating>,
    /// Items beside each other, to be merged (`merging`).
    pub(super) merging: Option<merging::Merging>,
    /// Citing in a style: its windows, and what is laid out.
    pub(super) citing: citing::State,
    pub(super) related: related::Found,
    pub(super) missing: related::Missing,
    /// Rows of the table being dragged, and what they are over (`row_drag`).
    pub(super) row_drag: Option<row_drag::RowDrag>,
    /// A copy or a link waiting for the dialog that says what it is (`links::explain`).
    pub(super) explaining: Option<links::Explaining>,
    /// An export waiting for the fields it leaves out, and the list of those that copies do (`without`).
    pub(super) exporting: Option<export::Asking>,
    pub(super) choosing: Option<without::Choosing>,
    /// An item to select once its project has been read: one a drop added while the project
    /// was being switched to, or the one a notice's Show is about. Its project, and its folder.
    pub(super) reveal_after: Option<(PathBuf, PathBuf)>,
    /// When the project being read was asked for: the project shown before stays in view until
    /// it lands or [`KEEP_SHOWN`] passes, then progress shows (interaction.md: keep the current view
    /// up to 150 ms while the next gets ready, never a flash of placeholders).
    pub(super) asked: Option<rune::time::Instant>,
    /// The revision of the items shown: another whenever they change (a scan lands, items read
    /// again), for what's worked out from them once per change.
    pub(super) data_rev: u64,
    /// `Backend::drawn` as last drawn.
    pub(super) drawn: u64,
    /// What the details pane shows of a file, a note or an annotation.
    pub(super) part: details::child::State,
}

/// How long the project shown before stays in view while the next one is read.
pub(super) const KEEP_SHOWN: std::time::Duration = std::time::Duration::from_millis(150);

impl State {
    /// The library as window `me` opens, its project's scan started. It shows while no document
    /// is open (`tabs::front`), so a launch with files to open goes straight to them.
    pub fn new(backend: Rc<backend::Backend>, me: windows::Id) -> State {
        let p = prefs::load();
        let mut table = TableState::new().key(TABLE).multi_select(true);
        for (id, w) in &p.widths {
            table.set_column_width(id.clone(), *w);
        }
        columns::show_only(&mut table, &p.shown);
        table.set_column_order(p.order);
        let sort = Sort { column: p.sort, descending: p.descending };
        table.set_sort(sort.column.id(), if sort.descending { SortDir::Descending } else { SortDir::Ascending });
        let mut s = State {
            backend,
            me,
            strip: tabs::Strip::default(),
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
            tree: tree::Tree::default(),
            contents: contents::Cache::default(),
            going: None,
            column_drag: None,
            sort,
            fields: p.fields,
            shelf: shelf::State::default(),
            tabs: annotations::Followed::default(),
            counted: tour::Counted::default(),
            files: reffile::State::default(),
            filters: filters::Filters::default(),
            folded: BTreeMap::new(),
            edits: editing::Edits::default(),
            failed: None,
            copied: None,
            all_authors: None,
            asks: std::cell::Cell::default(),
            ingest: ingest::Adds::default(),
            folder: None,
            first: first_run::Form::default(),
            out: trash::Counts::default(),
            trash_seen: 0,
            notice: None,
            by_hand: by_hand::ByHand::default(),
            panes: p.panes,
            reading: remember::Reading::default(),
            exchange: exchange::Exchange::default(),
            drop_at: None,
            drop_named: None,
            drag: None,
            collections: collections::Collections::default(),
            tags: tags::Tags::default(),
            tagging: None,
            relating: None,
            merging: None,
            citing: citing::State::default(),
            related: related::Found::default(),
            missing: related::Missing::default(),
            row_drag: None,
            explaining: None,
            exporting: None,
            choosing: None,
            reveal_after: None,
            asked: None,
            data_rev: 0,
            drawn: 0,
            part: details::child::State::default(),
        };
        #[cfg(target_arch = "wasm32")]
        s.show_sample();
        s.take_projects();
        let start = p.project.filter(|p| s.projects.iter().any(|k| &k.path == p)).or_else(|| s.global.clone()).or_else(|| s.projects.first().map(|k| k.path.clone()));
        if let Some(path) = start {
            s.open(path);
        }
        s
    }

    /// The project at `path` becomes the one shown. The one before stays in view (nothing acts
    /// on it) until the new one is in or [`KEEP_SHOWN`] passes (`stale`).
    pub(super) fn open(&mut self, path: PathBuf) {
        self.current = Some(path.clone());
        self.load = Load::Loading;
        self.asked = Some(rune::time::Instant::now());
        self.pick = Pick::All;
        self.filters = filters::Filters::default();
        self.tagging = None;
        self.tags.naming = None;
        self.collections.naming = None;
        self.relating = None;
        self.merging = None;
        self.exporting = None;
        self.citing.close();
        self.table.reset_selection();
        self.backend.look(self.me, &path);
    }

    /// Read the shown project again on a thread: the table stays as it is until it's in.
    pub(super) fn rescan(&self) {
        if let Some(root) = &self.current {
            self.backend.rescan(root);
        }
    }

    /// The projects as the registry has them now, when they changed.
    pub(super) fn take_projects(&mut self) -> bool {
        let rev = self.backend.known_rev();
        if std::mem::replace(&mut self.known_rev, rev) == rev {
            return false;
        }
        let known = self.backend.known();
        (self.projects, self.global) = (known.projects, known.global);
        self.shelf.stale = true;
        true
    }

    /// The person picked, or looked for, something: what they added before isn't selected as it
    /// comes in, nor what waits for its project to be read.
    pub(super) fn went_on(&mut self) {
        self.ingest.went_on = true;
        self.reveal_after = None;
    }

    /// The folder of the item the table's cursor is on, or below, where that is now.
    pub(super) fn cursor_at(&self) -> Option<PathBuf> {
        Some(self.edits.now(&self.data.as_ref()?.lib.project.root.join(tree::item_of(self.table.cursor()?))))
    }

    /// The row selected, when it is read where its item is now: that one is.
    pub(super) fn follow_row(&mut self) {
        let Some(cursor) = self.table.cursor().filter(|_| self.table.selected_len() < 2) else { return };
        let was = tree::item_of(cursor);
        let new = self.cursor_at().and_then(|dir| self.row_at(&dir));
        if let Some(new) = new.filter(|id| id != was && self.data.as_ref().is_some_and(|d| d.by_id.contains_key(id))) {
            let new = cursor.replacen(was, &new, 1);
            self.table.reset_selection();
            self.table.select(new);
        }
    }

    /// The rows below the items that are open, after the list or what those hold changed. The one
    /// selected among them may be gone: what it was below is then.
    pub(super) fn lay_below(&mut self) {
        if let Some(d) = &self.data {
            self.tree.lay(d, &self.shown_at, &self.contents);
        }
        if self.table.selected_len() < 2
            && let Some(row) = self.table.cursor().and_then(|id| self.tree.instead(id))
        {
            self.table.reset_selection();
            self.table.select(row);
        }
    }

    /// The table's row id of an item of the shown project in the folder `dir`, there or not.
    pub(super) fn row_at(&self, dir: &Path) -> Option<String> {
        let rel = dir.strip_prefix(&self.data.as_ref()?.lib.project.root).ok()?;
        Some(rel.iter().map(|p| p.to_string_lossy()).collect::<Vec<_>>().join("/"))
    }

    /// Lets go of the items shown, so that a change to them is made in place when no other
    /// window shows them (a copy of 5,000 is a few ms); [`take_in`] takes them again.
    pub(super) fn let_go(&mut self) {
        if self.current.as_ref().is_some_and(|root| self.backend.rev_of(root) == Some(self.data_rev)) {
            self.data = None;
        }
    }

    /// The project shown is the one being read's predecessor, kept in view for a moment: nothing
    /// is added to it or deleted from it. Nor while the welcome is over it.
    pub(super) fn stale(&self) -> bool {
        (matches!(self.load, Load::Loading) || self.first.at.is_some()) && self.data.is_some()
    }

    /// The item the details pane shows and its one-item actions act on, its index in
    /// `data.rows`: the cursor's row while it shows, else the one selected row that shows. A row
    /// the search or the sidebar hides is never it (spec 10, as `targets`): the pane shows its
    /// empty state, and the selection stays for when the row shows again.
    pub(super) fn selected(&self) -> Option<usize> {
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
    pub(super) fn selected_id(&self) -> Option<&str> {
        Some(self.data.as_ref()?.ids[self.selected()?].as_str())
    }

    pub(super) fn selected_item(&self) -> Option<&Item> {
        Some(&self.data.as_ref()?.lib.items[self.selected()?])
    }

    /// Whether the search or a filter narrows the list.
    pub(super) fn is_narrowed(&self) -> bool {
        !self.search.text.trim().is_empty() || self.filters.on()
    }

    /// The rows the sidebar's pick, the search and the filters leave, in the sort's order.
    pub(super) fn refilter(&mut self) {
        let Some(d) = self.data.clone() else {
            self.visible.clear();
            self.shown_at.clear();
            self.tree.clear();
            return;
        };
        let t0 = rune::time::now();
        let query = lanti_library::search::Query::new(&self.search.text);
        let mut filter = Filter { dates: self.filters.dates(), picked: self.filters.picked(), ..Filter::default() };
        match &self.pick {
            Pick::All => {}
            Pick::Collection(c) => filter.collection = Some(collections::parts(c)),
            Pick::Tag(t) => filter.tags.push(t.clone()),
        }
        let (r, trash) = (self.backend.remember.borrow(), self.backend.trash.borrow());
        let root = &d.lib.project.root;
        let last_read = |it: &Item| r.last_read(it);
        let status = |it: &Item| r.item_status(root, it);
        // Items Delete moved out of view stay out until their Undo's time is up: a set lookup per
        // row, none when nothing is (a linear search per row was 548 ms after Delete on 5,000).
        let gone = (!trash.is_empty()).then_some(&*trash);
        // Under a pending Delete of one collection, an item still in view elsewhere isn't in the
        // one picked any more, when that collection was all that put it there.
        let within = self.pick.parts().unwrap_or_default();
        let found = |i: usize| d.rows[i].hay.matches(&query) && gone.is_none_or(|g| !g.hides(&d.lib.items[i].dir)) && !trash.leaves(root, &d.lib.items[i], &within);
        self.visible = self.sorted.iter().copied().filter(|&i| filter.matches(&d.lib.items[i], || &d.rows[i], last_read, status) && found(i)).collect();
        if let Some(list) = &mut self.filters.list {
            list.take(filter.values(list.facet, &d.lib.items, &d.rows, last_read, status, found));
        }
        if let Some(t) = &mut self.tagging {
            t.take(&d);
        }
        self.tags.naming.take_if(|n| !d.tags.iter().any(|(t, _)| *t == n.old));
        if let Some(r) = &mut self.relating {
            r.take(&d, &self.sorted, |dir| trash.hides(dir));
        }
        self.shown_at.clear();
        self.shown_at.resize(d.rows.len(), u32::MAX);
        for (at, &i) in self.visible.iter().enumerate() {
            // Past u32::MAX rows (never), a row reads as not shown.
            self.shown_at[i] = u32::try_from(at).unwrap_or(u32::MAX);
        }
        trash::recount(&trash, &mut self.out, &d, self.data_rev);
        drop((r, trash));
        self.lay_below();
        if self.backend.trace {
            trace(format_args!("library filtered {} of {} in {:.2} ms", self.visible.len(), d.rows.len(), t0.elapsed().as_secs_f64() * 1000.0));
        }
    }

    /// What the list to relate items from has: it opened, or something was typed in it.
    pub(super) fn look_relating(&mut self) {
        if let (Some(r), Some(d)) = (&mut self.relating, &self.data) {
            let trash = self.backend.trash.borrow();
            r.take(d, &self.sorted, |dir| trash.hides(dir));
        }
    }

    pub(super) fn resort(&mut self) {
        if let Some(d) = &self.data {
            let r = self.backend.remember.borrow();
            self.sorted = listing::sorted(&d.lib.items, &d.rows, self.sort, |it| r.last_read(it));
        }
        self.refilter();
    }

    /// When a paper was last opened, or its reading status, changed (or came in from the store):
    /// the list again if it's sorted or filtered by it.
    pub(super) fn reads_changed(&mut self) {
        self.shelf.stale = true;
        if self.sort.column == Column::LastRead || self.filters.by_reading() {
            self.resort();
        }
    }
}
