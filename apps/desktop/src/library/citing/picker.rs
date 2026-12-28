//! The style picker: a style is chosen by what it makes of the person's own papers. A search field,
//! the styles with a line of how each cites, and beside them the one the keys are at: a sentence
//! that cites and the list. What a row shows is laid out once it is in sight, a screenful at a
//! time on a thread, and kept until the papers, the language or the style's file are others.

use super::add;
use super::rich::{self, Rich};
use super::sheet::{self, In, Laid, Tongue};
use super::slot::Slot;
use super::{What, languages};
use crate::app::App;
use crate::library::backend::jobs::Job;
use crate::library::table;
use crate::own_menu::{self, At, Item as MenuItem, Rows};
use crate::tokens::{self, Tokens};
use crate::windows::wake;
use lanti_library::Entry;
use lanti_library::cited::Cited;
use lanti_styles::{COMMON, Entry as Named, Filter, Kind, search};
use reader_i18n::t;
use rune::{El, GrowthSpec, ScrollSpec, Span, TextEdit, TextStyle, Tx, col, el, icon, row, text};
use rune_kit::{Button, ButtonVariant, Checkbox, ControlSize, Dialog, IconButton, IconButtonVariant, Kit, ScrollBar};
use rune_theme_opencode::icons as ic;
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

const DIALOG: &str = "library-style-picker";
const FIELD: &str = "library-style-search";
const LIST: &str = "library-style-list";
const KINDS: &str = "library-style-kinds";
const FIELDS: &str = "library-style-fields";
const LANGUAGES: &str = "library-style-languages";

/// Narrower than this the preview goes under the list.
const BESIDE: f32 = 720.0;
const LEFT: f32 = 352.0;
const ROW_H: f32 = 48.0;
const HEAD_H: f32 = 28.0;
/// Where a checkbox's words begin, after its box.
const BOX: f32 = 28.0;
/// The most papers the preview has: it is to be looked at, not read through.
const SHOWN: usize = 30;
/// The most rows laid out in one go: about two screens of them.
const BATCH: usize = 24;

/// What the style picked is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// The default, in Settings.
    Default,
    /// The project that shows: its details and lists.
    Here,
    /// What was just copied, again.
    Again,
}

/// A row of the list.
enum Row {
    Head(&'static str),
    /// A style, by its place among all.
    Style(usize),
}

/// What the rows show, by the styles' ids; `None` for one that can't be laid out.
#[derive(Default)]
struct Samples {
    had: HashMap<String, Option<Rich>>,
    /// Rows drawn without theirs, since the last look.
    wanted: Vec<String>,
}

type Batch = Vec<(String, Option<Rich>)>;

struct Laying {
    ids: Vec<String>,
    lang: String,
    job: Job<Batch>,
}

pub struct Picker {
    why: Why,
    find: TextEdit,
    kind: Option<Kind>,
    field: Option<String>,
    rows: Vec<Row>,
    /// The row the keys are at, never a heading.
    at: usize,
    /// How many styles there are, said while something narrows them.
    count: Option<usize>,
    lang: String,
    /// The language was chosen here: it is remembered with the style.
    lang_chosen: bool,
    /// Whether the style is to be the project's, for all who have it, once that was said here; before,
    /// it is asked of the style the keys are at ([`Self::is_projects`]).
    for_all: Option<bool>,
    /// Its file goes into the project though it comes with the app.
    copy: bool,
    root: Option<PathBuf>,
    /// The style in use, which heads the list wherever else it would be.
    now: String,
    /// The style to stand at once the styles are read.
    first: String,
    /// The keys were taken elsewhere since.
    moved: bool,
    entries: Arc<[Entry]>,
    samples: RefCell<Samples>,
    /// Being laid out: the styles, and the language they are in.
    laying: Option<Laying>,
    preview: Slot<(String, String, u64), Laid>,
    /// One's own styles changed: what was laid out by them is laid out again.
    changed: u64,
}

impl Picker {
    pub fn composing(&self) -> bool {
        self.find.is_composing()
    }

    pub fn busy(&self) -> bool {
        self.laying.is_some() || self.preview.busy()
    }

