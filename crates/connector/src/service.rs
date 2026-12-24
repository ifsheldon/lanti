//! The extension's requests, answered over the library.
//!
//! Every write goes through the library's own ingest and transfer, one project at a time: a
//! project is scanned afresh for each (5,000 items take about 50 ms), so what the app, a command
//! or a `git checkout` did meanwhile is seen, and nothing here keeps a copy that could be stale.

use crate::http::{Body, Head, Reply};
use crate::session::{Held, Saved, Session, Sessions, Takes, lock};
use crate::{API_VERSION, Event, Host, OURS, Place, What};
use lanti_library::ingest::dup::Index;
use lanti_library::ingest::{Added, AddError, AddOptions, Incomplete, Ingest, web};
use lanti_library::transfer::{self, Mode, Status};
use lanti_library::{Error, Item, Library, Project, edit, ids, key, scan, time};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::{Read, Write};
use std::mem::DropGuard;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

/// The largest JSON body: a page's records. A search page of 200 papers is about 1 MB.
const MAX_JSON: u64 = 16 << 20;
/// Records in one save.
const MAX_ITEMS: usize = 1000;
/// Places kept as "recent" for the popup.
const RECENT: usize = 5;

type Answered = Result<Reply, Reply>;

pub struct Service {
    host: Arc<dyn Host>,
    sessions: Sessions,
    /// Places by the number the extension gets for them: it never sees or sends a path.
    places: Mutex<HashMap<u64, Place>>,
    recent: Mutex<Vec<Place>>,
    /// One writer a project.
    writing: Mutex<HashMap<PathBuf, Arc<Mutex<()>>>>,
}

fn bad(message: &str) -> Reply {
    Reply::error(400, "invalid_argument", message)
}

fn of_error(e: &Error) -> Reply {
    let status = match e.code {
        "duplicate" | "key_exists" | "hash_mismatch" => 409,
        "invalid_argument" | "not_a_pdf" | "no_such_item" | "no_such_collection" => 400,
        _ => 500,
    };
    Reply::error(status, e.code, &e.message)
}

fn text<'a>(v: &'a Value, k: &str) -> Result<&'a str, Reply> {
    v.get(k).and_then(Value::as_str).ok_or_else(|| bad(&format!("{k} is missing")))
}

fn today() -> String {
    time::now_utc().chars().take(10).collect()
}

/// What the person chose in the popup before saving. The official extension asks nothing first, and
/// sends neither.
struct Chosen {
    to: Option<String>,
    tags: Vec<String>,
}

fn chosen(v: &Value) -> Chosen {
    Chosen { to: v.get("target").and_then(Value::as_str).map(str::to_string), tags: tags(v) }
}

fn tags(v: &Value) -> Vec<String> {
    let all: Vec<&str> = match v.get("tags") {
        // Older extensions send one string.
        Some(Value::String(s)) => s.split(',').collect(),
        Some(Value::Array(a)) => a.iter().filter_map(Value::as_str).collect(),
        _ => Vec::new(),
    };
    all.into_iter().map(str::trim).filter(|t| !t.is_empty()).map(str::to_string).collect::<BTreeSet<_>>().into_iter().collect()
}

/// The Zotero type an entry is shown as in the popup (its icon).
fn icon(kind: &str) -> &'static str {
    match kind.to_ascii_lowercase().as_str() {
        "article" => "journalArticle",
        "inproceedings" | "conference" | "proceedings" => "conferencePaper",
        "book" | "booklet" | "manual" => "book",
        "incollection" | "inbook" => "bookSection",
        "phdthesis" | "mastersthesis" => "thesis",
        "techreport" => "report",
        _ => "preprint",
    }
}

/// `=?UTF-8?Q?…?=`, as the extension writes a title that isn't ASCII; anything else as it is.
fn rfc2047(s: &str) -> String {
    let Some(q) = s.strip_circumfix("=?UTF-8?Q?", "?=") else { return s.to_string() };
    let mut out = Vec::with_capacity(q.len());
    let mut b = q.bytes();
    while let Some(c) = b.next() {
        match c {
            b'_' => out.push(b' '),
            b'=' => {
                let hex = |c: Option<u8>| c.and_then(|c| char::from(c).to_digit(16)).and_then(|d| u8::try_from(d).ok());
                if let (Some(h), Some(l)) = (hex(b.next()), hex(b.next())) {
                    out.push(h << 4 | l);
                }
            }
            c => out.push(c),
        }
    }
    String::from_utf8_lossy_owned(out)
}

static TEMP: AtomicU64 = AtomicU64::new(0);

/// A new file only this user can read, in the system's temporary folder: what the browser sends
/// is whole and looked at before anything is written into a project.
fn temporary() -> std::io::Result<(std::fs::File, PathBuf)> {
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.subsec_nanos());
    let path = std::env::temp_dir().join(format!("lanti-connector-{}-{nanos}-{}.pdf", std::process::id(), TEMP.fetch_add(1, Ordering::Relaxed)));
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
    Ok((o.open(&path)?, path))
}

fn remove(p: PathBuf) {
    // A copy of ours that nothing needs; the system clears the folder too.
    std::fs::remove_file(p).unwrap_or_default();
}

