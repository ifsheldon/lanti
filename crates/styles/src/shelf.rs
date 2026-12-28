//! The styles there are: the packed ones and the person's own, and which one is meant by a name.

use crate::find::{Filter, fold, search};
use crate::pack::{Entry, Kind, Pack};
use crate::{Error, Result};
use ref_styles::{Error as Bad, Info, primary_locale};
use std::collections::HashSet;
use std::io::Read as _;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

/// The largest file read as a style: the longest there is has 0.4 MB.
pub const LARGEST: u64 = 8 << 20;
const TOO_LARGE: &str = "a style has 8 MB at most";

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

/// A file among the person's styles that is none, or can't be read, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unread {
    pub file: PathBuf,
    pub why: Error,
}

impl Unread {
    /// Its name, without the folder.
    pub fn name(&self) -> String {
        self.file.file_name().unwrap_or(self.file.as_os_str()).to_string_lossy().into_owned()
    }

    fn error(self) -> Error {
        let name = self.name();
        self.why.of(&name)
    }
}

type Files = Vec<(Entry, String, PathBuf)>;

/// The styles that come with the program and those in the person's folder.
#[derive(Clone, Debug, Default)]
pub struct Styles {
    /// The folder with the person's `.csl` files, there or not.
    own: Option<PathBuf>,
}

/// The end of a style's address, which it is asked for by. Without a `.csl`, which some end in: with it
/// the name would be a file's.
pub(crate) fn short_id(id: &str) -> &str {
    let end = id.trim_end_matches('/').rsplit('/').next().unwrap_or(id);
    let stem = end.len().checked_sub(4).and_then(|at| end.split_at_checked(at));
    stem.filter(|(_, e)| e.eq_ignore_ascii_case(".csl")).map_or(end, |(stem, _)| stem)
}

