//! Items and collections that are elsewhere now: renamed, moved or taken to another project, in
//! this window, in another, or from outside the app. Whatever remembers one by its folder, its key
//! or its name is told here, all in one go, so none is left acting on a place that is another
//! paper's by then: the back end's own ([`Back::went`]), then each window's ([`take`]). What is
//! added to the state and remembers one is added here too.

use super::back::{Back, News};
use super::fields::moved_to;
use super::{Pick, annotations, collections, reffile};
use crate::app::App;
use lanti_library::transfer::What;
use lanti_library::whereabouts::Elsewhere;
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// What is elsewhere, and where.
#[derive(Default)]
pub struct Went {
    /// Items' folders, then collections' whole (from, to).
    pub folders: Vec<(PathBuf, PathBuf)>,
    /// Of the one item whose key it is about: its files that were named by it (from, to).
    pub files: Vec<(String, String)>,
    /// What each is called now, in its project: the items with another key or in another project,
    /// and the collections.
    pub names: Vec<((PathBuf, What), (PathBuf, What))>,
}

impl Went {
    /// Seen from outside, in the project at `root`, whose reference directories are `refs`.
    pub(super) fn outside(root: &Path, refs: &[(String, PathBuf)], e: Elsewhere) -> Went {
        let mut w = Went::default();
        for (from, to) in e.items {
            if from.key != to.key {
                w.names.push(((root.to_path_buf(), What::Item(from.key)), (root.to_path_buf(), What::Item(to.key))));
            }
            w.folders.push((from.dir, to.dir));
        }
        for (from, to) in e.collections {
            let at = |refs: &Path, c: &[String]| refs.join(c.iter().collect::<PathBuf>());
            w.folders.extend(refs.iter().map(|(_, r)| (at(r, &from), at(r, &to))));
            w.names.push(((root.to_path_buf(), What::Collection(from)), (root.to_path_buf(), What::Collection(to))));
        }
        w
    }

    /// Where the folder or file at `path` is now; none: where it was.
    pub(super) fn path(&self, path: &Path) -> Option<PathBuf> {
        self.folders.iter().find_map(|(from, to)| {
            let name = path.strip_prefix(from).ok().and_then(|rest| self.files.iter().find(|(f, _)| rest.as_os_str() == f.as_str()));
            name.map_or_else(|| moved_to(path, from, to), |(_, now)| Some(to.join(now)))
        })
    }

    /// What `what` of the project at `root` is now, and in which project; none: what it was.
    pub(super) fn what(&self, root: &Path, what: &What) -> Option<(&Path, What)> {
        self.names.iter().filter(|((at, _), _)| at == root).find_map(|((_, from), (there, to))| {
            let now = match (what, from, to) {
                (What::Item(key), What::Item(from), to) if key == from => to.clone(),
                (What::Collection(c), What::Collection(from), What::Collection(to)) => What::Collection(to.iter().chain(c.strip_prefix(from.as_slice())?).cloned().collect()),
                _ => return None,
            };
            Some((there.as_path(), now))
        })
    }

    /// `path` goes where it is now.
    pub(super) fn follow(&self, path: &mut PathBuf) {
        if let Some(now) = self.path(path) {
            *path = now;
        }
    }

    /// The collection `c` of the project at `root`, by its name now while it is in that project.
    pub(super) fn follow_collection(&self, root: &Path, c: &mut Vec<String>) {
        if let Some((there, What::Collection(now))) = self.what(root, &What::Collection(c.clone()))
            && there == root
        {
            *c = now;
        }
    }

    /// The same, as the sidebar has it (`a/b`).
    pub(super) fn follow_name(&self, root: &Path, c: &mut String) {
        let mut parts = collections::parts(c);
        self.follow_collection(root, &mut parts);
        *c = parts.join("/");
    }

