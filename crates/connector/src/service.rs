//! The extension's requests, answered over the library.
//!
//! Every write goes through the library's own ingest and transfer, which hold the project
//! (`guard::projects`) while they change it. It is scanned afresh for each request (5,000 items
//! take about 30 ms), so what the app, a command or a `git checkout` did meanwhile is seen, and
//! nothing here keeps a copy that could be stale.

use crate::http::{Body, Head, Reply};
use crate::received::{self, Chosen, Inbox};
use crate::session::{Saved, Session, Sessions, Status, Takes, lock};
use crate::{API_VERSION, About, Event, Host, Place, What};
use lanti_library::bibtex_item::type_of;
use lanti_library::ingest::dup::Index;
use lanti_library::ingest::{Added, AddError, AddOptions, Ingest, Slot, web};
use lanti_library::transfer::{self, Mode};
use lanti_library::{Collection, Error, ErrorKind, FileKind, Item, Library, Project, collection, edit, guard, ids, key, scan, time};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};
use std::io::Read;
use std::path::Path;
use std::sync::{Arc, Mutex};

/// The largest JSON body: a page's records. A search page of 200 papers is about 1 MB.
const MAX_JSON: u64 = 16 << 20;
/// Records in one save.
const MAX_ITEMS: usize = 1000;

pub(super) type Answered = Result<Reply, Reply>;

pub struct Service {
    pub(super) host: Arc<dyn Host>,
    pub(super) sessions: Arc<Sessions>,
    inbox: Inbox,
    /// Places by the number the extension gets for them: it never sees or sends a path.
    pub(super) places: Mutex<HashMap<u64, Place>>,
    pub(super) recent: Mutex<Vec<Place>>,
}

fn bad(message: &str) -> Reply {
    Reply::error(400, ErrorKind::InvalidArgument.code(), message)
}

fn of_error(e: &Error) -> Reply {
    let status = match e.kind {
        ErrorKind::Duplicate | ErrorKind::KeyExists | ErrorKind::HashMismatch => 409,
        ErrorKind::InvalidArgument | ErrorKind::UnbalancedBraces | ErrorKind::NotAPdf | ErrorKind::NoSuchItem | ErrorKind::NoSuchCollection => 400,
        _ => 500,
    };
    Reply::error(status, e.code(), &e.message)
}

/// The item of the save `s` that the extension names `id`.
fn item_of<'a>(s: &'a mut Session, id: &str) -> Result<&'a mut Saved, Reply> {
    s.items.iter_mut().find(|i| i.id == id).ok_or_else(|| bad("no item of this save has that id"))
}

fn text<'a>(v: &'a Value, k: &str) -> Result<&'a str, Reply> {
    v.get(k).and_then(Value::as_str).ok_or_else(|| bad(&format!("{k} is missing")))
}

fn today() -> String {
    time::now_utc().chars().take(10).collect()
}

