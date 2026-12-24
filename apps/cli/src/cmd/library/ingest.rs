//! `lib add` and `lib fetch`: ingest (`lanti_library::ingest`) on the command line. The
//! network is whatever `Net::from_env` picks (canned replies under `LANTI_NET_FAKE`, for tests).
//! A command line never asks: what the app would ask about (the same arXiv paper in another
//! version) is an error naming the choices, each an option.

use crate::cmd::library::{ProjectArgs, ProjectDoc, fail, project, project_doc};
use crate::Global;
use super::schema;
use crate::out::{BIN, Fail, err_line, line, note, print_json};
use clap::{Args, ValueEnum};
use lanti_library::ingest::fetch;
use lanti_library::ingest::{self, Action, AddError, AddOptions, Added, Ingest, NewVersion, Request, Services};
use lanti_library::net::Net;
use lanti_library::Project;
use schemars::JsonSchema;
use serde::Serialize;
use std::collections::VecDeque;
use std::path::Path;

#[derive(Args, Debug)]
pub struct AddArgs {
    /// What to add, each in turn: PDF files, DOIs, arXiv ids or URLs, ISBNs, URLs of PDFs, reference files (BibTeX, RIS, EndNote tagged, CSL JSON: read by their content); `-` reads one from stdin, or the DOIs, arXiv ids and URLs in the text there.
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
    /// Make an empty item of this BibTeX type (`article`, `book`, `misc`…), to be filled in by hand in its `ref.bib`.
    #[arg(long, value_name = "TYPE", value_parser = entry_type, conflicts_with_all = ["what", "new_version", "as_is", "to"])]
    pub new: Option<String>,
    /// Of a reference file, add only this record, by its key or its number in the file (from 1; repeat for more).
    #[arg(long, value_name = "KEY|N", conflicts_with_all = ["new", "as_is", "to"])]
    pub only: Vec<String>,
    /// Recognise and look everything up, and report what would be added, but write and download nothing.
    #[arg(long)]
    pub dry_run: bool,
    /// Give the PDF (a file or a PDF's URL) to this existing item as its attachment, `KEY.pdf`, instead of adding a new item; refused when it has one.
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
pub struct ErrorDoc {
    pub(crate) code: String,
    pub(crate) message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    hint: Option<String>,
}

impl ErrorDoc {
    pub fn new(code: impl Into<String>, message: impl Into<String>, hint: Option<String>) -> Self {
        ErrorDoc { code: code.into(), message: message.into(), hint }
    }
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
    relocated: Option<crate::cmd::library_annotate::RelocateSummary>,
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

pub(super) fn rel(p: &Project, dir: &Path) -> String {
    dir.trim_prefix(&p.root).to_string_lossy().replace('\\', "/")
}

fn result_doc(label: &str, status: &str) -> AddResultDoc {
    AddResultDoc { input: label.to_string(), status: status.into(), key: None, path: None, incomplete: None, resolved: None, attachment: None, download_failed: None, possible_duplicates: Vec::new(), lost: Vec::new(), existing: None, error: None, relocated: None }
}

fn entry_type(s: &str) -> Result<String, String> {
    let kind = s.trim_start_matches('@').to_ascii_lowercase();
    if lanti_library::kind::is_valid(&kind) { Ok(kind) } else { Err(format!("a BibTeX entry type: {}…", lanti_library::kind::OFFERED.join(", "))) }
}

/// What ingest works through, for the commands that add.
pub(super) fn services(net: &Net) -> Services<'_> {
    Services { recognizer: net.recognizer.as_ref(), resolver: net.resolver.as_ref(), downloader: net.downloader.as_ref(), pdf: &crate::cmd::library_annotate::Reader }
}

pub fn add(a: &AddArgs, at: &ProjectArgs, g: &Global) -> Result<(), Fail> {
    let p = project(at)?;
    let mut lib = super::read_to_add(&p);
    let net = Net::from_env();
    let opts = AddOptions {
        collection: a.collection.clone().unwrap_or_default(),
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
    let mut requests: Vec<Result<Request, (String, Fail)>> = Vec::new();
    requests.extend(a.new.as_deref().map(|kind| Ok(ingest::blank(kind))));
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
            let f = lanti_library::reffile::RefFile::open(Path::new(w)).map_err(fail)?;
            let which = super::file::only(&f, &a.only)?;
            Ok(f.requests(Some(&which), w))
        } else {
            match ingest::classify(w) {
                Err(_) if a.as_is => Ok(vec![ingest::as_is(w)]),
                Ok(rs) if a.as_is && rs.iter().any(ingest::unsure) => Ok(vec![ingest::as_is(w)]),
                read => read,
            }
        };
        match read {
            Ok(rs) => requests.extend(rs.into_iter().map(Ok)),
            Err(e) => requests.push(Err((w.clone(), fail(e)))),
        }
    }
    let mut ing = Ingest::new(&mut lib, services(&net));
    // Together, for references go in many at a time; reported in the order they were given.
    let readable: Vec<(&Request, &AddOptions)> = requests.iter().flatten().map(|r| (r, &opts)).collect();
    let remember = crate::library_state::Remember::default();
    let mut outcomes = VecDeque::with_capacity(readable.len());
    ing.add_all(&readable, |outcome| {
        // The BibTeX as fetched, for the update check to come (spec 7.3, 8).
        if let Ok(Added { fetched: Some(bib), key, .. }) = &outcome
            && !a.dry_run
        {
            remember.fetched(&p.root, key, bib);
        }
        outcomes.push_back(outcome);
    });
    let mut results = Vec::new();
    let mut first_exit = None;
    for r in requests {
        let (label, lost, outcome) = match r {
            Err((label, f)) => (label, Vec::new(), Err(AddError::Failed(lanti_library::Error::new(f.code, f.message.clone())))),
            Ok(req) => match outcomes.pop_front() {
                Some(outcome) => (req.label, req.lost, outcome),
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
                d.path = Some(rel(&p, &added.dir));
                d.incomplete = added.incomplete.map(|i| IncompleteDoc { reason: i.reason.into(), message: i.message });
                d.resolved = added.resolved.map(|i| IdDoc { kind: i.kind().into(), value: i.value().into() });
                d.attachment = added.attachment.map(|e| LockEntryDoc { name: e.name, hash: e.hash, url: e.url });
                d.download_failed = added.download_failed;
                d.possible_duplicates = added.possible_duplicates;
                d.lost = lost.into_iter().map(|l| super::file::LostDoc::of(None, l)).collect();
                match added.relocated {
                    Some(Ok(r)) => d.relocated = Some(r.into()),
                    Some(Err(e)) => note(format!("{}: its annotations couldn't be found again: {} (`{BIN} lib relocate {}` tries again)", added.key, e.message, added.key)),
                    None => {}
                }
                d
            }
            Err(AddError::Duplicate { rule, key, dir }) => {
                first_exit.get_or_insert(1);
                let mut d = result_doc(&label, "duplicate");
                d.error = Some(ErrorDoc { code: "duplicate".into(), message: format!("the project has it already: {key} ({})", rule.describe()), hint: Some("--force adds it anyway".into()) });
                d.existing = Some(ExistingDoc { key, path: rel(&p, &dir), rule: Some(rule.code().into()), have: None, new: None });
                d
            }
            Err(AddError::OtherVersion { key, dir, have, new }) => {
                first_exit.get_or_insert(1);
                let mut d = result_doc(&label, "other_version");
                d.error = Some(ErrorDoc {
                    code: "other_version".into(),
                    message: format!("the project has this arXiv paper as {key} in version {have}; this is version {new}"),
                    // Given already: what was added brought no PDF, only its data.
                    hint: Some(if a.new_version.is_some() { "there's no PDF here to put into the item; --force adds this as an item of its own" } else { "--new-version replace puts this PDF in place of the item's; --new-version attach adds it beside it" }.into()),
                });
                d.existing = Some(ExistingDoc { key, path: rel(&p, &dir), rule: Some("arxiv".into()), have: Some(have), new: Some(new) });
                d
            }
            Err(AddError::Failed(e)) => {
                let f = fail(e);
                first_exit.get_or_insert(f.exit);
                let mut d = result_doc(&label, "failed");
                d.error = Some(ErrorDoc { code: f.code.into(), message: f.message.clone(), hint: f.hint });
                d
            }
        };
        results.push(doc);
    }
    let added = results.iter().filter(|r| matches!(r.status.as_str(), "added" | "replaced" | "attached")).count();
    let doc = LibAddDoc { schema: schema("lib-add"), project: project_doc(&p), dry_run: a.dry_run, added, failed: results.len() - added, results };
    if g.json {
        print_json(&doc)?;
    } else {
        print_add(&doc)?;
    }
    match first_exit {
        Some(exit) => Err(Fail { reported: true, ..Fail::new("add_failed", exit, "") }),
        None => Ok(()),
    }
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
                if !r.possible_duplicates.is_empty() {
                    line(format!("  possibly the same paper as {} (same title, first author and year)", r.possible_duplicates.join(", ")))?;
                }
            }
            _ => {
                if let Some(e) = &r.error {
                    err_line(&format!("error[{}]: {}: {}", e.code, r.input, e.message));
                    if let Some(h) = &e.hint {
                        err_line(&format!("  hint: {h}"));
                    }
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
    let done = match ing.complete(&a.key, a.dry_run) {
        Ok(d) => d,
        Err(AddError::Duplicate { rule, key, dir }) => {
            return Err(Fail::new("duplicate", 1, format!("{} turns out to be {key}, which the project has already ({})", a.key, rule.describe())).file(&rel(&p, &dir)).hint(format!("keep one of them: move the other to the trash, or `{BIN} lib show {key}`")));
        }
        Err(AddError::OtherVersion { key, .. }) => return Err(Fail::new("duplicate", 1, format!("{} turns out to be {key}, which the project has already", a.key))),
        Err(AddError::Failed(e)) => return Err(fail(e)),
    };
    if let Some(bib) = done.fetched.as_deref().filter(|_| !a.dry_run) {
        crate::library_state::Remember::default().fetched(&p.root, &done.key, bib);
    }
    let doc = LibCompleteDoc {
        schema: schema("lib-complete"),
        project: project_doc(&p),
        dry_run: a.dry_run,
        key: done.key.clone(),
        path: rel(&p, &done.dir),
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
    key: String,
    /// Inside the item folder.
    name: String,
    /// Relative to the project root.
    path: String,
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

/// `lanti.lib-fetch/1`
#[derive(Serialize, JsonSchema)]
pub struct LibFetchDoc {
    schema: String,
    project: ProjectDoc,
    dry_run: bool,
    fetched: usize,
    failed: usize,
    /// Every file lock.toml lists that wasn't on disk, by key then name.
    files: Vec<FetchFileDoc>,
}

pub fn fetch(a: &FetchArgs, at: &ProjectArgs, g: &Global) -> Result<(), Fail> {
    let p = project(at)?;
    // Named, each is read alone (a 5000-item project is listed, not read); else all the
    // project's own: another project's, here by a link, is fetched there or by its key.
    let mut items = if a.keys.is_empty() { super::read_all(&p).items.into_iter().filter(|i| !i.outside).collect() } else { a.keys.iter().map(|k| super::item_ref::load(&p, k)).collect::<Result<Vec<_>, _>>()? };
    items.sort_by(|a, b| a.key.cmp(&b.key));
    items.dedup_by(|a, b| a.dir == b.dir);
    let missing = fetch::missing(&items);
    let net = Net::from_env();
    let mut files = Vec::new();
    let mut first_exit = None;
    for m in &missing {
        let mut d = FetchFileDoc { key: m.key.clone(), name: m.entry.name.clone(), path: rel(&p, &m.path()), url: m.entry.url.clone(), status: "would_fetch".into(), bytes: None, hash_recorded: false, error: None };
        if a.dry_run && m.entry.url.is_some() {
            files.push(d);
            continue;
        }
        let r = if m.entry.url.is_none() { Err(lanti_library::Error::new("no_url", format!("lock.toml gives no URL for {}", m.entry.name))) } else { fetch::fetch(m, net.downloader.as_ref()) };
        match r {
            Ok(f) => {
                d.status = "fetched".into();
                d.bytes = Some(f.bytes);
                d.hash_recorded = f.hash_recorded;
            }
            Err(e) => {
                let f = fail(e);
                first_exit.get_or_insert(f.exit);
                d.status = "failed".into();
                d.error = Some(ErrorDoc { code: f.code.into(), message: f.message.clone(), hint: f.hint });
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
            match f.status.as_str() {
                "fetched" => line(format!("fetched {}  ({} bytes)", f.path, f.bytes.unwrap_or(0)))?,
                "would_fetch" => line(format!("would fetch {}  from {}", f.path, f.url.as_deref().unwrap_or("")))?,
                _ => {
                    if let Some(e) = &f.error {
                        err_line(&format!("error[{}]: {}: {}", e.code, f.path, e.message));
                    }
                }
            }
        }
        if doc.files.is_empty() {
            line("nothing missing")?;
        }
    }
    match first_exit {
        Some(exit) => Err(Fail { reported: true, ..Fail::new("fetch_failed", exit, "") }),
        None => Ok(()),
    }
}
