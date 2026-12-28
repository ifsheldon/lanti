//! Items merged into one (spec 3.4; `lanti_library::combine` does it, on the thread of `moves`). It
//! is done at the press, and the originals are out of sight, whole, until its Undo's time is up:
//! then they go to the trash, on a thread, as a Delete's do (`trash`). Taken back, all is as it was.

use super::jobs::Job;
use super::moved::Moved;
use super::trash::words;
use super::undo::Done;
use super::{Backend, News, remember};
use crate::library::errors::why;
use crate::windows::Id;
use lanti_library::combine::{self, Choice, Finished, MainPdf, Merged, Source};
use lanti_library::link::Unlinked;
use lanti_library::transfer::What;
use lanti_library::tree::Move;
use lanti_library::{Error, Project};
use reader_i18n::t;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Items to be merged, as they were when the person chose from them.
#[derive(Clone)]
pub struct Merge {
    pub root: PathBuf,
    pub sources: Arc<[Source]>,
    pub choice: Choice,
}

/// Items merged, to be undone or made final.
#[derive(Clone)]
pub struct One {
    pub merged: Merged,
    /// The originals' PDFs, and the hash of the one's: how far they were read.
    read: Vec<MainPdf>,
    pdf: Option<String>,
    /// What the reading status of its PDF was, when that is another now.
    status: Option<(String, remember::Status)>,
}

/// One whose originals are on their way to the trash.
pub struct Finishing {
    pub window: Id,
    one: Box<One>,
    /// Their folders, there again for a moment.
    pub passing: Vec<PathBuf>,
    pub job: Job<Result<Finished, Error>>,
}

impl Merge {
    /// On the thread.
    pub fn run(&self) -> Result<Box<One>, Error> {
        let project = Project::open(&self.root, crate::brand::PROJECT_FILE)?;
        let plan = combine::plan(&project, &self.sources, &self.choice)?;
        let merged = plan.apply()?;
        Ok(Box::new(One { merged, read: plan.read, pdf: plan.pdf, status: None }))
    }
}

impl One {
    fn words(&self) -> String {
        t::library_merged(self.merged.keys().count() as u64, &self.merged.key)
    }

    /// The folders of the originals, and its own.
    fn dirs(&self) -> Vec<PathBuf> {
        self.merged.places().map(Path::to_path_buf).chain([self.merged.dir.clone()]).collect()
    }
}

impl Finishing {
    /// The originals of `one` to the trash.
    pub fn start(window: Id, one: Box<One>) -> Finishing {
        let merged = one.merged.clone();
        let job = Job::spawn("library-trash", move || merged.finish(&lanti_trash::Trash));
        Finishing { window, passing: one.merged.passing(), one, job }
    }
}

impl Backend {
    /// Merged, or not: said in the window, the originals gone from the tables and the one there.
    pub(super) fn merged(&self, to: Id, m: &Merge, r: Result<Box<One>, Error>) {
        let root = m.root.as_path();
        let done = r.map(|mut one| {
            self.own(one.dirs());
            let dir = one.merged.dir.clone();
            let name = |key: &str| (root.to_path_buf(), What::Item(key.to_string()));
            let moved = Moved { folders: one.merged.moved(), names: one.merged.keys().map(|k| Move { from: name(k), to: name(&one.merged.key) }).collect(), ..Moved::default() };
            self.unlinked(to, &one.merged.unlinked);
            if let Some(pdf) = one.pdf.take() {
                one.status = remember::read_as_far(self, root, &one.read, &pdf).map(|was| (pdf, was));
            }
            let (words, dirs) = (one.words(), one.dirs());
            // Before what moved is told: what could be undone before stays about the originals.
            self.undo.borrow_mut().push(to, Done::Merge(one), words);
            self.moved(moved);
            self.reload(root, &dirs);
            dir
        });
        self.tell(to, News::Merged(Arc::clone(&m.sources), done));
    }

    /// Taken back, or not: then it can be tried again.
    pub(super) fn unmerged(&self, to: Id, one: &One, r: Result<Vec<Unlinked>, Error>) {
        match r {
            Ok(left) => {
                self.unlinked(to, &left);
                self.apart(one);
            }
            Err(e) => {
                self.fail(to, t::library_couldnt_unmerge().to_string(), why(&e));
                self.undo.borrow_mut().push(to, Done::Merge(Box::new(one.clone())), one.words());
            }
        }
    }

    /// The originals are items again, and the one isn't.
    fn apart(&self, one: &One) {
        let (m, root) = (&one.merged, one.merged.root());
        self.own(one.dirs());
        if let Some((pdf, was)) = &one.status {
            remember::put_status(self, pdf, *was);
        }
        let name = |key: &str| (root.to_path_buf(), What::Item(key.to_string()));
        let names = if m.keys().any(|k| k == m.key) { Vec::new() } else { vec![Move { from: name(&m.key), to: name(m.base()) }] };
        self.moved(Moved { folders: m.moved_back(), names, ..Moved::default() });
        self.reload(root, &one.dirs());
    }

    /// The trash's answer for one merge.
    pub(super) fn finished(&self, f: Finishing, went: Result<Finished, Error>) {
        let refused = match went {
            Ok(done) => {
                remember::keep(self, done.kept);
                let refused: Vec<(String, PathBuf, Error)> = done.originals.into_iter().filter_map(|o| Some((o.key, o.dir, o.went.err()?))).collect();
                // Beside the one again.
                self.reload(f.one.merged.root(), &refused.iter().map(|(_, dir, _)| dir.clone()).collect::<Vec<_>>());
                refused
            }
            Err(e) => {
                self.apart(&f.one);
                f.one.merged.keys().zip(f.one.merged.places()).map(|(key, dir)| (key.to_string(), dir.to_path_buf(), e.clone())).collect()
            }
        };
        if let Some((first, ..)) = refused.first() {
            self.fail(f.window, words::couldnt(first), refused.iter().map(|(key, _, e)| format!("{key}: {}", why(e))).collect::<Vec<_>>().join("\n"));
        }
        self.redraw();
    }
}
