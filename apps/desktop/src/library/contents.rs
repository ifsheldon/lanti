//! What the items open in the table hold, and the one in the details pane
//! (`lanti_library::contents`): read on a thread, again whenever the project's items are others, and
//! let go of once nobody looks.

use super::State;
use super::backend::jobs::Job;
use crate::app::App;
use lanti_library::{Contents, Item};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

#[derive(Default)]
pub struct Cache {
    /// By the item's folder, with the items' revision it was read at. The one read before shows
    /// until the next is in, and stays the same when nothing in it changed.
    read: BTreeMap<PathBuf, (u64, Rc<Contents>)>,
    reading: Option<Reading>,
}

struct Reading {
    rev: u64,
    dirs: Vec<PathBuf>,
    job: Job<Vec<Contents>>,
}

impl Cache {
    pub fn of(&self, dir: &Path) -> Option<&Rc<Contents>> {
        self.read.get(dir).map(|(_, c)| c)
    }

    /// Items that are elsewhere now, by where they are.
    pub fn follow(&mut self, now: impl Fn(&Path) -> Option<PathBuf>) {
        self.read = std::mem::take(&mut self.read).into_iter().map(|(dir, c)| (now(&dir).unwrap_or(dir), c)).collect();
    }

    /// Some is being read (`--settle` waits for it).
    pub fn busy(&self) -> bool {
        self.reading.is_some()
    }

    /// What was read, put in place: whether any of it is other than it was.
    fn land(&mut self) -> bool {
        let Some(answer) = self.reading.as_ref().and_then(|r| r.job.poll()) else { return false };
        let Some(Reading { rev, dirs, .. }) = self.reading.take() else { return false };
        // Not read at all: nothing below them, rather than asked for again without end.
        let read = answer.unwrap_or_else(|_| dirs.iter().map(|_| Contents::default()).collect());
        let mut changed = false;
        for (dir, now) in dirs.into_iter().zip(read) {
            let same = self.of(&dir).filter(|c| ***c == now).cloned();
            changed |= same.is_none();
            self.read.insert(dir, (rev, same.unwrap_or_else(|| Rc::new(now))));
        }
        changed
    }
}

/// Once a frame: what was read taken in, and what is missing asked for. True when the view changed.
pub fn poll(s: &mut App) -> bool {
    let st = &mut s.library;
    let changed = st.contents.land();
    if changed {
        st.lay_below();
    }
    ask(st);
    changed
}

/// What is looked at and isn't read as the items are now: the open ones, and the one in the details.
fn ask(st: &mut State) {
    let selected = st.selected_item().map(|i| i.dir.clone());
    let State { data: Some(d), tree, contents: Cache { read, reading }, data_rev: rev, .. } = st else { return };
    let wanted: BTreeSet<&PathBuf> = tree.open(&d.lib.project.root).chain(&selected).collect();
    read.retain(|dir, _| wanted.contains(dir));
    if reading.is_some() {
        return;
    }
    let old = |dir: &&PathBuf| read.get(*dir).is_none_or(|(at, _)| at != rev);
    let items: Vec<Item> = wanted.into_iter().filter(old).filter_map(|dir| d.at(dir)).map(|i| d.lib.items[i].clone()).collect();
    if !items.is_empty() {
        let dirs = items.iter().map(|i| i.dir.clone()).collect();
        *reading = Some(Reading { rev: *rev, dirs, job: Job::spawn("library-contents", move || items.iter().map(Contents::read).collect()) });
    }
}
