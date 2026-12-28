//! Import from Zotero…: a Zotero library copied into the project shown (spec 7.4;
//! `lanti_library_zotero` does the work and says the rules, as for `lib import zotero`). A dialog
//! from the empty library, the File menu or the project menu: where Zotero's library was found and
//! which of its libraries to bring in, then how far it is, then what came of it and what didn't
//! come in whole.
//!
//! Reading Zotero's database and the import each run on a thread. There is one import for all the
//! windows, kept in `backend::Backend` and shown in the window that asked for it: that window may close
//! while another goes on, and quitting waits for it as for papers being added (`ingest::holds_quit`).
//!
//! While it runs the project isn't read again: its folders change hundreds of times a second and
//! every lull would be a read of the whole project. The watcher is held (`Backend::pump_watch`), and
//! one rescan at the end puts it all in the table.

use crate::library::backend::jobs::{Job, guarded};
use crate::library::backend::watch::Watch;
use crate::library::backend::{Backend, remember, trash};
use crate::library::errors::why;
use crate::library::first_run::{shown_path, user_name, welcome};
use crate::library::{KEEP_SHOWN, ask};
use crate::app::App;
use crate::chrome::{self, TNUM};
use crate::tokens;
use crate::windows::{Id, News};
use lanti_library::{Project, scan};
use lanti_library_zotero::{self as zotero, Data, ErrorKind, Options, ProblemKind, Report, Status};
use reader_i18n::t;
use rune::time::Instant;
use rune::{El, GrowthSpec, ScrollSpec, Tx, col, el, icon, row, text};
use rune_kit::{Button, ButtonVariant, Checkbox, ControlSize, Kit, Progress, ScrollBar, Spinner};
use rune_theme_opencode::icons as ic;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

/// How long quitting waits for the items under way to be whole.
const QUIT_WAIT: Duration = Duration::from_secs(2);
/// A row of the list of what didn't come in whole: the item's title, and why.
const ROW_H: f32 = 44.0;
/// The list shows this much before it scrolls: five rows and a half, so that it shows there are more.
const LIST_H: f32 = 242.0;

/// The import, or its dialog before and after.
pub struct Import {
    /// The window whose dialog it is.
    window: Id,
    /// The project it goes to.
    root: PathBuf,
    view: View,
    /// Zotero's library being found and read.
    looking: Option<Looking>,
}

enum View {
    /// Nothing known yet.
    Asked,
    /// No library to import: none on this computer, or why one there can't be read, and its
    /// folder to try again.
    Nothing { why: Option<String>, again: Option<PathBuf> },
    Found(Found),
    Running(Running),
    Done(Summary),
}

struct Looking {
    job: Job<Looked>,
    since: Instant,
    /// Past [`KEEP_SHOWN`]: said, or shown on the button that asked.
    slow: bool,
}

enum Looked {
    /// None where Zotero keeps it.
    None,
    Read(Data),
    Failed(Option<PathBuf>, zotero::Error),
}

struct Found {
    data: Arc<Data>,
    /// Which of `data.libraries` to bring in.
    picked: Vec<bool>,
    /// Why another folder couldn't be taken, or the import couldn't start.
    error: Option<String>,
}

struct Running {
    found: Found,
    job: Job<zotero::Result<Report>>,
    far: Arc<Far>,
    /// `far` as last drawn.
    shown: (usize, usize),
}

/// How far the import is, written by its threads.
struct Far {
    done: AtomicUsize,
    total: AtomicUsize,
    stop: AtomicBool,
}

impl Far {
    fn at(&self) -> (usize, usize) {
        (self.done.load(Ordering::Relaxed), self.total.load(Ordering::Relaxed))
    }
}

/// What came of it, in words.
struct Summary {
    /// It got to its end: nothing to import again for.
    whole: bool,
    title: String,
    lines: Vec<Line>,
    /// What didn't come in whole: the item's title, and what about it.
    rows: Vec<(String, String)>,
}

struct Line {
    words: String,
    tone: Tone,
}

#[derive(Clone, Copy)]
enum Tone {
    Plain,
    Warning,
    Error,
}

