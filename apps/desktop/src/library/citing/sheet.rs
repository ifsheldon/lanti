//! What is laid out, all of it on threads: the styles there are, an entry as a row of the list
//! shows it, a sample of a style, a list whole, and its texts for other programs.

use super::rich::{Line, Rich};
use super::What;
use crate::brand;
use crate::library::errors;
use crate::library::export::Scope;
use crate::library::sidebar::collections;
use lanti_library::bibliography::{LeftOut, Which};
use lanti_library::{Entry, Project, scan};
use lanti_styles::render::{How, Sheet};
use lanti_styles::{Entry as Named, Format, Pack, Style, Styles};
use reader_i18n::t;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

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
}

impl In {
    /// The style itself. A project may name a `.csl` file of its own, from its folder.
    pub fn find(&self) -> Result<Style, String> {
        let file = self.root.as_ref().filter(|_| self.style.to_ascii_lowercase().ends_with(".csl")).map(|r| r.join(&self.style));
        let found = match &file {
            Some(f) => styles().find(&f.to_string_lossy()),
            None => styles().find(&self.style),
        };
        found.map_err(|e| e.message)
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
}

impl Known {
    /// Where the style `name` means is: by its id, else its name, as a project's file may have it.
    pub fn place(&self, name: &str) -> Option<usize> {
        self.by_id.get(name).copied().or_else(|| self.all.iter().position(|e| e.id.eq_ignore_ascii_case(name) || e.title == name || e.short.as_deref() == Some(name)))
    }
}

pub fn known() -> Result<Known, String> {
    let all = styles().all().map_err(|e| e.message)?;
    let languages = Pack::get().map_err(|e| e.message)?.languages().into_iter().map(str::to_owned).collect();
    let by_id = all.iter().enumerate().map(|(i, e)| (e.id.clone(), i)).collect();
    Ok(Known { all, by_id, languages })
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
    let mut out = Rich::read(&sheet.cite([0]));
    if only_number(&out)
        && let Some((_, first)) = sheet.list().entries.first()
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
    pub line: Line,
    pub hanging: bool,
}

pub fn one(of: &In, entry: Entry) -> Result<One, String> {
    let style = of.find()?;
    let list = of.sheet(&style, &[entry], Format::Html)?.list();
    let line = list.entries.first().map(|(i, e)| Line::read(*i, e)).unwrap_or_default();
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
}

/// Whether the interface's language puts a space before a bracket.
fn spaced() -> bool {
    let tag = reader_i18n::Language::current().tag();
    !["zh", "ja", "ko"].iter().any(|l| tag.starts_with(l))
}

/// A sentence that cites the first two entries, as the text of a paper would.
fn sentence(sheet: &mut Sheet, n: usize) -> (Rich, Option<Rich>) {
    if sheet.notes() {
        let mark = Rich::read("<sup>1</sup>");
        let mut note = mark.clone();
        note.text.push(' ');
        note.push(&Rich::read(&sheet.cite([0])));
        return (Rich::filled(&t::library_style_sample_one("\u{1}"), &[mark]), Some(note));
    }
    let mut cited = |i: usize| {
        let c = Rich::read(&sheet.cite([i]));
        if c.raised() || !spaced() {
            return c;
        }
        let mut out = Rich::plain(" ");
        out.push(&c);
        out
    };
    if n < 2 {
        return (Rich::filled(&t::library_style_sample_one("\u{1}"), &[cited(0)]), None);
    }
    (Rich::filled(&t::library_style_sample_two("\u{1}", "\u{2}"), &[cited(0), cited(1)]), None)
}

pub fn laid(of: &In, entries: &[Entry], what: What) -> Result<Laid, String> {
    let style = of.find()?;
    let mut sheet = of.sheet(&style, entries, Format::Html)?;
    let list = match what {
        What::List => sheet.list(),
        What::Citations => sheet.one_by_one(),
    };
    let (sentence, note) = if entries.is_empty() { <_>::default() } else { sentence(&mut sheet, entries.len()) };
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
    pub left: Vec<(String, String)>,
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

/// The whole text in one form.
pub fn text(of: &In, style: &Style, entries: &[Entry], whole: Whole, format: Format) -> Result<String, String> {
    let mut sheet = of.sheet(style, entries, format)?;
    Ok(match whole {
        Whole::List => sheet.list().text,
        Whole::Citations => sheet.one_by_one().text,
        Whole::Together => sheet.cite_all(),
    })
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
    let (html, rtf, plain) = (html?, rtf?, plain?);
    Ok(Forms { title: style.title, html, rtf, text: plain.trim_end().to_owned(), count: entries.len(), left: left.clone() })
}

/// A page with the text, for a file or the browser. `print`: it asks to be printed as it opens.
pub fn page(title: &str, body: &str, lang: &str, print: bool) -> String {
    let title = title.replace('&', "&amp;").replace('<', "&lt;");
    let lang: String = lang.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
    let script = if print { "<script>addEventListener(\"load\", () => print())</script>\n" } else { "" };
    // Serif, as a paper's own references mostly are; the page's margins are the printer's.
    format!("<!DOCTYPE html>\n<html lang=\"{lang}\">\n<head>\n<meta charset=\"utf-8\">\n<title>{title}</title>\n<style>body {{ font: 12pt serif; max-width: 44em; margin: 2em auto; padding: 0 1em }} a {{ color: inherit; text-decoration: none }} @media print {{ body {{ max-width: none; margin: 0; padding: 0 }} .csl-entry {{ break-inside: avoid }} }}</style>\n{script}</head>\n<body>\n{body}\n</body>\n</html>\n")
}