    /// Items and collections of the project at `root`, and the collection they are taken `from`,
    /// by their names now. They are of one project: when all went to another, that is theirs; when
    /// only some did, those are not found any more, which is then said.
    pub(super) fn follow_taken(&self, root: &mut PathBuf, what: &mut [What], from: &mut Option<Vec<String>>) {
        let now: Vec<(PathBuf, What)> = what.iter().map(|w| self.what(root, w).map_or_else(|| (root.clone(), w.clone()), |(there, w)| (there.to_path_buf(), w))).collect();
        if let Some(there) = now.first().map(|(there, _)| there.clone()).filter(|there| now.iter().all(|(r, _)| r == there)) {
            // Where they were is what that project calls it, if it went along.
            let out_of = from.as_ref().map(|c| What::Collection(c.clone()));
            let now = out_of.as_ref().and_then(|c| self.what(root, c)).or_else(|| Some((root.as_path(), out_of.clone()?)));
            *from = now.filter(|(at, _)| *at == there).and_then(|(_, c)| if let What::Collection(c) = c { Some(c) } else { None });
            *root = there;
        }
        for (w, (there, now)) in what.iter_mut().zip(now) {
            if there == *root {
                *w = now;
            }
        }
    }
}

impl Back {
    /// All that remembers those of `w` by their places goes on with them where they are now.
    pub(super) fn went(&self, w: Went) {
        if w.folders.is_empty() && w.names.is_empty() {
            return;
        }
        {
            let mut trash = self.trash.borrow_mut();
            trash.went(&w.folders);
            for ((root, from), (there, to)) in &w.names {
                if let (What::Collection(from), What::Collection(to)) = (from, to)
                    && root == there
                {
                    trash.collection_went(root, &from.join("/"), &to.join("/"));
                }
            }
        }
        self.ingest.borrow_mut().went(&w);
        self.clip.borrow_mut().went(&w);
        self.completing.borrow_mut().went(&w);
        self.moves.borrow_mut().went(&w);
        self.remember.borrow_mut().went(&w);
        #[cfg(feature = "ocr-native")]
        super::ocr::went(&w);
        // What a window hasn't heard yet is of before.
        self.each_news(|n| match n {
            News::Added(d) => d.went(&w),
            News::Left(l) => l.went(&w),
            News::Again(job) => {
                job.went(&w);
            }
            News::Notice(_, Some(action)) => action.went(&w),
            News::Failed(_) | News::Notice(_, None) | News::Keyed(..) | News::Named(..) | News::Went(_) | News::Trashed(_) => {}
        });
        let w = Rc::new(w);
        self.tell_others(None, || News::Went(Rc::clone(&w)));
    }
}

/// The same in this window: what shows them, what is typed in them, what it is to do with them.
pub(super) fn take(s: &mut App, w: &Went) {
    let st = &mut s.library;
    st.edits.went(w);
    st.blank.went(w);
    st.ingest.went(st.current.as_deref(), w);
    st.exchange.went(w);
    if let Some(dir) = &mut st.all_authors {
        w.follow(dir);
    }
    if let Some(i) = &mut st.folder {
        i.went(w);
    }
    // The papers of another project may be on the shelf.
    st.shelf.stale = true;
    if let Some(e) = &mut st.explaining {
        e.went(w);
    }
    if let Some(n) = &mut st.notice {
        n.went(w);
    }
    if let Some((_, dir)) = &mut st.reveal_after {
        w.follow(dir);
    }
    if let Some(root) = st.current.clone() {
        // The rows are filtered again when the project is read: until then they are the ones that
        // were in it under its old name.
        if let Pick::Collection(c) = &mut st.pick {
            w.follow_name(&root, c);
        }
        st.folded = std::mem::take(&mut st.folded).into_iter().map(|mut f| (w.follow_name(&root, &mut f), f).1).collect();
        let c = &mut st.collections;
        for name in c.focused.iter_mut().chain(c.naming.iter_mut().flat_map(|n| n.old.iter_mut().chain([&mut n.parent]))) {
            w.follow_name(&root, name);
        }
    }
    reffile::went(s, w);
    annotations::went(s, w);
}
