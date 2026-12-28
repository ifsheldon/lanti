//! Export: some of the project's bibliography written where the person chooses, as BibTeX or in
//! another format reference managers read, the same text as `lib bib -o` (`Library::export`).
//! "Export BibTeX…" of the project is always all of it, whatever the sidebar or the search shows: a
//! `.bib` that misses an entry breaks the paper citing it. What is less is asked for by name: the
//! items selected, or a collection with all below it. The project is read again from disk on a thread
//! (the table's rows may be in the order the watcher added them, and an agent may have changed a file
//! since), then written atomically. A confirmation pill says how many entries went where; a failure, an
//! error pill. Items whose `ref.bib` doesn't read are left out, as `lib bib` leaves them, and some
//! formats have no place for everything: then it's the error pill too (it stays until closed), with the
//! count written, the first keys left out and the kinds of things lost and, under Details, every one;
//! the details pane shows an item's parse error when it's selected.

use super::backend::jobs::Job;
use super::reffile::lost_name;
use super::sidebar::collections;
use super::{Failed, annotations, errors, notice};
use crate::app::App;
use crate::files;
use crate::own_menu::{At, Item as MenuItem, Row, Rows};
use lanti_library::bibliography::{Exported, LeftOut, Which};
use lanti_library::collection::folder;
use lanti_library::export::Target;
use lanti_library::reffile::by_kind;
use lanti_library::{Project, Without, fsio, scan};
use reader_i18n::t;
use rune::Tx;
use std::path::PathBuf;

/// The button that opens the menu of formats, for the items selected.
pub(super) const BUTTON: &str = "library-export";

/// What is exported, kept as it was asked for: the dialog waits, and the selection may change.
pub(super) enum Scope {
    Project,
    /// The items in these folders.
    Items(Vec<PathBuf>),
    /// The collection at this path of the sidebar's.
    Collection(String),
}

pub(super) struct Written {
    path: PathBuf,
    entries: usize,
    /// The items left out: the key, and what is wrong where.
    left: Vec<(String, String)>,
    /// What the format has no place for: the kinds with how many times each, and every one.
    lost: Vec<(String, usize)>,
    values: Vec<String>,
    format: &'static str,
}

/// The file written, or why not.
pub(super) type Outcome = Result<Written, String>;

/// The command: the whole project's `.bib`.
pub fn start(s: &mut App, tx: &mut Tx) {
    ask(s, Scope::Project, Target::Bibtex, tx);
}

/// The menu of what can be exported to: every format, by [`pick`]'s ids.
pub(super) fn menu() -> MenuItem {
    MenuItem::new("export", t::export()).submenu(formats())
}

fn formats() -> Vec<Row> {
    Target::ALL.into_iter().fold(Rows::new(), |rows, f| rows.item(MenuItem::new(format!("export:{}", f.id()), format!("{}…", f.name())))).done()
}

/// Whether `picked` is one of [`menu`]'s rows, which it then does.
pub(super) fn pick(s: &mut App, picked: &str, scope: impl FnOnce(&App) -> Scope, tx: &mut Tx) -> bool {
    let Some(target) = picked.strip_prefix("export:").and_then(|id| Target::ALL.into_iter().find(|f| f.id() == id)) else { return false };
    let scope = scope(s);
    ask(s, scope, target, tx);
    true
}

/// The same menu under the button keyed [`BUTTON`].
pub(super) fn menu_under(s: &mut App) {
    crate::own_menu::open(s, t::export(), formats(), At::Under(BUTTON.into()), |s, picked, tx| {
        pick(s, picked, selection, tx);
    });
}

/// The items selected.
pub(super) fn selection(s: &App) -> Scope {
    Scope::Items(super::targets(s).into_iter().map(|i| i.dir.clone()).collect())
}

/// A save dialog in the project's folder, the file named after what is in it: the one item's key, the
/// collection, or the project.
fn ask(s: &mut App, scope: Scope, target: Target, tx: &mut Tx) {
    let Some(d) = &s.library.data else { return };
    let project = &d.lib.project;
    let of_collection = |path: &str| collections::parts(path).last().cloned();
    let name = match &scope {
        Scope::Items(dirs) if dirs.is_empty() => return,
        Scope::Items(dirs) if dirs.len() == 1 => dirs.first().map(|d| super::name_of(d)),
        Scope::Items(_) => s.library.pick.collection().and_then(of_collection),
        Scope::Collection(path) => of_collection(path),
        Scope::Project => None,
    };
    let name = name.unwrap_or_else(|| folder(&project.display_name()));
    let title = if whole_bib(&scope, target) { t::library_export_bib().trim_end_matches('…').trim_end().to_string() } else { t::library_export_as(target.name()) };
    let root = project.root.clone();
    let options = rune::FileDialogOptions { title, directory: Some(root.clone()), file_name: Some(format!("{name}.{}", target.extension())), ..Default::default() }.filter(target.name(), &[target.extension()]);
    files::ask_save(tx, options, move |s, to, _tx| write(s, root, scope, target, files::path_of(&to)));
}

