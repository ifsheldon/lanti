//! Writing the files: Save, Save As, Convert.

use super::doc::read;
use super::{Doc, News, ask, commit, doc, doc_mut, drop_doc, failed, find, follow, run, shown_id};
use crate::app::App;
use crate::edit::Closing;
use crate::library::notice;
use lanti_library::convert::Target;
use lanti_library::reffile as files;
use reader_i18n::t;
use rune::Tx;
use std::path::{Path, PathBuf};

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
    let Some(d) = find(s, id) else { return };
    if d.origin.is_some() {
        return save_as(s, id, closing, tx);
    }
    if !d.dirty() {
        return go_on(s, id, closing, tx);
    }
    let path = d.path.clone();
    let Some(c) = &d.content else { return };
    // Gone is no one's change: it is written again.
    if !over && std::fs::read(&path).is_ok_and(|now| now != c.disk) {
        s.library.files.ask = Some(ask::Ask::Changed(id, closing));
        return;
    }
    let Some(bytes) = c.file.bytes() else { return };
    match write(&path, &bytes) {
        Ok(()) => {
            if let Some(d) = find(s, id) {
                d.saved = Some(d.undo.len());
                if let Some(c) = &mut d.content {
                    c.disk = bytes;
                }
            }
            s.mark_dirty();
            go_on(s, id, closing, tx);
        }
        Err(why) => {
            crate::edit::call_off(s, closing);
            failed(s, t::library_file_couldnt_save(name_of(&path)), why);
        }
    }
}

pub(super) fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    // Never over a library attachment (spec 4.6), as every save the app makes.
    crate::library::annotations::guard(path).map_err(|e| e.to_string())?;
    lanti_library::fsio::save(path, bytes).map_err(|e| crate::library::why::why(&e))
}

pub(super) fn name_of(path: &Path) -> String {
    path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned())
}

/// Once tab `id` is saved or let go of: the closing that waited for it.
pub(super) fn go_on(s: &mut App, id: u64, closing: Option<Closing>, tx: &mut Tx) {
    match closing {
        None => {}
        Some(Closing::Tab(_)) => drop_doc(s, id),
        Some(how) => crate::edit::go_on(s, how, tx),
    }
}

/// The system's dialog for a new file in `target`, or in any format that can be written;
/// `closing` is called off when it is cancelled.
pub(super) fn ask_where(d: &Doc, target: Option<Target>, closing: Option<Closing>, tx: &mut Tx, then: impl FnOnce(&mut App, Target, PathBuf, &mut Tx) + 'static) {
    let first = target.unwrap_or(Target::Bibtex);
    let to = files::beside(&d.path, first);
    let mut options = rune::FileDialogOptions { title: t::save_as_title().into(), directory: to.parent().map(Path::to_path_buf), file_name: to.file_name().map(|n| n.to_string_lossy().into_owned()), ..Default::default() };
    for f in std::iter::once(first).chain(Target::ALL.into_iter().filter(|f| target.is_none() && *f != first)) {
        options = options.filter(f.name(), extensions(f));
    }
    tx.save_file(options, move |s: &mut App, result, tx| {
        let Ok(Some(to)) = result else { return crate::edit::call_off(s, closing) };
        let ext = to.extension().map(|e| e.to_string_lossy().into_owned());
        then(s, target.or_else(|| Target::from_extension(ext.as_deref()?)).unwrap_or(first), to, tx);
    });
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
    let Some(d) = find(s, id) else { return };
    ask_where(d, None, closing, tx, move |s, target, to, tx| {
        let Some(d) = find(s, id) else { return };
        let Some(file) = d.file() else { return };
        let mut made = file.convert(target, None);
        if let Some((_, lost)) = &d.origin {
            // What the changes began without, before what this format has no place for.
            made.lost.splice(0..0, lost.iter().cloned());
        }
        ask::before_writing(s, ask::Writing { id, target, made, to: Some(to), becomes: true, closing }, tx);
    });
}

/// The file in another format, written as a new file.
pub(super) fn convert(s: &mut App, target: Target) {
    let tx = s.library.files.lane.tx.clone();
    let Some(d) = doc_mut(s) else { return };
    let Some(file) = d.file().cloned() else { return };
    d.converting = true;
    let id = d.id;
    run(tx, move || News::Converted(id, target, Box::new(file.convert(target, None))));
}

/// A file written: the tab goes on as it (Save As), or stays (Convert), and it is said.
pub(super) fn written(s: &mut App, w: ask::Writing, to: &Path, tx: &mut Tx) {
    let bytes = w.made.text.into_bytes();
    if let Err(why) = write(to, &bytes) {
        crate::edit::call_off(s, w.closing);
        return failed(s, t::library_file_couldnt_save(name_of(to)), why);
    }
    if w.becomes
        && let Some(d) = find(s, w.id)
    {
        d.path = std::fs::canonicalize(to).unwrap_or_else(|_| to.to_path_buf());
        if w.target == Target::Bibtex && d.file().is_some_and(|f| f.is_bib()) {
            // The same text: what was done stays to be undone.
            d.origin = None;
            d.saved = Some(d.undo.len());
            if let Some(c) = &mut d.content {
                c.disk = bytes;
            }
        } else {
            let read = read(&d.path);
            if let Ok(c) = read {
                d.take(c);
            }
        }
        follow(s);
        s.mark_dirty();
    }
    notice::show(s, t::library_file_saved(name_of(to)), None);
    go_on(s, w.id, w.closing, tx);
}
