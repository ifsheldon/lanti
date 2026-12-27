//! The files that hold references (`.bib`, `.ris` and the like) opened with this app: Settings ▸
//! General's row, each kind its own box, and the welcome's one box for the two people have. The
//! work is `lanti_default_app`'s, which `default-app` uses too; PDF's own row is upstream's
//! (`crate::default_app`), and only sets through here.
//!
//! Everything asked of the system is asked off the main thread, one thing at a time: `xdg-mime` is a
//! script, and macOS asks the person, whose answer can take minutes.

use crate::library::backend::jobs::guarded;
use crate::library::errors;
use crate::app::App;
use crate::brand;
use crate::windows::{News, wake};
#[cfg(not(windows))]
use lanti_default_app::PDF;
use lanti_default_app::{Answer, App as Target, CHOOSES, Kept, Kind, REFERENCES, Status};
use reader_i18n::t;
use rune::{El, col, row, text};
use rune_kit::{Checkbox, Kit};
use std::sync::{Mutex, MutexGuard, PoisonError};

const APP: Target = Target { id: brand::BUNDLE_ID, name: brand::NAME };

/// The kinds the welcome's box is for: the ones people have. All five would be five questions in a
/// row on macOS.
const COMMON: [&str; 2] = ["bib", "ris"];

