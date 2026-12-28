//! `lib file`: reference files as files (`lanti_library::reffile`): what is in one, written in
//! another format, its citation keys made by the convention, its entries changed. None of them
//! needs a project, and none puts anything in one (`lib add` does).

use super::exits::Own;
use super::common::warn;
use super::item_ref::attachment_of;
use super::{fail, schema};
use crate::Global;
use crate::out::{BIN, Fail, emit, err_line, line, note, print_json};
use clap::{Args, Subcommand, ValueEnum};
use lanti_library::listing::short_people;
use lanti_library::reffile::{self, Lost, RefFile};
use lanti_library::without::can_go;
use lanti_library::{Entry, Error, ErrorKind, Person, Without, bibtex, bibtex_item, fsio, guard};
use ref_formats::audit::LossKind;
use ref_formats::export::Target;
use schemars::JsonSchema;
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Args, Debug)]
pub struct FileArgs {
    #[command(subcommand)]
    pub command: FileCommand,
}

#[derive(Subcommand, Debug)]
pub enum FileCommand {
    /// What is in a reference file: its format, each record's key, authors, year and title, and those that can't be read; with --json every field.
    Show(FileShowArgs),
    /// Write a reference file in another format (BibTeX, RIS, CSL JSON or EndNote XML), and say what is lost.
    Convert(FileConvertArgs),
    /// Change a .bib file's citation keys to this library's convention (`vaswani2017attention`), or to those given. `crossref` and the like follow; comments and your papers' \cite don't.
    Rekey(FileRekeyArgs),
    /// Set or remove fields of one entry of a .bib file, or delete entries. Nothing else in the file changes.
    Edit(FileEditArgs),
    /// The papers that are in a reference file more than once: the same DOI, arXiv id or ISBN; or the same title, first author and year.
    Duplicates(FileDuplicatesArgs),
}

