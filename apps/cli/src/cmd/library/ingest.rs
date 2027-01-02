//! `lib add` and `lib fetch`: ingest (`lanti_library::ingest`) on the command line. The
//! network is whatever `Net::from_env` picks (canned replies under `LANTI_NET_FAKE`, for tests).
//! A command line never asks: what the app would ask about (the same arXiv paper in another
//! version) is an error naming the choices, each an option.

use super::exits::Own;
use super::schema;
use crate::cmd::library::common::{ErrorDoc, ended, given_collection, rel, warn};
use crate::cmd::library::{ProjectArgs, ProjectDoc, fail, project, project_doc};
use crate::Global;
use crate::out::{BIN, Fail, line, print_json};
use clap::{Args, ValueEnum};
use lanti_library::ingest::fetch;
use lanti_library::ingest::{self, Action, AddError, AddOptions, Ingest, Input, NewVersion, Request, Services};
use lanti_library::item::LOCK_FILE;
use lanti_library::net::Net;
use lanti_library::reffile::RefFile;
use lanti_library::{Collection, Entry, Error, ErrorKind, FileKind, Item, ItemType, Library, Project, Run, bibtex, bibtex_item};
use schemars::JsonSchema;
use serde::Serialize;
use std::collections::{BTreeSet, VecDeque};
use std::path::Path;