/// What the headers say about the file in the body.
struct Meta {
    id: String,
    parent: String,
    title: String,
    url: String,
    chosen: Chosen,
}

fn meta(h: &Head) -> Result<Meta, Reply> {
    let v: Value = h.header("x-metadata").and_then(|m| serde_json::from_str(m).ok()).ok_or_else(|| Reply::error(400, "METADATA_NOT_PROVIDED", "X-Metadata is missing or doesn't read"))?;
    let get = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
    Ok(Meta { id: get("id"), parent: get("parentItemID"), title: rfc2047(&get("title")), url: get("url"), chosen: chosen(&v) })
}

/// What a file sent under this address is called: the address's last part when it names a PDF,
/// else the title.
fn file_name(m: &Meta) -> String {
    let last = m.url.split(['?', '#']).next().unwrap_or_default().rsplit('/').next().unwrap_or_default();
    if last.to_ascii_lowercase().ends_with(".pdf") { last.to_string() } else { m.title.clone() }
}

/// The address `lock.toml` gets. arXiv's without a version gives another file once a new one
/// is out: the stamp on the file itself says which version these bytes are.
fn source(url: &str, file: &Path) -> Option<String> {
    let url = web::public_url(url)?;
    if let Some((id, None)) = ids::arxiv_of_url(&url)
        && let Some(stamp) = lanti_library_pdf::stamp::read(file).filter(|s| s.id == id)
    {
        return Some(ids::arxiv_pdf_url(&stamp.versioned()));
    }
    Some(url)
}

impl Service {
    pub fn new(host: Arc<dyn Host>) -> Self {
        Service { host, sessions: Sessions::default(), places: Mutex::default(), recent: Mutex::default(), writing: Mutex::default() }
    }

    pub fn handle(&self, h: &Head, body: &mut Body) -> Reply {
        let r = match (h.method.as_str(), h.path.strip_prefix("/connector/").unwrap_or_default()) {
            ("POST", "ping") => Ok(self.ping()),
            ("POST", "getSelectedCollection") => json_body(h, body).and_then(|v| self.selected(&v)),
            ("POST", "saveItems") => json_body(h, body).and_then(|v| self.save_items(&v)),
            ("POST", "saveSnapshot") => json_body(h, body).and_then(|v| self.save_page(&v)),
            ("POST", "saveAttachment") => self.save_attachment(h, body),
            ("POST", "saveStandaloneAttachment") => self.save_pdf(h, body),
            ("POST", "getRecognizedItem") => json_body(h, body).and_then(|v| self.recognized(&v)),
            ("POST", "hasAttachmentResolvers") => Ok(Reply::json(200, &json!(false))),
            ("POST", "updateSession") => json_body(h, body).and_then(|v| self.update(&v)),
            // Ours: what to do about a paper that is there already, a failed one again, which of a
            // list are there, and showing one.
            ("POST", "choose") => json_body(h, body).and_then(|v| self.choose(&v)),
            ("POST", "retry") => json_body(h, body).and_then(|v| self.retry(&v)),
            ("POST", "known") => json_body(h, body).and_then(|v| self.known(&v)),
            ("POST", "show") => json_body(h, body).and_then(|v| self.show(&v)),
            _ => Err(Reply::error(501, "unsupported", "Lanti doesn't do this")),
        };
        r.unwrap_or_else(|e| e)
    }

    fn ping(&self) -> Reply {
        Reply::json(
            200,
            &json!({
                "prefs": {
                    "automaticSnapshots": false,
                    "downloadAssociatedFiles": true,
                    "reportActiveURL": false,
                    "supportsAttachmentUpload": true,
                    "supportsTagsAutocomplete": true,
                    "canUserAddNote": false,
                    "googleDocsAddNoteEnabled": false,
                    "googleDocsAddAnnotationEnabled": false,
                    "googleDocsCitationExplorerEnabled": false,
                },
                "lanti": { "version": OURS, "api": API_VERSION, "ready": self.host.target().is_some(), "shows": self.host.shows() },
            }),
        )
    }

    // Places.

    /// The same whenever this runs: the popup stays open until the person has chosen, and
    /// meanwhile the app can take over from the background or be started again. Numbers given in
    /// turn would then name another collection. 48 bits, which JavaScript holds exactly.
    fn number(&self, p: &Place) -> u64 {
        let mut h = blake3::Hasher::new();
        h.update(p.root.as_os_str().as_encoded_bytes());
        for c in &p.collection {
            h.update(b"\0").update(c.as_bytes());
        }
        let n = h.finalize().as_bytes().iter().take(6).fold(0, |n, b| n << 8 | u64::from(*b));
        lock(&self.places).entry(n).or_insert_with(|| p.clone());
        n
    }

    /// The extension's id for a place: `L` and a number for a project, `C` for a collection.
    fn id(&self, p: &Place) -> String {
        format!("{}{}", if p.collection.is_empty() { 'L' } else { 'C' }, self.number(p))
    }

