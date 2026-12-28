//! One's own styles: `.csl` files chosen or dropped are looked through one after the other, and each
//! goes to them or is refused with the line that is wrong; one that would take another's place asks
//! first. What came of them stands at the list's foot, where they were asked for. The work goes on
//! when the picker closes, and what came of it is said over the library then.

use super::picker::{self, to_search};
use super::sheet;
use crate::app::App;
use crate::files;
use crate::library::{Failed, errors, name_of, notice};
use crate::library::backend::jobs::Job;
use crate::tokens;
use lanti_library::delete::Trash;
use lanti_styles::{Problem, check};
use reader_i18n::t;
use rune::{El, TextStyle, Tx, col, icon, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, IconButton, IconButtonVariant, Kit};
use rune_theme_opencode::icons as ic;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};

/// How many things a style has that aren't known are named, and how many styles added at once.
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
    /// A file that was there already and can't be read.
    Unread { file: String, why: String },
}

/// Something to be done with a style of the person's own.
enum Todo {
    /// `over`: one there already may go.
    Add { file: PathBuf, over: bool },
    Remove(String),
}

#[derive(Default)]
pub struct Adding {
    next: VecDeque<Todo>,
    job: Option<Job<Came>>,
    /// What came of them, those that want an answer or a look first ([`Adding::first`]).
    said: Vec<Came>,
    /// A style is being dragged over the picker.
    pub over: bool,
    /// Files said to be unreadable since the picker opened: once is enough.
    told: Vec<(String, String)>,
}

impl Adding {
    pub fn busy(&self) -> bool {
        self.job.is_some()
    }

    /// Another project shows: what was said is over.
    pub fn quiet(&mut self) {
        (self.said, self.over) = (Vec::new(), false);
    }

    /// The person goes on to something else: what they have seen is over, but not a question, and
    /// what went well needs no more words. What stood behind it is still to be said.
    fn seen(&mut self) {
        if let Some(i) = self.first().filter(|i| !matches!(self.said.get(*i), Some(Came::Asks { .. }))) {
            self.said.remove(i);
        }
        self.said.retain(|c| !c.plain());
    }

    /// The styles were read, and these files couldn't be.
    pub fn unread(&mut self, files: &[(String, String)]) {
        self.said.retain(|c| !matches!(c, Came::Unread { .. }));
        for (file, why) in files.iter().filter(|f| !self.told.contains(f)) {
            self.said.push(Came::Unread { file: file.clone(), why: why.clone() });
        }
    }

    fn want(&mut self, all: impl IntoIterator<Item = Todo>) {
        self.next.extend(all);
        self.go();
    }

    fn go(&mut self) {
        if self.job.is_none() && let Some(todo) = self.next.pop_front() {
            self.job = Some(Job::spawn("library-styles", move || match todo {
                Todo::Add { file, over } => take(&file, over),
                Todo::Remove(id) => put_away(id),
            }));
        }
    }

    /// Where in `said` the one is that shows: a question, then what went wrong, then what is to be looked
    /// at, then the rest.
    fn first(&self) -> Option<usize> {
        let order = |c: &Came| match c {
            Came::Asks { .. } => 0,
            Came::Refused { .. } | Came::NotRemoved { .. } => 1,
            Came::Unread { .. } => 3,
            c if c.plain() => 4,
            _ => 2,
        };
        self.said.iter().enumerate().min_by_key(|(_, c)| order(c)).map(|(i, _)| i)
    }

    /// The one that shows is done with; what went well is, all at once.
    fn settle(&mut self) -> Option<Came> {
        let shown = self.first().map(|i| self.said.remove(i))?;
        if let Came::Unread { file, why } = &shown {
            self.told.push((file.clone(), why.clone()));
        }
        if shown.plain() {
            self.said.clear();
        }
        Some(shown)
    }
}

fn line(p: &Problem) -> String {
    let said = t::library_style_line(p.line as u64, p.message.trim_end_matches('.'));
    // "…; is it title?" ends by itself.
    if p.message.ends_with('?') { said.trim_end_matches(['.', '。', '।']).to_owned() } else { said }
}

