//! Citing in a style: the picker of styles, the window a list of references is made in, copying a
//! list or a citation, the entry on top of the details pane and the default in Settings
//! (docs/specs/citations.md).
//!
//! The project's own `style` and `locale` win; else it is the style used last, which Settings shows
//! as the default: one setting, not two. Everything is laid out on threads (`sheet`, `slot`); a
//! window's [`State`] has what came of it.

mod add;
mod entry;
mod languages;
mod picker;
mod printing;
mod rich;
mod setting;
mod sheet;
mod slot;
mod window;

pub(super) use entry::view as entry;
pub(super) use setting::view as setting;
pub(super) use window::{picked, scope_row};

use super::export::Scope;
use super::notice::{self, Action};
use super::{Failed, errors};
use super::backend::jobs::Job;
use crate::app::App;
use lanti_library::Entry;
use lanti_library::bibliography::Which;
use reader_i18n::t;
use rune::{ClipboardOffer, El, Tx};
use rune_kit::Kit;
use sheet::{Forms, In, Known, Source, Whole};
use std::path::PathBuf;
use std::sync::Arc;

/// The style used last, and the language for those that have none of their own.
const STYLE: &str = "library.citation-style";
const LANGUAGE: &str = "library.citation-language";
/// The styles used, the last first (state).
const USED: &str = "library.styles-used";
const USED_KEPT: usize = 5;

/// How many selected items are taken as they are in memory: more are read again on a thread.
const FEW: usize = 200;

/// What the window lays out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum What {
    #[default]
    List,
    Citations,
}

/// Entries kept to be copied again in another style ("Change style…").
struct Copied {
    entries: Arc<[Entry]>,
    whole: Whole,
}

/// Who asked for a copy: where it is confirmed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Asker {
    /// A command or a menu: a pill.
    Command,
    /// A button that shows a check.
    Window,
    Details,
}

/// What is copied, and of what, to copy it again in another style.
type Copy = (Result<Forms, String>, Option<Arc<[Entry]>>);

struct Copying {
    job: Job<Copy>,
    whole: Whole,
    asker: Asker,
}

/// A style and a language picked in place of those that the file of the project in `root` names.
struct Here {
    root: PathBuf,
    style: Option<String>,
    lang: Option<String>,
}

/// A window's citing.
#[derive(Default)]
pub struct State {
    /// The styles there are, once the picker was opened.
    known: Option<Known>,
    reading: Option<Job<Result<Known, String>>>,
    /// What was picked in projects whose files name another: until the app quits.
    here: Vec<Here>,
    entry: entry::Laying,
    rest: entry::Rest,
    setting: setting::Laying,
    picker: Option<picker::Picker>,
    window: Option<window::Window>,
    copying: Option<Copying>,
    copied: Option<Copied>,
    /// Not the picker's: it goes on when that closes.
    adding: add::Adding,
}

impl State {
    /// One of its windows is open over the library.
    pub fn open(&self) -> bool {
        self.picker.is_some() || self.window.is_some()
    }

    pub fn composing(&self) -> bool {
        self.picker.as_ref().is_some_and(picker::Picker::composing)
    }

    /// Another project shows: what is open is about the one before. What was copied stays: the pill
    /// that says so does, with its "Change style…".
    pub fn close(&mut self) {
        (self.picker, self.window) = (None, None);
        self.adding.quiet();
        // The project's own file is among the styles.
        (self.known, self.reading) = (None, None);
    }

    fn busy(&self) -> bool {
        self.reading.is_some() || self.copying.is_some() || self.adding.busy() || self.entry.busy() || self.rest.waits() || self.setting.busy() || self.picker.as_ref().is_some_and(picker::Picker::busy) || self.window.as_ref().is_some_and(window::Window::busy)
    }
}

/// Something is being laid out (for `--settle`).
pub(super) fn loading(s: &App) -> bool {
    s.library.citing.busy()
}

// ---- Which style ----

/// Why a style can't be used, under the words that say so: in English, as the command line has it.
fn unusable(why: &str) -> String {
    format!("{}\n{why}", t::library_style_unusable())
}