    fn style<'a>(&self, known: &'a sheet::Known) -> Option<&'a Named> {
        match self.rows.get(self.at)? {
            Row::Style(i) => known.all.get(*i),
            Row::Head(_) => None,
        }
    }

    /// The style the keys are at is the one the project's file names, for all who have it, and in the
    /// language it has there.
    fn is_projects(&self, known: &sheet::Known, said: &Cited) -> bool {
        let named = said.style.as_deref().and_then(|n| known.all.get(known.place(n)?));
        let here = self.style(known).is_some_and(|e| named.is_some_and(|n| n.id == e.id) && !known.private.contains(&e.id));
        here && (!self.lang_chosen || said.locale.as_deref() == Some(self.lang.as_str()))
    }

    fn of(&self, id: &str) -> In {
        In { style: id.to_owned(), lang: self.lang.clone(), root: self.root.clone(), changes: self.changed }
    }

    fn narrowed(&self) -> bool {
        !self.find.text.trim().is_empty() || self.kind.is_some() || self.field.is_some()
    }

    /// The rows for what is typed and picked; the keys go to `stand` when it is there.
    fn look(&mut self, known: &sheet::Known, stand: Option<&str>) {
        self.rows.clear();
        self.count = None;
        // A project's own file is no default for the others.
        let hidden = known.project.filter(|_| self.why == Why::Default);
        let place = |id: &str| known.place(id).filter(|i| Some(*i) != hidden);
        if self.narrowed() {
            let filter = Filter { kind: self.kind, field: self.field.as_deref() };
            let found = search(&known.all, &self.find.text, filter);
            self.count = Some(found.len());
            self.rows.extend(found.into_iter().filter_map(|e| place(&e.id)).map(Row::Style));
        } else {
            let mut had = std::collections::HashSet::new();
            let mut group = |head: &'static str, ids: &mut dyn Iterator<Item = usize>| {
                let new: Vec<usize> = ids.filter(|i| had.insert(*i)).collect();
                if !new.is_empty() {
                    self.rows.push(Row::Head(head));
                    self.rows.extend(new.into_iter().map(Row::Style));
                }
            };
            let project = known.project.filter(|_| hidden.is_none());
            group(t::library_style_used(), &mut project.into_iter().chain(place(&self.now)).chain(super::used().iter().filter_map(|id| place(id))));
            group(t::library_style_own(), &mut known.all.iter().enumerate().filter(|(_, e)| e.own).map(|(i, _)| i));
            // The Chinese standard's come first to those who write in Chinese, else last.
            let chinese = reader_i18n::Language::current().tag().starts_with("zh");
            let (standard, rest): (Vec<&str>, Vec<&str>) = COMMON.iter().partition(|id| id.starts_with("GB-T"));
            let order = if chinese { [standard, rest] } else { [rest, standard] };
            group(t::library_style_common(), &mut order.into_iter().flatten().filter_map(place));
        }
        let stand = stand.and_then(place).and_then(|i| self.rows.iter().position(|r| matches!(r, Row::Style(x) if *x == i)));
        self.at = stand.or_else(|| self.rows.iter().position(|r| matches!(r, Row::Style(_)))).unwrap_or(0);
    }

    /// Everything laid out is in another language, or by other files, now.
    fn forget(&mut self) {
        *self.samples.borrow_mut() = Samples::default();
        self.laying = None;
        self.changed = sheet::changes();
    }
}

fn row_key(i: usize) -> String {
    format!("library-style-row-{i}")
}

fn picker_mut(s: &mut App) -> Option<&mut Picker> {
    s.library.citing.picker.as_mut()
}

/// The picker and the styles, once both are there.
fn both(s: &mut App) -> Option<(&mut Picker, &sheet::Known)> {
    let c = &mut s.library.citing;
    c.picker.as_mut().zip(c.known.as_ref())
}

pub fn open(s: &mut App, why: Why, tx: &mut Tx) {
    let of = if why == Why::Default { super::usual() } else { super::now(s) };
    // What was copied is what is copied again.
    let copied = s.library.citing.copied.as_ref().filter(|_| why == Why::Again).map(|c| c.entries.iter().take(SHOWN).cloned().collect());
    let entries = copied.unwrap_or_else(|| super::sample(s, SHOWN));
    let p = Picker {
        why,
        find: TextEdit::new(""),
        kind: None,
        field: None,
        rows: Vec::new(),
        at: 0,
        count: None,
        lang: of.lang,
        lang_chosen: false,
        for_all: None,
        copy: false,
        root: of.root,
        now: of.style.clone(),
        first: of.style,
        moved: false,
        entries,
        samples: RefCell::default(),
        laying: None,
        preview: Slot::default(),
        changed: sheet::changes(),
    };
    s.library.citing.picker = Some(p);
    // One's own may have changed since, from the command line too.
    super::read_known(s);
    refresh(s, None);
    tx.focus_when_shown(FIELD, false);
}