    /// The place an id stands for, when saves may go there now.
    fn place(&self, id: &str) -> Result<Place, Reply> {
        let n: u64 = id.strip_prefix(['L', 'C']).and_then(|n| n.parse().ok()).ok_or_else(gone)?;
        let named = || lock(&self.places).get(&n).cloned();
        let p = named().or_else(|| {
            // Named by the one that ran before this.
            for root in self.host.projects() {
                let Ok(p) = Project::open(&root, self.host.marker()) else { continue };
                for collection in std::iter::once(Vec::new()).chain(scan::scan(&p).collections) {
                    self.number(&Place { root: root.clone(), collection });
                }
            }
            named()
        });
        let p = p.filter(|p| self.host.projects().contains(&p.root)).ok_or_else(gone)?;
        self.still(&p)?;
        Ok(p)
    }

    /// Adding would make the collection's folder again: one the person deleted since they were
    /// shown it isn't made anew by a save. The one the host itself names may be yet to be made
    /// (`lib connector --collection`).
    fn still(&self, p: &Place) -> Result<(), Reply> {
        let there = !self.host.deleted(p) && p.on_disk(self.host.marker());
        if there || self.host.target().as_ref() == Some(p) { Ok(()) } else { Err(gone()) }
    }

    fn used(&self, p: &Place) {
        let mut r = lock(&self.recent);
        r.retain(|x| x != p);
        r.insert(0, p.clone());
        r.truncate(RECENT);
    }

    fn target(&self) -> Result<Place, Reply> {
        self.host.target().ok_or_else(|| Reply::json(500, &json!({ "error": "no_project", "message": "there is no library yet: open Lanti and make one", "libraryEditable": false })))
    }

    fn open(&self, root: &Path) -> Result<Project, Reply> {
        Project::open(root, self.host.marker()).map_err(|e| Reply::json(500, &json!({ "error": e.code, "message": e.message, "libraryEditable": false })))
    }

    fn selected(&self, v: &Value) -> Answered {
        // Ours sends its session, so the popup names where the save went even when the person
        // has looked at another project since.
        let of_session = v.get("sessionID").and_then(Value::as_str).and_then(|id| self.sessions.get(id)).and_then(|s| lock(&s).place.clone());
        let at = of_session.map_or_else(|| self.target(), Ok)?;
        let here = self.open(&at.root)?;
        let top = Place { root: at.root.clone(), collection: Vec::new() };
        let recent = lock(&self.recent).clone();
        let mut roots = self.host.projects();
        // The one saved to first, the rest as the host orders them.
        roots.retain(|r| *r != at.root);
        roots.insert(0, at.root.clone());
        let (mut targets, mut tags) = (Vec::new(), serde_json::Map::new());
        for root in roots {
            // A project that can't be read now (a disk not mounted) can't be saved to.
            let Ok(p) = Project::open(&root, self.host.marker()) else { continue };
            let lib = scan::scan(&p);
            let mut row = |collection: Vec<String>, name: String| {
                let (level, place) = (collection.len(), Place { root: root.clone(), collection });
                let mut t = json!({ "id": self.id(&place), "name": name, "level": level, "filesEditable": true });
                if recent.contains(&place) {
                    t["recent"] = json!(true);
                }
                targets.push(t);
                self.id(&place)
            };
            let id = row(Vec::new(), p.display_name());
            for c in lib.collections.iter().filter(|c| !self.host.deleted(&Place { root: root.clone(), collection: (*c).clone() })) {
                row(c.clone(), c.last().cloned().unwrap_or_default());
            }
            let all: BTreeSet<&str> = lib.items.iter().flat_map(|i| i.tags.iter().map(String::as_str)).collect();
            tags.insert(id, all.into_iter().map(|t| json!({ "tag": t })).collect());
        }
        let library = self.number(&top);
        Ok(Reply::json(
            200,
            &json!({
                "libraryID": library,
                "libraryName": here.display_name(),
                "libraryEditable": true,
                "filesEditable": true,
                "editable": true,
                "id": if at.collection.is_empty() { Value::Null } else { json!(self.id(&at)) },
                "name": at.collection.last().cloned().unwrap_or_else(|| here.display_name()),
                "targets": targets,
                "tags": tags,
            }),
        ))
    }

    // Writing.

    /// Hold the projects at `roots` for writing, in one order whoever asks.
    fn writing(&self, roots: &[&Path]) -> Vec<Arc<Mutex<()>>> {
        let roots: BTreeSet<&Path> = roots.iter().copied().collect();
        let mut all = lock(&self.writing);
        roots.into_iter().map(|r| Arc::clone(all.entry(r.to_path_buf()).or_default())).collect()
    }

    fn tell(&self, what: What, root: &Path, key: &str, dir: &Path, message: Option<String>) {
        self.host.event(&Event { what, root: root.to_path_buf(), key: key.to_string(), dir: dir.to_path_buf(), message });
    }

    /// Where the person said, else where the app is.
    fn wanted(&self, to: Option<&str>) -> Result<Place, Reply> {
        to.map_or_else(|| self.target(), |id| self.place(id))
    }

