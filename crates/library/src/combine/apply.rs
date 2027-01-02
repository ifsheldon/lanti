//! The merge carried out, taken back, or made final.

use super::files::{Plan, links_to};
use super::stamps_of;
use crate::delete::Trash;
use crate::guard::{self, Projects};
use crate::ingest::PaperReader;
use crate::kept::{Kept, Of};
use crate::link::{self, LINK_FILE, Unlinked};
use crate::project::Project;
use crate::related::{self, Change};
use crate::tree::{Move, Moves, into_place, taken};
use crate::{Error, ErrorKind, Result, fsio, hidden, item, key, scan};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// One of the items, out of sight until it goes to the trash or back.
#[derive(Clone, Debug)]
struct Aside {
    key: String,
    /// Where it was, and where it is.
    from: PathBuf,
    at: PathBuf,
    /// What its files are called in it, and are in the one.
    files: Vec<Move<String>>,
    /// Its place was free once the one was there: it is in it again on its way to the trash.
    passes: bool,
}

/// Items merged. The originals are set aside, whole, until one of [`Merged::finish`] and
/// [`Merged::undo`]; a program that stops before either leaves them there, and `lib check` says so.
#[derive(Clone, Debug)]
#[must_use = "the originals are neither back nor in the trash yet"]
pub struct Merged {
    project: Project,
    pub key: String,
    /// The key it was made with, which what `related` says of it calls it by.
    first: String,
    pub dir: PathBuf,
    aside: Vec<Aside>,
    /// The links to the originals, which led to it before, with what each said.
    links: Vec<(PathBuf, Vec<u8>)>,
    related: Change,
    /// The one as it was made.
    stamps: super::Stamps,
    /// Links that couldn't be made; the project's file, when what the items were related to couldn't
    /// be written there.
    pub unlinked: Vec<Unlinked>,
    /// The key of the original whose collection it is in.
    base: String,
}

/// What became of one of the originals.
#[derive(Debug)]
pub struct Original {
    pub key: String,
    /// Where it was.
    pub dir: PathBuf,
    /// Whether it went to the trash. One that didn't is there again.
    pub went: Result<()>,
}

/// What became of the originals.
#[derive(Debug, Default)]
pub struct Finished {
    pub originals: Vec<Original>,
    pub kept: Vec<Kept>,
}

impl Plan {
    /// Do it, on the project as it is now. An error when it couldn't be done, and then nothing is:
    /// `Changed` when one of the items isn't as it was.
    pub fn apply(&self, reader: &dyn PaperReader) -> Result<Merged> {
        // The copies first, with no one kept waiting: whether an item changed meanwhile is looked at
        // when it is set aside.
        let stage = hidden::folder(&self.refs, self.dir.parent().unwrap_or(&self.refs))?;
        self.build(&stage)?;
        for book in &self.waiting {
            // One that isn't found keeps what is needed to look for it again: no reason not to merge.
            let _not_found = reader.place_in_book(&stage, book);
        }
        let held = guard::projects([self.project.root.as_path()])?;
        let now = scan::folders(&self.project);
        let dirs: Vec<&Path> = self.of.iter().map(|(d, ..)| d.as_path()).collect();
        if let Some((dir, key, _)) = self.of.iter().find(|(d, ..)| !now.items.contains(d)) {
            return Err(Error::new(ErrorKind::NoSuchItem, format!("{key} moved or was removed meanwhile")).at(dir));
        }
        let links = links_to(&now.links, &dirs);
        self.check_free(&links)?;
        let mut done = Merged {
            project: self.project.clone(),
            key: self.key.clone(),
            first: self.key.clone(),
            dir: self.dir.clone(),
            aside: Vec::new(),
            links: Vec::new(),
            related: Change::default(),
            stamps: Vec::new(),
            unlinked: Vec::new(),
            base: self.of.get(self.base).map_or_default(|(_, k, _)| k.clone()),
        };
        self.swap(&held, &stage, &links, &mut done).map_err(|e| {
            let left = done.put_back(&held);
            left.into_iter().fold(e, |e, (dir, b)| e.also(format!("and {} couldn't be put back ({})", dir.display(), b.message)))
        })?;
        // The one is there: what fails from here on is said, not undone.
        let mut parents: Vec<&Path> = dirs.iter().copied().chain(links.iter().map(|l| l.dir.as_path())).filter_map(Path::parent).filter(|p| Some(*p) != self.dir.parent()).collect();
        parents.sort_unstable();
        parents.dedup();
        for p in parents {
            let at = p.join(&self.key);
            done.unlinked.extend(link::create(&held, &at, &self.dir).err().map(|e| (at, e)));
        }
        match related::merged(&self.project, self.of.iter().map(|(_, k, _)| k), &self.key) {
            Ok(c) => done.related = c,
            Err(e) => done.unlinked.push(e),
        }
        for a in &mut done.aside {
            a.passes = !a.from.exists();
        }
        Ok(done)
    }