/// The command: Zotero's library looked for, and the dialog. With an import under way in another
/// window, its dialog comes to this one.
pub fn start(s: &mut App, _tx: &mut Tx) {
    let Some(root) = s.library.data.as_ref().filter(|_| !s.library.stale()).map(|d| d.lib.project.root.clone()) else { return };
    crate::library::show(s);
    open(s, root);
}

/// What it does, and where to. The welcome says the app: its library is the only one there, and is
/// named after the folder suggested for it, which is the app's name in Latin letters.
fn goes_into(s: &App, root: &Path) -> String {
    if s.library.first.at.is_some() { t::library_zotero_about_app(crate::i18n::display_name()) } else { t::library_zotero_about(s.library.backend.name_of(root)) }
}

/// The welcome's: into the library it just made or shows over (`State::stale`).
pub fn from_welcome(s: &mut App) {
    if let Some(root) = s.library.global.clone() {
        open(s, root);
    }
}

fn open(s: &mut App, root: PathBuf) {
    let backend = &s.library.backend;
    if backend.left_to_import() == 0 {
        // Items on their way to the trash go now: still in their folders, they'd be taken for
        // papers the library has.
        trash::flush(s);
        *backend.import.borrow_mut() = Some(Import { window: s.id, root, view: View::Asked, looking: None });
        look(s, None);
    } else if let Some(i) = backend.import.borrow_mut().as_mut() {
        i.window = s.id;
    }
    s.library.backend.redraw();
}

/// Whether Zotero has a library on this computer, as far as [`find`] knows.
static HERE: AtomicBool = AtomicBool::new(false);
static NEWS: News = News::new();

/// Looks whether Zotero is here, for the welcome to offer the import. On a thread: Zotero's folder
/// may be on a drive that is slow to answer.
pub fn find() {
    let spawned = crate::background::spawn("library-zotero", || {
        // A panic is in the log, and leaves it as not here.
        if let Ok(found) = guarded(zotero::found) {
            HERE.store(!found.is_empty(), Ordering::Relaxed);
            NEWS.tell();
            crate::library::wake();
        }
    });
    if let Err(e) = spawned {
        tracing::warn!("couldn't look for Zotero: {e}");
    }
}

pub fn here() -> bool {
    HERE.load(Ordering::Relaxed)
}

pub fn news() -> bool {
    NEWS.take()
}

/// Read Zotero's library on a thread: the one at `from`, else the one found.
fn look(s: &App, from: Option<PathBuf>) {
    let job = Job::spawn("library-zotero", move || {
        let at = match from {
            Some(dir) => zotero::at(&dir).map(Some).map_err(|e| Looked::Failed(None, e)),
            None => Ok(zotero::found().into_iter().next()),
        };
        match at {
            Err(l) => l,
            Ok(None) => Looked::None,
            Ok(Some(at)) => match zotero::read(&at) {
                Ok(data) => Looked::Read(data),
                Err(e) => Looked::Failed(Some(at.data), e),
            },
        }
    });
    if let Some(i) = s.library.backend.import.borrow_mut().as_mut() {
        i.looking = Some(Looking { job, since: Instant::now(), slow: false });
    }
}

/// Another folder than the one found.
fn choose(_s: &mut App, tx: &mut Tx) {
    let options = rune::FileDialogOptions { title: t::library_zotero_folder_title().into(), ..Default::default() };
    crate::files::ask_folder(tx, options, |s, dir, _tx| look(s, Some(dir)));
}

fn again(s: &mut App) {
    let at = match s.library.backend.import.borrow().as_ref().map(|i| &i.view) {
        Some(View::Nothing { again: Some(at), .. }) => at.clone(),
        _ => return,
    };
    look(s, Some(at));
}

fn close(s: &mut App) {
    let was = s.library.backend.import.borrow_mut().take();
    if matches!(was, Some(Import { view: View::Done(d), .. }) if d.whole) {
        welcome::imported(s);
    }
}