    fn options(&self, collection: &[String], tags: &[String], force: bool) -> AddOptions {
        AddOptions { collection: collection.join("/"), tags: tags.to_vec(), force, dry_run: self.host.dry_run(), ..AddOptions::default() }
    }

    /// `saved` as adding it went, and those who run this told.
    fn went(&self, saved: &mut Saved, lib: &Library, r: Result<Added, AddError>) {
        match r {
            Ok(a) => {
                if let Some(bib) = a.fetched.as_deref().filter(|_| !self.host.dry_run()) {
                    self.host.fetched(&saved.root, &a.key, bib);
                }
                if let Some(t) = a.entry.title() {
                    saved.title = t;
                }
                saved.status = "created";
                saved.kind = icon(&a.entry.kind);
                saved.key.clone_from(&a.key);
                saved.added = a.item.as_ref().and_then(|i| i.added.clone());
                saved.has_pdf = a.attachment.is_some();
                saved.takes = if saved.file.is_some() { Takes::Nothing } else { Takes::New };
                saved.possible = a.possible_duplicates;
                saved.versions = None;
                saved.error = a.incomplete.map(|Incomplete { reason, message }| (reason.to_string(), message));
                self.tell(What::Added, &saved.root, &a.key, &a.dir, None);
            }
            Err(AddError::Duplicate { key, dir, .. }) => self.there(saved, lib, &key, &dir, None),
            Err(AddError::OtherVersion { key, dir, have, new }) => self.there(saved, lib, &key, &dir, Some((have, new))),
            Err(AddError::Failed(e)) => {
                saved.status = "failed";
                saved.takes = Takes::Nothing;
                self.tell(What::Failed, &saved.root, "", &saved.root, Some(format!("{}: {}", saved.title, e.message)));
                saved.error = Some((e.code.to_string(), e.message));
            }
        }
    }

    /// The project has it already: nothing is done until the person says what.
    fn there(&self, saved: &mut Saved, lib: &Library, key: &str, dir: &Path, versions: Option<(u32, u32)>) {
        saved.status = if versions.is_some() { "other_version" } else { "duplicate" };
        saved.takes = Takes::Undecided;
        saved.versions = versions;
        saved.key = key.to_string();
        if let Some(i) = lib.get(key) {
            saved.added.clone_from(&i.added);
            saved.collection.clone_from(&i.collection);
            saved.has_pdf = web::has_pdf(i);
            if let Some(b) = &i.bib {
                saved.kind = icon(&b.kind);
                if let Some(t) = b.title() {
                    saved.title = t;
                }
            }
        }
        self.tell(What::Duplicate, &saved.root, key, dir, None);
    }

    /// The session a first request makes: the place it goes to, fixed now. `Err` is the answer
    /// when there is nothing to do: the same request again, or the id used for another.
    fn begin(&self, id: &str, request: &str, chosen: Chosen, work: impl FnOnce(&mut Session, &Place) -> Answered) -> Answered {
        let Chosen { to, tags } = chosen;
        let session = self.sessions.begin(id, &format!("{request} {to:?} {tags:?}")).ok_or_else(|| Reply::error(409, "SESSION_EXISTS", "this save's id is used for another"))?;
        let mut s = lock(&session);
        if let Some((status, v)) = &s.answer {
            return Ok(Reply::json(*status, v));
        }
        // Left by the same request, which failed while this one waited.
        s.items.clear();
        s.tags = tags;
        let r = self.wanted(to.as_deref()).and_then(|p| {
            s.place = Some(p.clone());
            work(&mut s, &p)
        });
        // An answer that isn't a success leaves nothing to come back to, but for records, which
        // our extension can try again one by one.
        let kept = s.items.iter().any(|i| i.record.is_some());
        drop(s);
        if !kept && !matches!(&r, Ok(r) if r.status < 300) {
            self.sessions.forget(id);
        }
        r
    }

    fn save_items(&self, v: &Value) -> Answered {
        let id = text(v, "sessionID")?;
        let items = v.get("items").and_then(Value::as_array).ok_or_else(|| bad("items is missing"))?;
        if items.is_empty() || items.len() > MAX_ITEMS {
            return Err(bad(&format!("a save is of 1 to {MAX_ITEMS} items")));
        }
        let made: Vec<_> = items.iter().map(|i| (i.get("id").and_then(Value::as_str).unwrap_or_default(), i.get("title").and_then(Value::as_str).unwrap_or_default(), web::entry(i, &today()))).collect();
        self.begin(id, &lanti_library::lock::hash_bytes(v["items"].to_string().as_bytes()), chosen(v), |s, p| self.save_entries(s, p, made))
    }

    fn save_page(&self, v: &Value) -> Answered {
        let (id, url) = (text(v, "sessionID")?, text(v, "url")?);
        if v.get("pdf").and_then(Value::as_bool) == Some(true) {
            return Err(Reply::error(501, "unsupported", "a PDF is sent as a file"));
        }
        let title = v.get("title").and_then(Value::as_str).unwrap_or_default();
        self.begin(id, &format!("page {url}"), chosen(v), |s, p| self.save_entries(s, p, vec![(url, title, web::page(title, url, &today()))]))
    }