fn close(s: &mut App) {
    s.library.citing.picker = None;
    add::closed(s);
}

/// The keyboard to the search field, from a button that did its work or is gone.
pub fn to_search(tx: &mut Tx) {
    tx.focus(FIELD, false);
}

/// The style the keys were taken to; none while they are where they began, which the list read last
/// may not have had.
pub fn standing(s: &mut App) -> Option<String> {
    let (p, known) = both(s).filter(|(p, _)| p.moved)?;
    p.style(known).map(|e| e.id.clone())
}

/// The styles are read: the rows are of them, and the keys at `stand`, or where they are to begin.
pub fn refresh(s: &mut App, stand: Option<String>) {
    if let Some((p, known)) = both(s) {
        let stand = stand.unwrap_or_else(|| p.first.clone());
        p.look(known, Some(&stand));
    }
}

/// One's own styles changed: read again, and `stand` at this one.
pub(super) fn reread(s: &mut App, stand: Option<String>) {
    if let Some(p) = picker_mut(s) {
        p.forget();
        if let Some(id) = stand {
            p.first = id;
            p.moved = false;
            p.find = TextEdit::new("");
            (p.kind, p.field) = (None, None);
            p.rows.clear();
        }
    }
    super::read_known(s);
}

pub fn poll(s: &mut App) -> bool {
    let Some((p, known)) = both(s) else { return false };
    let mut changed = p.preview.poll();
    if let Some(r) = p.laying.as_ref().and_then(|l| l.job.poll())
        && let Some(l) = p.laying.take()
    {
        if l.lang == p.lang {
            // One of them broke the thread: none is tried again, or it would go on for ever.
            p.samples.get_mut().had.extend(r.unwrap_or_else(|_| l.ids.into_iter().map(|id| (id, None)).collect()));
        }
        changed = true;
    }
    if p.laying.is_none() {
        let mut ids = std::mem::take(&mut p.samples.get_mut().wanted);
        // The rows drawn last are the ones in sight.
        let ids = ids.split_off(ids.len().saturating_sub(BATCH));
        if !ids.is_empty() {
            let of: Vec<In> = ids.iter().map(|id| p.of(id)).collect();
            let entries = Arc::clone(&p.entries);
            let work = move || of.into_iter().map(|of| (of.style.clone(), sheet::sample(&of, &entries))).collect();
            p.laying = Some(Laying { ids, lang: p.lang.clone(), job: Job::spawn("library-styles", work) });
        }
    }
    if let Some(id) = p.style(known).map(|e| e.id.clone()) {
        let (of, entries) = (p.of(&id), Arc::clone(&p.entries));
        p.preview.want((id, p.lang.clone(), p.changed), || move || sheet::laid(&of, &entries, What::List));
    }
    changed
}

// ---- What the keys and the buttons do ----

fn typed(s: &mut App, tx: &mut Tx) {
    if let Some((p, known)) = both(s) {
        p.moved = true;
        p.look(known, None);
        let at = p.at;
        // From its heading on.
        tx.scroll_into_view_in(LIST, row_key(at.saturating_sub(1)));
    }
}

fn step(s: &mut App, by: isize, tx: &mut Tx) {
    let Some(p) = picker_mut(s) else { return };
    let mut at = p.at;
    while let Some(next) = at.checked_add_signed(by).filter(|n| *n < p.rows.len()) {
        at = next;
        if matches!(p.rows.get(at), Some(Row::Style(_))) {
            (p.at, p.moved) = (at, true);
            break;
        }
    }
    // The first row brings its heading with it.
    let shown = if p.at == 1 { 0 } else { p.at };
    tx.scroll_into_view_in(LIST, row_key(shown));
}

/// What the file of the project that shows says of its style: none in Settings, where it isn't asked for.
fn said(s: &App) -> Option<&Cited> {
    s.library.citing.picker.as_ref().filter(|p| p.why != Why::Default)?;
    s.library.data.as_ref().map(|d| &d.lib.project.config.cited)
}