#[derive(Args, Debug)]
pub struct FileShowArgs {
    /// A reference file, in any format `lib add` reads.
    pub file: PathBuf,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum TargetArg {
    Bibtex,
    Ris,
    CslJson,
    EndnoteXml,
}

impl From<TargetArg> for Target {
    fn from(t: TargetArg) -> Target {
        match t {
            TargetArg::Bibtex => Target::Bibtex,
            TargetArg::Ris => Target::Ris,
            TargetArg::CslJson => Target::CslJson,
            TargetArg::EndnoteXml => Target::EndnoteXml,
        }
    }
}

/// The fields the entries are written without.
#[derive(Args, Debug)]
pub struct WithoutArg {
    /// Leave these BibTeX fields out of every entry (`abstract,keywords`; repeat for more). Only those named here: what the app leaves out when it copies is its own setting.
    #[arg(long, value_name = "FIELD", value_delimiter = ',', value_parser = left_out)]
    without: Vec<String>,
}

impl WithoutArg {
    pub fn fields(&self) -> Without {
        Without::new(&self.without)
    }
}

/// A field to leave out, for clap.
fn left_out(arg: &str) -> Result<String, String> {
    let name = arg.trim();
    match (bibtex::is_field_name(name), can_go(name)) {
        (false, _) => Err("this takes a BibTeX field's name".to_string()),
        (_, false) => Err(format!("an entry needs its {name}")),
        _ => Ok(name.to_string()),
    }
}

#[derive(Args, Debug)]
pub struct FileConvertArgs {
    pub file: PathBuf,
    /// The format to write; without it, what the output's extension says (.bib, .ris, .json, .xml), else BibTeX.
    #[arg(long, value_enum, value_name = "FORMAT")]
    pub to: Option<TargetArg>,
    #[command(flatten)]
    pub without: WithoutArg,
    /// Write it to this new file instead of stdout; `-` is stdout.
    #[arg(short, long, value_name = "PATH")]
    pub output: Option<String>,
    /// Write over the output if it is there.
    #[arg(long)]
    pub force: bool,
    /// Write nothing when something would be lost (exit 1).
    #[arg(long)]
    pub strict: bool,
}

#[derive(Args, Debug)]
pub struct FileRekeyArgs {
    /// A .bib file; changed where it is unless -o names another.
    pub file: PathBuf,
    /// Change only this key, to this one (repeat for more). Without it, every key is made by the convention.
    #[arg(long = "key", value_name = "OLD=NEW", value_parser = pair)]
    pub keys: Vec<(String, String)>,
    /// Write the result to this new file, leaving FILE as it is; `-` is stdout.
    #[arg(short, long, value_name = "PATH")]
    pub output: Option<String>,
    /// Write over the output if it is there.
    #[arg(long)]
    pub force: bool,
    /// Report the old and new keys, but write nothing.
    #[arg(long)]
    pub dry_run: bool,
}

#[derive(Args, Debug)]
pub struct FileEditArgs {
    /// A .bib file; changed where it is unless -o names another.
    pub file: PathBuf,
    /// The entry to change, by its key.
    #[arg(value_name = "KEY", required_unless_present = "delete")]
    pub key: Option<String>,
    /// Set a field to this LaTeX text (repeat for more).
    #[arg(long = "set", value_name = "FIELD=VALUE", value_parser = pair, requires = "key")]
    pub set: Vec<(String, String)>,
    /// Remove a field (repeat for more).
    #[arg(long = "unset", value_name = "FIELD", requires = "key")]
    pub unset: Vec<String>,
    /// Delete the entry with this key (repeat for more). Refused when another entry's `crossref` or the like names it, unless --force.
    #[arg(long = "delete", value_name = "KEY")]
    pub delete: Vec<String>,
    /// Write the result to this new file, leaving FILE as it is; `-` is stdout.
    #[arg(short, long, value_name = "PATH")]
    pub output: Option<String>,
    /// Write over the output if it is there; delete entries others name.
    #[arg(long)]
    pub force: bool,
    /// Check and report, but write nothing.
    #[arg(long)]
    pub dry_run: bool,
}

#[derive(Args, Debug)]
pub struct FileDuplicatesArgs {
    pub file: PathBuf,
}

/// `NAME=VALUE`.
fn pair(s: &str) -> Result<(String, String), String> {
    let (a, b) = s.split_once('=').ok_or("write it as NAME=VALUE")?;
    if a.trim().is_empty() { Err("write it as NAME=VALUE".into()) } else { Ok((a.trim().to_string(), b.to_string())) }
}

#[derive(Serialize, JsonSchema)]
pub struct UnreadDoc {
    /// Where, in a .bib (from 1).
    #[serde(skip_serializing_if = "Option::is_none")]
    line: Option<usize>,
    /// Which record, in the other formats (from 1).
    #[serde(skip_serializing_if = "Option::is_none")]
    record: Option<usize>,
    message: String,
}

#[derive(Serialize, JsonSchema)]
pub struct FileRecordDoc {
    /// The key it has in the file; none when it has none.
    #[serde(skip_serializing_if = "Option::is_none")]
    key: Option<String>,
    /// The key this library's convention gives it.
    suggested_key: String,
    /// Its BibTeX type.
    kind: String,
    /// What it is by Zotero's item types, which tell apart what BibTeX calls `misc`.
    item_type: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    line: Option<usize>,
    title: Option<String>,
    /// Each as `Family, Given`.
    authors: Vec<String>,
    year: Option<String>,
    /// Its fields as BibTeX (LaTeX text).
    fields: BTreeMap<String, String>,
}

/// `lanti.lib-file-show/1`
#[derive(Serialize, JsonSchema)]
pub struct LibFileShowDoc {
    schema: String,
    file: String,
    /// The format's id (`ris`) and its name.
    format: String,
    format_name: String,
    unread: Vec<UnreadDoc>,
    records: Vec<FileRecordDoc>,
}

/// Something a conversion doesn't keep.
#[derive(Serialize, JsonSchema)]
pub struct LostDoc {
    /// The key of the record it was in; none for a comment after the last.
    #[serde(skip_serializing_if = "Option::is_none")]
    key: Option<String>,
    /// Its name in the source (`AD`, `annote`), or in Zotero's fields when it was read and the format has no place for it; `creator`, `tag`, `note`, `attachment`, `type`, `citationKey` or `comment`.
    pub(super) field: String,
    value: String,
    /// What it became, when something is left of it.
    #[serde(skip_serializing_if = "Option::is_none")]
    became: Option<String>,
}

impl LostDoc {
    pub fn of(key: Option<String>, l: ref_formats::audit::Loss) -> LostDoc {
        LostDoc { key, field: l.kind.to_string(), value: l.value, became: l.became }
    }
}

/// `lanti.lib-file-convert/1`
#[derive(Serialize, JsonSchema)]
pub struct LibFileConvertDoc {
    schema: String,
    file: String,
    from: String,
    to: String,
    /// The records' keys, in order.
    keys: Vec<String>,
    unread: Vec<UnreadDoc>,
    lost: Vec<LostDoc>,
    /// Whether it was written: not with --strict and something lost.
    written: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    output: Option<String>,
    /// The result itself, when it goes to no file.
    #[serde(skip_serializing_if = "Option::is_none")]
    text: Option<String>,
}

#[derive(Serialize, JsonSchema)]
pub struct RekeyDoc {
    old: String,
    new: String,
}

/// `lanti.lib-file-rekey/1`
#[derive(Serialize, JsonSchema)]
pub struct LibFileRekeyDoc {
    schema: String,
    file: String,
    dry_run: bool,
    /// The keys that change.
    keys: Vec<RekeyDoc>,
    unread: Vec<UnreadDoc>,
    #[serde(skip_serializing_if = "Option::is_none")]
    output: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    text: Option<String>,
}

/// `lanti.lib-file-edit/1`
#[derive(Serialize, JsonSchema)]
pub struct LibFileEditDoc {
    schema: String,
    file: String,
    dry_run: bool,
    changed: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    output: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    text: Option<String>,
}

#[derive(Serialize, JsonSchema)]
pub struct SameDoc {
    /// `doi`, `arxiv` or `isbn`; none when only the title, first author and year are the same.
    #[serde(skip_serializing_if = "Option::is_none")]
    rule: Option<String>,
    /// The records, counted from 1, and their keys.
    records: Vec<usize>,
    keys: Vec<String>,
}

/// `lanti.lib-file-duplicates/1`
#[derive(Serialize, JsonSchema)]
pub struct LibFileDuplicatesDoc {
    schema: String,
    file: String,
    duplicates: Vec<SameDoc>,
}

pub fn run(a: &FileArgs, g: &Global) -> Result<(), Fail> {
    match &a.command {
        FileCommand::Show(x) => show(x, g),
        FileCommand::Convert(x) => convert(x, g),
        FileCommand::Rekey(x) => rekey(x, g),
        FileCommand::Edit(x) => edit(x, g),
        FileCommand::Duplicates(x) => duplicates(x, g),
    }
}

/// The file, read.
fn open(path: &Path) -> Result<RefFile, Fail> {
    RefFile::open(path).map_err(fail)
}

/// The file of a `.bib` that is being changed.
struct Source<'a> {
    path: &'a Path,
    /// What was read.
    disk: Vec<u8>,
    /// Held until it is written, when it is changed where it is: 12 of these at once on one file
    /// left one's change in it.
    held: Option<guard::BibFile>,
}