/// "Export BibTeX…", which has words of its own.
fn whole_bib(scope: &Scope, target: Target) -> bool {
    matches!(scope, Scope::Project) && target == Target::Bibtex
}

fn write(s: &mut App, root: PathBuf, scope: Scope, target: Target, path: PathBuf) {
    let couldnt = if whole_bib(&scope, target) { t::library_couldnt_export_bib() } else { t::library_couldnt_export_items() };
    let job = Job::spawn("library-export", move || {
        // Never over a library attachment (spec 4.6), as every save the app makes.
        annotations::guard(&path).map_err(|e| e.to_string())?;
        let p = Project::open(&root, crate::brand::PROJECT_FILE).map_err(|e| errors::why(&e))?;
        let lib = scan::scan(&p);
        let picked;
        let which = match &scope {
            Scope::Project => Which::All,
            Scope::Items(dirs) => Which::Folders(dirs),
            Scope::Collection(c) => {
                picked = collections::parts(c);
                Which::In(&picked)
            }
        };
        let Exported { text, keys, left, lost } = lib.export(which, target, &Without::default()).map_err(|e| errors::why(&e))?;
        let left = left.into_iter().map(|(key, why)| {
            let why = match why {
                LeftOut::Unread(why) => why,
                // Their links lead nowhere.
                LeftOut::Elsewhere => format!("{key}: {}", t::library_broken_links_about()),
            };
            (key, why)
        });
        let left = left.collect();
        fsio::save(&path, text.as_bytes()).map_err(|e| errors::why(&e))?;
        let values = lost.iter().map(|l| {
            let key = l.record.and_then(|i| keys.get(i)).map_or("", String::as_str);
            let became = l.loss.became.as_deref().map_or_default(|b| format!(" ({})", t::library_file_lost_became(b)));
            format!("{key}: {}: {}{became}", lost_name(&l.loss.kind), l.loss.value)
        });
        Ok(Written { path, entries: keys.len(), left, values: values.collect(), lost: by_kind(&lost).into_iter().map(|(f, n)| (lost_name(f), n)).collect(), format: target.name() })
    });
    s.library.backend.exporting.borrow_mut().add(s.library.me, couldnt, job);
}

/// The answer: the confirmation, or the error pill.
pub fn poll(s: &mut App) -> bool {
    let backend = &s.library.backend;
    let Some((title, r)) = backend.exporting.borrow_mut().poll(s.library.me, &backend.windows) else { return false };
    match r.unwrap_or_else(|e| Err(errors::why(&e))) {
        Ok(w) => {
            let done = t::library_exported_bib(w.entries as u64, super::name_of(&w.path));
            if w.left.is_empty() && w.lost.is_empty() {
                notice::show(s, done, None);
            } else {
                // Not a plain success: it stays until closed, and names what's missing.
                let mut words = vec![done];
                if !w.left.is_empty() {
                    let keys: Vec<String> = w.left.iter().map(|(k, _)| k.clone()).collect();
                    words.push(t::library_bib_left_out(keys.len() as u64, notice::some_of(&keys)));
                }
                if !w.lost.is_empty() {
                    words.push(t::library_format_lost(w.format, notice::some_of(&notice::counted(&w.lost))));
                }
                tracing::warn!("exported the bibliography without {} items, and {} kinds of fields", w.left.len(), w.lost.len());
                let details = w.left.into_iter().map(|(_, why)| why).chain(w.values).collect::<Vec<_>>().join("\n");
                s.library.failed = Some(Failed { title: notice::sentences(&words), details: Some(details), shown: false });
            }
        }
        Err(why) => {
            tracing::warn!("couldn't export the bibliography: {why}");
            s.library.backend.refuse();
            s.library.failed = Some(Failed { title: title.to_string(), details: Some(why), shown: false });
        }
    }
    true
}