/// Reads `file` and, sound, puts it with the person's own; `over`: one there already may go.
fn take(file: &Path, over: bool) -> Came {
    let refused = |why: String| Came::Refused { file: name_of(file), why };
    let xml = match lanti_styles::read(file) {
        Ok(x) => x,
        Err(e) if e.kind() == std::io::ErrorKind::FileTooLarge => return refused(t::library_style_too_large().to_owned()),
        Err(e) => return refused(errors::why(&lanti_library::Error::io(file, e))),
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

/// One of the person's own, to the system's trash.
fn put_away(id: String) -> Came {
    match sheet::styles().file(&id) {
        Err(e) => Came::NotRemoved { title: id, why: e.message },
        Ok((e, file)) => match lanti_trash::Trash.put(&file) {
            Ok(()) => Came::Removed { title: e.title, gone: sheet::styles().find(&e.id).is_err().then_some(e.id) },
            Err(why) => Came::NotRemoved { title: e.title, why: errors::why(&why) },
        },
    }
}

/// `files`, one after the other.
fn add(s: &mut App, files: impl IntoIterator<Item = PathBuf>, tx: &mut Tx) {
    s.library.citing.adding.seen();
    s.library.citing.adding.want(files.into_iter().map(|file| Todo::Add { file, over: false }));
    // Enter is for the style it stands at by then, not for the button again.
    to_search(tx);
}

/// "Add your own style…".
pub fn ask(s: &mut App, tx: &mut Tx) {
    s.mark_dirty();
    let options = rune::FileDialogOptions { title: t::library_style_add().trim_end_matches('…').to_owned(), ..Default::default() }.filter("CSL", &["csl"]);
    files::ask_open(tx, options, |s: &mut App, paths, tx| {
        if !paths.is_empty() {
            add(s, paths, tx);
        }
    });
}

fn is_style(p: &Path) -> bool {
    p.extension().is_some_and(|e| e.eq_ignore_ascii_case("csl"))
}

pub fn takes(paths: &[PathBuf]) -> bool {
    paths.iter().any(|p| is_style(p))
}

pub fn hovered(s: &mut App, over: bool, _tx: &mut Tx) {
    s.library.citing.adding.over = over;
}

/// Files dropped on the picker: the styles among them.
pub fn dropped(s: &mut App, paths: &[PathBuf], tx: &mut Tx) {
    hovered(s, false, tx);
    add(s, paths.iter().filter(|p| is_style(p)).cloned(), tx);
}

pub fn remove(s: &mut App, id: String, tx: &mut Tx) {
    s.library.citing.adding.seen();
    s.library.citing.adding.want([Todo::Remove(id)]);
    to_search(tx);
}

pub fn poll(s: &mut App) -> bool {
    let a = &mut s.library.citing.adding;
    let Some(r) = a.job.as_ref().and_then(Job::poll) else { return false };
    a.job = None;
    a.go();
    let came = r.unwrap_or_else(|e| Came::Refused { file: String::new(), why: errors::why(&e) });
    let open = s.library.citing.picker.is_some();
    let (stand, gone) = match &came {
        Came::Added { id, .. } => (Some(id.clone()), None),
        Came::Removed { gone, .. } => (None, gone.clone()),
        _ => (None, None),
    };
    if matches!(came, Came::Added { .. } | Came::Removed { .. }) {
        sheet::changed();
        if let Some(id) = gone {
            super::gone(s, &id);
        }
        if open {
            picker::reread(s, stand);
        }
    }
    s.library.citing.adding.said.push(came);
    if !open {
        tell(s);
    }
    true
}

/// The picker closes: what it hadn't come to say is said over the library.
pub fn closed(s: &mut App) {
    let a = &mut s.library.citing.adding;
    a.over = false;
    a.told.clear();
    // It is said again when the styles are looked at again.
    a.said.retain(|c| !matches!(c, Came::Unread { .. }));
    if let Some(shown) = a.first() {
        a.said.remove(shown);
    }
    a.said.retain(|c| !c.plain());
    tell(s);
}

/// Over the library, all of it at once when the last is done: one word there takes another's place.
fn tell(s: &mut App) {
    let a = &mut s.library.citing.adding;
    if a.busy() {
        return;
    }
    let (well, ill): (Vec<Came>, Vec<Came>) = std::mem::take(&mut a.said).into_iter().partition(|c| matches!(c, Came::Added { .. } | Came::Removed { .. }));
    if let Some(words) = together(&well).map(|(words, _)| words).or_else(|| well.last().map(Came::words)) {
        notice::show(s, words, None);
    }
    let mut failed: Vec<(String, String, String)> = ill
        .into_iter()
        .filter_map(|c| {
            let words = c.words();
            Some(match c {
                Came::Asks { file, .. } => (name_of(&file), t::library_style_couldnt_add(name_of(&file)), format!("{words} {}", t::library_style_replace_about())),
                Came::Refused { file, why } => (file, words, why),
                Came::NotRemoved { title, why } => (title, words, why),
                Came::Unread { file, why } => (file, words, why),
                Came::Added { .. } | Came::Removed { .. } => return None,
            })
        })
        .collect();
    let (title, details) = match failed.len() {
        0 => return,
        1 => {
            let Some((_, title, why)) = failed.pop() else { return };
            (title, why)
        }
        _ => {
            let names: Vec<String> = failed.iter().map(|(name, ..)| name.clone()).collect();
            (t::library_style_couldnt_add(notice::some_of(&names)), failed.iter().map(|(_, title, why)| format!("{title}\n{why}")).collect::<Vec<_>>().join("\n\n"))
        }
    };
    s.library.failed = Some(Failed { title, details: Some(details), shown: false });
}

/// Several styles added, or put in others' places: how many, and which.
fn together(said: &[Came]) -> Option<(String, String)> {
    let added: Vec<(String, bool)> = said.iter().filter_map(|c| if let Came::Added { title, over, .. } = c { Some((title.clone(), *over)) } else { None }).collect();
    let count = added.len() as u64;
    let words = if added.iter().all(|(_, over)| *over) { t::library_style_replaced_many } else { t::library_style_added_many };
    let names: Vec<String> = added.into_iter().map(|(title, _)| title).collect();
    (count > 1).then(|| (words(count), notice::some_of(&names)))
}

fn dismiss(s: &mut App, tx: &mut Tx) {
    _ = s.library.citing.adding.settle();
    to_search(tx);
}

fn replace(s: &mut App, tx: &mut Tx) {
    if let Some(Came::Asks { file, .. }) = s.library.citing.adding.settle() {
        s.library.citing.adding.want([Todo::Add { file, over: true }]);
    }
    to_search(tx);
}

impl Came {
    /// It went well, and there is nothing more to it.
    fn plain(&self) -> bool {
        match self {
            Came::Added { doubts, .. } => doubts.is_empty(),
            Came::Removed { .. } => true,
            Came::Asks { .. } | Came::Refused { .. } | Came::NotRemoved { .. } | Came::Unread { .. } => false,
        }
    }

    /// In a line.
    fn words(&self) -> String {
        match self {
            Came::Added { title, over: true, .. } => t::library_style_replaced(title),
            Came::Added { title, .. } => t::library_style_added(title),
            Came::Asks { title, .. } => t::library_style_replace_ask(title),
            Came::Refused { file, .. } => t::library_style_couldnt_add(file),
            Came::Removed { title, .. } if cfg!(windows) => t::library_style_removed_recycle(title),
            Came::Removed { title, .. } => t::library_style_removed(title),
            Came::NotRemoved { title, .. } => t::library_style_couldnt_remove(title),
            Came::Unread { file, why } => t::cant_read(file, why),
        }
    }

    /// What there is to say beside it.
    fn about(&self) -> Option<String> {
        match self {
            Came::Added { doubts, .. } => (!doubts.is_empty()).then(|| {
                let first: Vec<&str> = doubts.iter().take(NAMED).map(String::as_str).collect();
                format!("{}\n{}", t::library_style_doubts(doubts.len() as u64), first.join("\n"))
            }),
            Came::Asks { .. } => Some(t::library_style_replace_about().to_owned()),
            Came::Refused { why, .. } | Came::NotRemoved { why, .. } => Some(why.clone()),
            Came::Removed { .. } | Came::Unread { .. } => None,
        }
    }
}

/// What came of the last files, at the list's foot: one at a time, but for those added together.
pub fn card(a: &Adding, k: &Kit) -> Option<El> {
    let tk = tokens::tokens(k.dark);
    let came = a.said.get(a.first()?)?;
    let asks = matches!(came, Came::Asks { .. });
    let (sign, sign_ink, ink) = match came {
        Came::Added { .. } | Came::Removed { .. } => (&ic::CHECK, tk.success, tk.text_strong),
        Came::Asks { .. } | Came::Unread { .. } => (&ic::WARNING, tk.warning, tk.text_strong),
        Came::Refused { .. } | Came::NotRemoved { .. } => (&ic::WARNING, tk.danger, tk.danger),
    };
    // Only once nothing else is left to be said of any.
    let several = together(&a.said).filter(|_| came.plain());
    let (title, about) = several.map_or_else(|| (came.words(), came.about()), |(words, names)| (words, Some(names)));
    let small = TextStyle::new(12.0, 400.0).lh(18.0);
    let words = col()
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .child(text(title).font(k.ty.ui_medium).color(ink).wrap_anywhere())
        .children(about.map(|a| text(a).font(small).color(tk.text).wrap_anywhere().selectable(true).selection_color(k.selection())))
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
