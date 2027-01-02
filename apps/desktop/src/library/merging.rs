//! "Merge N items…" (spec 3.4, 10): the items beside each other, a column each, and what they come
//! to at the right. A row for everything they say: those that differ first and marked, those only
//! some have next, and those that are the same behind one line. A press on a value takes it, one on
//! a column's head takes all of that item, and the right column can be typed in. What a person
//! would most often take is taken already (`lanti_library::combine::suggest`).
//!
//! Reading the items and merging them is a thread's. When one of them changes meanwhile, all are
//! read again and it is said: what was typed stays, what was taken from an item is what that says
//! now.

use super::backend::jobs::Job;
use super::backend::merges::Merge;
use super::backend::moved::Moved;
use super::backend::moves::{self, Todo};
use super::details::{editing, shown_fields};
use super::field_editor::code;
use super::{Failed, ask, errors, ingest, item_type, targets};
use crate::app::App;
use crate::tokens;
use lanti_library::combine::{self, Choice, How, MOST, Row, Source, Unsound, What};
use lanti_library::{Entry, Error, ErrorKind, Item, ItemType, Project};
use reader_i18n::t;
use rune::time::Instant;
use rune::{El, TextEdit, TextStyle, Tx, col, el, icon, row, text, text_input};
use rune_kit::{Button, ButtonVariant, ControlSize, Dialog, Kit, ScrollBar, Spinner};
use rune_theme_opencode::icons as ic;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

/// How long reading them may take before a dialog says that it goes on.
const SLOW: Duration = Duration::from_millis(300);
const GO: &str = "library-merge-go";
const LIST: &str = "library-merge-list";

/// The dialog.
pub struct Merging {
    root: PathBuf,
    /// The items' folders, in the order the table shows them.
    dirs: Vec<PathBuf>,
    /// They are being read, for the first time or again.
    reading: Option<Job<Result<Vec<Source>, Error>>>,
    since: Instant,
    /// The revision of the project's items they were read at.
    rev: u64,
    table: Option<Table>,
}

struct Table {
    sources: Arc<[Source]>,
    rows: Vec<Row>,
    /// What was taken for the person.
    suggested: Choice,
    /// What is taken now.
    choice: Choice,
    /// The fields' text, as it was taken and typed over since.
    typed: Vec<(String, TextEdit)>,
    /// The rows that are the same show too.
    all: bool,
    /// One of them changed since they were first read.
    changed: bool,
    /// They are being merged.
    going: bool,
    error: Option<Wrong>,
}

/// Why they couldn't be merged.
struct Wrong {
    /// The field it is about, and the text that won't do.
    field: Option<(String, String)>,
    why: String,
}

/// How many of `items` can be merged into one: two to [`MOST`], every one the project's own.
pub fn offers(items: &[&Item]) -> Option<usize> {
    let n = items.len();
    (super::ON_DISK && (2..=MOST).contains(&n) && items.iter().all(|i| !i.outside)).then_some(n)
}

/// The items selected, beside each other.
pub fn open(s: &mut App, _tx: &mut Tx) {
    let items = targets(s);
    if offers(&items).is_some() {
        let dirs = items.into_iter().map(|i| i.dir.clone()).collect();
        show(s, dirs);
    }
}

/// Those with these keys in the project at `root`, if that is the one that shows, beside each other.
pub fn open_keys(s: &mut App, root: &Path, keys: &[String]) {
    let Some(d) = s.library.data.clone().filter(|d| d.lib.project.root == root) else { return };
    let items: Vec<&Item> = keys.iter().filter_map(|k| d.lib.items.iter().find(|i| i.key == *k && !i.outside)).collect();
    if offers(&items).is_some() {
        show(s, items.into_iter().map(|i| i.dir.clone()).collect());
    }
}

fn show(s: &mut App, dirs: Vec<PathBuf>) {
    // What is being typed in one of them is in its file first.
    editing::settle_all(s);
    let st = &mut s.library;
    let Some(root) = st.data.as_ref().map(|d| d.lib.project.root.clone()) else { return };
    let mut m = Merging { root, dirs, reading: None, since: Instant::now(), rev: st.data_rev, table: None };
    m.read(st.data_rev);
    st.merging = Some(m);
}

pub(super) fn close(s: &mut App) {
    // Under way, it is done: closing wouldn't stop it.
    s.library.merging.take_if(|m| m.table.as_ref().is_none_or(|t| !t.going));
}