    /// The originals and the links to them out of the way, and the one in its place.
    fn swap(&self, held: &Projects, stage: &Path, links: &[&link::Link], done: &mut Merged) -> Result<()> {
        for (i, (dir, key, stamps)) in self.of.iter().enumerate() {
            // An annotation being written is waited for, and then it isn't as it was.
            let _item = guard::item(dir)?;
            if stamps_of(dir).ok().as_ref() != Some(stamps) {
                return Err(Error::new(ErrorKind::Changed, format!("{key} has changed meanwhile: look at it again before merging")).at(dir));
            }
            let at = hidden::moving(dir.parent().unwrap_or(dir), key);
            std::fs::rename(dir, &at).map_err(|e| Error::io(dir, e))?;
            let files = self.files.iter().filter(|f| f.of == i).map(|f| Move { from: f.from.clone(), to: f.to.clone() }).collect();
            done.aside.push(Aside { key: key.clone(), from: dir.clone(), at, files, passes: false });
        }
        for l in links {
            let file = l.dir.join(LINK_FILE);
            let text = std::fs::read(&file).map_err(|e| Error::io(&file, e))?;
            link::remove(held, &l.dir)?;
            done.links.push((l.dir.clone(), text));
        }
        held.must_cover(&self.dir);
        into_place(stage, &self.dir)?;
        done.stamps = stamps_of(&self.dir).unwrap_or_default();
        Ok(())
    }
}

impl Merged {
    /// What is elsewhere now: the originals' files, and for whatever else is in them
    /// their folders.
    pub fn moved(&self) -> Vec<Move> {
        let files = self.aside.iter().flat_map(|a| a.files.iter().map(|f| Move { from: a.from.join(&f.from), to: self.dir.join(&f.to) }));
        self.aside.iter().map(|a| Move { from: a.from.clone(), to: self.dir.clone() }).chain(files).collect()
    }

    /// The same once it is taken back: what was the one's is the original's whose place it has, or
    /// whose file it is a copy of. Not where one of them is again: that is its own.
    pub fn moved_back(&self) -> Vec<Move> {
        let moved = self.moved();
        let there: HashSet<&Path> = moved.iter().map(|m| m.from.as_path()).collect();
        let base = self.aside.iter().find(|a| a.key == self.base).map(|a| a.from.as_path());
        // Of several that are one now, the last here is the one it goes by: the base's.
        let mut back: Vec<Move> = moved.iter().filter(|m| !there.contains(m.to.as_path())).map(|m| Move { from: m.to.clone(), to: m.from.clone() }).collect();
        back.sort_by_key(|m| base.is_some_and(|b| m.to.starts_with(b)));
        back
    }

