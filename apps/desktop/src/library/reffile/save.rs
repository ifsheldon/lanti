//! Writing the files: Save, Save As, Convert.

use super::ask::Writing;
use super::doc::{Content, Saving, read};
use super::{Doc, News, ask, close, commit, doc, drop_doc, failed, find, follow, prepare, run, shown_id, window_with};
use crate::app::App;
use crate::edit::Closing;
use crate::library::why::why;
use crate::library::{name_of, notice};
use lanti_library::convert::Target;
use lanti_library::guard;
use lanti_library::reffile as files;
use reader_i18n::t;
use rune::Tx;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub fn can_save(s: &App) -> bool {
    doc(s).is_some_and(|d| d.content.is_some())
}

/// Save: the `.bib` where it is; what was made of another format, where the person says.
pub fn save_command(s: &mut App, tx: &mut Tx) {
    if !commit(s) {
        return;
    }
    if let Some(id) = shown_id(s) {
        save(s, id, None, false, tx);
    }
}

/// Save As: the file's records in any format that can be written.
pub fn save_as_command(s: &mut App, tx: &mut Tx) {
    if commit(s)
        && let Some(id) = shown_id(s)
    {
        save_as(s, id, None, tx);
    }
}

/// Save tab `id`'s file, then go on `closing`. `over`: whatever another app wrote there since.
pub(super) fn save(s: &mut App, id: u64, closing: Option<Closing>, over: bool, tx: &mut Tx) {
    let lane = s.library.files.lane.tx.clone();
    let Some(d) = find(s, id) else { return };
    if let Some(w) = &mut d.saving {
        // Once that is written.
        w.again = true;
        w.closing = closing.or(w.closing);
        return;
    }
    if d.origin.is_some() {
        return save_as(s, id, closing, tx);
    }
    if !d.dirty() {
        return go_on(s, id, closing, tx);
    }
    let Some(c) = &d.content else { return };
    let (path, file, disk) = (d.path.clone(), Arc::clone(&c.now.file), Arc::clone(&c.disk));
    d.saving = Some(Saving::new(&file, closing));
    run(lane, move || {
        // Between the look and the write no command changes it (`lib file edit`, `rekey`).
        let _held = match guard::bib(&path) {
            Ok(held) => held,
            Err(e) => return News::Saved(id, Err(why(&e))),
        };
        // Gone is no one's change: it is written again.
        if !over && std::fs::read(&path).is_ok_and(|now| now != *disk) {
            return News::Saved(id, Ok(None));
        }
        let bytes = file.bytes().unwrap_or_default();
        News::Saved(id, write(&path, &bytes).map(|()| Some(bytes.into())))
    }, move |why| Some(News::Saved(id, Err(why))));
}

/// A save is over: what was written, `None` when another app had written the file since, or why
/// it couldn't be.
pub(super) fn saved_to(s: &mut App, id: u64, done: Result<Option<Arc<[u8]>>, String>, tx: &mut Tx) {
    let Some(d) = find(s, id) else { return };
    match done {
        Ok(Some(bytes)) => {
            wrote(d, bytes);
            s.mark_dirty();
            after(s, id, tx);
        }
        Ok(None) => {
            let closing = not_written(s, id);
            ask::later(s, ask::Ask::Changed(id, closing));
        }
        Err(why) => {
            let name = d.name();
            let closing = not_written(s, id);
            failed(s, t::library_file_couldnt_save(name), why);
            crate::edit::call_off(s, closing);
        }
    }
}

/// `bytes` are on the disk: its changes are saved, but for those made since.
fn wrote(d: &mut Doc, bytes: Arc<[u8]>) {
    let as_written = d.saving.as_ref().is_some_and(|w| d.is_at(&w.file));
    d.saved = as_written.then_some(d.undo.len());
    d.version += 1;
    if let Some(c) = &mut d.content {
        c.disk = bytes;
    }
}

/// A write of tab `id` is over. The next begins, if one waits, and has what waited for this one:
/// `None` then.
fn over(s: &mut App, id: u64) -> Option<Saving> {
    let mut was = find(s, id)?.saving.take()?;
    let Some((w, to)) = was.next.try_remove(0) else { return Some(was) };
    write_to(s, w, to);
    if let Some(now) = &mut find(s, id)?.saving {
        (now.again, now.closing, now.next) = (was.again, was.closing.or(now.closing), was.next);
    }
    None
}