impl Merging {
    pub fn composing(&self) -> bool {
        self.table.as_ref().is_some_and(|t| t.typed.iter().any(|(_, e)| e.is_composing()))
    }

    /// Items are elsewhere now: those here are read there.
    pub fn follow(&mut self, moved: &Moved) {
        if self.table.as_ref().is_some_and(|t| t.going) {
            return;
        }
        for dir in &mut self.dirs {
            if let Some(now) = moved.path(dir).filter(|now| now != dir) {
                *dir = now;
                self.reading = None;
                self.rev = 0;
            }
        }
    }

    fn read(&mut self, rev: u64) {
        let (root, dirs) = (self.root.clone(), self.dirs.clone());
        self.rev = rev;
        self.reading = Some(Job::spawn("library-compare", move || combine::read(&Project::open(&root, crate::brand::PROJECT_FILE)?, &dirs)));
    }

    /// They were read.
    fn take(&mut self, sources: Vec<Source>) {
        let now = match &self.table {
            Some(t) if t.sources.len() == sources.len() && t.sources.iter().zip(&sources).all(|(a, b)| a.is_same(b)) => return,
            Some(t) => t.again(sources),
            None => Table::new(sources),
        };
        self.table = Some(now);
    }
}

impl Table {
    fn new(sources: Vec<Source>) -> Table {
        let (rows, suggested) = (combine::rows(&sources), combine::suggest(&sources));
        let typed = fields(&rows).map(|(name, _)| (name.to_string(), TextEdit::new(suggested.shown(name)))).collect();
        Table { sources: sources.into(), rows, choice: suggested.clone(), suggested, typed, all: false, changed: false, going: false, error: None }
    }

    /// The same of the items as they are now: what the person did stays.
    fn again(&self, sources: Vec<Source>) -> Table {
        let mut now = Table { all: self.all, changed: true, ..Table::new(sources) };
        let pick = |was: usize, first: usize, new: usize| if was == first { new } else { was };
        let (first, new) = (&self.suggested, now.suggested.clone());
        now.choice.base = pick(self.choice.base, first.base, new.base);
        now.choice.key = pick(self.choice.key, first.key, new.key);
        if self.choice.pdf != first.pdf {
            now.choice.pdf = self.choice.pdf.filter(|i| now.value(&What::Pdf, *i).is_some()).or(new.pdf);
        }
        if self.choice.item_type() != first.item_type() {
            now.choice.set_type(&self.choice.work());
        }
        for (name, edit) in &self.typed {
            let was = &edit.text;
            if first.shown(name) == *was {
                continue;
            }
            let of = What::Field(name.clone());
            match (0..self.sources.len()).find(|i| self.value(&of, *i).unwrap_or_default() == was) {
                Some(i) => now.take(&of, i),
                None => {
                    now.choice.set(name, self.choice.field(name).cloned());
                    now.put(name, was);
                }
            }
        }
        now
    }

    /// What the item at `at` says of `what`.
    fn value(&self, what: &What, at: usize) -> Option<&str> {
        self.rows.iter().find(|r| r.what == *what)?.values.get(at)?.as_deref()
    }

    fn type_of(&self, at: usize) -> Option<ItemType> {
        self.sources.get(at).map(|s| ItemType::of(&s.entry))
    }

    fn text(&self, name: &str) -> &str {
        self.typed.iter().find(|(n, _)| n == name).map_or("", |(_, e)| e.text.as_str())
    }

    fn put(&mut self, name: &str, text: &str) {
        match self.typed.iter_mut().find(|(n, _)| n == name) {
            Some((_, e)) => *e = TextEdit::new(text),
            None => self.typed.push((name.to_string(), TextEdit::new(text))),
        }
    }

    /// The value of the item at `at` is the one taken; `ty` is what the one is by now.
    fn on(&self, r: &Row, at: usize, ty: ItemType) -> bool {
        let value = r.values.get(at).and_then(Option::as_deref);
        match &r.what {
            What::Key => self.choice.key == at,
            What::Kind => self.type_of(at) == Some(ty),
            What::Pdf => self.choice.pdf == Some(at),
            What::Field(name) => value.unwrap_or_default().trim() == self.text(name).trim(),
        }
    }