fn accept(s: &mut App, _tx: &mut Tx) {
    let said = said(s).cloned();
    let Some((p, known)) = both(s) else { return };
    // One that can't be laid out isn't taken: why is in the preview.
    if matches!(p.preview.now(), Some(Err(_))) {
        return;
    }
    let Some(id) = p.style(known).map(|e| e.id.clone()) else { return };
    let (why, lang, chosen, copy) = (p.why, p.lang.clone(), p.lang_chosen, p.copy);
    let projects = said.is_some_and(|said| p.is_projects(known, &said));
    match (p.for_all.unwrap_or(projects), projects) {
        (true, false) => super::choose_for_all(s, &id, &lang, copy),
        (true, true) if copy => super::choose_for_all(s, &id, &lang, copy),
        (false, true) => super::choose_for_none(s, &id, &lang),
        _ => super::choose(s, &id, chosen.then_some(lang.as_str()), why),
    }
    close(s);
    super::chosen(s, why);
}

fn kind_name(k: Kind) -> &'static str {
    match k {
        Kind::AuthorDate => t::library_style_kind_author_date(),
        Kind::Numeric => t::library_style_kind_numeric(),
        Kind::Note => t::library_style_kind_note(),
        Kind::Author => t::library_style_kind_author(),
        Kind::Label => t::library_style_kind_label(),
    }
}

/// The subjects styles are filed under, by CSL's names.
fn subjects() -> [(&'static str, &'static str); 26] {
    [
        ("anthropology", t::library_subject_anthropology()),
        ("astronomy", t::library_subject_astronomy()),
        ("biology", t::library_subject_biology()),
        ("botany", t::library_subject_botany()),
        ("chemistry", t::library_subject_chemistry()),
        ("communications", t::library_subject_communications()),
        ("engineering", t::library_subject_engineering()),
        ("geography", t::library_subject_geography()),
        ("geology", t::library_subject_geology()),
        ("history", t::library_subject_history()),
        ("humanities", t::library_subject_humanities()),
        ("law", t::library_subject_law()),
        ("linguistics", t::library_subject_linguistics()),
        ("literature", t::library_subject_literature()),
        ("math", t::library_subject_math()),
        ("medicine", t::library_subject_medicine()),
        ("philosophy", t::library_subject_philosophy()),
        ("physics", t::library_subject_physics()),
        ("political_science", t::library_subject_political_science()),
        ("psychology", t::library_subject_psychology()),
        ("science", t::library_subject_science()),
        ("social_science", t::library_subject_social_science()),
        ("sociology", t::library_subject_sociology()),
        ("theology", t::library_subject_theology()),
        ("zoology", t::library_subject_zoology()),
        ("generic-base", t::library_subject_general()),
    ]
}

/// Narrowed otherwise: the rows again, the keys back in the field.
fn narrow(s: &mut App, tx: &mut Tx, change: impl FnOnce(&mut Picker)) {
    if let Some(p) = picker_mut(s) {
        change(p);
    }
    typed(s, tx);
    tx.focus(FIELD, false);
}

fn kinds_menu(s: &mut App) {
    let Some(now) = picker_mut(s).map(|p| p.kind) else { return };
    let rows = Rows::new().item(MenuItem::new("", t::library_style_all_formats()).checked(now.is_none())).group();
    let rows = Kind::ALL.into_iter().fold(rows, |r, k| r.item(MenuItem::new(k.id(), kind_name(k)).checked(now == Some(k)))).done();
    own_menu::open(s, t::library_style_all_formats(), rows, At::Under(KINDS.into()), |s, picked, tx| {
        let kind = Kind::from_id(picked);
        narrow(s, tx, |p| p.kind = kind);
    });
}

fn subjects_menu(s: &mut App) {
    let Some(now) = picker_mut(s).map(|p| p.field.clone()) else { return };
    let rows = Rows::new().item(MenuItem::new("", t::library_style_all_subjects()).checked(now.is_none())).group();
    let rows = subjects().into_iter().fold(rows, |r, (id, name)| r.item(MenuItem::new(id, name).checked(now.as_deref() == Some(id)))).done();
    own_menu::open(s, t::library_style_all_subjects(), rows, At::Under(FIELDS.into()), |s, picked, tx| {
        let field = (!picked.is_empty()).then(|| picked.to_owned());
        narrow(s, tx, |p| p.field = field);
    });
}