/// What the last change came to, under the boxes.
#[derive(Clone, Debug)]
enum Note {
    Failed { ext: &'static str, why: String },
    /// Unticked, and no app is known to give the files back to.
    Orphan(&'static str),
}

struct Shared {
    /// In `REFERENCES`' order; empty until first known.
    found: Vec<Status>,
    looking: bool,
    /// A change is under way: on macOS, its question is up.
    changing: bool,
    note: Option<Note>,
}

static SHARED: Mutex<Shared> = Mutex::new(Shared { found: Vec::new(), looking: false, changing: false, note: None });

/// A worker changed what's shown.
static NEWS: News = News::new();

fn shared() -> MutexGuard<'static, Shared> {
    SHARED.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn news() -> bool {
    NEWS.take()
}

fn spawn(f: impl FnOnce() + Send + 'static) {
    let spawned = crate::background::spawn("default-files", move || {
        f();
        NEWS.tell();
        wake();
    });
    if let Err(e) = spawned {
        tracing::warn!("can't check which app opens reference files: {e}");
        let mut sh = shared();
        (sh.looking, sh.changing) = (false, false);
    }
}

/// One that can't be asked about, not even with an error, counts as nobody's: asked again on every
/// frame otherwise.
fn look() -> Vec<Status> {
    REFERENCES.iter().map(|k| guarded(|| lanti_default_app::status(APP, k)).unwrap_or(Status::Nothing)).collect()
}

/// Looks again: the person may have chosen in the system since.
pub fn refresh() {
    {
        let mut sh = shared();
        if sh.looking || sh.changing {
            return;
        }
        sh.looking = true;
    }
    spawn(|| {
        let found = look();
        let mut sh = shared();
        sh.found = found;
        sh.looking = false;
    });
}

/// The window got the focus.
pub fn focused(settings_open: bool) {
    if settings_open {
        refresh();
    }
}

fn kept() -> Result<Kept, String> {
    lanti_files::dirs::app_state_dir(brand::BUNDLE_ID).map(Kept::new).ok_or_else(|| "no home folder".to_string())
}

/// What PDF's row sets with, where the system lets an app: the app that had them is kept. A no to
/// macOS' question is nothing to report: the row goes on saying which app has them.
#[cfg(not(windows))]
pub fn take_pdf() -> Result<(), String> {
    kept()?.take(APP, &PDF).map(|_| ()).map_err(|e| e.to_string())
}

/// Each of `kinds` opened with this app, or given back; stops at the first that isn't done, so a no
/// to macOS' question isn't followed by the next one.
fn change(kinds: Vec<&'static Kind>, on: bool) {
    {
        let mut sh = shared();
        if sh.changing {
            return;
        }
        sh.changing = true;
        sh.note = None;
    }
    spawn(move || {
        let mut note = None;
        for k in kinds {
            let done = guarded(|| kept().and_then(|kept| if on { kept.take(APP, k) } else { kept.give_back(APP, k) }.map_err(|e| e.to_string())));
            match done.unwrap_or_else(|e| Err(errors::why(&e))) {
                Ok(Answer::Done) => continue,
                Ok(Answer::Declined | Answer::Choosing) => {}
                Ok(Answer::Orphan) => note = Some(Note::Orphan(k.ext)),
                Err(why) => {
                    tracing::warn!("couldn't change the app for .{} files: {why}", k.ext);
                    note = Some(Note::Failed { ext: k.ext, why });
                }
            }
            break;
        }
        let found = look();
        let mut sh = shared();
        sh.found = found;
        sh.changing = false;
        sh.note = note;
    });
}

/// Whether this copy can be a file's app: PDF's row knows (a build run from its folder can't).
fn offered() -> bool {
    use crate::default_app::{Status, state};
    state().0.is_some_and(|s| s != Status::Unavailable)
}

fn common() -> Vec<&'static Kind> {
    let sh = shared();
    REFERENCES.iter().zip(&sh.found).filter(|(k, s)| COMMON.contains(&k.ext) && **s != Status::Ours).map(|(k, _)| k).collect()
}

/// The welcome can ask: another app, or none, opens these files.
pub fn can_ask() -> bool {
    offered() && !common().is_empty()
}

/// The welcome's box was ticked. `pdf`: so was PDF's, which on Windows has opened the same page.
pub fn asked(pdf: bool) {
    if !(CHOOSES && pdf) {
        change(common(), true);
    }
}

/// `.bib`, its dot kept in front among right-to-left words.
fn dotted(kind: &Kind) -> String {
    format!("\u{2066}.{}\u{2069}", kind.ext)
}

/// Settings' row: a box for each kind, and which app has the ones that aren't ticked.
pub fn setting(k: &Kit) -> Option<El> {
    if !offered() {
        return None;
    }
    let (found, looking, changing, note) = {
        let sh = shared();
        (sh.found.clone(), sh.looking, sh.changing, sh.note.clone())
    };
    if found.is_empty() {
        if !looking {
            refresh();
        }
        return None;
    }
    let small = |words: String, color| text(words).font(k.ty.small).color(color).wrap().w_full();
    let app = crate::i18n::display_name();
    let about = if CHOOSES { t::library_files_default_about_windows(app) } else { t::library_files_default_about(app) };
    let boxes = REFERENCES.iter().zip(&found).map(|(kind, status)| {
        let on = *status == Status::Ours;
        Checkbox::new(on).label(dotted(kind)).aria_disabled(changing).on_toggle(move |_: &mut App| change(vec![kind], !on)).build(k).key(format!("default-files-{}", kind.ext))
    });
    // The kinds each other app has, together: ".bib: TeXShop · .ris, .ciw: Zotero".
    let mut others: Vec<(&str, Vec<String>)> = Vec::new();
    for (kind, status) in REFERENCES.iter().zip(&found) {
        if let Status::Other(name) = status {
            let ext = dotted(kind);
            match others.iter_mut().find(|(n, _)| n == name) {
                Some((_, exts)) => exts.push(ext),
                None => others.push((name, vec![ext])),
            }
        }
    }
    let others = others.into_iter().map(|(name, exts)| format!("\u{2066}{}: {name}\u{2069}", exts.join(", "))).collect::<Vec<_>>().join(" · ");
    let note = match note {
        _ if changing && cfg!(target_os = "macos") => Some(small(t::library_files_default_asking().to_string(), k.c.text_base)),
        Some(Note::Failed { ext, why }) => Some(small(t::library_files_default_failed(ext, why), k.c.danger.fg)),
        Some(Note::Orphan(ext)) => Some(small(t::library_files_default_orphan(ext), k.c.text_base)),
        None => None,
    };
    let words = col()
        .w_full()
        .gap(8.0)
        .child(small(about, k.c.text_muted))
        .child(row().w_full().flex_wrap().gap(16.0).children(boxes))
        .children((!others.is_empty()).then(|| small(others, k.c.text_muted)))
        .children(note);
    Some(crate::settings::setting_with(k, "default-files", t::library_files_default(), Some(words), None))
}