/// It couldn't be written: the closing that waited for it, which doesn't go on.
fn not_written(s: &mut App, id: u64) -> Option<Closing> {
    let closing = find(s, id)?.saving.as_mut()?.closing.take();
    over(s, id);
    closing
}

/// Tab `id`'s file is written: what waited for that goes on.
fn after(s: &mut App, id: u64, tx: &mut Tx) {
    let Some(w) = over(s, id) else { return };
    let Some(d) = find(s, id) else { return };
    if w.again && d.dirty() {
        return save(s, id, w.closing, false, tx);
    }
    match w.closing {
        None => {}
        // Changed since: it asks.
        Some(Closing::Tab(_)) => close(s, id),
        Some(how) => crate::edit::go_on(s, how, tx),
    }
}

pub(super) fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    // Never over a library attachment (spec 4.6), as every save the app makes.
    crate::library::annotations::guard(path).map_err(|e| e.to_string())?;
    lanti_library::fsio::save(path, bytes).map_err(|e| why(&e))
}

/// Tab `id` has nothing to save, or was let go of: the closing that asked.
pub(super) fn go_on(s: &mut App, id: u64, closing: Option<Closing>, tx: &mut Tx) {
    match closing {
        None => {}
        Some(Closing::Tab(_)) => drop_doc(s, id),
        Some(how) => crate::edit::go_on(s, how, tx),
    }
}

/// The system's dialog for a new file made of tab `id`'s, in `target` or in any format that can be
/// written. `closing` waits for it, and is called off with it.
pub(super) fn ask_where(s: &mut App, id: u64, target: Option<Target>, closing: Option<Closing>, tx: &mut Tx, then: impl FnOnce(&mut App, Target, PathBuf, &mut Tx) + 'static) {
    let Some(d) = find(s, id) else { return };
    let first = target.unwrap_or(Target::Bibtex);
    let to = files::beside(&d.path, first);
    let mut options = rune::FileDialogOptions { title: t::save_as_title().into(), directory: to.parent().map(Path::to_path_buf), file_name: to.file_name().map(|n| n.to_string_lossy().into_owned()), ..Default::default() };
    for f in std::iter::once(first).chain(Target::ALL.into_iter().filter(|f| target.is_none() && *f != first)) {
        options = options.filter(f.name(), extensions(f));
    }
    let chosen = move |s: &mut App, to: crate::files::Target, tx: &mut Tx| {
        let to = crate::files::path_of(&to);
        if in_another_tab(s, id, &to) {
            failed(s, t::library_file_couldnt_save(name_of(&to)), t::library_file_open_elsewhere().to_string());
            return crate::edit::call_off(s, closing);
        }
        let ext = to.extension().map(|e| e.to_string_lossy().into_owned());
        then(s, target.or_else(|| Target::from_extension(ext.as_deref()?)).unwrap_or(first), to, tx);
    };
    crate::files::ask_save_or(tx, options, chosen, move |s| crate::edit::call_off(s, closing));
}

/// Whether the file at `to` is open, here or in another window, in a tab other than `id`: two
/// tabs of one file would each save over the other.
fn in_another_tab(s: &mut App, id: u64, to: &Path) -> bool {
    let Ok(to) = std::fs::canonicalize(to) else { return false };
    window_with(s, &to).is_some() && find(s, id).is_none_or(|d| d.path != to)
}

pub(super) fn extensions(f: Target) -> &'static [&'static str] {
    match f {
        Target::Bibtex => &["bib"],
        Target::Ris => &["ris"],
        Target::CslJson => &["json"],
        Target::EndnoteXml => &["xml"],
    }
}

pub(super) fn save_as(s: &mut App, id: u64, closing: Option<Closing>, tx: &mut Tx) {
    ask_where(s, id, None, closing, tx, move |s, target, to, _| make(s, id, target, Some(to), closing));
}

/// The file in another format, written as a new file.
pub(super) fn convert(s: &mut App, target: Target) {
    if let Some(id) = shown_id(s) {
        make(s, id, target, None, None);
    }
}