    fn save_entries(&self, s: &mut Session, p: &Place, records: Vec<(&str, &str, lanti_library::Result<web::Record>)>) -> Answered {
        let project = self.open(&p.root)?;
        let held = self.writing(&[&p.root]);
        let _writing: Vec<_> = held.iter().map(|m| lock(m)).collect();
        let mut lib = scan::scan(&project);
        for (id, title, record) in records {
            let mut saved = new_saved(id, title, p, &s.tags);
            let r = match record {
                Ok(e) => {
                    let r = Ingest::new(&mut lib, self.host.services()).add_record(&e, &self.options(&p.collection, &s.tags, false));
                    saved.record = Some(e);
                    r
                }
                Err(e) => Err(AddError::Failed(e)),
            };
            self.went(&mut saved, &lib, r);
            s.items.push(saved);
        }
        let v = self.report(s);
        if let Some(e) = s.items.iter().all(|i| i.status == "failed").then(|| s.items.first().and_then(|i| i.error.clone())).flatten() {
            return Err(Reply::json(500, &json!({ "error": e.0, "message": e.1, "items": v["items"] })));
        }
        self.used(p);
        s.answer = Some((201, v.clone()));
        Ok(Reply::json(201, &v))
    }

    /// The session's items as they are now, for our extension; the official one doesn't look.
    fn report(&self, s: &Session) -> Value {
        json!({ "items": s.items.iter().map(Saved::to_json).collect::<Vec<_>>(), "target": s.place.as_ref().map(|p| self.id(p)), "dryRun": self.host.dry_run() })
    }

    fn session(&self, id: Option<&str>) -> Result<Arc<Mutex<Session>>, Reply> {
        let id = id.ok_or_else(|| Reply::error(400, "SESSION_ID_NOT_PROVIDED", "sessionID is missing"))?;
        self.sessions.get(id).ok_or_else(|| Reply::error(400, "SESSION_NOT_FOUND", "this save isn't known any more: save the page again"))
    }

    /// The body into a file of ours: a whole PDF, or an error and no file.
    fn receive(h: &Head, body: &mut Body) -> Result<(Held, String), Reply> {
        if h.length > lanti_library::ingest::MAX_PDF_BYTES {
            return Err(Reply::error(413, "too_large", "the PDF is larger than 512 MiB"));
        }
        let io = |e: std::io::Error| Reply::error(500, "io", &format!("the PDF couldn't be received: {e}"));
        let (mut f, path) = temporary().map_err(io)?;
        let held: Held = DropGuard::new(path, remove);
        let (mut hash, mut got, mut buf) = (blake3::Hasher::new(), 0u64, vec![0u8; 256 << 10]);
        loop {
            let n = body.read(&mut buf).map_err(io)?;
            let Some(b) = buf.get(..n).filter(|b| !b.is_empty()) else { break };
            hash.update(b);
            f.write_all(b).map_err(io)?;
            got += b.len() as u64;
        }
        if got != h.length || got == 0 {
            return Err(Reply::error(400, "truncated", "the PDF didn't arrive whole"));
        }
        Ok((held, hash.finalize().to_hex().to_string()))
    }

    fn save_attachment(&self, h: &Head, body: &mut Body) -> Answered {
        let m = meta(h)?;
        let session = self.session(h.query("sessionID"))?;
        if !matches!(h.content_type(), "application/pdf" | "application/octet-stream" | "application/x-pdf") {
            return Err(Reply::error(415, "unsupported", "only PDFs are kept"));
        }
        // Known before the bytes are read, so a paper that is there already costs no disk.
        let refused = |i: &Saved| match i.takes {
            Takes::Undecided => Some(Reply::json(409, &json!({ "error": "duplicate", "message": format!("the library has it already, as {}", i.key), "key": i.key }))),
            Takes::Nothing => Some(Reply::error(409, "one_pdf", "the item takes no other PDF")),
            _ => None,
        };
        let find = |s: &Session| s.items.iter().position(|i| i.id == m.parent).ok_or_else(|| bad("no item of this save has that id"));
        let early = {
            let s = lock(&session);
            let at = find(&s)?;
            s.items.get(at).filter(|i| i.sent.is_empty()).and_then(refused)
        };
        if let Some(r) = early {
            return Err(r);
        }
        let (file, hash) = Self::receive(h, body)?;
        let mut s = lock(&session);
        let at = find(&s)?;
        let i = &mut s.items[at];
        match i.sent.get(&m.id) {
            Some((sent, v)) if *sent == hash => return Ok(Reply::json(201, v)),
            Some(_) => return Err(Reply::error(409, "conflict", "another file was sent under this id")),
            None => {}
        }
        if let Some(r) = refused(i) {
            return Err(r);
        }
        let got = web::Received { url: source(&m.url, &file), path: file.to_path_buf(), file_name: file_name(&m) };
        self.give(i, &got)?;
        let v = i.to_json();
        i.sent.insert(m.id, (hash, v.clone()));
        drop(s);
        Ok(Reply::json(201, &v))
    }

