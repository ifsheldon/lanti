//! `lib style`: the citation styles there are, the person's own, and the project's.

use super::exits::{Own, exit_of};
use super::common::{ProjectDoc, fail, project, project_doc, warn};
use super::{ProjectArgs, schema};
use crate::Global;
use crate::brand;
use crate::out::{BIN, Fail, line, note, print_json};
use clap::{Args, Subcommand, ValueEnum};
use lanti_files::dirs;
use lanti_library::check::StyleFault;
use lanti_library::cited::{self, Change, Cited};
use lanti_library::delete::Trash as _;
use lanti_library::net::{Address, DownloadOptions, Net};
use lanti_library::project::rel;
use lanti_library::{Project, Run};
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
    /// Make a style the project's: `lib cite` and the app go by it, for everyone who has the project. The project file says which (`style`). One that doesn't come with the program goes into the project as a file.
    Set(StyleSetArgs),
    /// Take the style out of the project file: everyone uses their own again.
    Unset(StyleUnsetArgs),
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

#[derive(Args, Debug)]
pub struct StyleSetArgs {
    /// The style: its id (`ieee`), its name, or a .csl file. `lib style search` finds one.
    #[arg(value_name = "STYLE")]
    pub style: String,
    /// The language (`en-GB`, `zh-CN`), for a style that doesn't have its own. Without it the project's (`locale` in its file), else American English.
    #[arg(long, value_name = "LANG")]
    pub locale: Option<String>,
    /// Put the style's file into the project's folder in any case (`ieee.csl`), and go by that: it stays as it is now, whatever a newer version of the program has, and other programs can use it.
    #[arg(long)]
    pub copy: bool,
    /// Report what would change, but change nothing.
    #[arg(long)]
    pub dry_run: bool,
}

#[derive(Args, Debug)]
pub struct StyleUnsetArgs {
    /// Report what would change, but change nothing.
    #[arg(long)]
    pub dry_run: bool,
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

/// `lanti.lib-style-set/1`: of `set` and `unset`.
#[derive(Serialize, JsonSchema)]
pub struct LibStyleSetDoc {
    schema: String,
    project: ProjectDoc,
    dry_run: bool,
    /// What the project file says of it now.
    now: ProjectStyleDoc,
    /// What it said before; the same when nothing changed.
    before: ProjectStyleDoc,
    /// The style's file, when it was put into the project now.
    #[serde(skip_serializing_if = "Option::is_none")]
    file: Option<String>,
}

#[derive(Serialize, JsonSchema)]
pub struct ProjectStyleDoc {
    /// A style's id, or the path of a `.csl` file in the project; null: everyone uses their own.
    style: Option<String>,
    /// The language, for a style that doesn't have its own.
    locale: Option<String>,
}

impl From<Cited> for ProjectStyleDoc {
    fn from(c: Cited) -> Self {
        Self { style: c.style, locale: c.locale }
    }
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

/// `--locale`, as styles call the language.
pub(super) fn language(asked: &str) -> Result<&'static str, Fail> {
    Styles::language(asked).ok_or_else(|| Fail::usage(format!("--locale {asked}: styles aren't written in that language here; en-GB, zh-CN and fr-FR are some they are")))
}

/// Said when `--locale` changes nothing.
pub(super) fn always_in(id: &str, own: Option<&str>, asked: Option<&str>) {
    if let (Some(own), Some(asked)) = (own, asked)
        && own != asked
    {
        warn(format!("{id} is always in {own}"));
    }
}

/// What is wrong with the style the project's file names, for `lib check`.
pub(super) fn fault(p: &Project) -> Option<StyleFault> {
    let (name, styles) = (p.config.cited.style.as_deref()?, own_styles());
    // As the project's first: no path of a file that may be anyone's is followed out of it.
    match styles.of_project(&p.root, name).and_then(|_| styles.shared(&p.root, name, false)) {
        Err(e) => Some(StyleFault::Unusable(e.message)),
        Ok(s) => s.text.is_some().then_some(StyleFault::NotShared),
    }
}

pub fn run(a: &StyleArgs, at: &ProjectArgs, g: &Global) -> Result<(), Fail> {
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
        StyleCommand::Set(x) => set(x, at, g),
        StyleCommand::Unset(x) => unset(x, at, g),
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

fn set(a: &StyleSetArgs, at: &ProjectArgs, g: &Global) -> Result<(), Fail> {
    let p = project(at)?;
    let asked = a.locale.as_deref().map(language).transpose()?;
    let name = if lanti_styles::is_file(&a.style) {
        crate::confine::read(&a.style)?;
        // From here, as everywhere on the command line; the project's file has it from the project.
        let path = std::path::absolute(&a.style).map_err(|e| Fail::io(e.to_string()).file(&a.style))?;
        path.to_string_lossy().into_owned()
    } else {
        a.style.clone()
    };
    let style = own_styles().shared(&p.root, &name, a.copy).map_err(failed)?;
    always_in(&style.id, style.locale.as_deref(), asked);
    let lang = asked.or_else(|| Styles::language(p.config.cited.locale.as_deref()?)).unwrap_or("en-US");
    let to = Cited { locale: style.locale.is_none().then(|| lang.to_owned()), style: Some(style.name) };
    let done = cited::set(&p, to, style.text.as_deref(), Run::dry_if(a.dry_run)).map_err(fail)?;
    let (same, doc) = (done.is_empty(), set_doc(&p, done, a.dry_run));
    if g.json {
        return print_json(&doc);
    }
    line(format!("{}  {}", style.id, style.title))?;
    let lang = style.locale.as_deref().unwrap_or(lang);
    note(match (same, a.dry_run) {
        (true, _) => format!("it is the project's style already, in {lang}"),
        (_, true) => format!("it would be the project's style, in {lang}"),
        _ => format!("it is the project's style now, in {lang}"),
    });
    if let Some(f) = &doc.file {
        note(format!("{f} {} in the project's folder: all who have the project have the style", if a.dry_run { "would be" } else { "is" }));
    }
    said_left(&doc);
    Ok(())
}

fn unset(a: &StyleUnsetArgs, at: &ProjectArgs, g: &Global) -> Result<(), Fail> {
    let p = project(at)?;
    let done = cited::set(&p, Cited::default(), None, Run::dry_if(a.dry_run)).map_err(fail)?;
    let (same, doc) = (done.is_empty(), set_doc(&p, done, a.dry_run));
    if g.json {
        return print_json(&doc);
    }
    if let Some(was) = &doc.before.style {
        line(was)?;
    }
    note(match (same, a.dry_run) {
        (true, _) => "the project file names no style",
        (_, true) => "it would no longer be the project's style",
        _ => "it is no longer the project's style",
    });
    said_left(&doc);
    Ok(())
}

/// The file of the style before stays: it may be somebody's, and used elsewhere.
fn said_left(doc: &LibStyleSetDoc) {
    if let Some(f) = doc.before.style.as_ref().filter(|s| lanti_styles::is_file(s) && doc.now.style.as_ref() != Some(*s)) {
        note(format!("{f} stays in the project's folder"));
    }
}

fn set_doc(p: &Project, done: Change, dry_run: bool) -> LibStyleSetDoc {
    let file = done.file.map(|f| rel(&p.root, &f.path));
    LibStyleSetDoc { schema: schema("lib-style-set"), project: project_doc(p), dry_run, now: done.now.into(), before: done.before.into(), file }
}
