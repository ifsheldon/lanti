//! Entries laid out in a style: citations, and a list of references as a whole text.
//!
//! The text around the entries is Zotero's (`cite.js`: `makeFormattedBibliographyOrCitationList`,
//! `makeFormattedBibliography`, `getBibliographyFormatParameters`), Copyright © 2009 Center for
//! History and New Media, George Mason University, licensed under the GNU Affero General Public
//! License, version 3 or later.

use crate::shelf::{Style, Styles, unusable};
use crate::{Result, abbreviations};
use ref_styles::{Bibliography, Citation, Cite, Engine, Format, Options, nothing};
use ref_formats::bibtex::Entry;
use ref_formats::cite;
use std::collections::HashSet;
use std::fmt::Write as _;

/// How entries are laid out, beside the style.
#[derive(Clone, Copy, Debug)]
pub struct How<'a> {
    pub format: Format,
    /// The language, where the style doesn't have its own.
    pub lang: &'a str,
    /// An article with pages has its address too.
    pub addresses: bool,
}

/// A style with the entries it lays out.
pub struct Sheet {
    engine: Engine,
    /// The style's, for what goes wrong with it.
    id: String,
    format: Format,
    notes: bool,
    /// Each entry's data as web pages carry it, for other programs to find there; only for HTML.
    data: Vec<String>,
    count: usize,
}

/// A list of references.
#[derive(Clone, Debug, Default)]
pub struct List {
    pub text: String,
    /// What each entry of it is, in its order: which of the entries given, and its text.
    pub entries: Vec<(usize, String)>,
    /// Those the style writes nothing for, by their places: Chicago's list leaves out what has no year.
    pub left: Vec<usize>,
    /// The style has no list of references: these are its citations, one for each entry.
    pub citations: bool,
    /// An entry's lines after its first are set in.
    pub hanging: bool,
}

/// Styles whose subtitles begin with a capital though their titles are left as they are
/// (`uppercaseSubtitlesRE`).
fn capital_subtitles(id: &str) -> bool {
    ["apa", "academy-of-management"].iter().any(|s| id.strip_prefix(s).is_some_and(|r| r.is_empty() || r.starts_with('-'))) || id.starts_with("freshwater-science")
}

fn engine(style: &Style, lang: &str, format: Format) -> std::result::Result<Engine, ref_styles::Error> {
    let forced = style.parent.is_some() && style.locale.is_some();
    let lang = style.locale.as_deref().unwrap_or(lang);
    let options = Options { capital_subtitles: [Some(&style.id), style.parent.as_ref()].into_iter().flatten().any(|i| capital_subtitles(i)), links: true };
    Engine::new(&style.xml, &Styles::words, lang, forced, format, options)
}

/// Whether the engine takes the style, and gets to the end of an entry with it.
pub(crate) fn usable(style: &Style) -> std::result::Result<(), ref_styles::Error> {
    let mut e = engine(style, "en-US", Format::Text)?;
    let entry = serde_json::json!({ "id": "1", "type": "article-journal", "title": "A title", "container-title": "A journal", "author": [{ "family": "Doe", "given": "Jane" }], "issued": { "date-parts": [[2020, 1, 1]] }, "volume": "1", "page": "1-9" });
    e.set_entries(vec![ref_styles::Item::read(&entry, false)])?;
    e.alone(&Citation { cites: vec![Cite::default()], ..Citation::default() })?;
    e.bibliography().map(|_| ())
}

/// How an entry is read for a style.
#[derive(Clone, Copy)]
struct Read<'a> {
    event: bool,
    /// The style has journals' names in short.
    short: bool,
    by_language: bool,
    how: How<'a>,
}

impl Read<'_> {
    /// The entry as the engine takes it, and what a web page carries of it.
    fn entry(&self, e: &Entry) -> (ref_styles::Item, String) {
        let mut v = cite::entry(e, self.how.addresses);
        if self.event && let Some(t) = v.get("event-title").cloned() {
            v.insert("event".into(), t);
        }
        // A web site's or a programme's name isn't shortened, though Zotero would.
        let serial = v.get("type").and_then(|t| t.as_str()).is_some_and(|t| matches!(t, "article-journal" | "paper-conference"));
        if self.short && serial && !v.contains_key("journalAbbreviation") && !v.contains_key("container-title-short")
            && let Some(s) = v.get("container-title").and_then(|t| abbreviations::shorten(t.as_str()?))
        {
            v.insert("container-title-short".into(), s.into());
        }
        // Latin letters are read as English, which such a style writes `et al.` for: without a
        // language it would write 等. Elsewhere it would change how a foreign author of a Chinese title is written.
        let guess = if !self.by_language || v.contains_key("language") { None } else { v.get("title").and_then(|t| Some(cite::language_of(t.as_str()?).unwrap_or("en"))) };
        let data = if self.how.format == Format::Html { ref_formats::to_context_object(&ref_formats::from_bibtex(e)) } else { String::new() };
        let mut item = ref_styles::Item::read(&serde_json::Value::Object(v), false);
        if let Some(l) = guess {
            item.language = Some(l.to_owned());
        }
        (item, data)
    }
}