    /// Put the PDF into the item, which must still be the one meant.
    fn give(&self, i: &mut Saved, got: &web::Received) -> Result<(), Reply> {
        let place = match i.takes {
            Takes::New => web::Place::Main,
            Takes::Replace => web::Place::Replace,
            Takes::Version(v) => web::Place::Version(v),
            Takes::Undecided | Takes::Nothing => return Ok(()),
        };
        if self.host.dry_run() {
            i.takes = Takes::Nothing;
            i.has_pdf = true;
            self.tell(What::Attached, &i.root, &i.key, &i.root, None);
            return Ok(());
        }
        let project = self.open(&i.root)?;
        let held = self.writing(&[&i.root]);
        let _writing: Vec<_> = held.iter().map(|m| lock(m)).collect();
        let mut lib = scan::scan(&project);
        let (dir, marked) = meant(&lib, i).map(|x| (x.dir.clone(), x.annotation_count > 0)).map_err(|e| of_error(&e))?;
        let r = Ingest::new(&mut lib, self.host.services()).give(&i.key, got, place, &self.options(&[], &[], i.twice));
        let a = r.map_err(|e| {
            let r = match e {
                AddError::Duplicate { key, .. } | AddError::OtherVersion { key, .. } => Reply::json(409, &json!({ "error": "duplicate", "message": format!("the library has this PDF already, in {key}"), "key": key })),
                AddError::Failed(e) => of_error(&e),
            };
            self.tell(What::Failed, &i.root, &i.key, &dir, serde_json::from_slice::<Value>(&r.body).ok().and_then(|v| v["message"].as_str().map(str::to_string)));
            r
        })?;
        let replaced = a.action == lanti_library::ingest::Action::Replaced;
        self.tell(if replaced { What::Replaced } else { What::Attached }, &i.root, &i.key, &a.dir, None);
        // The new file may set the text elsewhere: the marks follow it (spec 5).
        if replaced && marked && let Err(e) = self.host.relocate(&a.dir) {
            self.tell(What::Warning, &i.root, &i.key, &a.dir, Some(format!("its annotations couldn't be found again: {e}")));
        }
        i.takes = Takes::Nothing;
        i.has_pdf = true;
        Ok(())
    }

    /// A PDF on its own: added as `lib add` adds a file. Answered when that is done, the
    /// recogniser's and the lookup's few seconds included: only then is it known to be saved.
    fn save_pdf(&self, h: &Head, body: &mut Body) -> Answered {
        let m = meta(h)?;
        let id = h.query("sessionID").ok_or_else(|| Reply::error(400, "SESSION_ID_NOT_PROVIDED", "sessionID is missing"))?;
        // Known before the bytes are read.
        self.wanted(m.chosen.to.as_deref())?;
        let (file, hash) = Self::receive(h, body)?;
        let (attachment, title, url, file_name) = (m.id.clone(), m.title.clone(), source(&m.url, &file), file_name(&m));
        self.begin(id, &format!("pdf {hash}"), m.chosen, |s, p| {
            let project = self.open(&p.root)?;
            let mut saved = new_saved(&attachment, &title, p, &s.tags);
            let got = web::Received { url, path: file.to_path_buf(), file_name };
            let held = self.writing(&[&p.root]);
            let _writing: Vec<_> = held.iter().map(|m| lock(m)).collect();
            let mut lib = scan::scan(&project);
            let r = Ingest::new(&mut lib, self.host.services()).add_received(&got, &self.options(&p.collection, &s.tags, false));
            saved.file = Some((file, got));
            self.went(&mut saved, &lib, r);
            if saved.takes != Takes::Undecided {
                saved.file = None;
            }
            let failed = saved.error.clone().filter(|_| saved.status == "failed");
            s.items.push(saved);
            let mut v = self.report(s);
            if let Some((code, message)) = failed {
                return Err(Reply::json(if code == "not_a_pdf" { 400 } else { 500 }, &json!({ "error": code, "message": message })));
            }
            self.used(p);
            v["canRecognize"] = json!(true);
            s.answer = Some((201, v.clone()));
            Ok(Reply::json(201, &v))
        })
    }

    /// What a PDF on its own turned out to be: known since it was saved.
    fn recognized(&self, v: &Value) -> Answered {
        let session = self.session(v.get("sessionID").and_then(Value::as_str))?;
        let s = lock(&session);
        let Some(i) = s.items.first() else { return Ok(Reply::empty(204)) };
        let mut r = i.to_json();
        // The official extension shows this line and nothing else: the key goes in it, and that
        // nothing was added.
        r["title"] = json!(if i.made() { format!("{} ({})", i.title, i.key) } else { format!("{} ({}, already in the library)", i.title, i.key) });
        r["name"] = json!(i.title);
        drop(s);
        Ok(Reply::json(200, &r))
    }

