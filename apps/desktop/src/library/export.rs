//! Export BibTeX…: the project's `.bib` written where the person chooses, the same text as
//! `lib bib -o` (`Library::export_bib`). It is always the whole project, whatever the sidebar or
//! the search shows, as `lib bib` has no filter: a `.bib` that misses an entry breaks the paper
//! citing it. The project is read again from disk on a thread (the table's rows may be in the
//! order the watcher added them, and an agent may have changed a file since), then written
//! atomically. A confirmation pill says how many entries went where; a failure, an error pill.
//! Items whose `ref.bib` doesn't read are left out, as `lib bib` leaves them: then it's the error
//! pill too (it stays until closed), with the count written, the first keys left out and, under
//! Details, every one with why; the details pane shows an item's parse error when it's selected.

use super::jobs::Job;
use super::{Failed, notice};
use crate::app::App;
use reader_i18n::t;
use lanti_library::scan::{Exported, LeftOut};
use lanti_library::{Project, fsio, scan};
use rune::Tx;
use std::path::PathBuf;

/// The file written, its entry count and the items left out (key, what's wrong where), or why
/// not.
pub(super) type Outcome = Result<(PathBuf, usize, Vec<(String, String)>), String>;

/// The command: a save dialog in the project's folder, named after it.
pub fn start(s: &mut App, tx: &mut Tx) {
    let Some(root) = s.library.data.as_ref().map(|d| d.lib.project.root.clone()) else { return };
    let name = root.file_name().map(|n| n.to_string_lossy().into_owned()).filter(|n| !n.is_empty()).unwrap_or_else(|| "references".into());
    let options = rune::FileDialogOptions { title: t::library_export_bib().trim_end_matches('…').trim_end().to_string(), directory: Some(root.clone()), file_name: Some(format!("{name}.bib")), ..Default::default() }.filter("BibTeX", &["bib"]);
    tx.save_file(options, move |s: &mut App, result, _tx| {
        let Ok(Some(target)) = result else { return };
        write(s, root, target);
    });
}

fn write(s: &mut App, root: PathBuf, target: PathBuf) {
    let job = Job::spawn("library-export-bib", move || {
        // Never over a library attachment (spec 4.6), as every save the app makes.
        super::annotations::guard(&target).map_err(|e| e.to_string())?;
        let p = Project::open(&root, crate::brand::PROJECT_FILE).map_err(|e| super::why::why(&e))?;
        let Exported { text, entries, left } = scan::scan(&p).export_bib().map_err(|e| super::why::why(&e))?;
        let left = left.into_iter().map(|(key, why)| {
            let why = match why {
                LeftOut::Unread(why) => why,
                // Their links lead nowhere.
                LeftOut::Elsewhere => format!("{key}: {}", t::library_broken_links_about()),
            };
            (key, why)
        });
        let left = left.collect();
        fsio::save(&target, text.as_bytes()).map_err(|e| super::why::why(&e))?;
        Ok((target, entries, left))
    });
    s.library.back.exporting.borrow_mut().add(s.library.me, t::library_couldnt_export_bib(), job);
}

/// The answer: the confirmation, or the error pill.
pub fn poll(s: &mut App) -> bool {
    let back = &s.library.back;
    let Some((title, r)) = back.exporting.borrow_mut().poll(s.library.me, &back.windows) else { return false };
    match r.unwrap_or_else(|e| Err(super::why::why(&e))) {
        Ok((path, n, left)) => {
            let file = super::name_of(&path);
            let done = t::library_exported_bib(n as u64, &file);
            if left.is_empty() {
                notice::show(s, done, None);
            } else {
                // Not a plain success: it stays until closed, and names what's missing.
                let keys: Vec<String> = left.iter().map(|(k, _)| k.clone()).collect();
                let title = format!("{done} {}", t::library_bib_left_out(left.len() as u64, notice::some_of(&keys)));
                let details = left.iter().map(|(_, why)| why.as_str()).collect::<Vec<_>>().join("\n");
                tracing::warn!("exported the BibTeX without {}", left.len());
                s.library.failed = Some(Failed { title, details: Some(details), shown: false });
            }
        }
        Err(why) => {
            tracing::warn!("couldn't export the BibTeX: {why}");
            s.library.back.refuse();
            s.library.failed = Some(Failed { title: title.to_string(), details: Some(why), shown: false });
        }
    }
    true
}