#[derive(Args, Debug)]
pub struct AddArgs {
    /// What to add, each in turn: PDF and EPUB files, DOIs, arXiv ids or URLs, ISBNs, URLs of PDFs and EPUBs, reference files (BibTeX, RIS, EndNote, CSL JSON and some 20 more, told apart by their content); `-` reads one from stdin, or the DOIs, arXiv ids and URLs in the text there.
    #[arg(required_unless_present = "new", num_args = 1.., value_name = "WHAT")]
    pub what: Vec<String>,
    /// Put new items in this collection (`transformers/vision`), made if it isn't there.
    #[arg(long, value_name = "PATH")]
    pub collection: Option<String>,
    /// Tag new items (repeat for more).
    #[arg(long = "tag", value_name = "TAG")]
    pub tags: Vec<String>,
    /// Add it even when the project has the paper already (the same file, DOI or arXiv id, or a book's ISBN).
    #[arg(long)]
    pub force: bool,
    /// The project has the same arXiv paper in another version: `replace` its PDF with this one, or `attach` this one beside it.
    #[arg(long, value_enum, value_name = "HOW")]
    pub new_version: Option<NewVersionArg>,
    /// Add what isn't recognised all the same, as an item left to be completed: a file as its attachment, any other text as its title.
    #[arg(long)]
    pub as_is: bool,
    /// Make an empty item of this type, to be filled in by hand in its `ref.bib`: by BibTeX's name (`article`, `book`), or Zotero's for what BibTeX has none for (`preprint`).
    #[arg(long, value_name = "TYPE", value_parser = new_entry, conflicts_with_all = ["what", "new_version", "as_is", "to"])]
    pub new: Option<Entry>,
    /// Of a reference file, add only this record, by its key or its number in the file (from 1; repeat for more).
    #[arg(long, value_name = "KEY|N", conflicts_with_all = ["new", "as_is", "to"])]
    pub only: Vec<String>,
    /// Recognise and look everything up, and report what would be added, but write and download nothing.
    #[arg(long)]
    pub dry_run: bool,
    /// Give the PDF or the EPUB (a file or its URL) to this existing item as its attachment, `KEY.pdf` or `KEY.epub`, instead of adding a new item; refused when it has one of that kind.
    #[arg(long, value_name = "KEY", value_parser = super::item_ref::key_arg, conflicts_with_all = ["collection", "tags", "new_version", "as_is"])]
    pub to: Option<String>,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum NewVersionArg {
    Replace,
    Attach,
}

#[derive(Args, Debug)]
pub struct CompleteArgs {
    /// The item's citation key.
    #[arg(value_parser = super::item_ref::key_arg)]
    pub key: String,
    /// Look it up and report what would be written, but write nothing.
    #[arg(long)]
    pub dry_run: bool,
}

#[derive(Args, Debug)]
pub struct FetchArgs {
    /// Only these items (all of them by default).
    #[arg(value_name = "KEY", value_parser = super::item_ref::key_arg)]
    pub keys: Vec<String>,
    /// Report what would be downloaded, but download nothing.
    #[arg(long)]
    pub dry_run: bool,
}

#[derive(Serialize, JsonSchema)]
pub struct LockEntryDoc {
    /// Inside the item folder.
    name: String,
    /// `blake3:…`; none for a PDF still to be downloaded.
    #[serde(skip_serializing_if = "Option::is_none")]
    hash: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    url: Option<String>,
}

#[derive(Serialize, JsonSchema)]
pub struct IncompleteDoc {
    /// `unreadable`, `no_text`, `unrecognized`, `offline` or `unresolved`.
    reason: String,
    message: String,
}

#[derive(Serialize, JsonSchema)]
pub struct IdDoc {
    /// `doi`, `arxiv` or `isbn`.
    kind: String,
    value: String,
}

#[derive(Serialize, JsonSchema)]
pub struct ExistingDoc {
    key: String,
    /// The folder, relative to the project root.
    path: String,
    /// What matched: `hash`, `doi`, `arxiv` or `isbn`.
    #[serde(skip_serializing_if = "Option::is_none")]
    rule: Option<String>,
    /// For `other_version`: the arXiv version the project has, and this one's.
    #[serde(skip_serializing_if = "Option::is_none")]
    have: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    new: Option<u32>,
}

impl ExistingDoc {
    pub fn new(key: String, path: String, rule: Option<String>) -> Self {
        ExistingDoc { key, path, rule, have: None, new: None }
    }
}

/// One input's outcome.
#[derive(Serialize, JsonSchema)]
pub struct AddResultDoc {
    /// The argument (a reference file's records as `SOURCE#key` for BibTeX, `SOURCE#N` counted from 1 for the other formats).
    input: String,
    /// `added`, `replaced` or `attached` (another arXiv version's PDF); `duplicate`, `other_version` or `failed`.
    status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    key: Option<String>,
    /// The item's folder, relative to the project root.
    #[serde(skip_serializing_if = "Option::is_none")]
    path: Option<String>,
    /// Left to be completed (metadata.toml's `incomplete`), and why.
    #[serde(skip_serializing_if = "Option::is_none")]
    incomplete: Option<IncompleteDoc>,
    /// The identifier the bibliographic data came from.
    #[serde(skip_serializing_if = "Option::is_none")]
    resolved: Option<IdDoc>,
    #[serde(skip_serializing_if = "Option::is_none")]
    attachment: Option<LockEntryDoc>,
    /// The PDF couldn't be downloaded (why); lock.toml has its URL, for `lib fetch`.
    #[serde(skip_serializing_if = "Option::is_none")]
    download_failed: Option<String>,
    /// Items that may be the same paper (the same title, first author and year): added anyway.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    possible_duplicates: Vec<String>,
    /// What of a reference file's record isn't in the item's ref.bib: fields that aren't read, or that BibTeX has no place for.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    lost: Vec<super::file::LostDoc>,
    /// For `duplicate` and `other_version`: the item the project has.
    #[serde(skip_serializing_if = "Option::is_none")]
    existing: Option<ExistingDoc>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<ErrorDoc>,
    /// For `replaced`: the item's annotations found again in the new PDF (spec 5), unless a dry run.
    #[serde(skip_serializing_if = "Option::is_none")]
    relocated: Option<super::annotations::relocate::RelocateSummary>,
    /// They couldn't be found again (why): `lib relocate` tries again.
    #[serde(skip_serializing_if = "Option::is_none")]
    relocate_failed: Option<String>,
}

/// `lanti.lib-add/1`
#[derive(Serialize, JsonSchema)]
pub struct LibAddDoc {
    schema: String,
    project: ProjectDoc,
    dry_run: bool,
    /// Inputs added (or attached), and those that weren't.
    added: usize,
    failed: usize,
    /// In the order given.
    results: Vec<AddResultDoc>,
}

fn result_doc(label: &str, status: &str) -> AddResultDoc {
    AddResultDoc { input: label.to_string(), status: status.into(), key: None, path: None, incomplete: None, resolved: None, attachment: None, download_failed: None, possible_duplicates: Vec::new(), lost: Vec::new(), existing: None, error: None, relocated: None, relocate_failed: None }
}

/// `--new`'s value.
fn new_entry(s: &str) -> Result<Entry, String> {
    let kind = s.trim_start_matches('@').to_ascii_lowercase();
    if kind != "misc"
        && bibtex_item::zotero_type(&kind).is_none()
        && let Some(t) = ItemType::named(&kind).next()
    {
        return Ok(t.entry());
    }
    if bibtex::is_entry_type(&kind) { Ok(Entry::new(&kind, "")) } else { Err("a BibTeX entry type (article, inproceedings, book, misc…) or one of Zotero's item types (preprint, webpage…)".into()) }
}

/// What ingest works through, for the commands that add.
pub(super) fn services(net: &Net) -> Services<'_> {
    Services { recognizer: net.recognizer.as_ref(), resolver: net.resolver.as_ref(), downloader: net.downloader.as_ref(), reader: &lanti_library_pdf::Engine }
}