/// Whether the result goes over `file` itself: no output is named, or the same file is. Then nothing
/// may change it between the read and the write: with `-o` naming it, eight commands at once lost
/// changes in 40 rounds of 40, and each said `changed`.
fn over_itself(file: &Path, output: Option<&str>) -> bool {
    output.is_none_or(|o| matches!((fsio::real(file), fsio::real(Path::new(o))), (Ok(a), Ok(b)) if a == b))
}

/// The `.bib` at `path`, to be changed: where it is, or into another file.
fn open_bib(path: &Path, in_place: bool) -> Result<(RefFile, Source<'_>), Fail> {
    let read = || std::fs::read(path).map_err(|e| fail(Error::io(path, e)));
    let mut disk = read()?;
    let held = if in_place {
        let held = guard::bib(path).map_err(fail)?;
        disk = read()?;
        Some(held)
    } else {
        None
    };
    let file = RefFile::read(&disk, path.extension().map(|e| e.to_string_lossy()).as_deref()).map_err(|e| fail(e.at(path)))?;
    if !file.is_bib() {
        return Err(fail(Error::new(ErrorKind::InvalidArgument, format!("it is {}, and only .bib files are changed where they are", file.format().name)).at(path)).hint(format!("`{BIN} lib file convert` makes a .bib of it")));
    }
    Ok((file, Source { path, disk, held }))
}

fn unread(f: &RefFile) -> Vec<UnreadDoc> {
    f.unread().iter().map(|u| UnreadDoc { line: u.line, record: u.record, message: u.message.clone() }).collect()
}