/// Why Zotero's library can't be read, in the person's words.
fn couldnt_read(e: &zotero::Error) -> String {
    match e {
        zotero::Error::Zotero { kind: ErrorKind::NoZotero, path, .. } => t::library_zotero_not_here(path.as_deref().map_or_default(crate::library::name_of)),
        zotero::Error::Zotero { kind: ErrorKind::Busy, .. } => t::library_zotero_busy().to_string(),
        zotero::Error::Zotero { kind: ErrorKind::Unsupported, .. } => t::library_zotero_old().to_string(),
        zotero::Error::Zotero { kind: ErrorKind::Damaged, .. } => t::library_zotero_damaged().to_string(),
        _ => t::library_zotero_unreadable(import_why(e)),
    }
}

/// Why it wasn't brought in.
fn import_why(e: &zotero::Error) -> String {
    match e {
        zotero::Error::Zotero { message, .. } => message.clone(),
        zotero::Error::Library(e) => why(e),
    }
}

/// Import: the libraries picked, on a thread.
fn go(s: &mut App, _tx: &mut Tx) {
    let mut b = s.library.backend.import.borrow_mut();
    let Some(i) = b.as_mut().filter(|i| i.looking.is_none()) else { return };
    let View::Found(found) = &mut i.view else { return };
    let picked = || found.data.libraries.iter().zip(&found.picked).filter(|(_, on)| **on).map(|(l, _)| l);
    if picked().next().is_none() {
        found.error = Some(t::library_zotero_pick().to_string());
        return;
    }
    let libraries = picked().map(|l| l.id).collect();
    // As far as known until it's worked out which are here already.
    let total = picked().map(|l| found.data.items_in(l.id)).sum();
    let by = user_name();
    let options = Options { libraries: Some(libraries), ..Options::default() };
    let far = Arc::new(Far { done: AtomicUsize::new(0), total: AtomicUsize::new(total), stop: AtomicBool::new(false) });
    let (root, data, on) = (i.root.clone(), Arc::clone(&found.data), Arc::clone(&far));
    let job = Job::spawn("library-import", move || {
        let p = Project::open(&root, crate::brand::PROJECT_FILE)?;
        let mut lib = scan::scan(&p);
        let plan = zotero::plan(&data, &lib, &options)?;
        Ok(zotero::run(&plan, &mut lib, by.as_deref(), &on.stop, &|p| {
            on.total.store(p.total, Ordering::Relaxed);
            // From several threads: one that is behind doesn't take the count back.
            on.done.fetch_max(p.done, Ordering::Relaxed);
            crate::library::wake();
        }))
    });
    if let View::Found(mut found) = std::mem::replace(&mut i.view, View::Asked) {
        found.error = None;
        i.view = View::Running(Running { found, job, shown: far.at(), far });
    }
}

/// Stop: the items under way are finished, what is in stays.
fn stop(s: &mut App) {
    if let Some(Import { view: View::Running(r), .. }) = s.library.backend.import.borrow().as_ref() {
        r.far.stop.store(true, Ordering::Relaxed);
    }
}

/// Quitting without waiting: stopped between two items, and where files were read to kept. Runs
/// before the remembered state's last flush (`hooks::quitting`).
pub fn on_quit(backend: &Backend) {
    let Some(Import { root, view: View::Running(r), .. }) = backend.import.borrow_mut().take() else { return };
    r.far.stop.store(true, Ordering::Relaxed);
    match r.job.wait(QUIT_WAIT).map(|r| r.map_err(zotero::Error::from).flatten()) {
        Some(Ok(report)) => remember::read_to(backend, &root, &report),
        Some(Err(e)) => tracing::warn!("couldn't import from Zotero: {e}"),
        None => tracing::warn!("quitting before the import from Zotero had stopped"),
    }
}

impl Backend {
    /// Whether an import into the project at `root` is under way.
    pub(in crate::library) fn importing(&self, root: &Path) -> bool {
        self.import.borrow().as_ref().is_some_and(|i| i.root == root && matches!(i.view, View::Running(_)))
    }

    /// Items an import under way has still to make: at least one until it's over.
    pub(in crate::library) fn left_to_import(&self) -> usize {
        match self.import.borrow().as_ref().map(|i| &i.view) {
            Some(View::Running(r)) => r.shown.1.saturating_sub(r.shown.0).max(1),
            _ => 0,
        }
    }