    /// What the person says to do about a paper that is there already.
    fn choose(&self, v: &Value) -> Answered {
        let session = self.session(v.get("sessionID").and_then(Value::as_str))?;
        let (item, choice) = (text(v, "itemID")?, text(v, "choice")?);
        let mut s = lock(&session);
        let i = s.items.iter_mut().find(|i| i.id == item).ok_or_else(|| bad("no item of this save has that id"))?;
        if i.takes != Takes::Undecided {
            return Err(Reply::error(409, "conflict", "that is decided already"));
        }
        match (choice, i.versions) {
            ("cancel", _) => {
                i.takes = Takes::Nothing;
                i.file = None;
            }
            ("replace", _) => self.decided(i, Takes::Replace)?,
            ("version", Some((_, new))) => self.decided(i, Takes::Version(new))?,
            ("new", _) => {
                let place = s.place.clone().ok_or_else(|| bad("this save has no place"))?;
                let i = s.items.iter_mut().find(|i| i.id == item).ok_or_else(|| bad("no item of this save has that id"))?;
                self.another(i, &place)?;
            }
            _ => return Err(bad("choice is replace, version, new or cancel")),
        }
        let v = self.report(&s);
        drop(s);
        Ok(Reply::json(200, &v))
    }

    /// One that failed, once more; the rest of its save stays as it is.
    fn retry(&self, v: &Value) -> Answered {
        let session = self.session(v.get("sessionID").and_then(Value::as_str))?;
        let item = text(v, "itemID")?;
        let mut s = lock(&session);
        let i = s.items.iter_mut().find(|i| i.id == item).ok_or_else(|| bad("no item of this save has that id"))?;
        let Some(record) = i.record.clone().filter(|_| i.status == "failed") else {
            return Err(Reply::error(409, "conflict", "there is nothing to try again"));
        };
        self.still(&Place { root: i.root.clone(), collection: i.collection.clone() })?;
        let project = self.open(&i.root)?;
        let held = self.writing(&[&i.root]);
        let _writing: Vec<_> = held.iter().map(|m| lock(m)).collect();
        let mut lib = scan::scan(&project);
        let r = Ingest::new(&mut lib, self.host.services()).add_record(&record, &self.options(&i.collection, &i.tags, false));
        i.error = None;
        self.went(i, &lib, r);
        let v = self.report(&s);
        drop(s);
        Ok(Reply::json(200, &v))
    }

    /// Which of a page's list of results the project has, by what their addresses say. The rest is
    /// known once they are fetched.
    fn known(&self, v: &Value) -> Answered {
        let links = v.get("items").and_then(Value::as_array).filter(|a| a.len() <= MAX_ITEMS).ok_or_else(|| bad("items is missing or too long"))?;
        let lib = scan::scan(&self.open(&self.wanted(v.get("target").and_then(Value::as_str))?.root)?);
        let index = Index::new(&lib);
        let there: serde_json::Map<String, Value> = links
            .iter()
            .filter_map(Value::as_str)
            .filter_map(|link| {
                let (_, at) = index.by_ids(&ids::of_link(link), None)?;
                Some((link.to_string(), json!(lib.items.get(at)?.key)))
            })
            .collect();
        Ok(Reply::json(200, &json!({ "items": there })))
    }

    fn show(&self, v: &Value) -> Answered {
        let session = self.session(v.get("sessionID").and_then(Value::as_str))?;
        let item = text(v, "itemID")?;
        let s = lock(&session);
        let i = s.items.iter().find(|i| i.id == item).ok_or_else(|| bad("no item of this save has that id"))?;
        let lib = scan::scan(&self.open(&i.root)?);
        let dir = meant(&lib, i).map_err(|e| of_error(&e))?.dir.clone();
        let shown = self.host.show(&i.root, &dir);
        drop(s);
        if shown { Ok(Reply::empty(204)) } else { Err(Reply::error(501, "unsupported", "there is no window to show it in")) }
    }

    /// The PDF goes into the existing item: at once when it is here, else when it is sent.
    fn decided(&self, i: &mut Saved, takes: Takes) -> Result<(), Reply> {
        i.takes = takes;
        if let Some((file, got)) = i.file.take()
            && let Err(e) = self.give(i, &got)
        {
            i.takes = Takes::Undecided;
            i.file = Some((file, got));
            return Err(e);
        }
        Ok(())
    }

    /// A second item of the same paper, its key with a suffix.
    fn another(&self, i: &mut Saved, p: &Place) -> Result<(), Reply> {
        self.still(p)?;
        let project = self.open(&p.root)?;
        let held = self.writing(&[&p.root]);
        let _writing: Vec<_> = held.iter().map(|m| lock(m)).collect();
        let mut lib = scan::scan(&project);
        let opts = self.options(&p.collection, &i.tags, true);
        let r = {
            let mut ing = Ingest::new(&mut lib, self.host.services());
            match (&i.file, &i.record) {
                (Some((_, got)), _) => ing.add_received(got, &opts),
                (None, Some(e)) => ing.add_record(e, &opts),
                (None, None) => return Err(bad("there is nothing to make it of")),
            }
        };
        if let Err(AddError::Failed(e)) = &r {
            return Err(of_error(e));
        }
        i.root.clone_from(&p.root);
        i.collection.clone_from(&p.collection);
        self.went(i, &lib, r);
        i.twice = true;
        i.file = None;
        Ok(())
    }

