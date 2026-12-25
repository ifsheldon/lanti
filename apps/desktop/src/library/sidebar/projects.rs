//! The projects the app knows (the registry, spec 2 and 8): reading it, switching between them,
//! the switcher's menu, and choosing a folder to add as a project.

use crate::library::backend::jobs::Job;
use crate::library::backend::{Known, trash};
use crate::library::errors::{self, why, why_at};
use crate::library::{Failed, Load, export, ingest, save_prefs, show};
use crate::app::App;
use lanti_library::guard;
use lanti_library::registry::{KnownProject, Registry};
use rune::Tx;
use std::path::{Path, PathBuf};

pub fn registry_path() -> Option<PathBuf> {
    Registry::path(crate::brand::BUNDLE_ID)
}

/// The registry as it is on disk: the projects, global first.
pub fn read_registry() -> Known {
    let reg = registry_path().map(|p| Registry::load(&p));
    let (mut projects, global, unread) = match reg {
        Some(Ok(r)) => (r.projects(), r.global(), false),
        Some(Err(e)) => {
            tracing::warn!("the project registry doesn't read: {e}");
            (Vec::new(), None, true)
        }
        None => (Vec::new(), None, false),
    };
    if let Some(g) = &global {
        if let Some(i) = projects.iter().position(|p| &p.path == g) {
            let p = projects.remove(i);
            projects.insert(0, p);
        } else {
            projects.insert(0, KnownProject { path: g.clone(), name: None });
        }
    }
    Known { projects, global, unread }
}

/// The project at `path` becomes the current one.
pub fn switch(s: &mut App, path: PathBuf) {
    if s.library.current.as_ref() == Some(&path) && !matches!(s.library.load, Load::Failed { .. } | Load::Missing(_)) {
        return;
    }
    // What was put in the trash goes now; what's being added goes on being added there.
    trash::flush(s);
    ingest::switched(s);
    // A notice about the project left (a duplicate's Add anyway) goes with it.
    s.library.notice = None;
    s.library.open(path);
    ingest::arrived(s);
    save_prefs(s);
}

/// The project switcher's menu: the projects, then adding one.
pub fn project_menu(s: &mut App, _tx: &mut Tx) {
    use crate::own_menu::{At, Item as MenuItem, Rows};
    let st = &s.library;
    let mut rows = Rows::new();
    for (i, p) in st.projects.iter().enumerate() {
        let name = project_name(p);
        let mut it = MenuItem::new(format!("p{i}"), name).checked(st.current.as_ref() == Some(&p.path));
        if st.global.as_ref() == Some(&p.path) {
            it = it.description(reader_i18n::t::library_global_project());
        }
        rows = rows.item(it);
    }
    let rows = rows.group().item(MenuItem::new("add", reader_i18n::t::library_add_project()).icon(&rune_theme_opencode::icons::FOLDER_ADD_LEFT)).item_if(crate::library::ON_DISK && st.data.is_some(), MenuItem::new("folder", reader_i18n::t::library_import_folder()).icon(&rune_theme_opencode::icons::FOLDER)).item_if(crate::library::ON_DISK && st.data.is_some(), MenuItem::new("zotero", reader_i18n::t::library_import_zotero()).icon(&rune_theme_opencode::icons::ARROW_DOWN_TO_LINE)).item_if(st.data.is_some(), MenuItem::new("export", reader_i18n::t::library_export_bib())).done();
    let paths: Vec<PathBuf> = st.projects.iter().map(|p| p.path.clone()).collect();
    crate::own_menu::open(s, reader_i18n::t::library_switch_project(), rows, At::Under("library-projects".into()), move |s, picked, tx| {
        if picked == "add" {
            choose_folder(s, tx, false);
        } else if picked == "folder" {
            crate::library::import_folder(s, tx);
        } else if picked == "zotero" {
            crate::library::import_zotero(s, tx);
        } else if picked == "export" {
            export::start(s, tx);
        } else if let Some(p) = picked.strip_prefix('p').and_then(|n| n.parse::<usize>().ok()).and_then(|i| paths.get(i)) {
            switch(s, p.clone());
        }
    });
}

/// How the switcher names a project: the registry's name, the marker's, else the folder's.
pub fn project_name(p: &KnownProject) -> String {
    p.name.clone().unwrap_or_else(|| crate::library::name_of(&p.path))
}

/// The project this window shows.
pub fn shown(s: &App) -> Option<PathBuf> {
    s.library.current.clone()
}

/// Whether the registry still has the project at `root`.
pub fn knows(s: &App, root: &Path) -> bool {
    s.library.projects.iter().any(|p| p.path == root)
}

/// A window being made starts with the project at `root`, not the one it would.
pub fn open(s: &mut App, root: PathBuf) {
    if s.library.current.as_ref() != Some(&root) {
        s.library.open(root);
    }
}

pub fn can_switch(s: &App) -> bool {
    !s.library.projects.is_empty()
}

