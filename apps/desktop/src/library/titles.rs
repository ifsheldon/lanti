//! What a document's tab is called: a paper's title, its citation key, or the file's name, as the
//! person chose. Only a paper's main attachment goes by its paper: a supplement open beside it
//! would be the same words twice, so it keeps its file's name, as any other PDF does.

use super::annotations::attachment_of;
use crate::app::App;
use lanti_library::item::{self, Item};
use std::path::{Path, PathBuf};

/// `[tabs] title` in the settings file.
pub const SETTING: &str = "tabs.title";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum By {
    #[default]
    Title,
    Key,
    File,
}

impl By {
    pub const ALL: [By; 3] = [By::Title, By::Key, By::File];

    fn id(self) -> &'static str {
        match self {
            By::Title => "title",
            By::Key => "key",
            By::File => "file",
        }
    }

    pub fn configured() -> By {
        crate::config::string(SETTING).and_then(|t| By::ALL.into_iter().find(|b| b.id() == t)).unwrap_or_default()
    }

    pub fn set(self) {
        crate::config::set(SETTING, Some(self.id()));
    }
}

/// A tab's name and what it was worked out from.
#[derive(Default)]
pub struct Name {
    from: Option<(PathBuf, By, u64)>,
    said: Option<String>,
    paper: Option<PathBuf>,
}

impl Name {
    /// The item folder, when the file is a library's.
    pub fn paper(&self) -> Option<&Path> {
        self.paper.as_deref()
    }
}

impl crate::tab::Tab {
    /// The name it goes by in the window; `title` stays the file's.
    pub fn name(&self) -> &str {
        self.name.said.as_deref().unwrap_or(&self.title)
    }
}

/// Every tab's name follows its file, the setting and the library. True when one changed.
pub fn follow(s: &mut App) -> bool {
    let by = By::configured();
    let rev = s.library.backend.revision();
    let mut changed = false;
    for i in 0..s.tabs.len() {
        let t = &s.tabs[i];
        if t.start || t.name.from.as_ref().is_some_and(|(p, b, r)| (b, r) == (&by, &rev) && *p == t.path) {
            continue;
        }
        // Read from the disk only when the tab is new: later the library's own watch says.
        let read = t.name.from.as_ref().is_none_or(|(p, b, _)| *b != by || *p != t.path);
        let said = match of(s, &t.path, by, read) {
            Some(said) => said,
            None => t.name.said.clone(),
        };
        let paper = if t.name.from.as_ref().is_some_and(|(p, ..)| *p == t.path) { t.name.paper.clone() } else { attachment_of(&t.path).map(|(dir, _)| dir) };
        let from = Some((t.path.clone(), by, rev));
        let name = &mut s.tabs[i].name;
        changed |= name.said != said;
        *name = Name { from, said, paper };
    }
    changed
}

/// `Some(None)`: the file's own name. `None`: its project isn't open, and the disk isn't to be read.
fn of(s: &App, path: &Path, by: By, read: bool) -> Option<Option<String>> {
    if by == By::File {
        return Some(None);
    }
    let Some((dir, file)) = attachment_of(path) else { return Some(None) };
    if let Some(known) = s.library.backend.paper(&dir, |item, row| (item.main_attachment() == Some(&file)).then(|| if by == By::Key { item.key.clone() } else { row.title.clone() })) {
        return Some(known);
    }
    if !read {
        return None;
    }
    let key = dir.file_name()?.to_string_lossy().into_owned();
    // The whole item is read only for an attachment not named after it.
    if file != format!("{key}.{}", lanti_library::FileKind::Pdf.ext()) && Item::load(&dir, "", lanti_library::Collection::default()).main_attachment() != Some(&file) {
        return Some(None);
    }
    Some(Some(match by {
        By::Title => item::read_bib(&dir).ok().and_then(|(_, e)| e.title()).unwrap_or(key),
        _ => key,
    }))
}