    /// Window `from` closed: an import under way is `to`'s to show, anything else goes with it.
    pub(in crate::library) fn hand_over_import(&self, from: Id, to: Id) {
        let mut b = self.import.borrow_mut();
        if let Some(i) = b.as_mut().filter(|i| i.window == from) {
            i.window = to;
            if !matches!(i.view, View::Running(_)) {
                *b = None;
            }
        }
    }

    /// Zotero's library read, the import's count, and its end. How long until looking is slow
    /// enough to say so.
    pub(in crate::library) fn pump_import(&self) -> Option<Duration> {
        let mut b = self.import.borrow_mut();
        let i = b.as_mut()?;
        let mut due = None;
        if let Some(l) = &mut i.looking {
            if let Some(looked) = l.job.poll() {
                i.looking = None;
                looked_at(&mut i.view, looked.unwrap_or_else(|e| Looked::Failed(None, e.into())));
                self.redraw();
            } else if !l.slow {
                let left = KEEP_SHOWN.saturating_sub(l.since.elapsed());
                l.slow = left.is_zero();
                if l.slow {
                    self.redraw();
                } else {
                    due = Some(left);
                }
            }
        }
        let View::Running(r) = &mut i.view else { return due };
        if let Some(result) = r.job.poll().map(|r| r.map_err(zotero::Error::from).flatten()) {
            let root = i.root.clone();
            let View::Running(r) = std::mem::replace(&mut i.view, View::Asked) else { return due };
            let report = match result {
                Ok(report) => {
                    i.view = View::Done(summary(&report));
                    Some(report)
                }
                Err(e) => {
                    tracing::warn!("couldn't import from Zotero: {e}");
                    i.view = View::Found(Found { error: Some(import_why(&e)), ..r.found });
                    None
                }
            };
            drop(b);
            if let Some(report) = report {
                remember::read_to(self, &root, &report);
            }
            self.with_watch(&root, Watch::forget);
            self.rescan(&root);
            self.redraw();
        } else if r.far.at() != r.shown {
            r.shown = r.far.at();
            self.redraw();
        }
        due
    }
}

/// What looking came to. A folder chosen that isn't Zotero's leaves what was found before.
fn looked_at(view: &mut View, looked: Looked) {
    match (looked, view) {
        (Looked::Read(data), view) => {
            let picked = data.libraries.iter().map(|l| l.group.is_none()).collect();
            *view = View::Found(Found { data: Arc::new(data), picked, error: None });
        }
        (Looked::Failed(_, e), View::Found(f)) => f.error = Some(couldnt_read(&e)),
        (Looked::Failed(again, e), view) => *view = View::Nothing { why: Some(couldnt_read(&e)), again },
        (Looked::None, view) => *view = View::Nothing { why: None, again: None },
    }
}