    /// Take what the item at `at` says of `what`.
    fn take(&mut self, what: &What, at: usize) {
        let value = self.value(what, at).map(str::to_string);
        match what {
            What::Key => self.choice.key = at,
            What::Kind => {
                let Some(s) = self.sources.get(at) else { return };
                let ty = ItemType::of(&s.entry);
                self.choice.set_type(&s.entry);
                // A thesis's degree can be in its `type`.
                if ty.zotero() == ItemType::Thesis.id() && self.chosen().item_type() != ty {
                    self.take(&What::Field("type".to_string()), at);
                }
            }
            What::Pdf if value.is_some() => self.choice.pdf = Some(at),
            What::Pdf => {}
            What::Field(name) => {
                self.choice.set(name, self.sources.get(at).and_then(|s| s.entry.get(name)).cloned());
                self.put(name, &value.unwrap_or_default());
            }
        }
        self.error = None;
    }

    /// Take all of the item at `at`.
    fn take_all(&mut self, at: usize) {
        self.choice = Choice::all_of(&self.sources, at);
        for (name, e) in &mut self.typed {
            *e = TextEdit::new(self.choice.shown(name));
        }
        self.error = None;
    }

    /// What is still wrong: not the text of a field that is another by now.
    fn wrong(&self) -> Option<&Wrong> {
        self.error.as_ref().filter(|w| w.field.as_ref().is_none_or(|(name, text)| self.text(name) == text))
    }

    /// The choice, with what is typed.
    fn chosen(&self) -> Choice {
        let mut out = self.choice.clone();
        for (name, e) in &self.typed {
            out.set_typed(&self.sources, name, &e.text);
        }
        out
    }
}

fn fields(rows: &[Row]) -> impl Iterator<Item = (&str, How)> {
    rows.iter().filter_map(|r| if let What::Field(name) = &r.what { Some((name.as_str(), r.how)) } else { None })
}

fn table(s: &mut App) -> Option<&mut Table> {
    s.library.merging.as_mut()?.table.as_mut().filter(|t| !t.going)
}

/// Once a frame: what was read taken in, and read again when the project's items are others.
pub fn poll(s: &mut App, tx: &mut Tx) -> bool {
    let rev = s.library.data_rev;
    let Some(m) = &mut s.library.merging else { return false };
    if let Some(read) = m.reading.as_ref().and_then(Job::poll) {
        m.reading = None;
        match read.flatten() {
            Ok(sources) => m.take(sources),
            Err(e) => {
                s.library.merging = None;
                couldnt(s, &e);
            }
        }
        return true;
    }
    if m.reading.is_none() && m.rev != rev && m.table.as_ref().is_none_or(|t| !t.going) {
        m.read(rev);
    }
    if m.table.is_none() && m.since.elapsed() < SLOW {
        tx.wake_after(SLOW.saturating_sub(m.since.elapsed()));
    }
    false
}

fn couldnt(s: &mut App, e: &Error) {
    s.library.failed = Some(Failed { title: t::library_couldnt_merge().to_string(), details: Some(errors::why_at(e)), shown: false });
}

fn go(s: &mut App, tx: &mut Tx) {
    let Some(t) = table(s) else { return };
    let choice = t.chosen();
    if let Some(Unsound { field, why: e }) = choice.unsound() {
        let why = if e.kind == ErrorKind::UnbalancedBraces { t::library_braces().to_string() } else { errors::why(&e) };
        t.error = Some(Wrong { field: Some((field.to_string(), t.text(field).to_string())), why });
        tx.focus(field_key(field), true);
        return;
    }
    (t.going, t.error) = (true, None);
    let sources = Arc::clone(&t.sources);
    if let Some(m) = &mut s.library.merging {
        // Being read again, they would be found gone: that is for when they couldn't be merged.
        if m.reading.take().is_some() {
            m.rev = 0;
        }
        let root = m.root.clone();
        moves::start(s, Todo::Merge(Box::new(Merge { root, sources, choice })));
    }
}

/// `of` are one in the folder given, or why they aren't (`News::Merged`). The dialog may be gone by
/// now, or be another's: the project that shows was changed.
pub fn landed(s: &mut App, of: &Arc<[Source]>, r: Result<PathBuf, Error>, tx: &mut Tx) {
    let ours = |m: &Merging| m.table.as_ref().is_some_and(|t| t.going && Arc::ptr_eq(&t.sources, of));
    let e = match r {
        Ok(dir) => {
            if let Some(m) = s.library.merging.take_if(|m| ours(m)) {
                ingest::show_item(s, &m.root, &dir, tx);
            }
            return;
        }
        Err(e) => e,
    };
    let Some(m) = s.library.merging.as_mut().filter(|m| ours(m)) else { return couldnt(s, &e) };
    let Some(t) = &mut m.table else { return };
    t.going = false;
    if matches!(e.kind, ErrorKind::Changed | ErrorKind::NoSuchItem) {
        // Read again, which says what is another now, or that one is gone.
        m.rev = 0;
    } else {
        t.error = Some(Wrong { field: None, why: errors::why_at(&e) });
    }
}