pub fn add(a: &AddArgs, at: &ProjectArgs, g: &Global) -> Result<(), Fail> {
    let p = project(at)?;
    let opts = AddOptions {
        collection: given_collection(a.collection.as_deref())?,
        tags: a.tags.clone(),
        force: a.force,
        new_version: a.new_version.map(|v| match v {
            NewVersionArg::Replace => NewVersion::Replace,
            NewVersionArg::Attach => NewVersion::Attach,
        }),
        dry_run: a.dry_run,
        to: a.to.clone(),
    };
    // Each argument read first: one that isn't anything is its own failure, the rest go ahead.
    let mut requests: Vec<Asked> = Vec::new();
    let with = |r: Request| Ok((r, opts.clone()));
    requests.extend(a.new.clone().map(|e| with(ingest::blank(e))));
    let mut stdin_read = false;
    for w in &a.what {
        let read = if w == "-" {
            if stdin_read {
                return Err(Fail::usage("`-` (references on stdin) can be given once"));
            }
            stdin_read = true;
            let text = std::io::read_to_string(std::io::stdin()).map_err(|e| Fail::io(e.to_string()))?;
            match ingest::from_text(&text, "stdin") {
                Some(Ok(rs)) => Ok(rs),
                _ if a.as_is => Ok(vec![Request { label: "stdin".into(), ..ingest::as_is(&text) }]),
                Some(e) => e,
                None => Some(ingest::named_in(&text)).filter(|found| !found.is_empty()).ok_or_else(|| ingest::not_references("stdin")),
            }
        } else if !a.only.is_empty() {
            RefFile::open(Path::new(w)).map(|f| {
                let mut which = Vec::with_capacity(a.only.len());
                for o in &a.only {
                    match super::file::record(&f, o) {
                        Ok(i) => which.push(i),
                        Err(e) => requests.push(Err((format!("{w}#{o}"), e))),
                    }
                }
                f.requests(Some(&which), w)
            })
        } else {
            match ingest::classify(w) {
                Err(_) if a.as_is => Ok(vec![ingest::as_is(w)]),
                Ok(rs) if a.as_is && rs.iter().any(ingest::unsure) => Ok(vec![ingest::as_is(w)]),
                read => read,
            }
        };
        match read {
            Ok(rs) => requests.extend(rs.into_iter().map(with)),
            Err(e) => requests.push(Err((if w == "-" { "stdin".into() } else { w.clone() }, fail(e)))),
        }
    }
    ended(add_all(&p, requests, a.dry_run, false, g)?)
}