/// The languages there are, under the button `key`: those near at hand first.
pub fn languages_menu(s: &mut App, key: &'static str, now: &str, pick: fn(&mut App, &str, &mut Tx)) {
    let Some(known) = &s.library.citing.known else { return };
    let base = |tag: &str| tag.split('-').next().unwrap_or_default().to_owned();
    let ours = base(reader_i18n::Language::current().tag());
    let near = |tag: &str| tag == now || tag == "en-US" || tag == "en-GB" || base(tag) == ours;
    let item = |tag: &String| MenuItem::new(tag.as_str(), languages::name(tag)).checked(tag == now);
    let (first, mut rest): (Vec<&String>, Vec<&String>) = known.languages.iter().partition(|l| near(l));
    rest.sort_by_key(|l| languages::name(l));
    let rows = first.into_iter().fold(Rows::new(), |r, l| r.item(item(l))).group();
    let rows = rest.into_iter().fold(rows, |r, l| r.item(item(l))).done();
    own_menu::open(s, t::library_style_language(), rows, At::Under(key.into()), pick);
}

fn pick_language(s: &mut App, picked: &str, tx: &mut Tx) {
    if let Some(p) = picker_mut(s).filter(|p| p.lang != picked) {
        picked.clone_into(&mut p.lang);
        p.lang_chosen = true;
        p.forget();
    }
    tx.focus(FIELD, false);
}

// ---- Drawing ----

/// A button with a chevron that opens a menu.
pub fn chip(words: String, open: bool) -> Button {
    let shown = words.clone();
    Button::new(words)
        .label_with(move |font, ink| row().gap(4.0).center_y().child(text(shown).font(font).color(ink).truncate().max_w(200.0)).child(icon(&ic::CHEVRON_DOWN, 12.0).color(ink)))
        .variant(ButtonVariant::Neutral)
        .control_size(ControlSize::Small)
        .expanded(open)
}

/// What is typed, marked where it is in the name.
fn marked(name: &str, query: &str, ink: rune::Color) -> Vec<Span> {
    let letters: Vec<(usize, char)> = name.char_indices().map(|(i, c)| (i, c.to_lowercase().next().unwrap_or(c))).collect();
    let mut out: Vec<(usize, usize)> = Vec::new();
    for word in query.split_whitespace() {
        let word: Vec<char> = word.chars().map(|c| c.to_lowercase().next().unwrap_or(c)).collect();
        if let Some(at) = letters.windows(word.len()).position(|w| w.iter().map(|(_, c)| c).eq(&word)) {
            let from = letters.get(at).map_or(0, |(i, _)| *i);
            let to = letters.get(at + word.len()).map_or(name.len(), |(i, _)| *i);
            if out.iter().all(|(a, b)| to <= *a || from >= *b) {
                out.push((from, to));
            }
        }
    }
    out.sort_unstable();
    out.into_iter().map(|(a, b)| Span::new(a, b).weight(650.0).color(ink)).collect()
}

fn row_of(s: &App, n: usize, k: &Kit) -> Option<El> {
    let c = &s.library.citing;
    let (p, known) = c.picker.as_ref().zip(c.known.as_ref())?;
    let tk = tokens::tokens(k.dark);
    let e = match p.rows.get(n)? {
        Row::Head(words) => return Some(row().role("presentation").w_full().h(HEAD_H).px(8.0).items_end().pb(4.0).child(text((*words).to_owned()).font(TextStyle::new(12.0, 600.0).lh(16.0)).color(tk.text_muted))),
        Row::Style(i) => known.all.get(*i)?,
    };
    let here = n == p.at;
    let small = TextStyle::new(12.0, 400.0).lh(16.0);
    // Said of one that is only another's name: which, for its line would be the same.
    let same = e.parent.as_ref().map(|id| known.by_id.get(id).and_then(|i| known.all.get(*i)).map_or_else(|| id.clone(), |x| x.title.clone()));
    let under = match same {
        Some(of) => text(t::library_style_same_as(of)).font(small).color(tk.text_muted),
        None => {
            let mut samples = p.samples.borrow_mut();
            match samples.had.get(&e.id) {
                Some(Some(r)) => rich::beside(r.el(small, tk.text_muted), &r.text),
                Some(None) => text(t::library_style_unusable().to_owned()).font(small).color(tk.text_muted),
                None => {
                    if !samples.wanted.contains(&e.id) {
                        samples.wanted.push(e.id.clone());
                        wake();
                    }
                    text(String::new()).font(small)
                }
            }
        }
    };
    let name = text(e.title.clone()).font(TextStyle::new(13.0, 600.0).lh(20.0)).color(tk.text_strong).spans(marked(&e.title, &p.find.text, k.c.text_accent)).truncate().help_when_truncated(e.title.clone()).w_full();
    let name = rich::beside(name, &e.title);
    let remove = (e.own && here).then(|| {
        let id = e.id.clone();
        IconButton::new(&ic::TRASH).variant(IconButtonVariant::GhostMuted).control_size(ControlSize::Small).help(t::library_style_remove()).on_press(move |s: &mut App, tx: &mut Tx| add::remove(s, id.clone(), tx)).build(k).key(format!("library-style-remove-{n}"))
    });
    let r = row()
        .role("option")
        .label(e.title.clone())
        .focus_selected(here)
        .w_full()
        .h(ROW_H)
        .px(8.0)
        .gap(8.0)
        .center_y()
        .radius(k.radius.md)
        .preserve_focus_on_press(true)
        .on_press(move |s: &mut App| {
            if let Some(p) = picker_mut(s) {
                (p.at, p.moved) = (n, true);
            }
        })
        .on_double_press(accept)
        .child(col().grow(1.0).shrink().min_w(0.0).child(name).child(under.truncate().w_full()))
        .children(remove);
    Some(if here { r.fill(tokens::selected(k.dark)) } else { r.hover(k.c.hover) })
}

