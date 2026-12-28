//! Items and collections that are elsewhere now: renamed, moved or taken to another project, in
//! this window, in another, or from outside the app. Whatever remembers one by its folder, its key
//! or its name is told here, all in one go, so none is left acting on a place that is another
//! paper's by then: the back end's own ([`Backend::moved`]), then each window's ([`take`]). What is
//! added to the state and remembers one is added here too.

use crate::library::sidebar::collections;
use crate::library::{Pick, annotations, reffile};
use super::{Backend, News};
use crate::app::App;
use lanti_library::Collection;
use lanti_library::combine::Merged;
use lanti_library::transfer::What;
use lanti_library::tree::{Move, Moves};
use lanti_library::whereabouts::Elsewhere;
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// An item or a collection of the project at the root.
pub type Named = (PathBuf, What);

/// What is elsewhere, and where.
#[derive(Clone, Default)]
pub struct Moved {
    /// Items' folders, then collections' whole.
    pub folders: Vec<Move>,
    /// Of the one item whose key it is about: its files that were named by it.
    pub files: Vec<Move<String>>,
    /// What each is called now, in its project: the items with another key or in another project,
    /// and the collections.
    pub names: Vec<Move<Named>>,
    /// Tags with another name, in the project at the root.
    pub tags: Vec<(PathBuf, Move<String>)>,
}

impl Moved {
    /// Seen from outside, in the project at `root`, whose reference directories are `refs`.
    pub fn outside(root: &Path, refs: &[(String, PathBuf)], e: Elsewhere) -> Moved {
        let mut w = Moved::default();
        for Move { from, to } in e.items {
            if from.key != to.key {
                w.names.push(Move { from: (root.to_path_buf(), What::Item(from.key)), to: (root.to_path_buf(), What::Item(to.key)) });
            }
            w.folders.push(Move { from: from.dir, to: to.dir });
        }
        for Move { from, to } in e.collections {
            let at = |refs: &Path, c: &[String]| refs.join(c.iter().collect::<PathBuf>());
            w.folders.extend(refs.iter().map(|(_, r)| Move { from: at(r, &from), to: at(r, &to) }));
            w.names.push(Move { from: (root.to_path_buf(), What::Collection(from)), to: (root.to_path_buf(), What::Collection(to)) });
        }
        w
    }

    /// The same but for what is said of the originals of `one`: they are the one now.
    pub fn without(&self, one: &Merged) -> Moved {
        let mut left = self.clone();
        let (places, keys): (Vec<&Path>, Vec<&str>) = (one.places().collect(), one.keys().collect());
        left.folders.retain(|m| !places.iter().any(|p| m.from.starts_with(p)));
        left.names.retain(|Move { from: (root, what), .. }| !(root == one.root() && matches!(what, What::Item(k) if keys.contains(&k.as_str()))));
        left
    }

    /// The key of an item of the project at `root`, as it is there now.
    pub fn follow_key(&self, root: &Path, key: &mut String) {
        if let Some((_, What::Item(now))) = self.what(root, &What::Item(key.clone())) {
            *key = now;
        }
    }

    /// Where the folder or file at `path` is now; none: where it was.
    pub fn path(&self, path: &Path) -> Option<PathBuf> {
        let named = |folder: &Move| {
            let rest = path.strip_prefix(&folder.from).ok()?;
            self.files.iter().find(|f| rest.as_os_str() == f.from.as_str()).map(|f| folder.to.join(&f.to))
        };
        self.folders.iter().find_map(named).or_else(|| Moves::of(&self.folders).follow(path))
    }

    /// What `what` of the project at `root` is now, and in which project; none: what it was.
    pub fn what(&self, root: &Path, what: &What) -> Option<(&Path, What)> {
        self.names.iter().filter(|m| m.from.0 == root).find_map(|Move { from: (_, from), to: (there, to) }| {
            let now = match (what, from, to) {
                (What::Item(key), What::Item(from), to) if key == from => to.clone(),
                (What::Collection(c), What::Collection(from), What::Collection(to)) => What::Collection(c.moved(from, to)?),
                _ => return None,
            };
            Some((there.as_path(), now))
        })
    }

    /// `path` goes where it is now.
    pub fn follow(&self, path: &mut PathBuf) {
        if let Some(now) = self.path(path) {
            *path = now;
        }
    }

    /// The collection `c` of the project at `root`, by its name now while it is in that project.
    pub fn follow_collection(&self, root: &Path, c: &mut Collection) {
        if let Some((there, What::Collection(now))) = self.what(root, &What::Collection(c.clone()))
            && there == root
        {
            *c = now;
        }
    }