/// Something to add and how, or what was given and why nothing can be made of it.
pub(super) type Asked = Result<(Request, AddOptions), (String, Fail)>;

/// Add `requests` to the project `p` and report what came of each: the exit status of the first
/// that didn't go in, not counting what the project has already when it may have some (`again`).
pub(super) fn add_all(p: &Project, requests: Vec<Asked>, dry_run: bool, again: bool, g: &Global) -> Result<Option<u8>, Fail> {
    let mut lib = super::read_to_add(p);
    let net = Net::from_env();
    let mut ing = Ingest::new(&mut lib, services(&net));
    // Together, for references go in many at a time; reported in the order they were given.
    let readable: Vec<(&Request, &AddOptions)> = requests.iter().flatten().map(|(r, opts)| (r, opts)).collect();
    let remember = super::store::Remember::default();
    let mut outcomes = VecDeque::with_capacity(readable.len());
    ing.add_all(&readable, |outcome| {
        if let Ok(added) = &outcome {
            remember.keep(&added.kept);
        }
        outcomes.push_back(outcome);
    });
    let mut results = Vec::new();
    let mut first_exit = None;
    for r in requests {
        let (label, lost, chosen, given, outcome) = match r {
            Err((label, f)) => {
                results.push(AddResultDoc { error: Some(ErrorDoc::of(f, &mut first_exit)), ..result_doc(&label, "failed") });
                continue;
            }
            Ok((req, opts)) => match outcomes.pop_front() {
                Some(outcome) => {
                    let given = if let Input::Paper(f) = &req.input { FileKind::of_name(&f.to_string_lossy()) } else { None };
                    (req.label, req.lost, opts.new_version.is_some(), given, outcome)
                }
                None => break,
            },
        };
        let doc = match outcome {
            Ok(added) => {
                let status = match added.action {
                    Action::Created => "added",
                    Action::Replaced => "replaced",
                    Action::Attached => "attached",
                };
                let mut d = result_doc(&label, status);
                d.key = Some(added.key.clone());
                d.path = Some(rel(&p.root, &added.dir));
                d.incomplete = added.incomplete.map(|i| IncompleteDoc { reason: i.reason.code().into(), message: i.message });
                d.resolved = added.resolved.map(|i| IdDoc { kind: i.kind().into(), value: i.value().into() });
                d.attachment = added.attachment.map(|e| LockEntryDoc { name: e.name, hash: e.hash, url: e.url });
                d.download_failed = added.download_failed;
                d.possible_duplicates = added.possible_duplicates;
                d.lost = lost.into_iter().map(|l| super::file::LostDoc::of(None, l)).collect();
                match added.relocated {
                    Some(Ok(r)) => d.relocated = Some(r.into()),
                    Some(Err(e)) => d.relocate_failed = Some(e.message),
                    None => {}
                }
                d
            }
            Err(AddError::Duplicate { rule, key, dir }) => {
                let mut d = result_doc(&label, "duplicate");
                // The book of a paper that is there as a PDF, or the other way round.
                let wanted = given.is_some_and(|k| Item::load(&dir, "", Collection::default()).wants(k));
                let hint = if wanted { format!("--to {key} gives the file to that item; --force adds it anyway") } else { "--force adds it anyway".to_string() };
                d.error = (!again).then(|| ErrorDoc::of(Fail::of(ErrorKind::Duplicate, format!("the project has it already: {key} ({})", rule.describe())).hint(hint), &mut first_exit));
                d.existing = Some(ExistingDoc { key, path: rel(&p.root, &dir), rule: Some(rule.code().into()), have: None, new: None });
                d
            }
            Err(AddError::OtherVersion { key, dir, have, new }) => {
                let mut d = result_doc(&label, "other_version");
                // Given already: what was added brought no PDF, only its data.
                let hint = if chosen { "there's no PDF here to put into the item; --force adds this as an item of its own" } else { "--new-version replace puts this PDF in place of the item's; --new-version attach adds it beside it" };
                let f = Fail::of(Own::OtherVersion, format!("the project has this arXiv paper as {key} in version {have}; this is version {new}")).hint(hint);
                d.error = Some(ErrorDoc::of(f, &mut first_exit));
                d.existing = Some(ExistingDoc { key, path: rel(&p.root, &dir), rule: Some("arxiv".into()), have: Some(have), new: Some(new) });
                d
            }
            Err(AddError::Failed { error: e, .. }) => {
                let mut d = result_doc(&label, "failed");
                d.error = Some(ErrorDoc::of(fail(e), &mut first_exit));
                d
            }
        };
        results.push(doc);
    }
    let added = results.iter().filter(|r| matches!(r.status.as_str(), "added" | "replaced" | "attached")).count();
    let doc = LibAddDoc { schema: schema("lib-add"), project: project_doc(p), dry_run, added, failed: results.iter().filter(|r| r.error.is_some()).count(), results };
    if g.json {
        print_json(&doc)?;
    } else {
        print_add(&doc)?;
    }
    Ok(first_exit)
}

