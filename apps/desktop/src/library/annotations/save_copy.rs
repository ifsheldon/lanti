//! Saving a page edit of an attachment as a copy beside it.

use super::mode;
use crate::app::App;
#[cfg(feature = "fs")]
use lanti_library::item::ASSETS_DIR;
#[cfg(feature = "fs")]
use reader_i18n::t;
use std::path::Path;
#[cfg(feature = "fs")]
use std::path::PathBuf;

/// Where Save As starts for tab `i`'s document: the item's `assets/` and `<key>-edited.pdf`
/// (spec 6).
#[cfg(feature = "fs")]
fn copy_place(s: &App, i: usize) -> Option<(String, PathBuf)> {
    let m = mode(s, i)?;
    // A folder that's gone isn't made again by saving into it.
    if m.shown.gone {
        return None;
    }
    Some((format!("{}-edited.pdf", m.key), m.dir.join(ASSETS_DIR)))
}

/// Save As's dialog for tab `i`, then `then` with the place picked, or `cancelled`: for an attachment it starts
/// in the item's `assets/`. A dialog can't start in a folder that isn't there, so a missing
/// `assets/` is made for it, and taken away again when the dialog is cancelled or the copy went
/// elsewhere and left it empty: the item gets the folder only with a copy in it.
///
/// [`ask_copy`] is the same for a copy that has a name and a title of its own (a signed one, a converted book).
#[cfg(not(feature = "fs"))]
pub fn ask_save(_: &App, _: usize, tx: &mut rune::Tx, o: rune::FileDialogOptions, then: impl FnOnce(&mut App, crate::files::Target, &mut rune::Tx) + 'static, cancelled: impl FnOnce(&mut App) + 'static) {
    // No library on the web: there is no item folder to start in.
    crate::files::ask_save_or(tx, o, then, cancelled);
}

#[cfg(not(feature = "fs"))]
pub fn ask_copy(_: &App, _: usize, tx: &mut rune::Tx, o: rune::FileDialogOptions, then: impl FnOnce(&mut App, crate::files::Target, &mut rune::Tx) + 'static) {
    crate::files::ask_save(tx, o, then);
}

#[cfg(feature = "fs")]
pub fn ask_save(s: &App, i: usize, tx: &mut rune::Tx, o: rune::FileDialogOptions, then: impl FnOnce(&mut App, crate::files::Target, &mut rune::Tx) + 'static, cancelled: impl FnOnce(&mut App) + 'static) {
    let o = match copy_place(s, i) {
        Some((name, _)) => rune::FileDialogOptions { title: t::library_save_edited_copy().into(), file_name: Some(name), ..o },
        None => o,
    };
    ask_in_assets(s, i, tx, o, then, cancelled);
}

#[cfg(feature = "fs")]
pub fn ask_copy(s: &App, i: usize, tx: &mut rune::Tx, o: rune::FileDialogOptions, then: impl FnOnce(&mut App, crate::files::Target, &mut rune::Tx) + 'static) {
    ask_in_assets(s, i, tx, o, then, |_| {});
}

#[cfg(feature = "fs")]
fn ask_in_assets(s: &App, i: usize, tx: &mut rune::Tx, o: rune::FileDialogOptions, then: impl FnOnce(&mut App, crate::files::Target, &mut rune::Tx) + 'static, cancelled: impl FnOnce(&mut App) + 'static) {
    let Some((_, dir)) = copy_place(s, i) else {
        return crate::files::ask_save_or(tx, o, then, cancelled);
    };
    // As the dialog answers, for `inside` below.
    let dir = crate::files::plain(dir);
    let made = !dir.exists() && std::fs::create_dir_all(&dir).is_ok();
    let o = rune::FileDialogOptions { directory: Some(dir.clone()), ..o };
    let tidy = {
        let dir = dir.clone();
        move || {
            // Tidying only: an empty `assets/` left behind is harmless, and the save already said
            // what happened to the copy.
            if made
                && std::fs::read_dir(&dir).is_ok_and(|mut d| d.next().is_none())
                && let Err(e) = std::fs::remove_dir(&dir)
            {
                tracing::debug!("couldn't remove the empty {}: {e}", dir.display());
            }
        }
    };
    let off = tidy.clone();
    let chosen = move |s: &mut App, to: crate::files::Target, tx: &mut rune::Tx| {
        let path = crate::files::path_of(&to);
        // A copy going into the folder keeps it: the save may be put off (text still being
        // recognised) and write after this returns.
        let inside = path.starts_with(&dir);
        then(s, path, tx);
        if !inside {
            tidy();
        }
    };
    crate::files::ask_save_or(tx, o, chosen, move |s| {
        off();
        cancelled(s);
    });
}

/// Tab `i`, an attachment, was saved to `to`: it goes on as that copy, opened again, its edits
/// written into it (the file's annotations, drawn over its pages, with them) and its history
/// starting again. True when it was an attachment.
pub fn leaving(s: &App, i: usize, to: &Path) -> bool {
    mode(s, i).is_some_and(|m| m.path != to)
}