/// The report in words: how many came in, a line for each thing worth knowing, and the items it
/// is about.
fn summary(r: &Report) -> Summary {
    let problems = |of: fn(&ProblemKind) -> bool| r.items.iter().flat_map(|i| &i.problems).chain(r.note_problems.iter().map(|(_, p)| p)).filter(|p| of(&p.kind)).count() as u64;
    let count = |f: fn(&Status) -> bool| r.items.iter().filter(|i| f(&i.status)).count() as u64;
    let mut lines = Vec::new();
    let mut say = |n: u64, tone: Tone, words: fn(u64) -> String| {
        if n > 0 {
            lines.push(Line { words: words(n), tone });
        }
    };
    say(count(|s| matches!(s, Status::Failed(_))), Tone::Error, t::library_zotero_failed);
    say(r.failed_notes.len() as u64, Tone::Error, t::library_zotero_notes_failed);
    say(problems(|k| matches!(k, ProblemKind::MissingFile(_))), Tone::Warning, t::library_zotero_missing);
    say(problems(|k| matches!(k, ProblemKind::UnreadableFile(_))), Tone::Warning, t::library_zotero_unread_files);
    say(problems(|k| matches!(k, ProblemKind::AnnotationSkipped(_))), Tone::Warning, t::library_zotero_marks_lost);
    say(problems(|k| matches!(k, ProblemKind::LinkFailed(_))), Tone::Warning, t::library_zotero_unlinked);
    say(problems(|k| matches!(k, ProblemKind::RelateFailed)), Tone::Warning, t::library_zotero_unrelated);
    say(problems(|k| matches!(k, ProblemKind::KeyChanged)), Tone::Plain, t::library_zotero_keys_changed);
    say(count(|s| matches!(s, Status::Duplicate(_))), Tone::Plain, t::library_zotero_duplicates);
    say(count(|s| matches!(s, Status::Completed)), Tone::Plain, t::library_zotero_completed);
    say(count(|s| matches!(s, Status::Already)), Tone::Plain, t::library_zotero_already);
    if r.stopped {
        lines.insert(0, Line { words: t::library_zotero_stopped().to_string(), tone: Tone::Warning });
    }
    if let Some(e) = &r.error {
        lines.insert(0, Line { words: why(e), tone: Tone::Error });
    }
    // The worst first, as the lines are.
    let mut rows: Vec<(u8, String, String)> = Vec::new();
    for i in &r.items {
        let title = || if i.title.trim().is_empty() { i.key.clone() } else { i.title.clone() };
        match &i.status {
            Status::Failed(e) => rows.push((0, title(), why(e))),
            Status::Duplicate(_) => rows.push((7, title(), t::library_zotero_there(&i.key))),
            Status::Imported | Status::Completed | Status::Already => {}
        }
        // Files by name, to look for them; a file's annotations are one row, side by side as they
        // were met.
        for same in i.problems.chunk_by(|a, b| matches!(a.kind, ProblemKind::AnnotationSkipped(_)) && a.kind == b.kind) {
            rows.extend(same.first().and_then(|p| about(&p.kind, same.len())).map(|(at, words)| (at, title(), words)));
        }
        if let Some(old) = &i.old_key {
            rows.push((6, title(), t::library_zotero_key_now(old, &i.key)));
        }
    }
    rows.extend(r.note_problems.iter().filter_map(|(title, p)| about(&p.kind, 1).map(|(at, words)| (at, title.clone(), words))));
    rows.extend(r.failed_notes.iter().map(|(title, e)| (1, title.clone(), why(e))));
    rows.sort_by_key(|(at, ..)| *at);
    Summary { whole: !r.stopped && r.error.is_none(), title: t::library_zotero_done(count(|s| matches!(s, Status::Imported))), lines, rows: rows.into_iter().map(|(_, a, b)| (a, b)).collect() }
}

/// A problem in words, `same` of its kind with one file, and its place in the list: the worst first.
/// Nothing for a changed key, which has a row of its own with both keys.
fn about(p: &ProblemKind, same: usize) -> Option<(u8, String)> {
    Some(match p {
        ProblemKind::MissingFile(f) => (2, t::library_zotero_file_missing(f)),
        ProblemKind::UnreadableFile(f) => (3, t::library_zotero_file_unread(f)),
        ProblemKind::AnnotationSkipped(f) => (4, t::library_zotero_file_marks(same as u64, f)),
        ProblemKind::LinkFailed(c) => (5, t::library_zotero_file_unlinked(c)),
        ProblemKind::RelateFailed => (6, t::library_zotero_item_unrelated().to_string()),
        ProblemKind::KeyChanged => return None,
    })
}

/// The empty library's way in, and the one for a project without its references folder yet.
pub fn button(k: &Kit) -> Option<El> {
    Some(Button::new(t::library_import_zotero()).variant(ButtonVariant::Neutral).on_press(start).build(k).key("library-import-zotero"))
}