/// Tab `id`'s file made another, on a thread; then what that loses is told, and it is written:
/// `to` where was asked first (Save As), and the tab goes on as it.
fn make(s: &mut App, id: u64, target: Target, to: Option<PathBuf>, closing: Option<Closing>) {
    let lane = s.library.files.lane.tx.clone();
    let Some(d) = find(s, id) else { return };
    let Some(file) = d.file().cloned() else { return };
    // What the changes began without, before what this format has no place for.
    let mut lost = d.origin.as_ref().filter(|_| to.is_some()).map(|o| o.lost.clone()).unwrap_or_default();
    d.busy += 1;
    run(lane, move || {
        let mut made = file.convert(target, None);
        lost.append(&mut made.lost);
        made.lost = lost;
        News::Converted(Box::new(Writing { id, target, file, made, to, closing }))
    }, move |why| Some(News::Unconverted(id, closing, why)));
}

pub(super) fn unconverted(s: &mut App, id: u64, closing: Option<Closing>, why: String) {
    let Some(d) = find(s, id) else { return };
    let closing = d.idle(closing);
    let name = d.name();
    failed(s, t::library_file_couldnt_save(name), why);
    crate::edit::call_off(s, closing);
}

/// The conversion is done.
pub(super) fn converted(s: &mut App, mut w: Box<Writing>) {
    let Some(d) = find(s, w.id) else { return };
    w.closing = d.idle(w.closing);
    if w.to.is_some() && !d.is_at(&w.file) {
        // Changed meanwhile: the tab can't go on as what it no longer is.
        return make(s, w.id, w.target, w.to, w.closing);
    }
    ask::later(s, ask::Ask::Lossy(w, Vec::new()));
}

/// Write what was made, once what it loses was agreed to.
pub(super) fn write_made(s: &mut App, w: Box<Writing>, tx: &mut Tx) {
    if let Some(to) = w.to.clone() {
        return write_to(s, w, to);
    }
    ask_where(s, w.id, Some(w.target), w.closing, tx, move |s, _, to, _| write_to(s, w, to));
}

fn write_to(s: &mut App, w: Box<Writing>, to: PathBuf) {
    let lane = s.library.files.lane.tx.clone();
    let id = w.id;
    let Some(d) = find(s, id) else { return };
    if let Some(now) = &mut d.saving {
        return now.next.push((w, to));
    }
    d.saving = Some(Saving::new(&w.file, w.closing));
    let place = to.clone();
    run(lane, move || {
        if let Err(why) = write(&to, w.made.text.as_bytes()) {
            return News::Unwritten(id, to, why);
        }
        let path = std::fs::canonicalize(&to).unwrap_or(to);
        let content = if w.stays_itself() { None } else { read(&path).ok() };
        News::Written(w, path, content.map(Box::new))
    }, move |why| Some(News::Unwritten(id, place.clone(), why)));
}

pub(super) fn unwritten(s: &mut App, id: u64, to: &Path, why: String) {
    let closing = not_written(s, id);
    failed(s, t::library_file_couldnt_save(name_of(to)), why);
    crate::edit::call_off(s, closing);
}

/// A file written: the tab goes on as it (Save As), or stays (Convert), and it is said.
pub(super) fn written(s: &mut App, w: Writing, path: PathBuf, content: Option<Box<Content>>, tx: &mut Tx) {
    let asked = ask::of_entries(s);
    let Some(d) = find(s, w.id) else { return };
    let name = name_of(&path);
    // Changed since it was made, or being changed: the tab stays the file it was, those changes
    // with it.
    if w.to.is_some() && d.is_at(&w.file) && (w.stays_itself() || !d.in_use(asked == Some(w.id))) {
        if w.stays_itself() {
            // The same text: what was done stays to be undone.
            d.path = path;
            (d.origin, d.ahead) = (None, None);
            wrote(d, w.made.text.into_bytes().into());
        } else if let Some(c) = content {
            d.path = path;
            d.take(*c);
        }
        prepare(s, w.id);
        follow(s);
        s.mark_dirty();
    }
    notice::show(s, t::library_file_saved(name), None);
    after(s, w.id, tx);
}