// ---- The dialog ----

const NAME_W: f32 = 100.0;
const RESULT_W: f32 = 260.0;
/// An item's column is as wide as there is room for, and no narrower than this: then the table
/// scrolls, the names and the result staying.
const COL_MIN: f32 = 150.0;
const COL_W: f32 = 220.0;
const GAP: f32 = 8.0;
/// Beside the rows, which have half a gap at their own ends.
const INSET: f32 = 12.0;

fn field_key(name: &str) -> String {
    format!("library-merge-field-{name}")
}

fn label(entry: &Entry, what: &What) -> String {
    match what {
        What::Key => t::library_citation_key().to_string(),
        What::Kind => t::library_col_item_type().to_string(),
        What::Pdf => "PDF".to_string(),
        What::Field(name) => shown_fields::name_in(entry, name).into_owned(),
    }
}

/// The table's words, which wrap in their columns.
fn small(k: &Kit) -> TextStyle {
    k.ty.small.lh(16.0)
}

pub fn dialog(s: &App, k: &Kit, layer: &mut Vec<El>, window_w: f32) -> bool {
    let Some(m) = &s.library.merging else { return false };
    let title = t::library_merge_title(m.dirs.len() as u64);
    let cancel = || ask::cancel("library-merge-cancel", close, k);
    let Some(tb) = &m.table else {
        // Under a moment, nothing shows (interaction.md: never a flash of a placeholder).
        if m.since.elapsed() >= SLOW {
            let spinner = Spinner::new().size(14.0).color(crate::chrome::progress(k, k.c.icon_muted)).build(k);
            let body = row().role("status").label(t::library_merge_reading()).w_full().px(16.0).gap(8.0).center_y().child(spinner).child(text(t::library_merge_reading()).font(k.ty.ui).color(k.c.text_muted));
            ask::dialog("library-merge", title, None, close, k).child(body).child(ask::buttons().child(el().grow(1.0)).child(cancel())).build(k, layer);
        }
        return true;
    };
    let n = f32::from(u8::try_from(tb.sources.len()).unwrap_or(u8::MAX));
    let beside = NAME_W + RESULT_W + GAP * (n + 2.0) + INSET * 2.0;
    let width = (beside + COL_W * n).min(window_w - 32.0);
    let column = ((width - beside) / n).floor().max(COL_MIN);
    // The row names follow the type chosen for the result, even when the sources disagree.
    let entry = tb.chosen().work();
    let said = tb.wrong().map(|w| w.field.as_ref().map_or_else(|| w.why.clone(), |(n, _)| format!("{}: {}", shown_fields::name_in(&entry, n), w.why)));
    let note = match said {
        Some(why) => Some(crate::chrome::inline_error("library-merge-error", why, k)),
        None if tb.changed => Some(text(t::library_merge_changed()).font(k.ty.small).color(k.c.text_muted).wrap().role("status")),
        None => None,
    };
    let submit = Button::new(t::library_merge_go()).variant(ButtonVariant::Submit).shortcut("↩").disabled(tb.going).on_press(go).build(k).key(GO).default_button().autofocus();
    let foot = ask::buttons().child(col().grow(1.0).shrink().min_w(0.0).children(note)).child(cancel()).child(submit);
    Dialog::new("library-merge", title)
        .description(if cfg!(windows) { t::library_merge_about_recycle() } else { t::library_merge_about() })
        .close_button(false)
        .width(width)
        .fit()
        .open(true)
        .on_close(close)
        .child(list(tb, &entry, column, beside + column * n, k))
        .child(foot)
        .build(k, layer);
    true
}