/// The switcher's command: its menu, under the switcher.
pub fn switch_project(s: &mut App, tx: &mut Tx) {
    show(s);
    project_menu(s, tx);
}

/// Choose a folder: a project already (its marker there) is added; any other folder becomes one
/// (`lib init`'s plan). The first project, or `global`, becomes the global one.
pub fn choose_folder(_s: &mut App, tx: &mut Tx, global: bool) {
    let options = rune::FileDialogOptions { title: reader_i18n::t::library_choose_folder_title().into(), ..Default::default() };
    crate::files::ask_folder(tx, options, move |s, dir, _tx| add(s, &dir, global));
}

/// A folder that is a project now, or why it can't be one.
pub type Added = Result<PathBuf, String>;

/// `dir` as a project, and the library shows it; why not when it can't be one.
pub fn add(s: &mut App, dir: &Path, global: bool) {
    let dir = std::path::absolute(dir).unwrap_or_else(|_| dir.to_path_buf());
    let job = Job::spawn("library-project", move || match use_folder(&dir, global, false) {
        Ok(()) => Ok(dir),
        Err(e) => Err(Refused::new(&e, &dir).map_or_else(|| why_at(&e), |r| r.words)),
    });
    s.library.backend.adding.borrow_mut().add(s.library.me, reader_i18n::t::library_couldnt_add_project(), job);
}

pub fn poll(s: &mut App) -> bool {
    let backend = &s.library.backend;
    let Some((title, r)) = backend.adding.borrow_mut().poll(s.library.me, &backend.windows) else { return false };
    match r.unwrap_or_else(|e| Err(why(&e))) {
        Ok(dir) => added(s, dir),
        Err(why) => {
            backend.refuse();
            s.library.failed = Some(Failed { title: title.to_string(), details: Some(why), shown: false });
        }
    }
    true
}

/// The registry has the project at `dir` now: the library shows it.
pub fn added(s: &mut App, dir: PathBuf) {
    s.library.backend.read_registry();
    s.library.take_projects();
    switch(s, dir);
}

/// The system doesn't let the app at a project's folder, in words that say what to do about it.
pub struct Refused {
    pub words: String,
    /// The person can allow it in System Settings (macOS): offer the way there.
    pub settings: bool,
}

impl Refused {
    /// `None` when `e` is something else, or about a file that isn't in `dir` (the registry's).
    pub fn new(e: &lanti_library::Error, dir: &Path) -> Option<Refused> {
        if !e.is_denied() || errors::in_use(e) || !e.path.as_ref().is_some_and(|p| p.starts_with(dir)) {
            return None;
        }
        let app = crate::i18n::display_name();
        let settings = e.is_privacy();
        let words = if settings { reader_i18n::t::library_refused_privacy(app) } else { reader_i18n::t::library_refused(app) };
        Some(Refused { words, settings })
    }
}

/// Take `dir` as a project, making one there unless it is one, and add it to the registry: as
/// the global project when asked, or when it's the first. One that is there must open: a folder
/// the system keeps the app out of is refused here, where another can be chosen. `anew`: a damaged
/// registry, which the person was told of, is put aside for a new one; else it is refused.
pub fn use_folder(dir: &Path, global: bool, anew: bool) -> lanti_library::Result<()> {
    let marker = crate::brand::PROJECT_FILE;
    // The registry first: one that can't be read leaves the folder as it was.
    let path = registry_path().ok_or_else(|| lanti_library::Error::new("io", "no config folder"))?;
    let damaged = match Registry::load(&path) {
        Err(e) if anew && is_damaged(&e) => true,
        read => read.map(|_| false)?,
    };
    if dir.join(marker).is_file() {
        lanti_library::project::Project::open(dir, marker)?;
    } else {
        lanti_library::project::plan_init(dir, marker, &lanti_library::project::InitOptions::default())?.apply()?;
    }
    if damaged {
        put_aside(&path)?;
    }
    Registry::change(&path, |reg| if global || reg.global().is_none() { reg.set_global(dir) } else { reg.add(dir, None).map(drop) })
}

/// What is in the registry is no list of projects; not one the system keeps the app out of.
fn is_damaged(e: &lanti_library::Error) -> bool {
    matches!(e.code, "invalid_registry" | "unparseable")
}

/// The damaged registry at `path` moved to a name beside it that is free: what can still be read in
/// it by eye is the only record of the other projects.
fn put_aside(path: &Path) -> lanti_library::Result<()> {
    let _held = guard::beside(path)?;
    // Mended since, or put aside by another process.
    if !Registry::load(path).is_err_and(|e| is_damaged(&e)) {
        return Ok(());
    }
    let named = |n: u32| path.with_extension(if n == 0 { "toml.bad".to_string() } else { format!("toml.bad{n}") });
    let Some(to) = (0..).map(named).find(|p| p.symlink_metadata().is_err()) else { return Ok(()) };
    std::fs::rename(path, &to).map_err(|e| lanti_library::Error::io(path, e))?;
    tracing::warn!("the damaged project registry is kept at {}", to.display());
    Ok(())
}