impl Service {
    pub fn new(host: Arc<dyn Host>) -> Self {
        Service { host, sessions: Arc::default(), inbox: Inbox::new(), places: Mutex::default(), recent: Mutex::default() }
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
                "lanti": { "api": API_VERSION, "ready": self.host.target().is_some(), "shows": self.host.window().is_some() },
            }),
        )
    }

    /// Of the item `key`, in the folder `dir` when that is known.
    fn tell(&self, what: What, root: &Path, key: &str, dir: Option<&Path>, message: Option<String>) {
        self.host.event(&Event { what, root: root.to_path_buf(), item: Some(About { key: key.to_string(), dir: dir.map(Path::to_path_buf) }), message });
    }

    fn options(&self, collection: &Collection, tags: &[String], force: bool) -> AddOptions {
        AddOptions { collection: collection.clone(), tags: tags.to_vec(), force, dry_run: self.host.dry_run(), ..AddOptions::default() }
    }

    /// `saved` as adding it went, and those who run this told.
    fn went(&self, saved: &mut Saved, lib: &Library, r: Result<Added, AddError>) {
        match r {
            Ok(a) => {
                self.host.keep(&a.kept);
                if let Some(t) = a.entry.title() {
                    saved.title = t;
                }
                saved.status = Status::Created(a.incomplete);
                saved.kind = type_of(&a.entry);
                saved.key.clone_from(&a.key);
                saved.added = a.item.as_ref().and_then(|i| i.added.clone());
                saved.has_pdf = a.attachment.is_some();
                saved.takes = if saved.file.is_some() { Takes::Nothing } else { Takes::New };
                saved.possible = a.possible_duplicates;
                self.tell(What::Added, &saved.root, &a.key, Some(&a.dir), None);
            }
            Err(AddError::Duplicate { key, dir, .. }) => self.there(saved, lib, &key, &dir, Status::Duplicate),
            Err(AddError::OtherVersion { key, dir, have, new }) => self.there(saved, lib, &key, &dir, Status::OtherVersion { have, new }),
            Err(AddError::Failed { error: e, .. }) => {
                saved.takes = Takes::Nothing;
                self.host.event(&Event { what: What::Failed, root: saved.root.clone(), item: None, message: Some(format!("{}: {}", saved.title, e.message)) });
                saved.status = Status::Failed(e);
            }
        }
    }

    /// The project has it already: nothing is done until the person says what.
    fn there(&self, saved: &mut Saved, lib: &Library, key: &str, dir: &Path, status: Status) {
        saved.status = status;
        saved.takes = Takes::Undecided;
        saved.key = key.to_string();
        if let Some(i) = lib.get(key) {
            saved.added.clone_from(&i.added);
            saved.collection.clone_from(&i.collection);
            // On disk now: it may have come since the scan.
            saved.has_pdf = i.main_of(saved.offers).is_some_and(|n| i.dir.join(n).is_file());
            if let Some(b) = &i.bib {
                saved.kind = type_of(b);
                if let Some(t) = b.title() {
                    saved.title = t;
                }
            }
        }
        self.tell(What::Duplicate, &saved.root, key, Some(dir), None);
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
            self.sessions.forget(id, session);
        }
        r
    }

    fn save_items(&self, v: &Value) -> Answered {
        let id = text(v, "sessionID")?;
        let items = v.get("items").and_then(Value::as_array).ok_or_else(|| bad("items is missing"))?;
        if items.is_empty() || items.len() > MAX_ITEMS {
            return Err(bad(&format!("a save is of 1 to {MAX_ITEMS} items")));
        }
        let made: Vec<_> = items.iter().map(|i| (i.get("id").and_then(Value::as_str).unwrap_or_default(), i.get("title").and_then(Value::as_str).unwrap_or_default(), offered(i), web::entry(i, &today()))).collect();
        self.begin(id, &lanti_library::lock::hash_bytes(v["items"].to_string().as_bytes()), received::chosen(v), |s, p| self.save_entries(s, p, made))
    }

    fn save_page(&self, v: &Value) -> Answered {
        let (id, url) = (text(v, "sessionID")?, text(v, "url")?);
        if v.get("pdf").and_then(Value::as_bool) == Some(true) {
            return Err(Reply::error(501, "unsupported", "a PDF is sent as a file"));
        }
        let title = v.get("title").and_then(Value::as_str).unwrap_or_default();
        self.begin(id, &format!("page {url}"), received::chosen(v), |s, p| self.save_entries(s, p, vec![(url, title, FileKind::Pdf, web::page(title, url, &today()))]))
    }

    fn save_entries(&self, s: &mut Session, p: &Place, records: Vec<(&str, &str, FileKind, lanti_library::Result<web::Record>)>) -> Answered {
        let project = self.open(&p.root)?;
        let mut lib = scan::scan(&project);
        let readable: Vec<web::Record> = records.iter().filter_map(|(_, _, _, r)| r.as_ref().ok().cloned()).collect();
        let mut added = Ingest::new(&mut lib, self.host.services()).add_records(&readable, &self.options(&p.collection, &s.tags, false)).into_iter();
        for (id, title, offers, record) in records {
            let mut saved = Saved { offers, ..new_saved(id, title, p, &s.tags) };
            let r = match record {
                Ok(e) => {
                    let Some(r) = added.next() else { break };
                    saved.record = Some(e);
                    r
                }
                Err(e) => Err(e.into()),
            };
            self.went(&mut saved, &lib, r);
            s.items.push(saved);
        }
        let v = self.report(s);
        if s.items.iter().all(|i| matches!(i.status, Status::Failed(_)))
            && let Some(Saved { status: Status::Failed(e), .. }) = s.items.first()
        {
            return Err(Reply::json(500, &json!({ "error": e.code(), "message": e.message, "items": v["items"] })));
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

    /// The session a request's body names.
    fn session_of(&self, v: &Value) -> Result<Arc<Mutex<Session>>, Reply> {
        self.session(v.get("sessionID").and_then(Value::as_str))
    }

    fn save_attachment(&self, h: &Head, body: &mut Body) -> Answered {
        let m = received::meta(h)?;
        let session = self.session(h.query("sessionID"))?;
        if !matches!(h.content_type(), "application/pdf" | "application/epub+zip" | "application/octet-stream" | "application/x-pdf") {
            return Err(Reply::error(415, "unsupported", "only PDFs and EPUBs are kept"));
        }
        // Known before the bytes are read, so a paper that is there already costs no disk.
        let refused = |i: &Saved| match i.takes {
            Takes::Undecided => Some(Reply::json(409, &json!({ "error": "duplicate", "message": format!("the library has it already, as {}", i.key), "key": i.key }))),
            Takes::Nothing => Some(Reply::error(409, "one_pdf", "the item takes no other file")),
            _ => None,
        };
        let mut s = lock(&session);
        let i = item_of(&mut s, &m.parent)?;
        let early = if i.sent.is_empty() { refused(i) } else { None };
        drop(s);
        if let Some(r) = early {
            return Err(r);
        }
        let (file, hash) = received::receive(&self.inbox, h, body)?;
        let mut s = lock(&session);
        let i = item_of(&mut s, &m.parent)?;
        match i.sent.get(&m.id) {
            Some((sent, v)) if *sent == hash => return Ok(Reply::json(201, v)),
            Some(_) => return Err(Reply::error(409, "conflict", "another file was sent under this id")),
            None => {}
        }
        if let Some(r) = refused(i) {
            return Err(r);
        }
        let got = web::Received { url: web::public_url(&m.url), path: file.to_path_buf(), hash: hash.clone(), file_name: received::file_name(&m) };
        self.give(i, &got)?;
        let v = i.to_json();
        i.sent.insert(m.id, (hash, v.clone()));
        drop(s);
        Ok(Reply::json(201, &v))
    }

    /// Put the PDF or the book into the item, which must still be the one meant.
    fn give(&self, i: &mut Saved, got: &web::Received) -> Result<(), Reply> {
        let slot = match i.takes {
            Takes::New => Slot::Main,
            Takes::Replace => Slot::Replace,
            Takes::Version(v) => Slot::Version(v),
            Takes::Undecided | Takes::Nothing => return Ok(()),
        };
        // The item this would have made isn't there to look at; one that is there is looked at.
        if self.host.dry_run() && slot == Slot::Main {
            i.takes = Takes::Nothing;
            i.has_pdf = true;
            self.tell(What::Attached, &i.root, &i.key, None, None);
            return Ok(());
        }
        let project = self.open(&i.root)?;
        let mut lib = scan::scan(&project);
        let dir = meant(&lib, i).map(|x| x.dir.clone()).map_err(|e| of_error(&e))?;
        let r = Ingest::new(&mut lib, self.host.services()).give(&i.key, got, slot, &self.options(&Collection::default(), &[], i.twice));
        let a = r.map_err(|e| {
            let (r, why) = match e {
                AddError::Duplicate { key, .. } | AddError::OtherVersion { key, .. } => {
                    let why = format!("the library has this file already, in {key}");
                    (Reply::json(409, &json!({ "error": "duplicate", "message": why, "key": key })), why)
                }
                AddError::Failed { error: e, .. } => (of_error(&e), e.message),
            };
            self.tell(What::Failed, &i.root, &i.key, Some(&dir), Some(why));
            r
        })?;
        let replaced = a.action == lanti_library::ingest::Action::Replaced;
        self.tell(if replaced { What::Replaced } else { What::Attached }, &i.root, &i.key, Some(&a.dir), None);
        if let Some(Err(e)) = &a.relocated {
            self.tell(What::Warning, &i.root, &i.key, Some(&a.dir), Some(format!("its annotations couldn't be found again: {e}")));
        }
        i.takes = Takes::Nothing;
        i.has_pdf = true;
        Ok(())
    }

    /// A PDF or a book on its own: added as `lib add` adds a file. Answered when that is done, the
    /// recogniser's and the lookup's few seconds included: only then is it known to be saved.
    fn save_pdf(&self, h: &Head, body: &mut Body) -> Answered {
        let m = received::meta(h)?;
        let id = h.query("sessionID").ok_or_else(|| Reply::error(400, "SESSION_ID_NOT_PROVIDED", "sessionID is missing"))?;
        // Known before the bytes are read.
        self.wanted(m.chosen.to.as_deref())?;
        let (file, hash) = received::receive(&self.inbox, h, body)?;
        let (attachment, title, url, file_name) = (m.id.clone(), m.title.clone(), web::public_url(&m.url), received::file_name(&m));
        self.begin(id, &format!("pdf {hash}"), m.chosen, |s, p| {
            let project = self.open(&p.root)?;
            let offers = FileKind::of_file(&file).ok().flatten().unwrap_or(FileKind::Pdf);
            let mut saved = Saved { offers, ..new_saved(&attachment, &title, p, &s.tags) };
            let got = web::Received { url, path: file.to_path_buf(), hash, file_name };
            let mut lib = scan::scan(&project);
            let r = Ingest::new(&mut lib, self.host.services()).add_received(&got, &self.options(&p.collection, &s.tags, false), || self.still_then(p));
            saved.file = Some((file, got));
            self.went(&mut saved, &lib, r);
            if saved.takes == Takes::Undecided {
                Sessions::clear_later(&self.sessions);
            } else {
                saved.file = None;
            }
            let failed = if let Status::Failed(e) = &saved.status { Some(Reply::error(if matches!(e.kind, ErrorKind::NotAPdf | ErrorKind::NoSuchCollection) { 400 } else { 500 }, e.code(), &e.message)) } else { None };
            s.items.push(saved);
            if let Some(r) = failed {
                return Err(r);
            }
            let mut v = self.report(s);
            self.used(p);
            v["canRecognize"] = json!(true);
            s.answer = Some((201, v.clone()));
            Ok(Reply::json(201, &v))
        })
    }

    /// What a PDF on its own turned out to be: known since it was saved.
    fn recognized(&self, v: &Value) -> Answered {
        let session = self.session_of(v)?;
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
        let session = self.session_of(v)?;
        let (item, choice) = (text(v, "itemID")?, text(v, "choice")?);
        let mut s = lock(&session);
        let i = item_of(&mut s, item)?;
        if i.takes != Takes::Undecided {
            return Err(Reply::error(409, "conflict", "that is decided already"));
        }
        match (choice, &i.status) {
            ("cancel", _) => {
                i.takes = Takes::Nothing;
                i.file = None;
            }
            ("replace", _) => self.decided(i, Takes::Replace)?,
            ("version", &Status::OtherVersion { new, .. }) => self.decided(i, Takes::Version(new))?,
            ("new", _) => {
                let place = s.place.clone().ok_or_else(|| bad("this save has no place"))?;
                let i = item_of(&mut s, item)?;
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
        let session = self.session_of(v)?;
        let item = text(v, "itemID")?;
        let mut s = lock(&session);
        let i = item_of(&mut s, item)?;
        let Some(record) = i.record.clone().filter(|_| matches!(i.status, Status::Failed(_))) else {
            return Err(Reply::error(409, "conflict", "there is nothing to try again"));
        };
        self.still(&Place { root: i.root.clone(), collection: i.collection.clone() })?;
        let project = self.open(&i.root)?;
        let mut lib = scan::scan(&project);
        let mut added = Ingest::new(&mut lib, self.host.services()).add_records(&[record], &self.options(&i.collection, &i.tags, false));
        let Some(r) = added.pop() else { return Err(bad("there is nothing to try again")) };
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
        let session = self.session_of(v)?;
        let item = text(v, "itemID")?;
        let mut s = lock(&session);
        let i = item_of(&mut s, item)?;
        let lib = scan::scan(&self.open(&i.root)?);
        let dir = meant(&lib, i).map_err(|e| of_error(&e))?.dir.clone();
        let shown = self.host.window().is_some_and(|w| w.show(&i.root, &dir));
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
        let mut lib = scan::scan(&project);
        let opts = self.options(&p.collection, &i.tags, true);
        let r = {
            let mut ing = Ingest::new(&mut lib, self.host.services());
            match (&i.file, &i.record) {
                (Some((_, got)), _) => Some(ing.add_received(got, &opts, || self.still_then(p))),
                (None, Some(e)) => ing.add_records(std::slice::from_ref(e), &opts).pop(),
                (None, None) => None,
            }
        }
        .ok_or_else(|| bad("there is nothing to make it of"))?;
        if let Err(AddError::Failed { error: e, .. }) = &r {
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
        let session = self.session_of(v)?;
        let to = self.place(text(v, "target")?)?;
        let tags = received::tags(v);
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
        for (key, e) in &problems {
            self.tell(What::Failed, &to.root, key, None, Some(e.message.clone()));
        }
        if let Some(e) = problems.into_values().next() {
            let r = of_error(&e);
            let mut v = self.report(&s);
            v["error"] = json!(e.code());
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
        if i.root == to.root && i.collection == to.collection {
            return Ok(());
        }
        // The item this would have made isn't there to move.
        if self.host.dry_run() {
            let dir = collection::target(&Project::open(&to.root, self.host.marker())?, &to.collection)?.dir.join(&i.key);
            (i.root, i.collection) = (to.root.clone(), to.collection.clone());
            self.tell(What::Moved, &i.root, &i.key, Some(&dir), None);
            return Ok(());
        }
        let mut src = scan::scan(&Project::open(&i.root, self.host.marker())?);
        meant(&src, i)?;
        let mut dst = if to.root == i.root { None } else { Some(scan::scan(&Project::open(&to.root, self.host.marker())?)) };
        let opts = transfer::Options { collection: to.collection.clone(), from: None, dry_run: false };
        let report = transfer::transfer(&mut src, dst.as_mut(), &[transfer::What::Item(i.key.clone())], Mode::Move, &opts)?;
        self.host.keep(&report.kept);
        let Some(r) = report.items.into_iter().next() else { return Err(Error::new(ErrorKind::NoSuchItem, format!("no item {}", i.key))) };
        match r.status {
            transfer::Status::Done | transfer::Status::Unchanged => {}
            transfer::Status::Duplicate { key, .. } => return Err(Error::new(ErrorKind::Duplicate, format!("that project has it already, as {key}: it stays where it is"))),
            transfer::Status::Failed(e) => return Err(e),
        }
        i.root.clone_from(&to.root);
        i.collection.clone_from(&to.collection);
        i.key = r.new_key;
        self.tell(What::Moved, &i.root, &i.key, Some(&r.to), None);
        Ok(())
    }

    fn tag_one(&self, i: &mut Saved, tags: &[String]) -> Result<(), Error> {
        if i.tags == tags {
            return Ok(());
        }
        if self.host.dry_run() {
            i.tags = tags.to_vec();
            self.tell(What::Tagged, &i.root, &i.key, None, None);
            return Ok(());
        }
        let _held = guard::projects([i.root.as_path()])?;
        let lib = scan::scan(&Project::open(&i.root, self.host.marker())?);
        let dir = meant(&lib, i)?.dir.clone();
        for t in i.tags.iter().filter(|t| !tags.contains(t)) {
            edit::remove_tag(&dir, t)?;
        }
        for t in tags {
            edit::add_tag(&dir, t)?;
        }
        i.tags = tags.to_vec();
        self.tell(What::Tagged, &i.root, &i.key, Some(&dir), None);
        Ok(())
    }
}

/// The session's item in the project, if it is still that one: renamed or deleted meanwhile, or
/// another made under its key, it isn't, and nothing is written into it.
fn meant<'a>(lib: &'a Library, i: &Saved) -> Result<&'a Item, Error> {
    lib.get(&i.key).filter(|x| key::same(&x.key, &i.key) && x.added == i.added).ok_or_else(|| Error::new(ErrorKind::NoSuchItem, format!("{} was renamed or removed meanwhile", i.key)))
}

/// What a record's page has of the paper: the extension sends one file of it, whose type is said before.
fn offered(item: &Value) -> FileKind {
    let book = item["attachments"][0]["mimeType"] == "application/epub+zip";
    if book { FileKind::Epub } else { FileKind::Pdf }
}

fn new_saved(id: &str, title: &str, p: &Place, tags: &[String]) -> Saved {
    Saved {
        id: id.to_string(),
        title: title.to_string(),
        record: None,
        file: None,
        status: Status::Created(None),
        root: p.root.clone(),
        collection: p.collection.clone(),
        key: String::new(),
        added: None,
        offers: FileKind::Pdf,
        has_pdf: false,
        takes: Takes::Nothing,
        twice: false,
        tags: tags.to_vec(),
        possible: Vec::new(),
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