/// The dialog, in the window it is for.
pub fn layer(s: &App, k: &Kit, layer: &mut Vec<El>) {
    let b = s.library.backend.import.borrow();
    let Some(i) = b.as_ref().filter(|i| i.window == s.id) else { return };
    let slow = i.looking.as_ref().is_some_and(|l| l.slow);
    let dialog = |title: &str, about| ask::dialog("library-zotero", title, about, close, k);
    let body = || col().key("library-zotero-body").w_full().px(16.0).gap(12.0).shrink().min_h(0.0);
    let cancel = || ask::cancel("library-zotero-cancel", close, k);
    let foot = || ask::buttons().flex_wrap().justify_end();
    let folder = |label: &str, variant| chrome::busy_button(label, slow, variant, k).on_press(choose);
    match &i.view {
        // Under a moment, nothing shows yet (interaction.md: never a flash of a placeholder).
        View::Asked if !slow => {}
        View::Asked => {
            let looking = row().role("status").gap(8.0).center_y().child(Spinner::new().size(14.0).color(chrome::progress(k, k.c.icon_muted)).build(k)).child(text(t::library_zotero_looking()).font(k.ty.ui).color(k.c.text_muted).wrap().shrink());
            dialog(t::library_zotero_title(), None).child(body().child(looking)).child(foot().child(cancel())).build(k, layer);
        }
        View::Nothing { why, again: at } => {
            let (label, variant) = if at.is_some() { (t::library_zotero_other_folder(), ButtonVariant::Neutral) } else { (t::library_zotero_folder(), ButtonVariant::Submit) };
            let other = folder(label, variant).build(k).key("library-zotero-folder");
            let retry = at.as_ref().map(|_| Button::new(t::library_try_again()).variant(ButtonVariant::Submit).on_press(again).build(k).key("library-zotero-again"));
            let d = match why {
                Some(e) => dialog(t::library_zotero_title(), None).child(body().child(chrome::inline_error("library-zotero-error", e.clone(), k).w_full())),
                None => dialog(t::library_zotero_title(), Some(t::library_zotero_none().into())),
            };
            d.child(foot().child(cancel()).child(other).children(retry)).build(k, layer);
        }
        View::Found(f) => {
            let change = folder(t::library_zotero_other_folder(), ButtonVariant::Neutral).control_size(ControlSize::Small).build(k).key("library-zotero-folder");
            let place = row().w_full().gap(8.0).center_y().child(icon(&ic::FOLDER, 16.0).color(k.c.icon_muted)).child(text(shown_path(&f.data.at.data)).font(k.ty.ui).color(k.c.text_base).truncate_middle().grow(1.0).shrink().min_w(0.0)).child(change);
            let places = text(t::library_zotero_places()).font(k.ty.small).color(k.c.text_muted).wrap().w_full();
            let buttons = foot().child(cancel()).child(ask::submit("library-zotero-go", t::library_zotero_go(), go, k));
            dialog(t::library_zotero_title(), Some(goes_into(s, &i.root)))
                .child(body().child(place).child(libraries(f, k)).child(places).children(f.error.clone().map(|e| chrome::inline_error("library-zotero-error", e, k).w_full())))
                .child(buttons)
                .build(k, layer);
        }
        View::Running(r) => {
            let (done, total) = r.shown;
            let stopping = r.far.stop.load(Ordering::Relaxed);
            let far = t::library_zotero_progress(done, total);
            let head = row().w_full().gap(8.0).child(text(t::library_zotero_importing()).font(k.ty.ui).color(k.c.text_muted).grow(1.0).shrink()).child(text(far.clone()).font(k.ty.ui.features(TNUM)).color(k.c.text_base));
            #[expect(clippy::cast_precision_loss, reason = "a share of a bar: no import has 2^24 items, and one that did would be off by less than a pixel")]
            let part = if total == 0 { 0.0 } else { done as f32 / total as f32 };
            let bar = Progress::new(Some(part)).value_text(far).height(4.0).color(k.c.bg_accent).track_color(k.c.text_strong.alpha(0.08)).build(k).label(t::library_zotero_importing());
            let stop = chrome::busy_button(t::library_zotero_stop(), stopping, ButtonVariant::Neutral, k).on_press(stop).build(k).key("library-zotero-stop");
            // It stays until it's over: Stop is what ends it.
            dialog(t::library_zotero_title(), Some(goes_into(s, &i.root))).close_disabled(true).child(body().child(head).child(bar)).child(foot().child(stop)).build(k, layer);
        }
        View::Done(d) => {
            // Beside a line with a mark, those without start where its words do.
            let marked = d.lines.iter().any(|l| !matches!(l.tone, Tone::Plain));
            let lines = (!d.lines.is_empty()).then(|| col().w_full().gap(6.0).children(d.lines.iter().map(|l| line(l, marked, k))));
            let ok = ask::submit("library-zotero-done", t::done(), close, k);
            let rows = (!d.rows.is_empty()).then(|| list(d.rows.len(), k));
            // Rows come only with a line that counts them.
            let mut done = dialog(&d.title, None);
            if let Some(l) = lines {
                done = done.child(body().child(l).children(rows));
            }
            done.child(foot().child(ok)).build(k, layer);
        }
    }
}