/// The style and language used last, for a project that names none.
fn usual() -> In {
    let chinese = reader_i18n::Language::current().tag().starts_with("zh-Hans");
    let first = if chinese { "GB-T-7714—2025（顺序编码，双语）" } else { "apa" };
    let set = |key| crate::config::string(key).filter(|v| !v.trim().is_empty());
    In { style: set(STYLE).unwrap_or_else(|| first.to_owned()), lang: set(LANGUAGE).unwrap_or_else(|| "en-US".to_owned()), root: None, changes: sheet::changes() }
}

/// The style of the project that shows.
fn now(s: &App) -> In {
    let usual = usual();
    let Some(p) = s.library.data.as_ref().map(|d| &d.lib.project) else { return usual };
    let here = s.library.citing.here.iter().find(|h| h.root == p.root);
    let first = |picked: Option<&String>, named: &Option<String>, usual: String| picked.or(named.as_ref()).cloned().unwrap_or(usual);
    In {
        style: first(here.and_then(|h| h.style.as_ref()), &p.config.style, usual.style),
        lang: first(here.and_then(|h| h.lang.as_ref()), &p.config.locale, usual.lang),
        root: Some(p.root.clone()),
        ..usual
    }
}

/// The style that the project's file names, whatever was picked in its place.
fn in_file(s: &App) -> In {
    let named = s.library.data.as_ref().and_then(|d| d.lib.project.config.style.clone());
    let now = now(s);
    In { style: named.unwrap_or_else(|| now.style.clone()), ..now }
}

/// The styles used, the last first.
fn used() -> Vec<String> {
    crate::config::state().get::<Vec<String>>(USED).unwrap_or_default()
}

/// `id` is used from now on, and `lang`. Where the project's file names its own, only here and for
/// now: the file is the project's authors', and a copy in another style isn't a change of it.
fn choose(s: &mut App, id: &str, lang: Option<&str>, why: picker::Why) {
    let project = s.library.data.as_ref().map(|d| &d.lib.project).filter(|_| why != picker::Why::Default);
    let (style_named, lang_named) = project.map_or((false, false), |p| (p.config.style.is_some(), p.config.locale.is_some()));
    if let Some(root) = project.map(|p| p.root.clone()).filter(|_| style_named || lang_named) {
        let all = &mut s.library.citing.here;
        let mut here = all.iter().position(|h| h.root == root).map_or(Here { root, style: None, lang: None }, |i| all.swap_remove(i));
        if style_named {
            here.style = Some(id.to_owned());
        }
        if lang_named && let Some(l) = lang {
            here.lang = Some(l.to_owned());
        }
        all.push(here);
    }
    if !style_named {
        crate::config::set(STYLE, Some(id));
    }
    if !lang_named && let Some(l) = lang {
        crate::config::set(LANGUAGE, Some(l));
    }
    // A project's own file is there without having been used.
    if lanti_styles::is_file(id) {
        return;
    }
    let mut all = used();
    all.retain(|u| u != id);
    all.insert(0, id.to_owned());
    all.truncate(USED_KEPT);
    if let Err(e) = crate::config::state().set(USED, &all) {
        tracing::warn!("couldn't remember the style used: {e}");
    }
}

/// One's own style `id` is gone, and there is no other of that name: whoever used it goes on with
/// the usual one.
fn gone(s: &mut App, id: &str) {
    if crate::config::string(STYLE).is_some_and(|now| now.eq_ignore_ascii_case(id)) {
        crate::config::set(STYLE, None::<&str>);
    }
    for h in &mut s.library.citing.here {
        h.style = h.style.take().filter(|now| !now.eq_ignore_ascii_case(id));
    }
}

// ---- What is cited ----

/// Two papers everyone knows, for a library with none to show a style by.
const KNOWN_PAPERS: &str = "@article{turing1950, author={Turing, Alan M.}, title={Computing Machinery and Intelligence}, journal={Mind}, year={1950}, volume={59}, number={236}, pages={433--460}, doi={10.1093/mind/LIX.236.433}}\n@article{shannon1948, author={Shannon, Claude E.}, title={A Mathematical Theory of Communication}, journal={Bell System Technical Journal}, year={1948}, volume={27}, number={3}, pages={379--423}, doi={10.1002/j.1538-7305.1948.tb01338.x}}";