fn list(p: &Picker, read: bool, height: Option<f32>, k: &Kit) -> El {
    let n = p.rows.len();
    let dark = k.dark;
    if n == 0 {
        let none = (read && p.narrowed()).then(|| row().w_full().h(36.0).px(8.0).center_y().child(text(t::find_no_matches()).font(k.ty.ui).color(k.c.text_muted)));
        let empty = col().w_full().padding(4.0).children(none);
        return match height {
            Some(h) => empty.h(h),
            None => empty.grow(1.0),
        };
    }
    let rows = col().w_full().growth(GrowthSpec::default()).virtual_rows(n, ROW_H, |_: &App, n| row_key(n).into(), move |s: &App, n| row_of(s, n, crate::chrome::kit(dark)).unwrap_or_else(el));
    let list = col()
        .key(LIST)
        .role("listbox")
        .label(t::library_style_choose())
        .w_full()
        .min_h(0.0)
        .shrink()
        .pr(8.0)
        .pb(8.0)
        .scroll_padding(4.0)
        .scroll(ScrollSpec::default())
        .child(rows);
    let list = match height {
        Some(h) => list.h(h),
        None => list.grow(1.0),
    };
    list.scroll_bar(k)
}

/// A heading of the preview.
fn heading(words: &str, tk: &Tokens) -> El {
    text(words.to_owned()).font(TextStyle::new(12.0, 600.0).lh(16.0)).color(tk.text_muted)
}

fn preview(p: &Picker, k: &Kit) -> El {
    let tk = tokens::tokens(k.dark);
    let font = TextStyle::new(13.0, 400.0).lh(20.0);
    let body = col().key("library-style-preview").w_full();
    // The one before stays until this one is in: a few milliseconds.
    let laid = match p.preview.now().or_else(|| p.preview.last()) {
        None => return body,
        Some(Err(why)) => return body.child(text(super::unusable(why)).font(k.ty.ui).color(tk.text_muted).wrap()),
        Some(Ok(l)) => l,
    };
    let numbers = rich::numbers(&laid.lines, font);
    let body = body.child(heading(t::library_style_in_text(), tk)).child(laid.sentence.el(font, tk.text_strong).wrap_anywhere().w_full().mt(8.0));
    let body = body.children(laid.note.as_ref().map(|n| n.el(TextStyle::new(12.0, 400.0).lh(16.0), tk.text_muted).wrap_anywhere().w_full().mt(8.0)));
    body.child(heading(t::library_bib_list(), tk).mt(20.0)).child(col().w_full().gap(8.0).mt(8.0).children(laid.lines.iter().map(|l| l.el(numbers, laid.hanging, font, tk.text_strong, k))))
}

