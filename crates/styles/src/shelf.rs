//! The styles there are: the packed ones and the person's own, and which one is meant by a name.

use crate::find::{Filter, fold, search};
use crate::pack::{Entry, Kind, Pack};
use crate::{Error, Result};
use lanti_csl::Error as Bad;
use std::path::{Path, PathBuf};

/// A style ready to be used.
#[derive(Clone, Debug)]
pub struct Style {
    pub id: String,
    pub title: String,
    /// The file it is laid out by: its own, or its parent's.
    pub xml: String,
    /// The language it is always in, and no other can be chosen.
    pub locale: Option<String>,
    /// What it is laid out as, when it is only another's name.
    pub parent: Option<String>,
}

/// What adding a style did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Added {
    New,
    /// One of the person's own had its id.
    Replaced,
    /// The same file was there.
    Same,
}

/// The styles that come with the program and those in the person's folder.
#[derive(Clone, Debug, Default)]
pub struct Styles {
    /// The folder with the person's `.csl` files, there or not.
    own: Option<PathBuf>,
}

/// The end of a style's address, which it is asked for by.
pub(crate) fn short_id(id: &str) -> &str {
    id.trim_end_matches('/').rsplit('/').next().unwrap_or(id)
}

/// The id as a file's name: no system takes these characters.
fn file_name(id: &str) -> String {
    let safe: String = id.chars().map(|c| if c.is_control() || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') { '-' } else { c }).collect();
    let safe = safe.trim_matches(['.', ' ']);
    format!("{}.csl", if safe.is_empty() { "style" } else { safe })
}

pub(crate) fn unusable(e: &Bad) -> Error {
    Error::new(if *e == Bad::Old { "style_too_old" } else { "invalid_style" }, e.to_string())
}

/// What the file says of itself. Its id is its address's end, or its file's name when it has none.
fn describe(xml: &str, path: &Path) -> Result<Entry> {
    let head = lanti_csl::head(xml).map_err(|e| unusable(&e))?;
    let doc = roxmltree::Document::parse(xml).map_err(|e| Error::new("invalid_style", e.to_string()))?;
    let info = doc.root_element().children().find(|n| n.tag_name().name() == "info");
    let named = |name: &'static str| info.into_iter().flat_map(|i| i.children()).filter(move |n| n.tag_name().name() == name);
    let text = |name| named(name).next().and_then(|n| n.text()).map(str::trim).filter(|t| !t.is_empty()).map(str::to_owned);
    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let id = Some(short_id(&head.id)).filter(|i| !i.is_empty()).map_or_else(|| stem.clone(), str::to_owned);
    Ok(Entry {
        title: if head.title.is_empty() { id.clone() } else { head.title },
        id,
        short: text("title-short"),
        kind: named("category").find_map(|c| Kind::from_id(c.attribute("citation-format")?)).or_else(|| head.notes.then_some(Kind::Note)),
        fields: named("category").filter_map(|c| c.attribute("field")).map(str::to_owned).collect(),
        locale: head.default_locale,
        updated: text("updated").unwrap_or_default().chars().take(10).collect(),
        parent: head.parent.map(|p| short_id(&p).to_owned()),
        own: true,
    })
}

impl Styles {
    /// `own`: the folder the person's styles are in.
    pub fn new(own: Option<PathBuf>) -> Self {
        Self { own }
    }

    /// The person's own, with their files, by title. A file that isn't a style isn't among them.
    fn files(&self) -> Vec<(Entry, String, PathBuf)> {
        let Some(dir) = self.own.as_ref().and_then(|d| std::fs::read_dir(d).ok()) else { return Vec::new() };
        let paths = dir.filter_map(|e| Some(e.ok()?.path())).filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("csl")));
        let mut all: Vec<(Entry, String, PathBuf)> = paths
            .filter_map(|p| {
                let xml = std::fs::read_to_string(&p).ok()?;
                Some((describe(&xml, &p).ok()?, xml, p))
            })
            .collect();
        all.sort_by_key(|(e, ..)| fold(&e.title));
        all
    }

    /// The person's own styles.
    pub fn own(&self) -> Vec<Entry> {
        self.files().into_iter().map(|(e, ..)| e).collect()
    }

    /// Every style: the person's own, and the packed ones that none of theirs stands for.
    pub fn all(&self) -> Result<Vec<Entry>> {
        let mut all = self.own();
        let packed = Pack::get()?.all();
        let theirs: Vec<String> = all.iter().map(|e| e.id.clone()).collect();
        all.extend(packed.into_iter().filter(|e| !theirs.contains(&e.id)));
        Ok(all)
    }

    /// The style `name` means: a `.csl` file's path, an id (`apa`), or a title or short title in
    /// full (`MLA`).
    pub fn find(&self, name: &str) -> Result<Style> {
        let path = Path::new(name);
        if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("csl")) {
            let xml = std::fs::read_to_string(path).map_err(|e| Error::new("io", format!("{name}: {e}")))?;
            return self.ready(describe(&xml, path)?, Some(xml));
        }
        // Only an address is cut to its end: names have a `/` too (GB/T 7714).
        let name = name.trim();
        let name = if ["http://", "https://"].iter().any(|s| name.get(..s.len()).is_some_and(|n| n.eq_ignore_ascii_case(s))) { short_id(name) } else { name };
        let own = self.files();
        if let Some((e, xml, _)) = own.iter().find(|(e, ..)| e.id.eq_ignore_ascii_case(name)) {
            return self.ready(e.clone(), Some(xml.clone()));
        }
        let pack = Pack::get()?;
        let now = pack.renamed(name).unwrap_or(name);
        if let Some(e) = pack.entry(now) {
            return self.ready(e, None);
        }
        let all = self.all()?;
        let found = search(&all, name, Filter::default());
        let folded = fold(name);
        if let Some(e) = found.iter().find(|e| fold(&e.title) == folded || e.short.as_deref().is_some_and(|s| fold(s) == folded)) {
            let xml = own.into_iter().find(|(o, ..)| e.own && o.id == e.id).map(|(_, xml, _)| xml);
            return self.ready((*e).clone(), xml);
        }
        let near: Vec<&str> = found.iter().take(5).map(|e| e.id.as_str()).collect();
        Err(Error::new("no_such_style", if near.is_empty() { format!("there is no style {name}") } else { format!("there is no style {name}; did you mean {}?", near.join(", ")) }))
    }

    /// The style with the text it is laid out by, its parent's if it is only another's name.
    fn ready(&self, e: Entry, xml: Option<String>) -> Result<Style> {
        let pack = Pack::get()?;
        let Some(parent) = e.parent.as_deref() else {
            let xml = match xml {
                Some(x) => x,
                None => pack.style(&e.id)?.ok_or_else(|| Error::new("no_such_style", format!("there is no style {}", e.id)))?,
            };
            return Ok(Style { id: e.id, title: e.title, xml, locale: e.locale, parent: None });
        };
        let own = self.files().into_iter().find(|(o, ..)| o.id == parent && o.parent.is_none());
        let now = pack.renamed(parent).unwrap_or(parent);
        let (xml, of_parent) = match own {
            Some((o, xml, _)) => (Some(xml), o.locale),
            None => (pack.style(now)?, pack.entry(now).and_then(|p| p.locale)),
        };
        let xml = xml.ok_or_else(|| Error::new("no_such_style", format!("{} is laid out as {parent}, and there is no such style; add that one too", e.id)))?;
        Ok(Style { id: e.id, title: e.title, xml, locale: e.locale.or(of_parent), parent: Some(parent.to_owned()) })
    }

    /// The words of a language, for the engine: its own locale, else one of the same language.
    pub(crate) fn words(lang: &str) -> Option<String> {
        let pack = Pack::get().ok()?;
        pack.locale(lang).or_else(|| {
            let bare = lang.split('-').next()?;
            let near = pack.languages().into_iter().find(|l| l.split('-').next() == Some(bare))?;
            pack.locale(near)
        })
    }

    /// What the style `xml` is, and which of the person's own [`Self::add`] would put it in the place of.
    pub fn stands_for(&self, xml: &str, path: &Path) -> Result<(Entry, Option<Entry>)> {
        let e = describe(xml, path)?;
        let before = self.files().into_iter().find(|(o, old, _)| o.id == e.id && old != xml);
        Ok((e, before.map(|(o, ..)| o)))
    }

    /// Puts a style with the person's own. `path`: where it was, for the name of one without an id.
    pub fn add(&self, xml: &str, path: &Path) -> Result<(Entry, Added)> {
        let e = describe(xml, path)?;
        // One that can't be used isn't taken: its parent is there, and the engine reads it.
        self.ready(e.clone(), Some(xml.to_owned())).and_then(|s| crate::render::usable(&s).map_err(|e| unusable(&e)))?;
        let dir = self.own.as_ref().ok_or_else(|| Error::new("no_config_dir", "there is no folder for your styles on this computer"))?;
        let before = self.files().into_iter().find(|(o, ..)| o.id == e.id);
        if before.as_ref().is_some_and(|(_, old, _)| old == xml) {
            return Ok((e, Added::Same));
        }
        let io = |err: std::io::Error| Error::new("io", format!("{}: {err}", dir.display()));
        std::fs::create_dir_all(dir).map_err(io)?;
        let to = before.as_ref().map_or_else(|| dir.join(file_name(&e.id)), |(.., p)| p.clone());
        // Whole or not at all: a style half written is one that doesn't read.
        let part = to.with_extension("part");
        std::fs::write(&part, xml).and_then(|()| std::fs::rename(&part, &to)).map_err(io)?;
        Ok((e, if before.is_some() { Added::Replaced } else { Added::New }))
    }

    /// The file of one of the person's own, for the caller to take away.
    pub fn file(&self, id: &str) -> Result<(Entry, PathBuf)> {
        let found = self.files().into_iter().find(|(e, ..)| e.id.eq_ignore_ascii_case(id));
        found.map(|(e, _, p)| (e, p)).ok_or_else(|| {
            let packed = Pack::get().is_ok_and(|p| p.entry(id).is_some());
            if packed { Error::new("style_comes_with", format!("{id} comes with the program and stays")) } else { Error::new("no_such_style", format!("you have no style {id}")) }
        })
    }
}
