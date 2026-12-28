//! `lib style`: the citation styles there are, and the person's own.

use super::exits::{Own, exit_of};
use super::common::{fail, warn};
use super::schema;
use crate::Global;
use crate::brand;
use crate::out::{BIN, Fail, line, note, print_json};
use clap::{Args, Subcommand, ValueEnum};
use lanti_library::delete::Trash as _;
use lanti_files::dirs;
use lanti_library::net::{Address, DownloadOptions, Net};
use lanti_styles::{Added, Entry, Error, Filter, Kind, LARGEST, MOST, Problem, Styles};
use schemars::JsonSchema;
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Args, Debug)]
pub struct StyleArgs {
    #[command(subcommand)]
    pub command: StyleCommand,
}

#[derive(Subcommand, Debug)]
pub enum StyleCommand {
    /// Find a style by its name or short name (`jama`, `7714`, `nature`); all of them without words.
    Search(StyleSearchArgs),
    /// The styles you added.
    List,
    /// Add your own style: a .csl file, or the address of one. One you added before with the same id is replaced.
    Add(StyleAddArgs),
    /// Take away a style you added; its file goes to the system's trash.
    Remove(StyleRemoveArgs),
    /// Say what is wrong in a .csl file, with its lines; exits 1 when there is something.
    Check(StyleCheckArgs),
}

#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum KindArg {
    /// (Doe, 2009)
    AuthorDate,
    /// (Doe 12)
    Author,
    /// [1]
    Numeric,
    /// [Doe09]
    Label,
    /// Footnotes.
    Note,
}

impl From<KindArg> for Kind {
    fn from(k: KindArg) -> Self {
        match k {
            KindArg::AuthorDate => Self::AuthorDate,
            KindArg::Author => Self::Author,
            KindArg::Numeric => Self::Numeric,
            KindArg::Label => Self::Label,
            KindArg::Note => Self::Note,
        }
    }
}

#[derive(Args, Debug)]
pub struct StyleSearchArgs {
    #[arg(value_name = "WORDS")]
    pub words: Vec<String>,
    /// Only those that cite so.
    #[arg(long, value_enum, value_name = "KIND")]
    pub kind: Option<KindArg>,
    /// Only those of this subject: `biology`, `history`, `law`, `medicine`…
    #[arg(long, value_name = "SUBJECT")]
    pub field: Option<String>,
    /// At most so many; 0 for all.
    #[arg(long, value_name = "N", default_value_t = 20)]
    pub limit: usize,
}

#[derive(Args, Debug)]
pub struct StyleAddArgs {
    #[arg(value_name = "FILE|URL")]
    pub from: String,
}

#[derive(Args, Debug)]
pub struct StyleRemoveArgs {
    /// The style's id, as `lib style list` gives it.
    #[arg(value_name = "ID")]
    pub id: String,
}

#[derive(Args, Debug)]
pub struct StyleCheckArgs {
    #[arg(value_name = "FILE")]
    pub file: PathBuf,
}

/// A citation style.
#[derive(Serialize, JsonSchema)]
pub struct StyleDoc {
    /// What `lib cite --style` takes.
    id: String,
    title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    short_title: Option<String>,
    /// How it cites: `author-date`, `author`, `numeric`, `label` or `note`.
    #[serde(skip_serializing_if = "Option::is_none")]
    kind: Option<String>,
    /// The subjects it is for.
    fields: Vec<String>,
    /// The one language it is written in, when it has one.
    #[serde(skip_serializing_if = "Option::is_none")]
    locale: Option<String>,
    /// The style it is laid out exactly as.
    #[serde(skip_serializing_if = "Option::is_none")]
    same_as: Option<String>,
    /// The day its authors changed it last.
    #[serde(skip_serializing_if = "String::is_empty")]
    updated: String,
    /// You added it.
    own: bool,
}

impl From<&Entry> for StyleDoc {
    fn from(e: &Entry) -> Self {
        Self { id: e.id.clone(), title: e.title.clone(), short_title: e.short.clone(), kind: e.kind.map(|k| k.id().to_owned()), fields: e.fields.clone(), locale: e.locale.clone(), same_as: e.parent.clone(), updated: e.updated.clone(), own: e.own }
    }
}

