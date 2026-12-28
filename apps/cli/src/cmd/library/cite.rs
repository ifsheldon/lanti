//! `lib cite`: items as citations or a list of references, in a citation style.

use super::exits::Own;
use super::common::{ProjectDoc, fail, project, project_doc, read_all, warn};
use super::style::{failed, own_styles};
use super::{ProjectArgs, schema};
use crate::Global;
use crate::out::{Fail, emit, note, print_json};
use clap::{Args, ValueEnum};
use lanti_library::bibliography::{LeftOut, Which};
use lanti_library::fsio;
use lanti_styles::Styles;
use lanti_styles::render::{How, Sheet, page};
use ref_styles::{Cite, Format, parse_locator};
use schemars::JsonSchema;
use serde::Serialize;
use std::collections::HashMap;
use std::path::Path;

/// The style where neither the command nor the project names one.
const STYLE: &str = "apa";

#[derive(Clone, Copy, PartialEq, Eq, Debug, ValueEnum)]
pub enum FormatArg {
    Html,
    Rtf,
    Markdown,
    Text,
}

impl FormatArg {
    fn from_path(path: &str) -> Option<Self> {
        Some(match Path::new(path).extension()?.to_string_lossy().to_ascii_lowercase().as_str() {
            "html" | "htm" => Self::Html,
            "rtf" => Self::Rtf,
            "md" | "markdown" => Self::Markdown,
            "txt" => Self::Text,
            _ => return None,
        })
    }

    fn id(self) -> &'static str {
        match self {
            Self::Html => "html",
            Self::Rtf => "rtf",
            Self::Markdown => "markdown",
            Self::Text => "text",
        }
    }
}

impl From<FormatArg> for Format {
    fn from(f: FormatArg) -> Self {
        match f {
            FormatArg::Html => Self::Html,
            FormatArg::Rtf => Self::Rtf,
            FormatArg::Markdown => Self::Markdown,
            FormatArg::Text => Self::Text,
        }
    }
}

#[derive(Args, Debug)]
pub struct CiteArgs {
    /// The items, by their citation keys: those given are one citation, `(Doe, 2009; Roe, 2012)`.
    #[arg(value_name = "KEY", value_parser = super::item_ref::key_arg, required_unless_present_any = ["collection", "bibliography", "each"])]
    pub keys: Vec<String>,
    /// The list of references instead: of the items given, or of the whole project without any.
    #[arg(long)]
    pub bibliography: bool,
    /// Each item's citation by itself, one after the other, instead of the list of references: of the items given, or of the whole project without any.
    #[arg(long, conflicts_with = "bibliography")]
    pub each: bool,
    /// The list of references of what is in this collection and those under it.
    #[arg(long, value_name = "PATH", conflicts_with = "keys")]
    pub collection: Option<String>,
    /// The style: its id (`ieee`), its name, or a .csl file. Without it the project's (`style` in its file), else APA. `lib style search` finds one.
    #[arg(long, value_name = "STYLE")]
    pub style: Option<String>,
    /// The language (`en-GB`, `zh-CN`), for a style that doesn't have its own. Without it the project's (`locale` in its file), else American English.
    #[arg(long, value_name = "LANG")]
    pub locale: Option<String>,
    /// The place in the item cited: `"p. 5"`, `"chap. 3"`, `"fig. 2"`; a number alone is a page. For one item.
    #[arg(long, value_name = "PLACE", conflicts_with_all = ["bibliography", "collection", "each"])]
    pub locator: Option<String>,
    /// Text before the citation, inside its brackets: `"see "`.
    #[arg(long, value_name = "TEXT", conflicts_with_all = ["bibliography", "collection", "each"])]
    pub prefix: Option<String>,
    /// Text after it.
    #[arg(long, value_name = "TEXT", conflicts_with_all = ["bibliography", "collection", "each"])]
    pub suffix: Option<String>,
    /// Leave the authors out, for a sentence that names them: `(2009)`.
    #[arg(long, conflicts_with_all = ["bibliography", "collection", "each"])]
    pub suppress_author: bool,
    /// Give the web address of articles that have page numbers too.
    #[arg(long)]
    pub urls: bool,
    /// What to write; without it, what the output's extension says (.html, .rtf, .md, .txt), else text.
    #[arg(long, value_enum, value_name = "FORMAT")]
    pub format: Option<FormatArg>,
    /// Write it to this file (atomically) instead of stdout; `-` is stdout.
    #[arg(short, long, value_name = "PATH")]
    pub output: Option<String>,
}