impl Sheet {
    pub fn new(style: &Style, entries: &[Entry], how: How) -> Result<Self> {
        let mut engine = engine(style, how.lang, how.format).map_err(|e| unusable(&e).of(&style.id))?;
        let read = Read {
            // `event` is CSL 1.0's name for `event-title`: a style that doesn't know the new one means it.
            event: !style.xml.contains("event-title"),
            short: style.xml.contains("container-title-short") || style.xml.contains("container-title") && style.xml.contains("form=\"short\""),
            by_language: engine.by_language(),
            how,
        };
        // Each by itself, and as long together as laying them out: on every processor.
        let threads = std::thread::available_parallelism().map_or(1, usize::from);
        let size = entries.len().div_ceil(threads).max(32);
        let read: Vec<(ref_styles::Item, String)> = if entries.len() <= size {
            entries.iter().map(|e| read.entry(e)).collect()
        } else {
            std::thread::scope(|s| {
                #[expect(clippy::needless_collect, reason = "all of them start before the first is waited for")]
                let parts: Vec<_> = entries.chunks(size).map(|part| s.spawn(move || part.iter().map(|e| read.entry(e)).collect::<Vec<_>>())).collect();
                // A thread that broke off breaks this one off, as it would have without them.
                parts.into_iter().flat_map(|p| p.join().unwrap_or_else(|e| std::panic::resume_unwind(e))).collect()
            })
        };
        let (items, data) = read.into_iter().unzip();
        engine.set_entries(items).map_err(|e| unusable(&e).of(&style.id))?;
        let notes = ref_styles::head(&style.xml).is_ok_and(|h| h.notes);
        Ok(Self { engine, id: style.id.clone(), format: how.format, notes, data, count: entries.len() })
    }

    /// The style writes each entry in the entry's own language.
    pub fn by_language(&self) -> bool {
        self.engine.by_language()
    }

    /// Its citations are footnotes.
    pub fn notes(&self) -> bool {
        self.notes
    }

    /// The citation of one entry, by its place; empty when the style writes nothing for it.
    pub fn cite(&mut self, item: usize) -> Result<String> {
        Ok(self.citation(vec![Cite { item, ..Cite::default() }])?.0)
    }

    /// One citation of all of them, as [`Self::citation_text`].
    pub fn cite_all(&mut self) -> Result<(String, Vec<usize>)> {
        self.citation_text((0..self.count).map(|item| Cite { item, ..Cite::default() }).collect())
    }

    /// A citation in the text or in a note, by itself, and the entries the style writes nothing for:
    /// they aren't in it. The engine would put an error in English there, for a paper to be printed with.
    fn citation(&mut self, mut cites: Vec<Cite>) -> Result<(String, Vec<usize>)> {
        let mut write = |cites: &[Cite]| {
            let text = self.engine.citations(&[Citation { cites: cites.to_vec(), ..Citation::default() }]).map_err(|e| unusable(&e).of(&self.id))?.concat();
            // It is said of the first alone; another is passed over without a word.
            Ok::<_, crate::Error>(if nothing(&text) { String::new() } else { text })
        };
        let alone: Vec<bool> = if cites.len() > 1 { cites.iter().map(|c| Ok(!write(std::slice::from_ref(c))?.is_empty())).collect::<Result<_>>()? } else { Vec::new() };
        let mut left: Vec<usize> = cites.iter().zip(&alone).filter(|(_, there)| !**there).map(|(c, _)| c.item).collect();
        if !left.is_empty() {
            cites.retain(|c| !left.contains(&c.item));
        }
        let text = if cites.is_empty() { String::new() } else { write(&cites)? };
        if text.trim().is_empty() {
            left.extend(cites.iter().map(|c| c.item));
        }
        Ok((text, left))
    }