    /// Another collection or project, and tags, for what this session made. What was there
    /// before it stays where it is, tagged as it was.
    fn update(&self, v: &Value) -> Answered {
        let session = self.session(v.get("sessionID").and_then(Value::as_str))?;
        let to = self.place(text(v, "target")?)?;
        let tags = tags(v);
        let mut s = lock(&session);
        if !s.items.iter().any(Saved::made) {
            return Err(Reply::error(409, "duplicate", "nothing new was saved: what the library has already stays as it is"));
        }
        let mut problems = BTreeMap::new();
        for i in s.items.iter_mut().filter(|i| i.made()) {
            if let Err(e) = self.move_one(i, &to).and_then(|()| self.tag_one(i, &tags)) {
                problems.insert(i.key.clone(), e);
            }
        }
        if let Some((key, e)) = problems.into_iter().next() {
            self.tell(What::Failed, &to.root, &key, &to.root, Some(e.message.clone()));
            let r = of_error(&e);
            let mut v = self.report(&s);
            v["error"] = json!(e.code);
            v["message"] = json!(e.message);
            return Err(Reply::json(r.status, &v));
        }
        s.place = Some(to.clone());
        let v = self.report(&s);
        drop(s);
        self.used(&to);
        Ok(Reply::json(200, &v))
    }

    fn move_one(&self, i: &mut Saved, to: &Place) -> Result<(), Error> {
        if self.host.dry_run() || (i.root == to.root && i.collection == to.collection) {
            return Ok(());
        }
        let held = self.writing(&[&i.root, &to.root]);
        let _writing: Vec<_> = held.iter().map(|m| lock(m)).collect();
        let mut src = scan::scan(&Project::open(&i.root, self.host.marker())?);
        meant(&src, i)?;
        let mut dst = if to.root == i.root { None } else { Some(scan::scan(&Project::open(&to.root, self.host.marker())?)) };
        let opts = transfer::Options { collection: to.collection.clone(), from: None, dry_run: false };
        let report = transfer::transfer(&mut src, dst.as_mut(), &[transfer::What::Item(i.key.clone())], Mode::Move, &opts)?;
        let Some(r) = report.items.into_iter().next() else { return Err(Error::new("no_such_item", format!("no item {}", i.key))) };
        match r.status {
            Status::Done | Status::Unchanged => {}
            Status::Duplicate { key, .. } => return Err(Error::new("duplicate", format!("that project has it already, as {key}: it stays where it is"))),
            Status::Failed(e) => return Err(e),
        }
        if !report.same_project {
            self.host.carried(&i.root, &i.key, &to.root, &r.new_key);
        }
        i.root.clone_from(&to.root);
        i.collection.clone_from(&to.collection);
        i.key = r.new_key;
        self.tell(What::Moved, &i.root, &i.key, &r.to, None);
        Ok(())
    }

    fn tag_one(&self, i: &mut Saved, tags: &[String]) -> Result<(), Error> {
        if self.host.dry_run() || i.tags == tags {
            return Ok(());
        }
        let held = self.writing(&[&i.root]);
        let _writing: Vec<_> = held.iter().map(|m| lock(m)).collect();
        let lib = scan::scan(&Project::open(&i.root, self.host.marker())?);
        let dir = meant(&lib, i)?.dir.clone();
        for t in i.tags.iter().filter(|t| !tags.contains(t)) {
            edit::remove_tag(&dir, t)?;
        }
        for t in tags {
            edit::add_tag(&dir, t)?;
        }
        i.tags = tags.to_vec();
        self.tell(What::Tagged, &i.root, &i.key, &dir, None);
        Ok(())
    }
}

fn gone() -> Reply {
    Reply::error(400, "COLLECTION_NOT_FOUND", "there is no such project or collection any more")
}

/// The session's item in the project, if it is still that one: renamed or deleted meanwhile, or
/// another made under its key, it isn't, and nothing is written into it.
fn meant<'a>(lib: &'a Library, i: &Saved) -> Result<&'a Item, Error> {
    lib.get(&i.key).filter(|x| key::same(&x.key, &i.key) && x.added == i.added).ok_or_else(|| Error::new("no_such_item", format!("{} was renamed or removed meanwhile", i.key)))
}

fn new_saved(id: &str, title: &str, p: &Place, tags: &[String]) -> Saved {
    Saved {
        id: id.to_string(),
        title: title.to_string(),
        record: None,
        file: None,
        status: "failed",
        root: p.root.clone(),
        collection: p.collection.clone(),
        key: String::new(),
        added: None,
        has_pdf: false,
        versions: None,
        takes: Takes::Nothing,
        twice: false,
        tags: tags.to_vec(),
        possible: Vec::new(),
        error: None,
        sent: HashMap::new(),
        kind: "preprint",
    }
}

fn json_body(h: &Head, body: &mut Body) -> Result<Value, Reply> {
    if h.content_type() != "application/json" {
        return Err(bad("the body must be JSON"));
    }
    if h.length > MAX_JSON {
        return Err(Reply::error(413, "too_large", "the request is larger than 16 MiB"));
    }
    let mut b = Vec::new();
    body.read_to_end(&mut b).map_err(|e| bad(&e.to_string()))?;
    serde_json::from_slice(&b).map_err(|e| bad(&format!("the body isn't JSON: {e}")))
}