fn print_add(doc: &LibAddDoc) -> Result<(), Fail> {
    for r in &doc.results {
        match r.status.as_str() {
            "added" | "replaced" | "attached" => {
                let verb = match (r.status.as_str(), doc.dry_run) {
                    ("added", false) => "added",
                    ("added", true) => "would add",
                    ("replaced", false) => "replaced the PDF of",
                    ("replaced", true) => "would replace the PDF of",
                    (_, false) => "attached to",
                    (_, true) => "would attach to",
                };
                line(format!("{verb} {}  {}  ({})", r.key.as_deref().unwrap_or(""), r.path.as_deref().unwrap_or(""), r.input))?;
                if let Some(i) = &r.incomplete {
                    line(format!("  incomplete: {}", i.message))?;
                }
                if let Some(a) = &r.attachment {
                    line(format!("  attachment {}{}", a.name, a.url.as_deref().map_or_default(|u| format!(" from {u}"))))?;
                }
                if let Some(m) = &r.download_failed {
                    line(format!("  not downloaded: {m} (`{BIN} lib fetch` tries again)"))?;
                }
                if let Some(x) = &r.relocated
                    && x.checked > 0
                {
                    line(format!("  annotations: {} checked, {} moved, {} unlocated", x.checked, x.moved, x.unlocated))?;
                }
                if !r.lost.is_empty() {
                    line(format!("  not kept: {}", r.lost.iter().map(|l| l.field.as_str()).collect::<BTreeSet<_>>().into_iter().collect::<Vec<_>>().join(", ")))?;
                }
                if let Some(m) = &r.relocate_failed {
                    warn(format!("the annotations of {0} couldn't be found again: {m} (`{BIN} lib relocate {0}` tries again)", r.key.as_deref().unwrap_or("")));
                }
                if !r.possible_duplicates.is_empty() {
                    line(format!("  possibly the same paper as {} (same title, first author and year)", r.possible_duplicates.join(", ")))?;
                }
            }
            _ => {
                if let (None, Some(x)) = (&r.error, &r.existing) {
                    line(format!("already in: {}  {}  ({})", x.key, x.path, r.input))?;
                }
                if let Some(e) = &r.error {
                    e.say(&r.input);
                }
            }
        }
    }
    Ok(())
}

