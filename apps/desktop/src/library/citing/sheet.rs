//! What is laid out, all of it on threads: the styles there are, an entry as a row of the list
//! shows it, a sample of a style, a list whole, and its texts for other programs.

use super::rich::{Line, Rich};
use super::What;
use crate::brand;
use crate::library::{errors, notice};
use crate::library::export::Scope;
use crate::library::sidebar::collections;
use lanti_library::bibliography::{LeftOut, Which};
use lanti_library::{Entry, Project, scan};
use lanti_styles::render::{How, Sheet};
use lanti_styles::{Entry as Named, Format, Pack, Style, Styles};
use reader_i18n::t;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

/// How often one's own styles changed here: what was laid out before is by other files.
static CHANGED: AtomicU64 = AtomicU64::new(0);

pub fn changed() {
    CHANGED.fetch_add(1, Ordering::Relaxed);
}

pub fn changes() -> u64 {
    CHANGED.load(Ordering::Relaxed)
}

/// The folder with the person's own styles, which `lib style` has too.
pub fn styles() -> Styles {
    Styles::new(lanti_files::dirs::app_config_dir(brand::BUNDLE_ID).map(|d| d.join("styles")))
}

/// A style, its language where it has none of its own, and the project that may have its file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct In {
    pub style: String,
    pub lang: String,
    pub root: Option<PathBuf>,
    /// [`changes`] when it was asked for: the same style may be another file by now.
    pub changes: u64,
}

impl In {
    /// The style itself. A project may name a `.csl` file of its own, from its folder.
    pub fn find(&self) -> Result<Style, String> {
        let found = match &self.root {
            Some(root) => styles().of_project(root, &self.style),
            None => styles().find(&self.style),
        };
        found.map_err(|e| if e.code == "no_such_style" { t::library_style_missing(&self.style) } else { e.message })
    }

    pub fn sheet(&self, style: &Style, entries: &[Entry], format: Format) -> Result<Sheet, String> {
        Sheet::new(style, entries, How { format, lang: &self.lang, addresses: false }).map_err(|e| e.message)
    }
}

/// The styles there are and the languages that can be chosen, for the picker.
pub struct Known {
    pub all: Vec<Named>,
    /// Where each is among them, by its id.
    pub by_id: HashMap<String, usize>,
    pub languages: Vec<String>,
    /// Where the project's own `.csl` file is among them, by the path it is named by.
    pub project: Option<usize>,
    /// The ids that mean another style to somebody else, or none ([`Styles::private`]).
    pub private: HashSet<String>,
    /// Files among the person's styles that can't be read, by name, and why.
    pub unread: Vec<(String, String)>,
}

impl Known {
    /// Where the style `name` means is: by its id, else its name, as a project's file may have it.
    pub fn place(&self, name: &str) -> Option<usize> {
        let is = |name: &str| self.by_id.get(name).copied().or_else(|| self.all.iter().position(|e| e.id.eq_ignore_ascii_case(name) || e.title == name || e.short.as_deref() == Some(name)));
        // Else as an address, or by the name it had.
        is(name).or_else(|| is(&lanti_styles::id_now(name)))
    }
}

/// `of`: the style in use, which may be a file of the project's.
pub fn known(of: &In) -> Result<Known, String> {
    let mut all = styles().all().map_err(|e| e.message)?;
    let private = styles().private(&all);
    let languages = Pack::get().map_err(|e| e.message)?.languages().into_iter().map(str::to_owned).collect();
    let project = of.root.as_ref().filter(|_| lanti_styles::is_file(&of.style)).and_then(|r| styles().file_of_project(r, &of.style).ok());
    let project = project.map(|e| {
        all.push(e);
        all.len() - 1
    });
    let by_id = all.iter().enumerate().map(|(i, e)| (e.id.clone(), i)).collect();
    let unread = styles().unread().into_iter().map(|u| (u.name(), u.why.message)).collect();
    Ok(Known { all, by_id, languages, project, private, unread })
}

/// Numbers and brackets alone: many styles cite so, and it tells none of them from another.
fn only_number(r: &Rich) -> bool {
    !r.text.chars().any(char::is_alphabetic)
}

/// What tells a style from another on one line: how it cites, and for one that cites by number how
/// the entry begins.
pub fn sample(of: &In, entries: &[Entry]) -> Option<Rich> {
    let entries = entries.get(..1)?;
    let mut sheet = of.sheet(&of.find().ok()?, entries, Format::Html).ok()?;
    let mut out = Rich::read(&sheet.cite(0).ok()?);
    if only_number(&out)
        && let Some((_, first)) = sheet.list().ok()?.entries.first()
    {
        if !out.is_empty() {
            out.text.push('\u{2002}');
        }
        out.push(&Line::read(0, first).words);
    }
    Some(out)
}

