//! One's own styles: a `.csl` file chosen or dropped is looked through, and either goes to them or
//! is refused with the line that is wrong; one that would take another's place asks first. What
//! came of it stands at the list's foot, where the file was asked for.

use super::picker::{self, Picker};
use super::sheet;
use crate::app::App;
use crate::files;
use crate::library::{errors, name_of};
use crate::library::backend::jobs::Job;
use crate::tokens;
use lanti_library::delete::Trash;
use lanti_styles::{LARGEST, Problem, check};
use reader_i18n::t;
use rune::{El, TextStyle, Tx, col, icon, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, IconButton, IconButtonVariant, Kit};
use rune_theme_opencode::icons as ic;
use std::io::Read as _;
use std::path::{Path, PathBuf};

/// How many things a style has that aren't known are named.
const NAMED: usize = 3;

/// What came of a file.
enum Came {
    /// Added, in another's place or not: its id and name, and the lines of what isn't known in it.
    Added { id: String, title: String, over: bool, doubts: Vec<String> },
    /// It would be written over one of the person's own, by this name.
    Asks { file: PathBuf, title: String },
    /// Its name, and why not.
    Refused { file: String, why: String },
    /// `gone`: its id, when no style that comes with the app has it.
    Removed { title: String, gone: Option<String> },
    NotRemoved { title: String, why: String },
}

#[derive(Default)]
pub struct Adding {
    job: Option<Job<Came>>,
    said: Option<Came>,
    /// A style is being dragged over the picker.
    pub over: bool,
}

impl Adding {
    pub fn busy(&self) -> bool {
        self.job.is_some()
    }
}

fn line(p: &Problem) -> String {
    let said = t::library_style_line(p.line as u64, p.message.trim_end_matches('.'));
    // "…; is it title?" ends by itself.
    if p.message.ends_with('?') { said.trim_end_matches(['.', '。', '।']).to_owned() } else { said }
}

/// The file's text, never more than a style can have.
fn read(file: &Path) -> lanti_library::Result<String> {
    let wrong = |e: std::io::Error| lanti_library::Error::io(file, e);
    let mut text = String::new();
    let n = std::fs::File::open(file).map_err(wrong)?.take(LARGEST).read_to_string(&mut text).map_err(wrong)?;
    if u64::try_from(n).is_ok_and(|n| n < LARGEST) { Ok(text) } else { Err(lanti_library::Error::new("too_large", t::library_style_too_large()).at(file)) }
}

/// Reads `file` and, sound, puts it with the person's own; `over`: one there already may go.
fn take(file: &Path, over: bool) -> Came {
    let refused = |why: String| Came::Refused { file: name_of(file), why };
    let xml = match read(file) {
        Ok(x) => x,
        Err(e) => return refused(errors::why(&e)),
    };
    let styles = sheet::styles();
    let found = check(&xml, &styles);
    if let Some(p) = found.iter().find(|p| p.fatal) {
        return refused(super::notice::sentences(&[line(p), t::library_style_fix().to_owned()]));
    }
    if !over {
        match styles.stands_for(&xml, file) {
            Ok((_, Some(before))) => return Came::Asks { file: file.to_path_buf(), title: before.title },
            Ok(_) => {}
            Err(e) => return refused(e.message),
        }
    }
    match styles.add(&xml, file) {
        Ok((e, _)) => Came::Added { id: e.id, title: e.title, over, doubts: found.iter().map(line).collect() },
        Err(e) => refused(e.message),
    }
}

fn start(s: &mut App, work: impl FnOnce() -> Came + Send + 'static) {
    if let Some(p) = &mut s.library.citing.picker {
        p.adding = Adding { job: Some(Job::spawn("library-styles", work)), ..Adding::default() };
    }
}

/// "Add your own style…".
pub fn ask(s: &mut App, tx: &mut Tx) {
    s.mark_dirty();
    let options = rune::FileDialogOptions { title: t::library_style_add().trim_end_matches('…').to_owned(), ..Default::default() }.filter("CSL", &["csl"]);
    files::ask_open(tx, options, |s: &mut App, paths, _tx| {
        if let Some(f) = paths.into_iter().next() {
            start(s, move || take(&f, false));
        }
    });
}

pub fn takes(paths: &[PathBuf]) -> bool {
    paths.iter().any(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("csl")))
}

pub fn hovered(s: &mut App, over: bool, _tx: &mut Tx) {
    if let Some(p) = &mut s.library.citing.picker {
        p.adding.over = over;
    }
}