/// The items to show a style by: those selected, else the first that show, at most `n`.
fn shown_by(s: &App, n: usize) -> Vec<PathBuf> {
    let read = |i: &&lanti_library::Item| i.bib.is_some();
    let picked: Vec<PathBuf> = super::targets(s).into_iter().filter(read).take(n).map(|i| i.dir.clone()).collect();
    if !picked.is_empty() {
        return picked;
    }
    let shown = s.library.data.iter().flat_map(|d| s.library.visible.iter().filter_map(|&i| d.lib.items.get(i)));
    shown.filter(read).take(n.min(4)).map(|i| i.dir.clone()).collect()
}

/// Their entries, as they are cited: with what they take over from those they refer to.
fn sample(s: &App, n: usize) -> Arc<[Entry]> {
    let dirs = shown_by(s, n);
    let read = s.library.data.as_ref().filter(|_| !dirs.is_empty()).and_then(|d| d.lib.entries(Which::Folders(&dirs)).ok());
    let mut out = read.map(|(entries, _)| entries).unwrap_or_default();
    if out.is_empty() {
        out = lanti_library::bibtex::parse_loose(KNOWN_PAPERS).entries.into_iter().map(|p| p.entry).take(n).collect();
    }
    out.sort_by(|a, b| a.key.cmp(&b.key));
    out.into()
}

/// The entries of `scope`: from memory for a few items, else from the project's files.
fn source(s: &App, scope: Scope) -> Option<Source> {
    let d = s.library.data.as_ref()?;
    match &scope {
        Scope::Items(dirs) if dirs.is_empty() => return None,
        Scope::Items(dirs) if dirs.len() <= FEW => {
            if let Ok((entries, left)) = d.lib.entries(Which::Folders(dirs))
                && left.is_empty()
            {
                return Some(Source::Here(entries.into()));
            }
        }
        _ => {}
    }
    Some(Source::Disk(d.lib.project.root.clone(), scope))
}

fn selection(s: &App) -> Scope {
    Scope::Items(super::targets(s).into_iter().map(|i| i.dir.clone()).collect())
}

// ---- Copying ----

/// The command: the selected items' references.
pub fn copy_bibliography(s: &mut App, _tx: &mut Tx) {
    copy_scope(s, Whole::List, Asker::Command);
}

/// The command: one citation of the selected items.
pub fn copy_citation(s: &mut App, _tx: &mut Tx) {
    copy_scope(s, Whole::Together, Asker::Command);
}

fn copy_scope(s: &mut App, whole: Whole, asker: Asker) {
    super::details::editing::settle_all(s);
    if let Some(from) = source(s, selection(s)) {
        copy(s, from, whole, asker);
    }
}

fn copy(s: &mut App, from: Source, whole: Whole, asker: Asker) {
    let of = now(s);
    let job = Job::spawn("library-cite", move || match from.read() {
        Ok(read) => (sheet::forms(&of, &read, whole), Some(read.entries)),
        Err(e) => (Err(e), None),
    });
    s.library.citing.copying = Some(Copying { job, whole, asker });
}

/// The pill's "Change style…": what was copied is copied again in the one picked.
pub(super) fn change_style(s: &mut App, tx: &mut Tx) {
    picker::open(s, picker::Why::Again, tx);
}

/// A style was picked: what waited for it goes on.
fn chosen(s: &mut App, why: picker::Why) {
    if why == picker::Why::Again
        && let Some((entries, whole)) = s.library.citing.copied.as_ref().map(|c| (Arc::clone(&c.entries), c.whole))
    {
        copy(s, Source::Here(entries), whole, Asker::Command);
    }
}