/// Say on stderr what can't be read.
fn note_unread(file: &Path, f: &RefFile, left: &str) {
    for u in f.unread() {
        let at = u.line.map(|l| format!(":{l}")).or_else(|| u.record.map(|r| format!("#{r}"))).unwrap_or_default();
        warn(format!("{}{at}: can't be read, {left}: {}", file.display(), u.message));
    }
}

fn shown(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

fn show(a: &FileShowArgs, g: &Global) -> Result<(), Fail> {
    let f = open(&a.file)?;
    let suggested = f.conventional_keys();
    let records: Vec<FileRecordDoc> = f
        .entries()
        .iter()
        .zip(suggested)
        .enumerate()
        .map(|(i, (e, suggested_key))| FileRecordDoc {
            key: Some(e.key.clone()).filter(|k| !k.is_empty()),
            suggested_key,
            kind: e.kind.clone(),
            item_type: bibtex_item::type_of(e),
            line: f.line(i),
            title: e.title(),
            authors: e.authors().iter().map(Person::family_first).collect(),
            // An article in a volume may have it from there alone.
            year: f.whole().get(i).and_then(Entry::year),
            fields: e.fields.iter().map(|f| (f.name.clone(), f.value.latex().into_owned())).collect(),
        })
        .collect();
    if g.json {
        return print_json(&LibFileShowDoc { schema: schema("lib-file-show"), file: shown(&a.file), format: f.format().id.into(), format_name: f.format().name.into(), unread: unread(&f), records });
    }
    note_unread(&a.file, &f, "left out");
    line(format!("{}, {} {}", f.format().name, records.len(), if records.len() == 1 { "record" } else { "records" }))?;
    for (e, r) in f.entries().iter().zip(&records) {
        let who = short_people(e);
        let parts: Vec<&str> = [who.as_str(), r.year.as_deref().unwrap_or_default(), r.title.as_deref().unwrap_or_default()].into_iter().filter(|p| !p.is_empty()).collect();
        line(format!("{}\t{}", r.key.as_deref().unwrap_or("-"), parts.join(", ")))?;
    }
    Ok(())
}

/// Where a result goes: a new file, unless told to write over one.
fn new_file(output: Option<&str>, force: bool) -> Result<Option<&Path>, Fail> {
    let Some(o) = output.filter(|o| *o != "-") else { return Ok(None) };
    crate::confine::write(o)?;
    let p = Path::new(o);
    if !force && p.exists() {
        return Err(Fail::of(Own::WouldOverwriteInput, format!("{o} is there already")).hint("--force writes over it"));
    }
    Ok(Some(p))
}

/// What a conversion loses, on stderr: each kind with how many records it is in, then each value.
pub(super) fn note_lost(lost: &[Lost], keys: &[String], total: usize) {
    if lost.is_empty() {
        return;
    }
    let kinds = reffile::by_kind(lost).into_iter().map(|(k, n)| if *k == LossKind::Comment { format!("{n} comments") } else { format!("{k} of {n}") }).collect::<Vec<_>>().join(", ");
    warn(format!("not kept, of {total} records: {kinds}"));
    for l in lost {
        let who = l.record.and_then(|r| keys.get(r)).map_or("the end", String::as_str);
        let value: String = l.loss.value.split_whitespace().collect::<Vec<_>>().join(" ");
        let short = value.get(..value.floor_char_boundary(100)).unwrap_or(&value);
        let more = if short.len() < value.len() { "…" } else { "" };
        err_line(&format!("  {who}: {}: {short}{more}{}", l.loss.kind, l.loss.became.as_ref().map_or_default(|b| format!(" -> {b}"))));
    }
}

fn convert(a: &FileConvertArgs, g: &Global) -> Result<(), Fail> {
    let to = new_file(a.output.as_deref(), a.force)?;
    let target = match (a.to, to.and_then(Path::extension)) {
        (Some(t), _) => t.into(),
        (None, Some(e)) => Target::from_extension(&e.to_string_lossy()).ok_or_else(|| Fail::usage(format!("no format is written as .{}: say which with --to", e.to_string_lossy())))?,
        (None, None) => Target::Bibtex,
    };
    let _held = to.filter(|p| over_itself(&a.file, p.to_str())).map(guard::bib).transpose().map_err(fail)?;
    let f = open(&a.file)?;
    let c = f.convert(target, None, &a.without.fields());
    note_unread(&a.file, &f, if f.is_bib() && target == Target::Bibtex { "kept as it is" } else { "left out" });
    note_lost(&c.lost, &c.keys, c.keys.len());
    let written = !(a.strict && !c.lost.is_empty());
    if written && let Some(p) = to {
        fsio::save(p, c.text.as_bytes()).map_err(fail)?;
    }
    let output = to.filter(|_| written).map(shown);
    if g.json {
        let lost = c.lost.into_iter().map(|l| LostDoc::of(l.record.and_then(|r| c.keys.get(r).cloned()), l.loss)).collect();
        print_json(&LibFileConvertDoc { schema: schema("lib-file-convert"), file: shown(&a.file), from: f.format().id.into(), to: target.id().into(), keys: c.keys, unread: unread(&f), lost, written, text: (written && to.is_none()).then_some(c.text), output })?;
    } else if let Some(o) = &output {
        note(format!("wrote {} records to {o} as {}", c.keys.len(), target.name()));
    } else if written {
        emit(c.text.as_bytes())?;
    }
    if written {
        return Ok(());
    }
    let f = Fail::of(Own::WouldLose, "nothing was written: something would be lost (--strict)");
    Err(if g.json { Fail { reported: true, ..f } } else { f })
}

/// The place of the entry with this key.
fn place(f: &RefFile, key: &str) -> Result<usize, Fail> {
    f.find(key).ok_or_else(|| Fail::of(ErrorKind::NoSuchItem, format!("the file has no record {key}")).hint(format!("`{BIN} lib file show FILE` lists them")))
}

/// A changed `.bib`, written where it goes: over itself, to a new file or on stdout. The file
/// written and the text, for the report.
fn put(source: &Source, f: &mut RefFile, new: String, output: Option<&str>, force: bool, dry_run: bool) -> Result<(Option<String>, Option<String>), Fail> {
    let to = match output {
        None => {
            // An item's `ref.bib` too: one field changed is still the item's file. A `.bib` that is
            // an item's attachment isn't changed, as none is.
            let may = if attachment_of(source.path).is_some() { crate::confine::write } else { crate::confine::within };
            may(&source.path.to_string_lossy())?;
            Some(source.path)
        }
        o => new_file(o, force)?,
    };
    let same = f.text() == Some(new.as_str());
    *f = f.with_text(new);
    if dry_run {
        return Ok((None, None));
    }
    let Some(p) = to else { return Ok((None, f.text().map(str::to_string))) };
    // Nothing to write over itself: the file's time stays.
    if !(same && output.is_none())
        && let Some(b) = f.bytes()
    {
        match &source.held {
            Some(held) => reffile::write_over(held, Some(&source.disk), &b),
            None => fsio::save(p, &b),
        }
        .map_err(fail)?;
    }
    Ok((Some(shown(p)), None))
}

fn rekey(a: &FileRekeyArgs, g: &Global) -> Result<(), Fail> {
    let (mut f, source) = open_bib(&a.file, over_itself(&a.file, a.output.as_deref()) && !a.dry_run)?;
    let changes: Vec<(usize, String)> = if a.keys.is_empty() {
        f.conventional_keys().into_iter().enumerate().filter(|(i, k)| f.entries().get(*i).is_some_and(|e| e.key != *k)).collect()
    } else {
        a.keys.iter().map(|(old, new)| Ok((place(&f, old)?, new.trim().to_string()))).collect::<Result<_, Fail>>()?
    };
    let keys: Vec<RekeyDoc> = changes.iter().filter_map(|(i, new)| Some(RekeyDoc { old: f.entries().get(*i)?.key.clone(), new: new.clone() })).filter(|k| k.old != k.new).collect();
    let new = f.rekeyed(&changes).map_err(fail)?;
    note_unread(&a.file, &f, "left as it is");
    let (output, text) = put(&source, &mut f, new, a.output.as_deref(), a.force, a.dry_run)?;
    if g.json {
        return print_json(&LibFileRekeyDoc { schema: schema("lib-file-rekey"), file: shown(&a.file), dry_run: a.dry_run, keys, unread: unread(&f), output, text });
    }
    if let Some(t) = text {
        return emit(t.as_bytes());
    }
    for k in &keys {
        line(format!("{} -> {}", if k.old.is_empty() { "-" } else { &k.old }, k.new))?;
    }
    if keys.is_empty() {
        note("every key is as it should be: nothing changed");
    } else {
        note(format!("{} {} of {} keys{}", if a.dry_run { "would change" } else { "changed" }, keys.len(), f.entries().len(), if a.dry_run { "" } else { "; a paper's \\cite of an old one has to be changed there" }));
    }
    Ok(())
}

fn edit(a: &FileEditArgs, g: &Global) -> Result<(), Fail> {
    if a.set.is_empty() && a.unset.is_empty() && a.delete.is_empty() {
        return Err(Fail::usage("say what to change: --set FIELD=VALUE, --unset FIELD or --delete KEY"));
    }
    let (mut f, source) = open_bib(&a.file, over_itself(&a.file, a.output.as_deref()) && !a.dry_run)?;
    let before = f.text().unwrap_or_default().to_string();
    let coding = f.bytes().unwrap_or_default();
    if let Some(k) = &a.key {
        let at = place(&f, k)?;
        for (name, value) in &a.set {
            let new = f.with_field(at, name, value).map_err(fail)?;
            f = f.with_text(new);
        }
        for name in &a.unset {
            let new = f.without_field(at, name).map_err(fail)?;
            f = f.with_text(new);
        }
    }
    if !a.delete.is_empty() {
        let gone: Vec<usize> = a.delete.iter().map(|k| place(&f, k)).collect::<Result<_, _>>()?;
        let named: Vec<String> = f.left_dangling(&gone).into_iter().filter_map(|(i, field)| Some(format!("{}'s {field}", f.entries().get(i)?.key))).collect();
        if !named.is_empty() && !a.force {
            return Err(Fail::of(ErrorKind::InvalidArgument, format!("{} would name no entry", named.join(", "))).hint("--force deletes it all the same"));
        }
        let new = f.without(&gone).map_err(fail)?;
        f = f.with_text(new);
    }
    let after = f.text().unwrap_or_default().to_string();
    let changed = f.bytes().is_some_and(|b| b != coding);
    f = f.with_text(before);
    let (output, text) = put(&source, &mut f, after, a.output.as_deref(), a.force, a.dry_run)?;
    if g.json {
        return print_json(&LibFileEditDoc { schema: schema("lib-file-edit"), file: shown(&a.file), dry_run: a.dry_run, changed, output, text });
    }
    match text {
        Some(t) => emit(t.as_bytes()),
        None => {
            note(match (changed, a.dry_run) {
                (false, _) => "nothing to change".to_string(),
                (true, true) => "it can be changed so".to_string(),
                (true, false) => format!("changed {}", output.unwrap_or_default()),
            });
            Ok(())
        }
    }
}

fn duplicates(a: &FileDuplicatesArgs, g: &Global) -> Result<(), Fail> {
    let f = open(&a.file)?;
    let made = f.keys();
    let duplicates: Vec<SameDoc> = f
        .repeated()
        .into_iter()
        .map(|s| SameDoc {
            rule: s.rule.map(|r| r.code().to_string()),
            keys: s.entries.iter().filter_map(|i| f.entries().get(*i).map(|e| &e.key).filter(|k| !k.is_empty()).or_else(|| made.get(*i)).cloned()).collect(),
            records: s.entries.iter().map(|i| i + 1).collect(),
        })
        .collect();
    if g.json {
        return print_json(&LibFileDuplicatesDoc { schema: schema("lib-file-duplicates"), file: shown(&a.file), duplicates });
    }
    note_unread(&a.file, &f, "left out");
    for d in &duplicates {
        line(format!("{}\t{}", d.rule.as_deref().unwrap_or("title"), d.keys.join(" ")))?;
    }
    if duplicates.is_empty() {
        note("no paper is in it twice");
    }
    Ok(())
}

/// The record of a reference file `lib add --only` names, by key or by number (from 1).
pub fn record(f: &RefFile, wanted: &str) -> Result<usize, Fail> {
    let by_number = || wanted.parse::<usize>().ok()?.checked_sub(1).filter(|i| *i < f.entries().len());
    f.find(wanted).or_else(by_number).map_or_else(|| place(f, wanted), Ok)
}