/// Files dropped on the picker: the first style among them.
pub fn dropped(s: &mut App, paths: &[PathBuf], tx: &mut Tx) {
    hovered(s, false, tx);
    if let Some(f) = paths.iter().find(|p| takes(std::slice::from_ref(p))).cloned() {
        start(s, move || take(&f, false));
    }
}

/// One of the person's own, to the system's trash.
pub fn remove(s: &mut App, id: String) {
    start(s, move || match sheet::styles().file(&id) {
        Err(e) => Came::NotRemoved { title: id, why: e.message },
        Ok((e, file)) => match lanti_trash::Trash.put(&file) {
            Ok(()) => Came::Removed { title: e.title, gone: sheet::styles().find(&e.id).is_err().then_some(e.id) },
            Err(why) => Came::NotRemoved { title: e.title, why: errors::why(&why) },
        },
    });
}

pub fn poll(s: &mut App) -> bool {
    let Some(a) = s.library.citing.picker.as_mut().map(|p| &mut p.adding) else { return false };
    let Some(r) = a.job.as_ref().and_then(Job::poll) else { return false };
    a.job = None;
    a.said = match r {
        Ok(came) => Some(came),
        Err(e) => Some(Came::Refused { file: String::new(), why: errors::why(&e) }),
    };
    let (stand, gone) = match &a.said {
        Some(Came::Added { id, .. }) => (Some(id.clone()), None),
        Some(Came::Removed { gone, .. }) => (None, gone.clone()),
        _ => return true,
    };
    sheet::changed();
    if let Some(id) = gone {
        super::gone(s, &id);
    }
    picker::reread(s, stand);
    true
}

fn dismiss(s: &mut App) {
    if let Some(p) = &mut s.library.citing.picker {
        p.adding.said = None;
    }
}

fn replace(s: &mut App) {
    let Some(p) = &mut s.library.citing.picker else { return };
    if let Some(Came::Asks { file, .. }) = p.adding.said.take() {
        start(s, move || take(&file, true));
    }
}

/// What came of the last file, at the list's foot.
pub fn card(p: &Picker, k: &Kit) -> Option<El> {
    let tk = tokens::tokens(k.dark);
    let (mark, title, about, asks) = match p.adding.said.as_ref()? {
        Came::Added { title, over, doubts, .. } => {
            let about = (!doubts.is_empty()).then(|| {
                let first: Vec<String> = doubts.iter().take(NAMED).cloned().collect();
                format!("{}\n{}", t::library_style_doubts(doubts.len() as u64), first.join("\n"))
            });
            ((&ic::CHECK, tk.success, tk.text_strong), if *over { t::library_style_replaced(title) } else { t::library_style_added(title) }, about, false)
        }
        Came::Asks { title, .. } => ((&ic::WARNING, tk.warning, tk.text_strong), t::library_style_replace_ask(title), Some(t::library_style_replace_about().to_owned()), true),
        Came::Refused { file, why } => ((&ic::WARNING, tk.danger, tk.danger), t::library_style_couldnt_add(file), Some(why.clone()), false),
        Came::Removed { title, .. } => ((&ic::CHECK, tk.success, tk.text_strong), if cfg!(windows) { t::library_style_removed_recycle(title) } else { t::library_style_removed(title) }, None, false),
        Came::NotRemoved { title, why } => ((&ic::WARNING, tk.danger, tk.danger), t::library_style_couldnt_remove(title), Some(why.clone()), false),
    };
    let (sign, sign_ink, ink) = mark;
    let small = TextStyle::new(12.0, 400.0).lh(18.0);
    let words = col()
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .child(text(title).font(k.ty.ui_medium).color(ink).wrap_anywhere())
        .children(about.map(|a| text(a).font(small).color(tk.text).wrap_anywhere().selectable(true)))
        .children(asks.then(|| {
            let small = |b: Button| b.control_size(ControlSize::Small);
            row()
                .gap(8.0)
                .pt(8.0)
                .child(small(Button::new(t::library_style_replace()).variant(ButtonVariant::Neutral)).on_press(replace).build(k).key("library-style-replace"))
                .child(small(Button::new(t::cancel()).variant(ButtonVariant::Ghost)).on_press(dismiss).build(k).key("library-style-keep"))
        }));
    let shut = (!asks).then(|| IconButton::new(&ic::XMARK_SMALL).variant(IconButtonVariant::GhostMuted).control_size(ControlSize::Small).help(t::close()).on_press(dismiss).build(k).key("library-style-said-close"));
    Some(row().key("library-style-said").role("status").gap(8.0).items_start().pl(12.0).pr(8.0).py(8.0).radius(8.0).fill(tk.bg_surface).border(1.0, tk.border_weak).child(icon(sign, 16.0).color(sign_ink).mt(2.0)).child(words).children(shut))
}