/// The items beside each other.
fn list(tb: &Table, entry: &Entry, column: f32, width: f32, k: &Kit) -> El {
    let c = &k.c;
    let ground = tokens::tokens(k.dark).bg_raised;
    let line = || row().w(width).gap(GAP);
    // The names and the result stay while the items scroll under them, and what is beside them
    // with them: nothing shows past their ends.
    let (r, half) = (k.radius.md, GAP / 2.0);
    let name = |e: El, fill| {
        let end = row().w_full().pl(half).fill(fill).corners([r, 0.0, 0.0, r]).child(e.w(NAME_W));
        row().w(INSET + half + NAME_W).pl(INSET).fill(ground).sticky_left(0.0).child(end)
    };
    let result = |e: El, fill| {
        let end = row().w_full().pr(half).fill(fill).corners([0.0, r, r, 0.0]).child(e.w(RESULT_W));
        row().w(RESULT_W + half + INSET).pr(INSET).fill(ground).sticky_right(0.0).child(end)
    };

    let heads = tb.sources.iter().enumerate().map(|(i, src)| {
        let all = Button::new(t::library_merge_use()).variant(ButtonVariant::Neutral).control_size(ControlSize::Small);
        let all = all.on_press(move |s: &mut App| {
            if let Some(t) = table(s) {
                t.take_all(i);
            }
        });
        row().w(column).child(all.build(k).label(format!("{}: {}", t::library_merge_use(), src.key())).key(format!("library-merge-use-{i}")))
    });
    let head = line()
        .py(6.0)
        .center_y()
        .sticky_top(0.0)
        .fill(ground)
        .child(name(el().h(24.0), ground))
        .children(heads)
        .child(result(row().h(24.0).center_y().child(text(t::library_merge_result()).font(k.ty.small_medium).color(c.text_strong).role("heading")), ground));

    // By what is typed too: a thesis's degree, an archive.
    let ty = ItemType::of(entry);
    let one = |r: &Row| {
        let differ = r.how == How::Differ;
        // Those that differ stand out: they are what there is to decide.
        let (ink, fill) = if differ { (c.text_strong, c.surface_raised_hover) } else { (c.text_muted, ground) };
        let title = label(entry, &r.what);
        let words = text(title.clone()).font(if differ { k.ty.small_medium.lh(16.0) } else { small(k) }).color(ink).wrap_anywhere();
        let cells = (0..tb.sources.len()).map(|i| cell(tb, r, i, ty, k).w(column).my(half));
        let value = outcome(tb, r, ty, &title, k);
        let line = line().fill(fill).key(row_key(&r.what)).role("group").label(title);
        line.child(name(col().px(4.0).py(half + 4.0).child(words), fill)).children(cells).child(result(col().py(half).child(value), fill))
    };
    let (same, differ): (Vec<&Row>, Vec<&Row>) = tb.rows.iter().partition(|r| r.how == How::Same);
    let mut rows: Vec<El> = differ.into_iter().map(one).collect();
    if !same.is_empty() {
        let words = t::library_merge_same(same.len() as u64);
        // Opened, the first few of them are to be seen.
        let first = same.iter().take(4).next_back().map(|r| row_key(&r.what));
        let more = row()
            .key("library-merge-same")
            .role("button")
            .label(words.clone())
            .expanded(tb.all)
            .focusable(true)
            .h(28.0)
            .px(6.0)
            .gap(6.0)
            .center_y()
            .radius(k.radius.md)
            .hover(c.hover)
            .on_press(move |s: &mut App, tx: &mut Tx| {
                let Some(t) = table(s) else { return };
                t.all = !t.all;
                if let Some(row) = first.as_ref().filter(|_| t.all) {
                    tx.scroll_into_view_in(LIST, row);
                }
            })
            .child(icon(if tb.all { &ic::CHEVRON_DOWN } else { &ic::CHEVRON_RIGHT }, 12.0).color(c.icon_muted))
            .child(text(words).font(k.ty.small).color(c.text_muted));
        rows.push(row().w(width).child(row().pl(INSET).sticky_left(0.0).child(more)));
        if tb.all {
            rows.extend(same.into_iter().map(one));
        }
    }
    col()
        .key(LIST)
        .w_full()
        .shrink()
        .min_h(0.0)
        .scroll_xy()
        .child(col().w(width).pb(4.0).gap(4.0).child(head).children(rows))
        .scroll_bar(k)
}