/// `lanti.lib-style-search/1`: of `search` and `list`.
#[derive(Serialize, JsonSchema)]
pub struct LibStyleSearchDoc {
    schema: String,
    /// How many there are, those past --limit too.
    total: usize,
    styles: Vec<StyleDoc>,
    /// Of `list`: files among your styles that can't be read as one.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    unread: Vec<UnreadDoc>,
}

#[derive(Serialize, JsonSchema)]
pub struct UnreadDoc {
    file: String,
    why: String,
}

/// `lanti.lib-style-add/1`
#[derive(Serialize, JsonSchema)]
pub struct LibStyleAddDoc {
    schema: String,
    style: StyleDoc,
    /// `new`, `replaced`, or `same`: that very file was there.
    added: String,
    problems: Vec<ProblemDoc>,
}

/// `lanti.lib-style-remove/1`
#[derive(Serialize, JsonSchema)]
pub struct LibStyleRemoveDoc {
    schema: String,
    style: StyleDoc,
}

/// Something wrong in a style.
#[derive(Serialize, JsonSchema)]
pub struct ProblemDoc {
    line: usize,
    message: String,
    /// The style can't be used so.
    fatal: bool,
}

impl From<Problem> for ProblemDoc {
    fn from(p: Problem) -> Self {
        Self { line: p.line, message: p.message, fatal: p.fatal }
    }
}

/// `lanti.lib-style-check/1`
#[derive(Serialize, JsonSchema)]
pub struct LibStyleCheckDoc {
    schema: String,
    file: String,
    /// It can be used.
    usable: bool,
    problems: Vec<ProblemDoc>,
}

pub(super) fn own_styles() -> Styles {
    Styles::new(dirs::app_config_dir(brand::BUNDLE_ID).map(|d| d.join("styles")))
}

pub(super) fn failed(e: Error) -> Fail {
    let hint = match e.code {
        "no_such_style" => Some(format!("`{BIN} lib style search` finds one")),
        "invalid_style" => Some(format!("`{BIN} lib style check FILE` says where")),
        _ => None,
    };
    let f = Fail::new(e.code, exit_of(e.code), e.message);
    match hint {
        Some(h) => f.hint(h),
        None => f,
    }
}

pub fn run(a: &StyleArgs, g: &Global) -> Result<(), Fail> {
    match &a.command {
        StyleCommand::Search(x) => find(x, g),
        StyleCommand::List => {
            let (own, unread) = (own_styles().own(), own_styles().unread());
            for u in &unread {
                warn(format!("{}: {}", u.file.display(), u.why));
            }
            let none = own.is_empty() && unread.is_empty();
            let unread = unread.into_iter().map(|u| UnreadDoc { file: u.file.to_string_lossy().into_owned(), why: u.why.message }).collect();
            say(&own.iter().collect::<Vec<_>>(), own.len(), unread, g)?;
            if none && !g.json {
                note(format!("no styles of your own; `{BIN} lib style search` finds those that come with the program"));
            }
            Ok(())
        }
        StyleCommand::Add(x) => add(x, g),
        StyleCommand::Remove(x) => remove(x, g),
        StyleCommand::Check(x) => check(x, g),
    }
}

fn say(styles: &[&Entry], total: usize, unread: Vec<UnreadDoc>, g: &Global) -> Result<(), Fail> {
    if g.json {
        return print_json(&LibStyleSearchDoc { schema: schema("lib-style-search"), total, styles: styles.iter().map(|e| StyleDoc::from(*e)).collect(), unread });
    }
    for e in styles {
        let same = e.parent.as_ref().map(|p| format!("  (same as {p})")).unwrap_or_default();
        line(format!("{}  {}{same}", e.id, e.title))?;
    }
    if total > styles.len() {
        note(format!("{} more; --limit 0 lists them all", total - styles.len()));
    }
    Ok(())
}