    /// Each of `what` of the project at `root` is what it is called now, while it is in it.
    pub fn follow_all(&self, root: &Path, what: &mut [What]) {
        for w in what {
            if let Some((_, now)) = self.what(root, w).filter(|(there, _)| *there == root) {
                *w = now;
            }
        }
    }

    /// The same, as the sidebar has it (`a/b`).
    pub fn follow_name(&self, root: &Path, c: &mut String) {
        let mut parts = collections::parts(c);
        self.follow_collection(root, &mut parts);
        *c = parts.to_string();
    }

    /// Items and collections of the project at `root`, and the collection they are taken `from`,
    /// by their names now. They are of one project: when all went to another, that is theirs; when
    /// only some did, those are not found any more, which is then said.
    pub fn follow_taken(&self, root: &mut PathBuf, what: &mut [What], from: &mut Option<Collection>) {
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

impl Backend {
    /// All that remembers those of `moved` by their places goes on with them where they are now.
    pub(in crate::library) fn moved(&self, moved: Moved) {
        if moved.folders.is_empty() && moved.names.is_empty() && moved.tags.is_empty() {
            return;
        }
        self.undo.borrow_mut().follow(&moved);
        self.trash.borrow_mut().follow(&self.undo.borrow(), &moved);
        self.ingest.borrow_mut().follow(&moved);
        self.clip.borrow_mut().follow(&moved);
        self.completing.borrow_mut().follow(&moved);
        self.moves.borrow_mut().follow(&moved);
        self.remember.borrow_mut().follow(&moved);
        #[cfg(feature = "ocr-native")]
        annotations::ocr::follow_moved(&moved);
        // What a window hasn't heard yet is of before.
        self.each_news(|n| match n {
            News::Added(d) => d.follow(&moved),
            News::Left(l) => l.follow(&moved),
            News::Again(job) => {
                job.follow(&moved);
            }
            News::Notice(_, Some(action)) => action.follow(&moved),
            News::Merged(_, Ok(dir)) => moved.follow(dir),
            News::Failed(_) | News::Notice(_, None) | News::Keyed(..) | News::Named(..) | News::Merged(_, Err(_)) | News::Moved(_) | News::Trashed(_) => {}
        });
        let moved = Rc::new(moved);
        self.tell_others(None, || News::Moved(Rc::clone(&moved)));
    }
}

/// The same in this window: what shows them, what is typed in them, what it is to do with them.
pub fn take(s: &mut App, moved: &Moved) {
    let st = &mut s.library;
    st.edits.follow(moved);
    st.by_hand.follow(moved);
    st.ingest.follow(st.current.as_deref(), moved);
    st.exchange.follow(moved);
    if let Some(dir) = &mut st.all_authors {
        moved.follow(dir);
    }
    if let Some(i) = &mut st.folder {
        i.follow(moved);
    }
    // The papers of another project may be on the shelf.
    st.shelf.stale = true;
    if let Some(e) = &mut st.explaining {
        e.follow(moved);
    }
    if let Some(n) = &mut st.notice {
        n.follow(moved);
    }
    if let Some((_, dir)) = &mut st.reveal_after {
        moved.follow(dir);
    }
    if let Some(t) = &mut st.tagging {
        t.follow(moved);
    }
    if let Some(r) = &mut st.relating {
        r.follow(moved);
    }
    if let Some(m) = &mut st.merging {
        m.follow(moved);
    }
    st.tree.follow(|path| moved.path(path));
    st.contents.follow(|path| moved.path(path));
    st.part.follow(moved);
    for (root, folded) in &mut st.folded {
        *folded = std::mem::take(folded).into_iter().map(|mut f| (moved.follow_name(root, &mut f), f).1).collect();
    }
    if let Some(root) = st.current.clone() {
        // The rows are filtered again when the project is read: until then they are the ones that
        // were in it under its old name.
        if let Pick::Collection(c) = &mut st.pick {
            moved.follow_name(&root, c);
        }
        let c = &mut st.collections;
        for name in c.focused.iter_mut().chain(c.naming.iter_mut().flat_map(|n| n.old.iter_mut().chain([&mut n.parent]))) {
            moved.follow_name(&root, name);
        }
        if let Some(n) = &mut c.naming {
            moved.follow_all(&root, &mut n.link);
        }
        for (_, Move { from: old, to: new }) in moved.tags.iter().filter(|(at, _)| *at == root) {
            if let Pick::Tag(t) = &mut st.pick
                && t == old
            {
                t.clone_from(new);
            }
            if let Some(n) = st.tags.naming.as_mut().filter(|n| n.old == *old) {
                n.old.clone_from(new);
            }
            st.filters.rename_tag(old, new);
        }
    }
    reffile::follow_moved(s, moved);
    annotations::follow_moved(s, moved);
}