/// Zotero's libraries, each with how many items it has: the person's own, then the groups.
fn libraries(f: &Found, k: &Kit) -> El {
    let rows = f.data.libraries.iter().zip(&f.picked).enumerate().map(|(at, (l, on))| {
        let name = l.group.as_ref().map_or_else(|| t::library_zotero_mine().to_string(), |g| g.name.clone());
        let items = t::library_items(f.data.items_in(l.id) as u64);
        let (shown, muted, count) = (name.clone(), k.c.text_muted, items.clone());
        let toggle = move |s: &mut App| {
            if let Some(Import { view: View::Found(f), .. }) = s.library.backend.import.borrow_mut().as_mut()
                && let Some(on) = f.picked.get_mut(at)
            {
                on.toggle();
                f.error = None;
            }
        };
        Checkbox::new(*on)
            .label(format!("{name}, {items}"))
            .label_with(move |font, ink| row().gap(8.0).min_w(0.0).shrink().child(text(shown).font(font).color(ink).truncate().min_w(0.0).shrink()).child(text(count).font(font.features(TNUM)).color(muted)))
            .on_toggle(toggle)
            .build(k)
            .key(format!("library-zotero-from-{at}"))
    });
    col().key("library-zotero-libraries").w_full().max_h(160.0).shrink().min_h(0.0).scroll(ScrollSpec::default()).child(col().w_full().gap(8.0).children(rows)).scroll_bar(k)
}

fn line(l: &Line, marked: bool, k: &Kit) -> El {
    let c = &k.c;
    let (mark, ink, words) = match l.tone {
        Tone::Plain => (None, c.icon_muted, c.text_muted),
        Tone::Warning => (Some(&ic::WARNING), c.warning.icon, c.text_base),
        Tone::Error => (Some(&ic::CIRCLE_EXCLAMATION), c.danger.fg, c.danger.fg),
    };
    let mark = mark.map(|m| icon(m, 14.0).color(ink)).or_else(|| marked.then(|| el().size(14.0, 14.0)));
    row().w_full().gap(8.0).items_start().children(mark.map(|m| m.mt(3.0))).child(text(l.words.clone()).font(k.ty.ui.features(TNUM)).color(words).wrap().shrink().min_w(0.0))
}

/// The items that didn't come in whole: thousands at worst, so only those in view are built.
fn list(n: usize, k: &Kit) -> El {
    let dark = k.dark;
    let rows = col().w_full().growth(GrowthSpec::default()).virtual_rows(n, ROW_H, |_: &App, at| at.to_string().into(), move |s: &App, at| {
        let (k, tk) = (chrome::kit(dark), tokens::tokens(dark));
        let b = s.library.backend.import.borrow();
        let Some(Import { view: View::Done(d), .. }) = b.as_ref() else { return el() };
        let Some((title, about)) = d.rows.get(at) else { return el() };
        col()
            .w_full()
            .h(ROW_H)
            .px(12.0)
            .justify_center()
            .child(text(title.clone()).font(k.ty.ui).color(tk.text).truncate().w_full().help(title.clone()))
            .child(text(about.clone()).font(k.ty.small).color(tk.text_muted).truncate_middle().w_full().help(about.clone()))
    });
    // Its height is known before its rows are: no jump as they're built.
    #[expect(clippy::cast_precision_loss, reason = "a height that is cut at LIST_H, far below where the count is inexact")]
    let h = (n as f32 * ROW_H).min(LIST_H);
    col().key("library-zotero-list").role("list").label(t::library_zotero_problems()).w_full().h(h).shrink().min_h(ROW_H).radius(k.radius.md).fill(k.c.bg_deep).scroll(ScrollSpec::default()).child(rows).scroll_bar(k)
}