fn find(a: &StyleSearchArgs, g: &Global) -> Result<(), Fail> {
    let all = own_styles().all().map_err(failed)?;
    let found = lanti_styles::search(&all, &a.words.join(" "), Filter { kind: a.kind.map(Kind::from), field: a.field.as_deref() });
    let shown = if a.limit == 0 { found.len() } else { a.limit.min(found.len()) };
    say(found.get(..shown).unwrap_or_default(), found.len(), Vec::new(), g)?;
    if found.is_empty() { Err(Fail { reported: g.json, ..Fail::of(Own::NoMatch, "no style has that name") }) } else { Ok(()) }
}

/// The style's text, from a file or an address.
fn text(from: &str) -> Result<(String, PathBuf), Fail> {
    if !(from.starts_with("https://") || from.starts_with("http://")) {
        crate::confine::read(from)?;
        let text = lanti_styles::read(Path::new(from)).map_err(|e| Fail::io(e.to_string()).file(from))?;
        return Ok((text, PathBuf::from(from)));
    }
    let tmp = reader_core::private::create_in(&std::env::temp_dir(), "style-", ".csl").map_err(|e| Fail::io(e.to_string()))?.0;
    let opts = DownloadOptions { max_bytes: LARGEST, from: Address::Given };
    let got = Net::from_env().downloader.download(from, &opts, &tmp);
    let text = std::fs::read_to_string(&tmp);
    // What it held is read by now.
    _ = std::fs::remove_file(&tmp);
    got.map_err(|e| fail(e.into()))?;
    let text = text.map_err(|e| Fail::io(e.to_string()))?;
    let name = from.split(['?', '#']).next().and_then(|p| p.rsplit('/').next()).unwrap_or("style");
    Ok((text, PathBuf::from(name)))
}

fn add(a: &StyleAddArgs, g: &Global) -> Result<(), Fail> {
    let (xml, path) = text(&a.from)?;
    let (entry, added) = own_styles().add(&xml, &path).map_err(failed)?;
    let problems = lanti_styles::check(&xml, &own_styles());
    for p in &problems {
        warn(format!("line {}: {}", p.line, p.message));
    }
    if g.json {
        let added = match added {
            Added::New => "new",
            Added::Replaced => "replaced",
            Added::Same => "same",
        };
        return print_json(&LibStyleAddDoc { schema: schema("lib-style-add"), style: (&entry).into(), added: added.into(), problems: problems.into_iter().map(ProblemDoc::from).collect() });
    }
    line(format!("{}  {}", entry.id, entry.title))?;
    note(match added {
        Added::New => "added",
        Added::Replaced => "added, in place of the one there was",
        Added::Same => "it was there already",
    });
    Ok(())
}

fn remove(a: &StyleRemoveArgs, g: &Global) -> Result<(), Fail> {
    let (entry, file) = own_styles().file(&a.id).map_err(failed)?;
    lanti_trash::Trash.put(&file).map_err(fail)?;
    if g.json { print_json(&LibStyleRemoveDoc { schema: schema("lib-style-remove"), style: (&entry).into() }) } else { line(format!("{}  {}", entry.id, entry.title)) }
}

fn check(a: &StyleCheckArgs, g: &Global) -> Result<(), Fail> {
    let file = a.file.to_string_lossy().into_owned();
    let (xml, _) = text(&file)?;
    let problems = lanti_styles::check(&xml, &own_styles());
    let n = problems.len();
    if g.json {
        print_json(&LibStyleCheckDoc { schema: schema("lib-style-check"), file, usable: !problems.iter().any(|p| p.fatal), problems: problems.into_iter().map(ProblemDoc::from).collect() })?;
    } else {
        for p in &problems {
            line(format!("{}:{}: {}", Path::new(&file).display(), p.line, p.message))?;
        }
    }
    if n == 0 {
        if !g.json {
            note("nothing is wrong with it");
        }
        return Ok(());
    }
    Err(Fail { reported: g.json, ..Fail::of(Own::ProblemsFound, match n {
        1 => "1 problem".into(),
        MOST.. => format!("{n} problems, and maybe more"),
        _ => format!("{n} problems"),
    }) })
}