/// A copy is ready: to the clipboard, and said where it was asked for.
fn copy_done(s: &mut App, tx: &mut Tx) -> bool {
    let c = &mut s.library.citing;
    let Some(r) = c.copying.as_ref().and_then(|c| c.job.poll()) else { return false };
    let Some(Copying { whole, asker, .. }) = c.copying.take() else { return false };
    let (forms, entries) = r.unwrap_or_else(|e| (Err(errors::why(&e)), None));
    let forms = match forms {
        Ok(f) => f,
        Err(why) => {
            if asker == Asker::Window {
                // The pill is under a dialog: the window goes.
                c.window = None;
            }
            failed(s, why);
            return true;
        }
    };
    if let Some(entries) = entries {
        c.copied = Some(Copied { entries, whole });
    }
    let left = forms.left_out();
    tx.copy_formats(ClipboardOffer::new().html(forms.html).rtf(forms.rtf).text(forms.text));
    match asker {
        Asker::Window => window::copied(s),
        Asker::Details => s.library.copied = Some(entry::COPY),
        Asker::Command => {
            let mut words = vec![if whole == Whole::Together { t::library_copied_citation(&forms.title) } else { t::library_copied_references(forms.count as u64, &forms.title) }];
            words.extend(left);
            notice::show(s, notice::sentences(&words), Some(Action::ChangeStyle));
        }
    }
    true
}

/// Nothing came of it: the error pill, which stays until closed.
fn failed(s: &mut App, why: String) {
    tracing::warn!("couldn't make the bibliography: {why}");
    s.library.backend.refuse();
    s.library.failed = Some(Failed { title: t::library_couldnt_cite().to_owned(), details: Some(why), shown: false });
}

// ---- Making a list ----

/// The command: of the items selected; without any, of what the table shows.
pub fn create(s: &mut App, _tx: &mut Tx) {
    let scope = if super::targets(s).is_empty() { Scope::Items(shown_dirs(s)) } else { selection(s) };
    create_of(s, scope);
}

fn shown_dirs(s: &App) -> Vec<PathBuf> {
    let Some(d) = &s.library.data else { return Vec::new() };
    s.library.visible.iter().filter_map(|&i| Some(d.lib.items.get(i)?.dir.clone())).collect()
}

pub fn can_create(s: &App) -> bool {
    super::actions::usable(s) && !s.library.visible.is_empty()
}

/// Of a collection, or of the whole project.
fn create_of(s: &mut App, scope: Scope) {
    super::details::editing::settle_all(s);
    if let Some(from) = source(s, scope) {
        window::open(s, from);
    }
}

// ---- Once a frame, and what is drawn ----

pub(super) fn poll(s: &mut App, tx: &mut Tx) -> bool {
    let mut changed = false;
    if let Some(r) = s.library.citing.reading.as_ref().and_then(Job::poll) {
        s.library.citing.reading = None;
        // By its name: the places are others in the new list.
        let stand = picker::standing(s);
        match r.unwrap_or_else(|e| Err(errors::why(&e))) {
            Ok(k) => {
                if s.library.citing.picker.is_some() {
                    s.library.citing.adding.unread(&k.unread);
                }
                s.library.citing.known = Some(k);
            }
            Err(why) => failed(s, why),
        }
        picker::refresh(s, stand);
        changed = true;
    }
    changed |= copy_done(s, tx);
    changed |= entry::poll(s, tx);
    changed |= setting::poll(s);
    changed |= add::poll(s);
    changed |= picker::poll(s);
    changed |= window::saved(s);
    changed |= window::poll(s, tx);
    changed
}

/// The styles are read (again), on a thread.
fn read_known(s: &mut App) {
    let of = in_file(s);
    s.library.citing.reading = Some(Job::spawn("library-styles", move || sheet::known(&of)));
}

/// Its windows, when one is open.
pub(super) fn dialog(s: &App, k: &Kit, layer: &mut Vec<El>, window_w: f32) -> bool {
    let c = &s.library.citing;
    // One at a time: the window comes back once a style is picked for it.
    if let Some(p) = &c.picker {
        picker::dialog(s, p, k, layer, window_w);
    } else if let Some(w) = &c.window {
        window::dialog(s, w, k, layer, window_w);
    }
    c.open()
}