/// What a style is called, and its sample: for Settings.
pub fn titled(of: &In, entries: &[Entry]) -> Result<(String, Option<Rich>), String> {
    Ok((of.find()?.title, sample(of, entries)))
}

/// An entry as the list of references has it: for the details pane.
pub struct One {
    pub title: String,
    /// None: the style leaves it out of its list.
    pub line: Option<Line>,
    pub hanging: bool,
}

pub fn one(of: &In, entry: Entry) -> Result<One, String> {
    let style = of.find()?;
    let list = of.sheet(&style, &[entry], Format::Html)?.list().map_err(|e| e.message)?;
    let line = list.entries.first().map(|(i, e)| Line::read(*i, e));
    Ok(One { title: style.title, line, hanging: list.hanging })
}

/// What the language of a style is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Tongue {
    /// The person's to choose.
    Free,
    /// The style's own.
    Set(String),
    /// Each entry's own.
    Each,
}

/// Entries laid out, to look at.
pub struct Laid {
    pub title: String,
    pub tongue: Tongue,
    /// How they are cited in a sentence, and the note under it for a style of footnotes.
    pub sentence: Rich,
    pub note: Option<Rich>,
    pub lines: Vec<Line>,
    pub hanging: bool,
    /// Entries that have no year, by their places; and all of their keys.
    pub no_year: Vec<bool>,
    pub keys: Vec<String>,
    /// The keys of those the style writes nothing for.
    pub skipped: Vec<String>,
}

/// Whether the interface's language puts a space before a bracket.
fn spaced() -> bool {
    let tag = reader_i18n::Language::current().tag();
    !["zh", "ja", "ko"].iter().any(|l| tag.starts_with(l))
}

/// A sentence that cites the first two entries, as the text of a paper would.
fn sentence(sheet: &mut Sheet, n: usize) -> lanti_styles::Result<(Rich, Option<Rich>)> {
    if sheet.notes() {
        let mark = Rich::read("<sup>1</sup>");
        let mut note = mark.clone();
        note.text.push(' ');
        note.push(&Rich::read(&sheet.cite(0)?));
        return Ok((Rich::filled(&t::library_style_sample_one("\u{1}"), &[mark]), Some(note)));
    }
    let mut cited = |i: usize| {
        let c = Rich::read(&sheet.cite(i)?);
        if c.raised() || !spaced() {
            return Ok(c.isolated());
        }
        // Between Arabic and a citation in Latin letters the space went to the citation's far side: a mark of
        // direction holds it to the word before.
        let mut out = Rich::plain(if reader_i18n::Language::current().rtl() { " \u{200F}" } else { " " });
        out.push(&c.isolated());
        Ok::<_, lanti_styles::Error>(out)
    };
    if n < 2 {
        return Ok((Rich::filled(&t::library_style_sample_one("\u{1}"), &[cited(0)?]), None));
    }
    Ok((Rich::filled(&t::library_style_sample_two("\u{1}", "\u{2}"), &[cited(0)?, cited(1)?]), None))
}

/// What the entries at these places are called.
fn titles_of(entries: &[Entry], places: &[usize]) -> Vec<String> {
    places.iter().filter_map(|i| entries.get(*i)).map(|e| e.title().filter(|t| !t.trim().is_empty()).unwrap_or_else(|| e.key.clone())).collect()
}

/// That the style writes nothing for the papers of these titles: Chicago's list has no place for one
/// without a year.
pub fn skipped(titles: &[String]) -> String {
    t::library_cite_skipped(titles.len() as u64, notice::some_titles(titles))
}

/// That these weren't read, by their keys.
pub fn unread(left: &[(String, String)]) -> String {
    let keys: Vec<String> = left.iter().map(|(k, _)| k.clone()).collect();
    t::library_cite_unread(keys.len() as u64, notice::some_of(&keys))
}