/// `lanti.lib-complete/1`
#[derive(Serialize, JsonSchema)]
pub struct LibCompleteDoc {
    schema: String,
    project: ProjectDoc,
    dry_run: bool,
    key: String,
    /// The item's folder, relative to the project root.
    path: String,
    /// The identifier the bibliographic data came from; none when the recogniser gave a title and authors only.
    #[serde(skip_serializing_if = "Option::is_none")]
    resolved: Option<IdDoc>,
    /// The key the new data would give, when it isn't the item's: `lib rename KEY SUGGESTED` takes it (the key is never changed here: it may be cited already). metadata.toml gets `provisional-key = true`, so the app offers it.
    #[serde(skip_serializing_if = "Option::is_none")]
    suggested_key: Option<String>,
    /// Items that may be the same paper (the same title, first author and year).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    possible_duplicates: Vec<String>,
}

pub fn complete(a: &CompleteArgs, at: &ProjectArgs, g: &Global) -> Result<(), Fail> {
    let p = project(at)?;
    let mut lib = super::read_all(&p);
    let net = Net::from_env();
    let mut ing = Ingest::new(&mut lib, services(&net));
    let done = match ing.complete(&a.key, Run::dry_if(a.dry_run)) {
        Ok(d) => d,
        Err(AddError::Duplicate { rule, key, dir }) => {
            return Err(Fail::of(ErrorKind::Duplicate, format!("{} turns out to be {key}, which the project has already ({})", a.key, rule.describe())).file(&rel(&p.root, &dir)).hint(format!("keep one of them: move the other to the trash, or `{BIN} lib show {key}`")));
        }
        Err(AddError::OtherVersion { key, .. }) => return Err(Fail::of(ErrorKind::Duplicate, format!("{} turns out to be {key}, which the project has already", a.key))),
        Err(AddError::Failed { error: e, .. }) => {
            let f = fail(e);
            return Err(if f.is(ErrorKind::AttachmentMissing) { f.hint(format!("`{BIN} lib fetch {}` downloads it", a.key)) } else { f });
        }
    };
    super::store::Remember::default().keep(&done.kept);
    let doc = LibCompleteDoc {
        schema: schema("lib-complete"),
        project: project_doc(&p),
        dry_run: a.dry_run,
        key: done.key.clone(),
        path: rel(&p.root, &done.dir),
        resolved: done.resolved.map(|i| IdDoc { kind: i.kind().into(), value: i.value().into() }),
        suggested_key: done.suggested_key,
        possible_duplicates: done.possible_duplicates,
    };
    if g.json {
        return print_json(&doc);
    }
    line(format!("{} {}  {}", if a.dry_run { "would complete" } else { "completed" }, doc.key, doc.path))?;
    if let Some(id) = &doc.resolved {
        line(format!("  from {} {}", id.kind, id.value))?;
    }
    if let Some(k) = &doc.suggested_key {
        line(format!("  its data would name it {k}: `{BIN} lib rename {} {k}` renames it", doc.key))?;
    }
    if !doc.possible_duplicates.is_empty() {
        line(format!("  possibly the same paper as {} (same title, first author and year)", doc.possible_duplicates.join(", ")))?;
    }
    Ok(())
}

#[derive(Serialize, JsonSchema)]
pub struct FetchFileDoc {
    /// The item's key, or what was given, when no item has it: then there is no `name` and `path`.
    key: String,
    /// Inside the item folder.
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    /// Relative to the project root.
    #[serde(skip_serializing_if = "Option::is_none")]
    path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    url: Option<String>,
    /// `fetched`, `would_fetch` or `failed`.
    status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    bytes: Option<u64>,
    /// lock.toml had no hash for it, and now has this file's.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    hash_recorded: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<ErrorDoc>,
}

impl FetchFileDoc {
    fn new(key: &str, status: &str) -> Self {
        FetchFileDoc { key: key.to_string(), name: None, path: None, url: None, status: status.into(), bytes: None, hash_recorded: false, error: None }
    }
}

