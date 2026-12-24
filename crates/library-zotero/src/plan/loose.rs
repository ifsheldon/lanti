//! Zotero's notes that belong to no item: Markdown files in their collections' folders. Each ends
//! with a comment that has Zotero's link to it, by which a later import knows it, whatever it is
//! called by then and wherever it is.

use super::{NoteJob, Planner, find, is_written, link};
use crate::names;
use crate::source::{Data, Library};
use lanti_library::Library as Here;
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct LooseNote {
    pub link: String,
    pub title: String,
    pub parent: PathBuf,
    pub note: NoteJob,
}

/// A picture of one, which wasn't on this computer when the note came in.
#[derive(Clone, Debug)]
pub struct LoosePicture {
    /// `None` when something has its name already: only the note's word of it goes.
    pub from: Option<PathBuf>,
    pub to: PathBuf,
    /// The note's file, and the line in it that says the picture is still to come.
    pub note: PathBuf,
    pub line: String,
}

/// How a note says that a picture is still to come: its key, and the name the note calls it by.
fn awaited(key: &str, name: &str) -> String {
    format!("<!-- zotero-left {key} {name} -->")
}

/// How a note ends: its own link, and a line for each picture that is still to come.
pub fn ending(n: &LooseNote) -> String {
    let left = n.note.pictures.iter().filter(|p| p.from.is_none()).map(|p| format!("{}\n", awaited(&p.key, &p.name)));
    format!("\n<!-- {} -->\n{}", n.link, left.collect::<String>())
}

/// What the Markdown files in the project's collections say at their ends.
#[derive(Default)]
struct Written {
    /// The file of each note, by its link.
    notes: HashMap<String, PathBuf>,
    /// Pictures still to come: the key and the name of each, and the note it is in.
    pictures: Vec<(String, String, PathBuf)>,
}

fn written(here: &Here) -> Written {
    let mut out = Written::default();
    let tops = here.project.refs_dirs().into_iter().map(|(_, d)| d);
    let dirs = tops.flat_map(|refs| std::iter::once(refs.clone()).chain(here.collections.iter().map(move |c| c.iter().fold(refs.clone(), |d, p| d.join(p)))));
    for dir in dirs {
        for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let path = e.path();
            if !e.file_type().is_ok_and(|t| !t.is_dir() && !t.is_symlink()) || !path.extension().is_some_and(|x| x.eq_ignore_ascii_case("md")) {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(&path) else { continue };
            for said in text.lines().filter_map(|l| l.trim().strip_circumfix("<!-- ", " -->")) {
                if said.starts_with("zotero://select/") {
                    out.notes.insert(said.to_string(), path.clone());
                } else if let Some((key, name)) = said.strip_prefix("zotero-left ").and_then(|s| s.split_once(' '))
                    // A file anyone may have written: the picture goes beside it and nowhere else.
                    && !name.contains(['/', '\\', ':'])
                    && !name.starts_with('.')
                {
                    out.pictures.push((key.to_string(), name.to_string(), path.clone()));
                }
            }
        }
    }
    out
}

/// The pictures of `there` that are on this computer now, or beside their notes already.
fn pictures(p: &Planner, data: &Data, there: Vec<(String, String, PathBuf)>) -> Vec<LoosePicture> {
    let mut out = Vec::new();
    for (key, name, note) in there {
        let to = note.with_file_name(&name);
        let is_there = std::fs::symlink_metadata(&to).is_ok();
        let a = data.attachments.iter().find(|a| !is_there && a.object.key == key && a.held == crate::source::Held::Embedded);
        let from = a.and_then(|a| find(a, p.at).from);
        if is_there || from.is_some() {
            out.push(LoosePicture { from, to, note, line: awaited(&key, &name) });
        }
    }
    out
}

impl Planner<'_> {
    /// The notes to write, and the pictures an earlier import missed.
    pub(super) fn loose(&mut self, libraries: &[Library], here: &Here) -> (Vec<LooseNote>, Vec<LoosePicture>) {
        let data = self.data;
        let mut out = Vec::new();
        let own: Vec<_> = data.notes.iter().filter(|n| n.parent.is_none() && is_written(&n.html)).filter_map(|n| Some((n, libraries.iter().find(|l| l.id == n.object.library)?))).collect();
        if own.is_empty() {
            return (out, Vec::new());
        }
        let there = written(here);
        for (n, l) in own {
            let link = link(l, &n.object);
            // Not an item, so a note that is here already isn't among the items left out.
            if there.notes.contains_key(&link) {
                continue;
            }
            let (home, _) = self.folders.choose(&n.collections, l.id);
            let parent = self.folders.dir(&home);
            let title = if n.title.trim().is_empty() { "Note".to_string() } else { n.title.trim().to_string() };
            let mut taken = std::mem::take(self.folders.names(&parent));
            let name = taken.free(&names::file(&format!("{title}.md")));
            let pictures = self.pictures(n.object.id, names::split(&name).0, &mut taken);
            *self.folders.names(&parent) = taken;
            out.push(LooseNote { link, title, parent, note: NoteJob { name, html: n.html.clone(), pictures } });
        }
        let pictures = pictures(self, data, there.pictures);
        (out, pictures)
    }
}