    /// A citation as a whole text of the format (RTF needs something around it), and the entries that
    /// aren't in it, for the style writes nothing for them.
    pub fn citation_text(&mut self, cites: Vec<Cite>) -> Result<(String, Vec<usize>)> {
        let (text, left) = self.citation(cites)?;
        Ok((if self.format == Format::Rtf && !text.is_empty() { format!("{{\\rtf {text}}}") } else { text }, left))
    }

    /// The list of references; a style without one lists a citation for each entry.
    pub fn list(&mut self) -> Result<List> {
        match self.engine.bibliography().map_err(|e| unusable(&e).of(&self.id))? {
            Some(b) => Ok(self.references(b)),
            None => self.one_by_one(),
        }
    }

    fn references(&self, b: Bibliography) -> List {
        let text = match self.format {
            Format::Html => self.html(&b),
            Format::Rtf => rtf(&b),
            // A line between two entries, or they would be one paragraph.
            Format::Markdown => format!("{}\n", b.entries.iter().map(|e| e.trim()).collect::<Vec<_>>().join("\n\n")),
            Format::Text => b.entries.concat(),
        };
        let there: HashSet<usize> = b.ids.iter().copied().collect();
        let left = (0..self.count).filter(|i| !there.contains(i)).collect();
        List { text, left, entries: b.ids.into_iter().zip(b.entries.into_iter().map(|e| e.trim().to_owned())).collect(), citations: false, hanging: b.hanging }
    }

    /// A citation for each entry, one after the other.
    pub fn one_by_one(&mut self) -> Result<List> {
        let (entries, left): (Vec<_>, Vec<_>) = (0..self.count).map(|i| Ok((i, self.cite(i)?))).collect::<Result<Vec<_>>>()?.into_iter().partition(|(_, t)| !t.trim().is_empty());
        let left = left.into_iter().map(|(i, _)| i).collect();
        let all = || entries.iter().map(|(_, t)| t.as_str());
        let numbered = |sep: &str| all().enumerate().map(|(i, t)| format!("{}. {t}{sep}", i + 1)).collect::<String>();
        let join = |sep| all().collect::<Vec<_>>().join(sep);
        let text = match (self.format, self.notes) {
            (Format::Html, true) => format!("<ol>\n\t<li>{}</li>\n</ol>", join("</li>\n\t<li>")),
            (Format::Html, false) => join("<br />"),
            (Format::Text | Format::Markdown, true) => numbered("\n"),
            (Format::Text, false) => format!("{}\n", join("\n")),
            (Format::Markdown, false) => format!("{}\n", join("\n\n")),
            (Format::Rtf, true) => {
                let mut out = RTF_LIST.to_owned();
                for (i, t) in all().enumerate() {
                    // Written to a `String`: it can't fail.
                    _ = writeln!(out, "{{\\listtext {}.\t}}{t}\\", i + 1);
                }
                out.push('}');
                out
            }
            (Format::Rtf, false) => format!("{{\\rtf \n{}\n}}", join("\\\n")),
        };
        Ok(List { text, entries, left, citations: true, hanging: false })
    }