/// What one item says, to be taken with a press.
fn cell(tb: &Table, r: &Row, at: usize, ty: ItemType, k: &Kit) -> El {
    let c = &k.c;
    let value = match r.what {
        What::Kind => tb.type_of(at).map(|ty| item_type::name(ty).to_string()),
        _ => r.values.get(at).cloned().flatten(),
    };
    // Where they are the same there is nothing to have chosen, nor where there is nothing.
    let on = r.how != How::Same && value.is_some() && tb.on(r, at, ty);
    let spoken = value.clone().unwrap_or_else(|| t::library_field_empty().to_string());
    let ink = if r.how == How::Same { c.text_muted } else { c.text_base };
    let words = match &value {
        Some(v) => value_text(&r.what, v, k).color(ink).max_lines(6),
        None => text("—").font(small(k)).color(c.text_faint).a11y_hidden(),
    };
    let what = r.what.clone();
    // An item without a PDF has none to give.
    let empty = value.is_none() && what == What::Pdf;
    let e = row()
        .key(format!("library-merge-{}-{at}", id(&r.what)))
        .min_h(24.0)
        .px(6.0)
        .py(4.0)
        .gap(4.0)
        .items_start()
        .radius(k.radius.md)
        .child(col().grow(1.0).shrink().min_w(0.0).child(words));
    if empty {
        return e;
    }
    let mark = on.then(|| icon(&ic::CHECK_SMALL, 16.0).color(c.icon_accent));
    let e = e
        .role("radio")
        .checked(on)
        .label(tb.sources.get(at).map_or_default(|s| s.key().to_string()))
        .description(spoken)
        .focusable(true)
        .children(mark)
        .on_press(move |s: &mut App| {
            if let Some(t) = table(s) {
                t.take(&what, at);
            }
        });
    k.interactive(if on { e.fill(tokens::selected(k.dark)) } else { e.hover(c.hover) })
}

/// A name for a row's elements.
fn id(what: &What) -> &str {
    match what {
        What::Key => shown_fields::KEY,
        What::Kind => shown_fields::TYPE,
        What::Pdf => ".file",
        What::Field(name) => name,
    }
}

fn row_key(what: &What) -> String {
    format!("library-merge-row-{}", id(what))
}

fn value_text(what: &What, value: &str, k: &Kit) -> El {
    let font = if *what == What::Key { k.ty.mono.lh(16.0) } else { small(k) };
    let field = match what {
        What::Key | What::Pdf => shown_fields::KEY,
        What::Kind => "",
        What::Field(name) => name,
    };
    code(field, text(value.to_string()).font(font).wrap_anywhere())
}

/// What the one is to have: a field to type in, or what was taken where typing makes no sense.
fn outcome(tb: &Table, r: &Row, ty: ItemType, label: &str, k: &Kit) -> El {
    let c = &k.c;
    let fixed = |value: Option<&str>, about: Option<&str>| {
        let words = value.map(|v| value_text(&r.what, v, k).color(c.text_strong));
        let about = about.map(|a| text(a.to_string()).font(small(k)).color(c.text_muted).wrap());
        col().w_full().px(6.0).py(4.0).gap(2.0).children(words).children(about)
    };
    let differ = r.how == How::Differ;
    let name = match &r.what {
        What::Key => return fixed(tb.value(&What::Key, tb.choice.key), Some(t::library_merge_other_keys())),
        What::Kind => return fixed(Some(item_type::name(ty)), None),
        What::Pdf => return fixed(tb.choice.pdf.and_then(|i| tb.value(&What::Pdf, i)), differ.then(t::library_merge_other_pdfs)),
        What::Field(name) => name,
    };
    let Some((_, edit)) = tb.typed.iter().find(|(n, _)| n == name) else { return el() };
    let wrong = tb.wrong().is_some_and(|w| w.field.as_ref().is_some_and(|(n, _)| n == name));
    let of = name.clone();
    let input = text_input(edit, small(k))
        .key(field_key(name))
        .label(format!("{}: {label}", t::library_merge_result()))
        .wrap_anywhere()
        .max_len(100_000)
        .w_full()
        .px(5.0)
        .py(3.0)
        .radius(k.radius.md)
        .fill(c.bg_base)
        .border(1.0, if wrong { c.danger.fg } else { tokens::tokens(k.dark).border })
        .color(c.text_base)
        .caret(c.text_base, k.selection())
        .on_edit_opt(rune::edit_access_opt(move |s: &mut App| table(s)?.typed.iter_mut().find(|(n, _)| *n == of).map(|(_, e)| e)))
        // On to the button, which the next Return presses.
        .on_submit(|_: &mut App, tx: &mut Tx| tx.focus(GO, true));
    code(name, input)
}