/// An entry of a list of references, or a citation.
#[derive(Serialize, JsonSchema)]
pub struct CitedDoc {
    /// The items it is of: more than one only in a citation.
    keys: Vec<String>,
    text: String,
}

/// `lanti.lib-cite/1`
#[derive(Serialize, JsonSchema)]
pub struct LibCiteDoc {
    schema: String,
    project: ProjectDoc,
    /// The style's id, and its name.
    style: String,
    style_title: String,
    /// The language it is in.
    locale: String,
    /// `html`, `rtf`, `markdown` or `text`.
    format: String,
    /// `citation`, `bibliography`, or `citations`: each item's by itself, with --each or in a style that has no list of references.
    kind: String,
    entries: Vec<CitedDoc>,
    /// Items left out: their ref.bib doesn't read, they are another project's, linked here, and aren't there, or the style writes nothing for them (Chicago's list has no place for a paper without a year).
    skipped: Vec<String>,
    /// The file written, with -o.
    output: Option<String>,
    /// The whole text, without -o.
    #[serde(skip_serializing_if = "Option::is_none")]
    text: Option<String>,
}

pub(super) fn run(a: &CiteArgs, at: &ProjectArgs, g: &Global) -> Result<(), Fail> {
    let listed = a.bibliography || a.each || a.collection.is_some();
    if a.keys.len() > 1 && (a.locator.is_some() || a.prefix.is_some() || a.suffix.is_some() || a.suppress_author) {
        return Err(Fail::usage("--locator, --prefix, --suffix and --suppress-author are for one item"));
    }
    let to_file = a.output.as_deref().filter(|o| *o != "-");
    let format = a.format.or_else(|| FormatArg::from_path(to_file?)).unwrap_or(FormatArg::Text);
    let p = project(at)?;
    let asked = a.style.as_deref().or(p.config.style.as_deref()).unwrap_or(STYLE);
    // The project's own `.csl` is found from the project, wherever the command is run.
    let own = a.style.is_none();
    if lanti_styles::is_file(asked) {
        crate::confine::read(&if own { p.root.join(asked).to_string_lossy().into_owned() } else { asked.to_owned() })?;
    }
    let style = if own { own_styles().of_project(&p.root, asked) } else { own_styles().find(asked) }.map_err(failed)?;
    if let Some(l) = a.locale.as_deref().filter(|l| Styles::language(l).is_none()) {
        return Err(Fail::usage(format!("--locale {l}: styles aren't written in that language here; en-GB, zh-CN and fr-FR are some they are")));
    }
    let lang = a.locale.as_deref().or(p.config.locale.as_deref()).map_or("en-US", |l| {
        Styles::language(l).unwrap_or_else(|| {
            warn(format!("styles aren't written in the project's language, {l}; this is in American English"));
            "en-US"
        })
    });
    if let (Some(own), Some(asked)) = (&style.locale, &a.locale)
        && own != asked
    {
        warn(format!("{} is always in {own}", style.id));
    }
    let lib = read_all(&p);
    let within = a.collection.as_deref().map(|c| lib.collection(c)).transpose().map_err(fail)?;
    let which = match &within {
        Some(c) => Which::In(c),
        None if a.keys.is_empty() => Which::All,
        None => Which::Keys(&a.keys),
    };
    let (entries, left) = lib.entries(which).map_err(fail)?;
    for (key, why) in &left {
        warn(match why {
            LeftOut::Unread(why) => format!("left out {key}: {why}"),
            LeftOut::Elsewhere => format!("left out {key}: it is linked from another project, and isn't there"),
        });
    }
    // Nothing isn't a citation, and least of all one to write over a file.
    if entries.is_empty() {
        return Err(Fail::of(Own::NothingToCite, "there is nothing to cite"));
    }
    let mut sheet = Sheet::new(&style, &entries, How { format: format.into(), lang, addresses: a.urls }).map_err(failed)?;
    let key = |i: usize| entries.get(i).map(|e| e.key.clone()).unwrap_or_default();
    let (kind, text, cited, out) = if listed {
        let list = if a.each { sheet.one_by_one() } else { sheet.list() }.map_err(failed)?;
        let cited = list.entries.into_iter().map(|(i, text)| CitedDoc { keys: vec![key(i)], text }).collect::<Vec<_>>();
        (if list.citations { "citations" } else { "bibliography" }, list.text, cited, list.left)
    } else {
        // In the order given, which a style that doesn't sort keeps.
        let place: HashMap<String, usize> = entries.iter().enumerate().map(|(i, e)| (e.key.to_ascii_lowercase(), i)).collect();
        let mut order: Vec<usize> = Vec::new();
        for i in a.keys.iter().filter_map(|k| place.get(&k.to_ascii_lowercase())) {
            if !order.contains(i) {
                order.push(*i);
            }
        }
        let (label, locator) = a.locator.as_deref().map_or(("", ""), parse_locator);
        let cites: Vec<Cite> = order
            .iter()
            .map(|&item| {
                let mut c = Cite::new(item);
                (c.label, c.locator) = (label.into(), locator.into());
                c.prefix = a.prefix.clone().unwrap_or_default();
                c.suffix = a.suffix.clone().unwrap_or_default();
                c.suppress_author = a.suppress_author;
                c
            })
            .collect();
        let (text, out) = sheet.citation_text(cites).map_err(failed)?;
        let there = order.into_iter().filter(|i| !out.contains(i)).map(key).collect();
        ("citation", text.clone(), vec![CitedDoc { keys: there, text }], out)
    };
    let mut skipped: Vec<String> = left.into_iter().map(|(key, _)| key).collect();
    for key in out.iter().map(|i| key(*i)) {
        warn(format!("left out {key}: {} writes nothing for it; it may lack something the style needs, such as the year", style.title));
        skipped.push(key);
    }
    if out.len() == entries.len() {
        return Err(Fail::of(Own::NothingToCite, format!("{} writes nothing for {}", style.title, if out.len() == 1 { "this item" } else { "any of these items" })));
    }
    if let Some(o) = to_file {
        crate::confine::write(o)?;
        // A file by itself says what it is written in; a part of a page is what stdout gives.
        let page = (format == FormatArg::Html).then(|| page(&style.title, &text, style.locale.as_deref().unwrap_or(lang), false));
        fsio::save(Path::new(o), page.as_ref().unwrap_or(&text).as_bytes()).map_err(fail)?;
    }
    if g.json {
        let locale = style.locale.clone().unwrap_or_else(|| lang.to_owned());
        print_json(&LibCiteDoc {
            schema: schema("lib-cite"),
            project: project_doc(&p),
            style: style.id,
            style_title: style.title,
            locale,
            format: format.id().into(),
            kind: kind.into(),
            entries: cited,
            skipped,
            output: to_file.map(str::to_owned),
            text: to_file.is_none().then_some(text),
        })?;
    } else if let Some(o) = to_file {
        note(format!("wrote {} to {o} in {}", if listed { format!("{} entries", cited.len()) } else { "the citation".into() }, style.title));
    } else {
        emit(text.as_bytes())?;
        if !text.is_empty() && !text.ends_with('\n') {
            emit(b"\n")?;
        }
    }
    Ok(())
}