    /// The originals' keys.
    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.aside.iter().map(|a| a.key.as_str())
    }

    /// And the folders they were in.
    pub fn places(&self) -> impl Iterator<Item = &Path> {
        self.aside.iter().map(|a| a.from.as_path())
    }

    /// The original it takes the place of.
    pub fn base(&self) -> &str {
        &self.base
    }

    /// The originals' folders that are there for a moment on their way to the trash: a caller that
    /// shows the project's items leaves them out.
    pub fn passing(&self) -> Vec<PathBuf> {
        self.aside.iter().filter(|a| a.passes).map(|a| a.from.clone()).collect()
    }

    /// What stops it being taken back, so far as can be told: an original's place has something else
    /// in it by now than the one, or a link to that.
    fn check_free(&self, links: &[PathBuf]) -> Result<()> {
        let in_the_way = |a: &&Aside| a.from.exists() && a.from != self.dir && !links.contains(&a.from) && !(a.from.parent() == self.dir.parent() && key::same(&a.key, &self.key));
        self.aside.iter().find(in_the_way).map_or(Ok(()), |a| Err(taken(&a.from)))
    }

    /// The originals and the links to them where they were; those that couldn't be, with why.
    fn put_back(&mut self, held: &Projects) -> Vec<Unlinked> {
        held.must_cover(&self.dir);
        let mut left = Vec::new();
        for a in std::mem::take(&mut self.aside) {
            if let Err(e) = std::fs::rename(&a.at, &a.from) {
                left.push((a.from.clone(), Error::new(ErrorKind::Io, format!("{} is at {} ({e})", a.key, a.at.display())).at(&a.at)));
                self.aside.push(a);
            }
        }
        for (dir, text) in std::mem::take(&mut self.links) {
            let back = std::fs::create_dir_all(&dir).map_err(|e| Error::io(&dir, e)).and_then(|()| fsio::write_atomic(&dir.join(LINK_FILE), &text));
            left.extend(back.err().map(|e| (dir, e)));
        }
        left
    }

    /// Folders are elsewhere now: the one renamed, or a collection with what is in it.
    pub fn follow(&mut self, moves: &[Move]) {
        // An item it was, or they were, related to has another key: they are to be related to that. The
        // one's own stays the one it was made with, which is what `undo` calls it by again; and what is
        // the one now is what it was made of.
        for Move { from, to } in moves.iter().filter(|m| m.from != self.dir && m.to != self.dir && item::is_item(&m.to)) {
            if let Some((old, new)) = from.file_name().zip(to.file_name()).filter(|(old, new)| old != new) {
                self.related.rename(&old.to_string_lossy(), &new.to_string_lossy());
            }
        }
        let moves = Moves::of(moves);
        // What was there and isn't goes where the folder it was in does: what is said of its own
        // place is of another item there, or of the one that took its place.
        let within = |dir: &mut PathBuf| {
            if let Some((above, name)) = dir.parent().zip(dir.file_name())
                && let Some(now) = moves.follow(above)
            {
                *dir = now.join(name);
            }
        };
        self.aside.iter_mut().flat_map(|a| [&mut a.from, &mut a.at]).chain(self.links.iter_mut().map(|(d, _)| d)).for_each(within);
        if let Some(now) = moves.follow(&self.dir) {
            self.dir = now;
        }
        self.key = self.dir.file_name().map_or_default(|n| n.to_string_lossy().into_owned());
    }

    /// Its project's.
    pub fn root(&self) -> &Path {
        &self.project.root
    }

    /// Take it back: the originals are as they were, links and all. What was written to the one since
    /// isn't lost: it goes to the `trash` then. What couldn't be put right is given back. An error
    /// when nothing was done.
    pub fn undo(mut self, trash: &impl Trash) -> Result<Vec<Unlinked>> {
        let held = guard::projects([self.project.root.clone().as_path()])?;
        // Whoever made them, they lead nowhere without it.
        let links: Vec<PathBuf> = links_to(&scan::folders(&self.project).links, &[self.dir.as_path()]).into_iter().map(|l| l.dir.clone()).collect();
        self.check_free(&links)?;
        if self.dir.exists() {
            let _item = guard::item(&self.dir)?;
            if stamps_of(&self.dir).is_ok_and(|s| s == self.stamps) {
                let out = hidden::moving(self.dir.parent().unwrap_or(&self.dir), &self.key);
                std::fs::rename(&self.dir, &out).map_err(|e| Error::io(&self.dir, e))?;
                // Copies, all of it: what is left of them is what `lib check` shows.
                std::fs::remove_dir_all(&out).unwrap_or_default();
            } else {
                trash.put(&self.dir)?;
            }
        }
        for dir in links {
            // `lib check` shows one that stays.
            link::remove(&held, &dir).unwrap_or_default();
        }
        let mut left = self.put_back(&held);
        if self.key != self.first {
            left.extend(related::renamed(&self.project, &self.key, &self.first));
        }
        left.extend(related::restore(&self.project, &std::mem::take(&mut self.related).back()));
        Ok(left)
    }

    /// Make it final: the originals go to the `trash`, each from where it was, so that it can be put
    /// back there. One that can't is there again, beside the one. An error when none could: then it
    /// is taken back.
    pub fn finish(mut self, trash: &impl Trash) -> Result<Finished> {
        let _held = guard::projects([self.project.root.clone().as_path()])?;
        let mut out = Finished::default();
        // First (from the end) that whose place the one has: it alone has nowhere to stay. The others
        // wait in the list, which is what is taken back.
        self.aside.sort_by_key(|a| a.from.exists());
        while let Some(a) = self.aside.pop() {
            let went = if a.from.exists() { put_from_box(&a, trash) } else { put_from_place(&a, trash) };
            if let Err(e) = &went
                && out.originals.iter().all(|o| o.went.is_err())
                && a.at.exists()
            {
                let e = e.clone();
                self.aside.push(a);
                return self.give_up(e, trash);
            }
            out.originals.push(Original { key: a.key, dir: a.from, went });
        }
        let of = |k: &str| Of::new(&self.project.root, k);
        // The original whose place it has keeps what is remembered of it.
        if self.base != self.key {
            out.kept.push(Kept::Moved { from: of(&self.base), to: of(&self.key) });
        }
        out.kept.extend(out.originals.iter().filter(|o| o.went.is_ok() && o.key != self.base && o.key != self.key).map(|o| Kept::Gone(of(&o.key))));
        Ok(out)
    }

    fn give_up(self, e: Error, trash: &impl Trash) -> Result<Finished> {
        match self.undo(trash) {
            Ok(left) => Err(left.into_iter().fold(e, |e, (dir, b)| e.also(format!("and {} couldn't be put back ({})", dir.display(), b.message)))),
            Err(b) => Err(e.half_done(format!("and it couldn't be taken back ({})", b.message))),
        }
    }
}

/// An original to the trash from where it was.
fn put_from_place(a: &Aside, trash: &impl Trash) -> Result<()> {
    std::fs::rename(&a.at, &a.from).map_err(|e| Error::io(&a.at, e))?;
    trash.put(&a.from)
}

/// One whose place is taken, from a folder of its own: in the trash it has its name.
fn put_from_box(a: &Aside, trash: &impl Trash) -> Result<()> {
    let near = a.at.parent().unwrap_or(&a.at);
    let folder = hidden::moving(near, "merged");
    #[expect(clippy::create_dir, reason = "one folder, made fresh: one already there must be an error")]
    std::fs::create_dir(&folder).map_err(|e| Error::io(&folder, e))?;
    let named = folder.join(&a.key);
    let went = std::fs::rename(&a.at, &named).map_err(|e| Error::io(&a.at, e)).and_then(|()| trash.put(&named).inspect_err(|_| std::fs::rename(&named, &a.at).unwrap_or_default()));
    link::remove_empty(&folder);
    went.map_err(|e| e.also(format!("it is at {}", a.at.display())))
}
