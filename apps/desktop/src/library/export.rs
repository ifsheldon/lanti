//! Export BibTeX…: the project's `.bib` written where the person chooses, the same text as
//! `lib bib -o` (`Library::export_bib`). It is always the whole project, whatever the sidebar or
//! the search shows, as `lib bib` has no filter: a `.bib` that misses an entry breaks the paper
//! citing it. The project is read again from disk on a thread (the table's rows may be in the
//! order the watcher added them, and an agent may have changed a file since), then written
//! atomically. A confirmation pill says how many entries went where; a failure, an error pill.
//! Items whose `ref.bib` doesn't read are left out, as `lib bib` leaves them: then it's the error
//! pill too (it stays until closed), with the count written, the first keys left out and, under
//! Details, every one with why; the details pane shows an item's parse error when it's selected.

use super::{Failed, notice};
use crate::app::App;
use reader_i18n::t;
use lanti_library::{Project, fsio, item, scan};
use rune::Tx;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};

/// The file written, its entry count and the items left out (key, what's wrong where), or why
/// not.
type Outcome = Result<(PathBuf, usize, Vec<(String, String)>), String>;

#[derive(Default)]
pub struct Exporting {
    rx: Option<Receiver<Outcome>>,
}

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
    let (tx, rx) = channel();
    s.library.exporting.rx = Some(rx);
    let failed = tx.clone();
    let spawned = crate::background::spawn("library-export-bib", move || {
        let r = (|| {
            // Never over a library attachment (spec 4.6), as every save the app makes.
            super::annotations::guard(&target).map_err(|e| e.to_string())?;
            let p = Project::open(&root, crate::brand::PROJECT_FILE).map_err(|e| super::why::why(&e))?;
            let lib = scan::scan(&p);
            let (text, skipped) = lib.export_bib().map_err(|e| super::why::why(&e))?;
            let n = lib.items.len() - skipped.len();
            let mut left: Vec<(String, String)> = skipped
                .iter()
                .map(|i| {
                    let why = i.errors.iter().find(|e| e.file == item::BIB_FILE).map_or("it doesn't read", |e| e.message.as_str());
                    (i.key.clone(), format!("{}/{}: {why}", i.rel_dir(), item::BIB_FILE))
                })
                .collect();
            // Papers another project had, which isn't here: their links lead nowhere.
            left.extend(lib.lost_outside().into_iter().map(|k| (k.to_string(), format!("{k}: {}", t::library_broken_links_about()))));
            fsio::write_atomic(&target, text.as_bytes()).map_err(|e| super::why::why(&e))?;
            Ok((target, n, left))
        })();
        if tx.send(r).is_ok() {
            super::wake();
        }
    });
    // No thread: the export fails as it would writing, in the error pill.
    if let Err(e) = spawned {
        drop(failed.send(Err(e.to_string())));
    }
}

/// The answer: the confirmation, or the error pill.
pub fn poll(s: &mut App) -> bool {
    let Some(rx) = &s.library.exporting.rx else { return false };
    let Ok(r) = rx.try_recv() else { return false };
    s.library.exporting.rx = None;
    match r {
        Ok((path, n, left)) => {
            let file = path.file_name().map_or_default(|n| n.to_string_lossy().into_owned());
            let done = t::library_exported_bib(n as u64, &file);
            if left.is_empty() {
                notice::show(s, done, None);
            } else {
                // Not a plain success: it stays until closed, and names what's missing.
                let shown: Vec<&str> = left.iter().take(2).map(|(k, _)| k.as_str()).collect();
                let more = left.len() - shown.len();
                let keys = if more == 0 { shown.join(", ") } else { t::library_keys_and_more(shown.join(", "), more) };
                let title = format!("{done} {}", t::library_bib_left_out(left.len() as u64, keys));
                let details = left.iter().map(|(_, why)| why.as_str()).collect::<Vec<_>>().join("\n");
                tracing::warn!("exported the BibTeX without {}", left.len());
                s.library.failed = Some(Failed { title, details: Some(details), shown: false });
            }
        }
        Err(why) => {
            tracing::warn!("couldn't export the BibTeX: {why}");
            s.library.failed = Some(Failed { title: t::library_couldnt_export_bib().to_string(), details: Some(why), shown: false });
        }
    }
    true
}