/// The language: to choose, or why there is nothing to.
fn language(s: &App, p: &Picker, k: &Kit) -> El {
    let tk = tokens::tokens(k.dark);
    let said = |words: String| text(words).font(k.ty.ui).color(tk.text_muted).nowrap().shrink().min_w(0.0);
    let tongue = p.preview.now().or_else(|| p.preview.last()).and_then(|r| r.as_ref().ok()).map(|l| &l.tongue);
    match tongue {
        None => el(),
        Some(Tongue::Each) => said(t::library_style_language_each().to_owned()),
        Some(Tongue::Set(tag)) => said(t::library_style_language_set(languages::name(tag))),
        Some(Tongue::Free) => {
            let open = own_menu::open_under(s, LANGUAGES);
            let button = chip(languages::name(&p.lang).to_owned(), open).on_press(|s: &mut App| {
                let Some(now) = picker_mut(s).map(|p| p.lang.clone()) else { return };
                languages_menu(s, LANGUAGES, &now, pick_language);
            });
            row().gap(8.0).center_y().child(text(t::library_style_language().to_owned()).font(k.ty.ui).color(tk.text_muted)).child(button.build(k).key(LANGUAGES))
        }
    }
}

/// Under the preview: whether the style is the project's, for all who have it, with the line that says so in
/// its file, and whether the style's own file goes in too. One that others don't have always does.
fn for_all(s: &App, p: &Picker, k: &Kit) -> Option<El> {
    let (said, known) = (said(s)?, s.library.citing.known.as_ref()?);
    let e = p.style(known)?;
    let tk = tokens::tokens(k.dark);
    let projects = p.is_projects(known, said);
    let on = p.for_all.unwrap_or(projects);
    // The project's own file is there.
    let (there, private) = (lanti_styles::is_file(&e.id), known.private.contains(&e.id));
    let file = lanti_styles::file_name(&e.id);
    let goes = !there && (private || on && p.copy);

    let small = TextStyle::new(12.0, 400.0).lh(16.0);
    let about = |words: String| text(words).font(small).color(tk.text_muted).wrap().w_full().pl(BOX);
    let tick = |check: Checkbox, key: &'static str, code: String| {
        let code = text(code.clone()).font(k.ty.mono.lh(20.0)).color(tk.text_muted).dir(rune::Direction::Ltr).truncate().help_when_truncated(code);
        // The arrows go on moving through the list.
        let check = check.build(k).key(key).preserve_focus_on_press(true);
        row().w_full().gap(16.0).center_y().child(check).child(el().grow(1.0)).child(row().shrink().min_w(0.0).child(code))
    };
    let whole = Checkbox::new(on).label(t::library_style_for_all()).on_toggle(move |s: &mut App| {
        if let Some(p) = picker_mut(s) {
            // As it was: the next style is asked again.
            p.for_all = Some(!on).filter(|now| *now != projects);
        }
    });
    let whole = tick(whole, "library-style-for-all", format!("style = \"{}\"", if goes { &file } else { &e.id }));
    let copy = (on && !there && !private).then(|| {
        let copy = Checkbox::new(p.copy).label(t::library_style_copy()).on_toggle(|s: &mut App| {
            if let Some(p) = picker_mut(s) {
                p.copy = !p.copy;
            }
        });
        col().w_full().child(tick(copy, "library-style-copy", file.clone())).child(about(t::library_style_copy_about().to_owned()))
    });
    let has_to = (on && !there && private).then(|| about(t::library_style_goes_in(&file)));
    Some(col().key("library-style-project").w_full().gap(8.0).child(col().w_full().child(whole).child(about(t::library_style_for_all_about(crate::brand::PROJECT_FILE))).children(has_to)).children(copy))
}