pub fn laid(of: &In, entries: &[Entry], what: What) -> Result<Laid, String> {
    let style = of.find()?;
    let mut sheet = of.sheet(&style, entries, Format::Html)?;
    let list = match what {
        What::List => sheet.list(),
        What::Citations => sheet.one_by_one(),
    };
    let list = list.map_err(|e| e.message)?;
    let (sentence, note) = if entries.is_empty() { <_>::default() } else { sentence(&mut sheet, entries.len()).map_err(|e| e.message)? };
    let tongue = if sheet.by_language() { Tongue::Each } else { style.locale.map_or(Tongue::Free, Tongue::Set) };
    Ok(Laid {
        title: style.title,
        tongue,
        sentence,
        note,
        lines: list.entries.iter().map(|(i, e)| Line::read(*i, e)).collect(),
        hanging: list.hanging,
        no_year: entries.iter().map(|e| e.year().is_none_or(|y| y.trim().is_empty())).collect(),
        keys: entries.iter().map(|e| e.key.clone()).collect(),
        skipped: titles_of(entries, &list.left),
    })
}

/// Where the entries come from: a few are in memory, many are read from their files again, which
/// an agent may have changed since.
pub enum Source {
    Here(Arc<[Entry]>),
    Disk(PathBuf, Scope),
}

/// Entries, and the papers that should be among them and aren't: the key, and what is wrong where.
#[derive(Clone)]
pub struct Read {
    pub entries: Arc<[Entry]>,
    pub left: Vec<(String, String)>,
}

impl Source {
    pub fn read(self) -> Result<Read, String> {
        let (root, scope) = match self {
            Source::Here(entries) => return Ok(Read { entries, left: Vec::new() }),
            Source::Disk(root, scope) => (root, scope),
        };
        let lib = scan::scan(&Project::open(&root, brand::PROJECT_FILE).map_err(|e| errors::why(&e))?);
        let picked;
        let which = match &scope {
            Scope::Project => Which::All,
            Scope::Items(dirs) => Which::Folders(dirs),
            Scope::Collection(c) => {
                picked = collections::parts(c);
                Which::In(&picked)
            }
        };
        let (entries, left) = lib.entries(which).map_err(|e| errors::why(&e))?;
        let left = left.into_iter().map(|(key, why)| match why {
            LeftOut::Unread(why) => (key, why),
            LeftOut::Elsewhere => {
                let why = format!("{key}: {}", t::library_broken_links_about());
                (key, why)
            }
        });
        Ok(Read { entries: entries.into(), left: left.collect() })
    }
}

/// A list or a citation for the clipboard, in each form programs take.
pub struct Forms {
    pub title: String,
    pub html: String,
    pub rtf: String,
    pub text: String,
    pub count: usize,
    left: Vec<(String, String)>,
    skipped: Vec<String>,
}

impl Forms {
    /// What isn't in it, and why, in as many sentences.
    pub fn left_out(&self) -> Vec<String> {
        let unread = (!self.left.is_empty()).then(|| unread(&self.left));
        unread.into_iter().chain((!self.skipped.is_empty()).then(|| skipped(&self.skipped))).collect()
    }
}

/// What is copied, or saved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Whole {
    /// The list of references.
    List,
    /// Each entry's citation, one after the other.
    Citations,
    /// One citation of all of them.
    Together,
}

/// The whole text in one form, and the places of the entries that aren't in it.
pub fn text(of: &In, style: &Style, entries: &[Entry], whole: Whole, format: Format) -> Result<(String, Vec<usize>), String> {
    let mut sheet = of.sheet(style, entries, format)?;
    let list = match whole {
        Whole::List => sheet.list(),
        Whole::Citations => sheet.one_by_one(),
        Whole::Together => return sheet.cite_all().map_err(|e| e.message),
    };
    list.map(|l| (l.text, l.left)).map_err(|e| e.message)
}

pub fn forms(of: &In, read: &Read, whole: Whole) -> Result<Forms, String> {
    let Read { entries, left } = read;
    if entries.is_empty() {
        return Err(t::library_cite_nothing().to_owned());
    }
    let style = of.find()?;
    let write = |format| text(of, &style, entries, whole, format);
    // Side by side: 5000 entries take most of a second in each.
    let (html, rtf, plain) = std::thread::scope(|s| {
        let (html, rtf) = (s.spawn(|| write(Format::Html)), s.spawn(|| write(Format::Rtf)));
        let plain = write(Format::Text);
        // A panic there is this job's own, which says so.
        let done = |r: std::thread::Result<_>| r.unwrap_or_else(|p| std::panic::resume_unwind(p));
        (done(html.join()), done(rtf.join()), plain)
    });
    let ((html, _), (rtf, _), (plain, out)) = (html?, rtf?, plain?);
    let skipped = titles_of(entries, &out);
    // Nothing goes over what the clipboard has.
    if skipped.len() == entries.len() {
        return Err(self::skipped(&skipped));
    }
    Ok(Forms { title: style.title, html, rtf, text: plain.trim_end().to_owned(), count: entries.len() - skipped.len(), left: left.clone(), skipped })
}