/// Ids are the same whatever the case: they are files' names, and some disks don't tell them apart.
fn same(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

fn is_address(name: &str) -> bool {
    ["http://", "https://"].iter().any(|s| name.get(..s.len()).is_some_and(|n| n.eq_ignore_ascii_case(s)))
}

/// A style's file: a plain file (a pipe would be waited for without end), and no larger than one can
/// be. A project names it, and a project may be anyone's.
pub fn read(path: &Path) -> std::io::Result<String> {
    use std::io::{Error, ErrorKind};
    let large = || Error::new(ErrorKind::FileTooLarge, TOO_LARGE);
    let about = std::fs::metadata(path)?;
    if about.is_dir() {
        return Err(ErrorKind::IsADirectory.into());
    }
    if !about.is_file() {
        return Err(Error::other("it isn't a file"));
    }
    let mut text = String::new();
    let file = std::fs::File::open(path)?;
    if about.len() > LARGEST || u64::try_from(file.take(LARGEST + 1).read_to_string(&mut text)?).is_ok_and(|n| n > LARGEST) { Err(large()) } else { Ok(text) }
}

/// Whether `name` is a `.csl` file's path, and not a style's name.
pub fn is_file(name: &str) -> bool {
    !is_address(name) && Path::new(name).extension().is_some_and(|e| e.eq_ignore_ascii_case("csl"))
}

/// The id as a file's name: no system takes these characters.
fn file_name(id: &str) -> String {
    let safe: String = id.chars().map(|c| if c.is_control() || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') { '-' } else { c }).collect();
    let safe = safe.trim_matches(['.', ' ']);
    // Windows' names for its devices, with an extension too.
    let stem = safe.split('.').next().unwrap_or_default().trim_end().to_ascii_uppercase();
    let numbered = |s: &str| stem.strip_prefix(s).is_some_and(|n| n.chars().count() == 1 && n.chars().all(|c| matches!(c, '0'..='9' | '¹' | '²' | '³')));
    let device = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL") || numbered("COM") || numbered("LPT");
    format!("{}{}.csl", if device { "_" } else { "" }, if safe.is_empty() { "style" } else { safe })
}

/// `name` in `dir`, with a number when another file has it: one put there by hand may be another
/// style, or not read.
fn free(dir: &Path, name: &str) -> PathBuf {
    let stem = name.strip_suffix(".csl").unwrap_or(name);
    let names = std::iter::once(name.to_owned()).chain((2..1000).map(|n| format!("{stem}-{n}.csl")));
    names.map(|n| dir.join(n)).find(|p| p.symlink_metadata().is_err()).unwrap_or_else(|| dir.join(name))
}

fn no_parent(id: &str, parent: &str) -> String {
    format!("{id} is laid out as {parent}, and there is no such style; add that one too")
}

/// Why a file wasn't read, without the system's own number for it.
fn unread(e: &std::io::Error) -> String {
    if e.kind() == std::io::ErrorKind::NotFound { "there is no such file".to_owned() } else { e.to_string() }
}

pub(crate) fn unusable(e: &Bad) -> Error {
    Error::new(if *e == Bad::Old { "style_too_old" } else { "invalid_style" }, e.to_string())
}

/// What the file says of itself. Its id is its address's end, or its file's name when it has none.
fn describe(xml: &str, path: &Path) -> Result<Entry> {
    let head = Info::parse(xml).map_err(|e| unusable(&e))?;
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

/// A project's own `.csl` file.
fn project_file(root: &Path, name: &str) -> Result<(Entry, String)> {
    let outside = || Error::new("style_outside", format!("{name} isn't in the project's folder"));
    // Before the disk is asked for anything.
    if !Path::new(name).components().all(|c| matches!(c, Component::Normal(_) | Component::CurDir)) {
        return Err(outside());
    }
    let io = |e: std::io::Error| Error::new("io", format!("{name}: {}", unread(&e)));
    let (root, file) = (root.canonicalize().map_err(io)?, root.join(name).canonicalize().map_err(io)?);
    if !file.starts_with(&root) {
        return Err(outside());
    }
    let xml = read(&file).map_err(io)?;
    Ok((describe(&xml, &file)?, xml))
}

/// A style's name as it was typed or written: an address is cut to its end, and only an address, for
/// names have a `/` too (GB/T 7714).
fn asked(name: &str) -> &str {
    let name = name.trim();
    if is_address(name) { short_id(name) } else { name }
}

/// What a style is called now, by its address or the name it had too.
pub fn id_now(name: &str) -> String {
    let name = asked(name);
    Pack::get().ok().and_then(|p| p.renamed(name)).unwrap_or(name).to_owned()
}

impl Styles {
    /// `own`: the folder the person's styles are in.
    pub fn new(own: Option<PathBuf>) -> Self {
        Self { own }
    }

    /// The person's own, with their files, by title, and the files that couldn't be read, by name.
    fn look(&self) -> (Files, Vec<Unread>) {
        let (mut all, mut unread) = (Vec::new(), Vec::new());
        let Some(folder) = &self.own else { return (all, unread) };
        let io = |e: &std::io::Error| Error::new("io", self::unread(e));
        let dir = match std::fs::read_dir(folder) {
            Ok(d) => d,
            Err(e) => {
                // Not there until the first is added.
                if e.kind() != std::io::ErrorKind::NotFound {
                    unread.push(Unread { file: folder.clone(), why: io(&e) });
                }
                return (all, unread);
            }
        };
        for e in dir {
            let file = match e {
                Ok(e) => e.path(),
                Err(e) => {
                    unread.push(Unread { file: folder.clone(), why: io(&e) });
                    continue;
                }
            };
            if !file.extension().is_some_and(|e| e.eq_ignore_ascii_case("csl")) {
                continue;
            }
            match read(&file).map_err(|e| io(&e)).and_then(|xml| Ok((describe(&xml, &file)?, xml))) {
                Ok((e, xml)) => all.push((e, xml, file)),
                Err(why) => unread.push(Unread { file, why }),
            }
        }
        all.sort_by_key(|(e, ..)| fold(&e.title));
        unread.sort_by(|a, b| a.file.cmp(&b.file));
        (all, unread)
    }

    fn files(&self) -> Files {
        self.look().0
    }

    /// The files among the person's styles that can't be read, for whoever lists the styles to say.
    pub fn unread(&self) -> Vec<Unread> {
        self.look().1
    }

    /// The file that is called `name`, when it is one of those.
    fn unread_as(&self, name: &str) -> Option<Error> {
        let called = |u: &Unread| u.file.file_stem().is_some_and(|s| same(&s.to_string_lossy(), name) || format!("{}.csl", s.to_string_lossy()) == file_name(name));
        self.unread().into_iter().find(called).map(Unread::error)
    }

    /// The person's own styles.
    pub fn own(&self) -> Vec<Entry> {
        self.files().into_iter().map(|(e, ..)| e).collect()
    }

    /// Every style: the person's own, and the packed ones that none of theirs stands for.
    pub fn all(&self) -> Result<Vec<Entry>> {
        let mut all = self.own();
        let packed = Pack::get()?.all();
        let theirs: HashSet<String> = all.iter().map(|e| e.id.to_ascii_lowercase()).collect();
        all.extend(packed.into_iter().filter(|e| !theirs.contains(&e.id.to_ascii_lowercase())));
        Ok(all)
    }

    /// The style `name` means: a `.csl` file's path, an id (`apa`), or a title or short title in
    /// full (`MLA`).
    pub fn find(&self, name: &str) -> Result<Style> {
        let path = Path::new(name);
        if is_file(name) {
            let xml = read(path).map_err(|e| Error::new("io", format!("{name}: {}", unread(&e))))?;
            return self.ready(describe(&xml, path)?, Some(xml));
        }
        let name = asked(name);
        let own = self.files();
        if let Some((e, xml, _)) = own.iter().find(|(e, ..)| same(&e.id, name)) {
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
        if let Some(why) = self.unread_as(name) {
            return Err(why);
        }
        let near: Vec<&str> = found.iter().take(5).map(|e| e.id.as_str()).collect();
        Err(Error::new("no_such_style", if near.is_empty() { format!("there is no style {name}") } else { format!("there is no style {name}; did you mean {}?", near.join(", ")) }))
    }

    /// The style a project's file names: as [`Self::find`], and a `.csl` file is the project's own, in
    /// its folder. The file may be anyone's: no path of it leads elsewhere, least of all to another
    /// computer (`\\host\share`), which Windows signs in to by itself.
    pub fn of_project(&self, root: &Path, name: &str) -> Result<Style> {
        if !is_file(name) {
            return self.find(name);
        }
        let (e, xml) = project_file(root, name)?;
        self.ready(e, Some(xml))
    }

    /// What the `.csl` file of a project says of itself, its id the path it is named by.
    pub fn file_of_project(&self, root: &Path, name: &str) -> Result<Entry> {
        let (e, _) = project_file(root, name)?;
        Ok(Entry { id: name.to_owned(), own: false, ..e })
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
        let own = self.files().into_iter().find(|(o, ..)| same(&o.id, parent) && o.parent.is_none());
        let now = pack.renamed(parent).unwrap_or(parent);
        let (xml, of_parent) = match own {
            Some((o, xml, _)) => (Some(xml), o.locale),
            None => (pack.style(now)?, pack.entry(now).and_then(|p| p.locale)),
        };
        let xml = xml.ok_or_else(|| Error::new("no_parent_style", no_parent(&e.id, parent)))?;
        Ok(Style { id: e.id, title: e.title, xml, locale: e.locale.or(of_parent), parent: Some(parent.to_owned()) })
    }

    /// What is wrong with a style that is only another's name: there isn't that other.
    pub(crate) fn lacks_parent(&self, id: &str, parent: &str) -> Option<String> {
        let parent = short_id(parent);
        let pack = Pack::get().ok()?;
        let there = pack.entry(pack.renamed(parent).unwrap_or(parent)).is_some_and(|e| e.parent.is_none()) || self.files().iter().any(|(o, ..)| same(&o.id, parent) && o.parent.is_none());
        (!there).then(|| no_parent(short_id(id), parent))
    }

    /// The language styles are written in when `lang` is asked for: itself, else the one its language
    /// mostly means (`de-DE` for `de`), else one near it. None when there are no words for it.
    pub fn language(lang: &str) -> Option<&'static str> {
        let all = Pack::get().ok()?.languages();
        let bare = |l: &str| l.split('-').next().unwrap_or_default().to_ascii_lowercase();
        let there = |lang: &str| all.iter().find(|l| l.eq_ignore_ascii_case(lang));
        there(lang).or_else(|| there(primary_locale(lang)?)).or_else(|| all.iter().find(|l| bare(l) == bare(lang))).copied()
    }

    /// The words of a language, for the engine: its own locale, else one of the same language.
    pub(crate) fn words(lang: &str) -> Option<String> {
        Pack::get().ok()?.locale(Self::language(lang)?)
    }

    /// What the style `xml` is, and which of the person's own [`Self::add`] would put it in the place of.
    pub fn stands_for(&self, xml: &str, path: &Path) -> Result<(Entry, Option<Entry>)> {
        let e = describe(xml, path)?;
        let before = self.files().into_iter().find(|(o, old, _)| same(&o.id, &e.id) && old != xml);
        Ok((e, before.map(|(o, ..)| o)))
    }

    /// Puts a style with the person's own. `path`: where it was, for the name of one without an id.
    pub fn add(&self, xml: &str, path: &Path) -> Result<(Entry, Added)> {
        // It would be passed over among the person's own ever after.
        if u64::try_from(xml.len()).is_ok_and(|n| n > LARGEST) {
            return Err(Error::new("invalid_style", TOO_LARGE));
        }
        let e = describe(xml, path)?;
        // One that can't be used isn't taken: its parent is there, and the engine reads it.
        self.ready(e.clone(), Some(xml.to_owned())).and_then(|s| crate::render::usable(&s).map_err(|e| unusable(&e)))?;
        let dir = self.own.as_ref().ok_or_else(|| Error::new("no_config_dir", "there is no folder for your styles on this computer"))?;
        let before = self.files().into_iter().find(|(o, ..)| same(&o.id, &e.id));
        if before.as_ref().is_some_and(|(_, old, _)| old == xml) {
            return Ok((e, Added::Same));
        }
        let io = |err: std::io::Error| Error::new("io", format!("{}: {err}", dir.display()));
        std::fs::create_dir_all(dir).map_err(io)?;
        let to = before.as_ref().map_or_else(|| free(dir, &file_name(&e.id)), |(.., p)| p.clone());
        // Whole or not at all: a style half written is one that doesn't read.
        // Each writer's own, for the app and the command line may add at once.
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let part = to.with_extension(format!("{}-{}.part", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
        if let Err(e) = std::fs::write(&part, xml).and_then(|()| std::fs::rename(&part, &to)) {
            // Nothing to say of it beside why it wasn't written.
            _ = std::fs::remove_file(&part);
            return Err(io(e));
        }
        Ok((e, if before.is_some() { Added::Replaced } else { Added::New }))
    }

    /// The file of one of the person's own, for the caller to take away.
    pub fn file(&self, id: &str) -> Result<(Entry, PathBuf)> {
        let found = self.files().into_iter().find(|(e, ..)| same(&e.id, id));
        found.map(|(e, _, p)| (e, p)).ok_or_else(|| {
            let packed = Pack::get().is_ok_and(|p| p.entry(id).is_some());
            if packed {
                Error::new("style_comes_with", format!("{id} comes with the program and stays"))
            } else {
                self.unread_as(id).unwrap_or_else(|| Error::new("no_such_style", format!("you have no style {id}")))
            }
        })
    }
}
