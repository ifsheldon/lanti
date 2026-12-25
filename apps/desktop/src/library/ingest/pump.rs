//! What the queue finished, into the tables and on its way to the window it was added in.

use crate::library::back::{Back, News};
use super::queue::{Done, Job, no_collection};
use lanti_library::ingest::AddError;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// How often what the worker finished is taken in, while more is coming: each time the table is
/// sorted and filtered again, which for every paper of a long file was all the app did.
const TAKEN_IN: Duration = Duration::from_millis(100);

impl Back {
    /// What the worker finished: rows replaced by items, and what came of each on its way to the
    /// window that added it. How long until the next are taken in, when some wait.
    pub(in crate::library) fn pump_ingest(&self) -> Option<Duration> {
        let sorted = self.ingest.borrow_mut().take_sorted();
        if !sorted.is_empty() {
            self.redraw();
        }
        for (window, left) in sorted {
            self.tell(window, News::Left(Box::new(left)));
        }
        let results = {
            let mut q = self.ingest.borrow_mut();
            let mut sh = q.shared.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            if sh.results.is_empty() {
                return None;
            }
            // The last of them are taken in at once.
            if let Some(due) = q.taken.and_then(|at| TAKEN_IN.checked_sub(at.elapsed())).filter(|d| !d.is_zero() && sh.results.len() < q.rows.len()) {
                return Some(due);
            }
            // What isn't there may be on its way elsewhere: known once the moves have landed.
            let moving = self.moves.borrow().busy();
            let (wait, results): (Vec<Done>, Vec<Done>) = std::mem::take(&mut sh.results).into_iter().partition(|d| moving && d.nowhere());
            sh.results = wait;
            drop(sh);
            q.taken = Some(rune::time::Instant::now());
            results
        };
        // Items added, put into their tables together after the loop: one collection tree for
        // what came in this frame, not one each. A new item comes as ingest wrote it.
        let mut fresh: BTreeMap<PathBuf, Vec<(PathBuf, Option<lanti_library::Item>)>> = BTreeMap::new();
        let mut done: Vec<Done> = Vec::new();
        for mut d in results {
            // Tried where its collection or item was, which is elsewhere now.
            if d.job.followed && matches!(d.result, Err(AddError::Failed(_))) {
                self.ingest.borrow().retry(d.job);
                continue;
            }
            if let Ok(a) = &mut d.result {
                // The BibTeX as fetched, for the update check to come (spec 7.3, 8), in its project.
                if let Some(bib) = &a.fetched {
                    crate::library::remember::fetched(self, &d.job.root, &a.key, bib);
                }
                fresh.entry(d.job.root.clone()).or_default().push((a.dir.clone(), a.item.take()));
                // Its collection was deleted meanwhile, and takes it along to the trash.
                if self.trash.borrow().hides_collection(&d.job.root, &d.job.opts.collection.to_string()) {
                    d.result = Err(AddError::Failed(no_collection(&d.job.root, &d.job.opts.collection)));
                }
            }
            self.ingest.borrow_mut().finished(d.job.id);
            done.push(d);
        }
        for (root, items) in fresh {
            self.put(&root, items);
        }
        for d in done {
            self.tell(d.job.window, News::Added(Box::new(d)));
        }
        self.redraw();
        None
    }

    /// The items in `dirs` have gone to the trash, or couldn't: what was added again meanwhile is
    /// now.
    pub(in crate::library) fn after_trash(&self, dirs: &[PathBuf]) {
        let jobs: Vec<Job> = self.ingest.borrow_mut().after_trash.extract_if(.., |(dir, _)| dirs.contains(dir)).map(|(_, j)| j).collect();
        for j in jobs {
            self.tell(j.window, News::Again(Box::new(j)));
        }
    }

    /// Items added, into the table of their project where it shows: a new one's row made from the
    /// item as ingest wrote it (`Added::item`), without reading its folder again on this thread;
    /// the rest (a PDF put into an item) read from their folders. In the order they came.
    fn put(&self, root: &Path, fresh: Vec<(PathBuf, Option<lanti_library::Item>)>) {
        let Some(d) = self.data(root) else {
            // Being read for the first time: these again when it lands, as it may have passed
            // their folders already.
            self.apply(root, fresh.into_iter().map(|(dir, _)| (dir, None)).collect());
            return;
        };
        let unread: Vec<PathBuf> = fresh.iter().filter(|(_, it)| it.is_none()).map(|(dir, _)| dir.clone()).collect();
        let mut read = if unread.is_empty() { Vec::new() } else { lanti_library::index::read_items(&d.lib.project, &unread) }.into_iter();
        // Let go of before the change, which is made in place then.
        drop(d);
        let items: Vec<lanti_library::index::ReadItem> = fresh
            .into_iter()
            .filter_map(|(dir, it)| match it {
                Some(it) => {
                    let row = lanti_library::listing::listing(&it);
                    Some((dir, Some((it, row))))
                }
                None => read.next(),
            })
            .collect();
        self.apply(root, items);
    }
}