pub fn dialog(s: &App, p: &Picker, k: &Kit, layer: &mut Vec<El>, window_w: f32) {
    let tk = tokens::tokens(k.dark);
    let read = s.library.citing.known.is_some();
    let beside = window_w >= BESIDE;
    let title = text(t::library_style_choose().to_owned()).role("heading").font(TextStyle::new(17.0, 600.0).lh(24.0)).color(tk.text_strong);

    let field = table::search(&p.find, FIELD, t::library_style_search(), |s: &mut App| picker_mut(s).map(|p| &mut p.find), typed, step, k).active_descendant(row_key(p.at)).on_submit(accept);
    let field = table::search_box("library-style-search-box", field, k).w_full();
    let kinds = chip(p.kind.map_or_else(t::library_style_all_formats, kind_name).to_owned(), own_menu::open_under(s, KINDS)).on_press(|s: &mut App| kinds_menu(s)).build(k).key(KINDS);
    let subject = p.field.as_deref().and_then(|f| subjects().into_iter().find(|(id, _)| *id == f)).map_or_else(t::library_style_all_subjects, |(_, name)| name);
    let subjects = chip(subject.to_owned(), own_menu::open_under(s, FIELDS)).on_press(|s: &mut App| subjects_menu(s)).build(k).key(FIELDS);
    let count = p.count.map(|n| text(t::library_style_count(n as u64)).role("status").font(k.ty.small.features(crate::chrome::TNUM)).color(tk.text_muted).nowrap());
    let chips = row().w_full().gap(8.0).center_y().child(kinds).child(subjects).child(el().grow(1.0)).children(count);
    let head = col().w_full().gap(8.0).pl(8.0).pb(8.0).child(field).child(chips);

    let add = Button::new(t::library_style_add()).variant(ButtonVariant::Ghost).icon(&ic::PLUS).on_press(add::ask).build(k).key("library-style-add");
    let cancel = Button::new(t::cancel()).variant(ButtonVariant::Outline).on_press(close).build(k).key("library-style-cancel");
    let go = Button::new(t::library_style_use()).variant(ButtonVariant::Submit).shortcut("↩").on_press(accept).build(k).key("library-style-use").default_button();
    let adding = &s.library.citing.adding;
    let card = add::card(adding, k);

    let ground = |e: El| e.fill(tk.bg_surface).min_h(0.0).scroll(ScrollSpec::default());
    let body = if beside {
        let left = col().w(LEFT).h_full().min_h(0.0).pl(16.0).child(head.pr(16.0)).child(list(p, read, None, k)).children(card.map(|c| c.mr(8.0).mb(8.0)));
        let right = ground(col().key("library-style-right").w_full().grow(1.0).corners([8.0, 0.0, 0.0, 0.0]).border_sides([1.0, 0.0, 0.0, 1.0], tk.border_weak)).child(col().w_full().px(24.0).py(20.0).child(preview(p, k)));
        let project = for_all(s, p, k).map(|e| e.px(24.0).py(12.0).border_sides([1.0, 0.0, 0.0, 1.0], tk.border_weak));
        let right = col().grow(1.0).h_full().min_w(0.0).min_h(0.0).child(right.scroll_bar(k)).children(project);
        let foot = row().w_full().gap(8.0).center_y().pt(12.0).pb(12.0).pl(16.0).pr(24.0).border_sides([1.0, 0.0, 0.0, 0.0], tk.border_weak);
        let foot = foot.child(row().w(LEFT - 16.0).center_y().child(add.ml(-8.0))).child(row().grow(1.0).shrink().min_w(0.0).pl(16.0).child(language(s, p, k))).child(cancel).child(go);
        col().w_full().grow(1.0).min_h(0.0).child(row().w_full().pt(20.0).pb(16.0).pl(24.0).pr(24.0).child(title)).child(row().w_full().grow(1.0).min_h(0.0).child(left).child(right)).child(foot)
    } else {
        // In a low window the list gives way, for a style is chosen by what it makes of one's papers.
        let left = col().w_full().shrink().min_h(0.0).pl(8.0).child(head.pr(16.0)).child(list(p, read, Some(236.0), k)).children(card.map(|c| c.mr(16.0).mb(8.0)));
        let right = ground(col().key("library-style-right").w_full().grow(1.0).border_sides([1.0, 0.0, 0.0, 0.0], tk.border_weak)).min_h(104.0).child(col().w_full().padding(16.0).child(preview(p, k)));
        let foot = col().w_full().gap(12.0).padding(16.0).border_sides([1.0, 0.0, 0.0, 0.0], tk.border_weak).children(for_all(s, p, k)).child(language(s, p, k)).child(row().w_full().gap(8.0).center_y().child(add.ml(-8.0)).child(el().grow(1.0)).child(cancel).child(go));
        col().w_full().grow(1.0).min_h(0.0).child(row().w_full().px(16.0).pt(16.0).pb(12.0).child(title)).child(left).child(right.scroll_bar(k)).child(foot)
    };
    let body = body.key("library-style-body").on_drop_files(add::dropped).on_drop_hover(add::hovered).accepts_drag(|_: &App, paths: &[PathBuf]| add::takes(paths));
    let body = body.children(adding.over.then(|| el().key("library-style-drop").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).radius(12.0).border(2.0, k.c.border_focus)));
    let (width, height) = if beside { (920.0_f32, 600.0) } else { (window_w - 32.0, 680.0) };
    Dialog::new(DIALOG, t::library_style_choose()).header(false).close_button(false).width(width.min(window_w - 32.0)).height(height).open(true).on_close(close).child(body).build(k, layer);
}