/// `lanti.lib-fetch/1`
#[derive(Serialize, JsonSchema)]
pub struct LibFetchDoc {
    schema: String,
    project: ProjectDoc,
    dry_run: bool,
    fetched: usize,
    failed: usize,
    /// Every file lock.toml lists that wasn't on disk, by key then name; before them, as `failed`,
    /// each key no item has and each lock.toml that doesn't read.
    files: Vec<FetchFileDoc>,
}

pub fn fetch(a: &FetchArgs, at: &ProjectArgs, g: &Global) -> Result<(), Fail> {
    let p = project(at)?;
    let mut files = Vec::new();
    let mut first_exit = None;
    // Named, each is read alone (a 5000-item project is listed, not read); else all the
    // project's own: another project's, here by a link, is fetched there or by its key.
    let mut items: Vec<Item> = Vec::new();
    if a.keys.is_empty() {
        items.extend(super::read_all(&p).items.into_iter().filter(|i| !i.outside));
    }
    for k in &a.keys {
        match super::item_ref::load(&p, k) {
            Ok(i) => items.push(i),
            Err(e) => files.push(FetchFileDoc { error: Some(ErrorDoc::of(e, &mut first_exit)), ..FetchFileDoc::new(k, "failed") }),
        }
    }
    items.sort_by(|a, b| a.key.cmp(&b.key));
    items.dedup_by(|a, b| a.dir == b.dir);
    let missing = fetch::missing(&items);
    let net = Net::from_env();
    // Read once a file has come, for its item may have moved meanwhile.
    let mut lib = Library::unread(p.clone());
    let mut ing = Ingest::new(&mut lib, services(&net));
    // What one that doesn't read lists can't be told: not "nothing missing".
    for i in &items {
        for e in i.errors.iter().filter(|e| e.file == LOCK_FILE) {
            let path = i.dir.join(LOCK_FILE);
            let error = ErrorDoc::of(fail(Error::new(if e.os_error.is_some() { ErrorKind::Io } else { ErrorKind::Unparseable }, e.message.clone()).at(&path)), &mut first_exit);
            files.push(FetchFileDoc { name: Some(LOCK_FILE.into()), path: Some(rel(&p.root, &path)), error: Some(error), ..FetchFileDoc::new(&i.key, "failed") });
        }
    }
    for m in &missing {
        let mut d = FetchFileDoc { name: Some(m.entry.name.clone()), path: Some(rel(&p.root, &m.path())), url: m.entry.url.clone(), ..FetchFileDoc::new(&m.item.key, "would_fetch") };
        if a.dry_run && m.entry.url.is_some() {
            files.push(d);
            continue;
        }
        match ing.fetch(m) {
            Ok(f) => {
                d.path = Some(rel(&p.root, &f.path));
                d.status = "fetched".into();
                d.bytes = Some(f.bytes);
                d.hash_recorded = f.hash_recorded;
            }
            Err(e) => {
                d.status = "failed".into();
                d.error = Some(ErrorDoc::of(fail(e), &mut first_exit));
            }
        }
        files.push(d);
    }
    let fetched = files.iter().filter(|f| f.status == "fetched").count();
    let failed = files.iter().filter(|f| f.status == "failed").count();
    let doc = LibFetchDoc { schema: schema("lib-fetch"), project: project_doc(&p), dry_run: a.dry_run, fetched, failed, files };
    if g.json {
        print_json(&doc)?;
    } else {
        for f in &doc.files {
            let path = f.path.as_deref().unwrap_or_default();
            match f.status.as_str() {
                "fetched" => line(format!("fetched {path}  ({} bytes)", f.bytes.unwrap_or(0)))?,
                "would_fetch" => line(format!("would fetch {path}  from {}", f.url.as_deref().unwrap_or("")))?,
                _ => {
                    if let Some(e) = &f.error {
                        e.say(f.path.as_deref().unwrap_or(&f.key));
                    }
                }
            }
        }
        if doc.files.is_empty() {
            line("nothing missing")?;
        }
    }
    ended(first_exit)
}