    /// The entries in one `<div>`, with what a page needs to show them as the style has them.
    fn html(&self, b: &Bibliography) -> String {
        const LEFT: &str = "<div class=\"csl-left-margin\">";
        const RIGHT: &str = "<div class=\"csl-right-inline\">";
        const ENTRY: &str = "<div class=\"csl-entry\">";
        let columns = b.entries.iter().any(|e| e.contains(LEFT));
        // One of the characters is mostly a point, which is narrow.
        let offset = b.offset.saturating_sub(2).max(1);
        let aligned = b.second_field.is_some();
        // Whole lines, as Zotero has them, and never closer than letters with accents need.
        let line = if b.line_spacing.trunc() <= 1.35 { 1.35 } else { b.line_spacing.trunc() };
        let hanging = if b.hanging && !columns { "margin-left: 2em; text-indent:-2em;" } else { "" };
        let mut out = format!("<div class=\"csl-bib-body\" style=\"line-height: {line}; {hanging}\">\n");
        let left = format!("<div class=\"csl-left-margin\" style=\"float: left; padding-right: 0.5em;{}\">", if aligned { format!("text-align: right; width: {offset}em;") } else { String::new() });
        let margin = if aligned { format!("{offset}.5") } else { "0".to_owned() };
        let right = format!("<div class=\"csl-right-inline\" style=\"margin: 0 .4em 0 {margin}em;{}\">", if b.hanging { "padding-left: 2em; text-indent:-2em;" } else { "" });
        let gap = b.entry_spacing.trunc();
        for (i, (e, id)) in b.entries.iter().zip(&b.ids).enumerate() {
            let mut style = String::new();
            if columns {
                style.push_str("clear: left; ");
            }
            if gap > 0.0 && i + 1 < b.entries.len() {
                _ = write!(style, "margin-bottom: {gap}em;");
            }
            let entry = if style.is_empty() { ENTRY.to_owned() } else { format!("<div class=\"csl-entry\" style=\"{style}\">") };
            let e = e.replace(ENTRY, &entry).replace(LEFT, &left).replace(RIGHT, &right).replace("<div class=\"csl-indent\">", "<div class=\"csl-indent\" style=\"margin: .5em 0 0 2em; padding: 0 0 .2em .5em; border-left: 5px solid #ccc;\">");
            out.push_str(&e);
            if let Some(d) = self.data.get(*id).filter(|d| !d.is_empty()) {
                _ = writeln!(out, "  <span class=\"Z3988\" title=\"{}\"></span>", d.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;"));
            }
        }
        out.push_str("</div>");
        out
    }
}

/// A page with the text, for a file or the browser. `print`: it asks to be printed as it opens.
pub fn page(title: &str, body: &str, lang: &str, print: bool) -> String {
    let title = title.replace('&', "&amp;").replace('<', "&lt;");
    let lang: String = lang.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
    // Styles and papers come from anywhere. Their words are escaped, and were one not, the page still
    // loads nothing and runs nothing but this script, which it knows by its hash.
    let (script, may) = if print { ("<script>addEventListener(\"load\", () => print())</script>\n", "; script-src 'sha256-J5NSipANhYp+johxQ2fsIDIJyq73eQLBgxNdXub5fII='") } else { ("", "") };
    // Serif, as a paper's own references mostly are; the page's margins are the printer's.
    format!("<!DOCTYPE html>\n<html lang=\"{lang}\">\n<head>\n<meta charset=\"utf-8\">\n<meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; style-src 'unsafe-inline'{may}\">\n<title>{title}</title>\n<style>body {{ font: 12pt serif; max-width: 44em; margin: 2em auto; padding: 0 1em }} a {{ color: inherit; text-decoration: none }} @media print {{ body {{ max-width: none; margin: 0; padding: 0 }} .csl-entry {{ break-inside: avoid }} }}</style>\n{script}</head>\n<body>\n{body}\n</body>\n</html>\n")
}

const RTF_LIST: &str = "{\\rtf \n{\\*\\listtable{\\list\\listtemplateid1\\listhybrid{\\listlevel\\levelnfc0\\levelnfcn0\\leveljc0\\leveljcn0\\levelfollow0\\levelstartat1\\levelspace360\\levelindent0{\\*\\levelmarker \\{decimal\\}.}{\\leveltext\\leveltemplateid1\\'02\\'00.;}{\\levelnumbers\\'01;}\\fi-360\\li720\\lin720 }{\\listname ;}\\listid1}}\n{\\*\\listoverridetable{\\listoverride\\listid1\\listoverridecount0\\ls1}}\n\\tx720\\li720\\fi-480\\ls1\\ilvl0\n";

/// In twentieths of a point: half an inch is 720, a line 240.
fn rtf(b: &Bibliography) -> String {
    let (mut tabs, mut indent, mut first) = (None, 0, 0i64);
    if b.hanging {
        (indent, first) = (720, -720);
    } else if let Some(align) = b.second_field.as_deref() {
        // Right for `[1]` and `1.`, which nearly all are.
        let at = 24 + i64::try_from(b.offset).unwrap_or(0) * 120;
        first = -at;
        if align == "margin" {
            tabs = Some(0);
        } else {
            (tabs, indent) = (Some(at), at);
        }
    }
    let tabs = tabs.map_or_else(String::new, |t| format!("\\tx{t} "));
    let entries: String = b.entries.iter().map(|e| format!("{e}\\\r\n")).collect();
    format!("{{\\rtf {tabs}\\li{indent} \\fi{first} \\sl{} \\slmult1 \\sa{} {entries}}}", 240.0 * b.line_spacing, 240.0 * b.entry_spacing)
}
