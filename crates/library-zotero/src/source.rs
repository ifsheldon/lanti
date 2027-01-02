//! Zotero's data on this computer: where it is, and its database read into plain records.
//! Nothing here writes to it.
//!
//! The database is Zotero's `zotero.sqlite`. While Zotero runs it holds the file locked, and a
//! Zotero that was killed leaves a journal beside it which only a writer may replay; in both
//! cases a copy in a private temporary folder is read instead ([`open`]).

use lanti_files::private_dir::PrivateDir;
use crate::{Error, ErrorKind, Result};
use lanti_library_pdf::cfi::Cfi;
use ref_formats::schema::is_date_field;
use rusqlite::types::ValueRef;
use rusqlite::{Connection, OpenFlags};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

const DB: &str = "zotero.sqlite";
/// What the path of a file in the linked files' folder begins with.
pub const BASE: &str = "attachments:";
/// Better BibTeX's citation keys, from before Zotero had a field for them (Zotero 7 and older).
const BBT_DB: &str = "better-bibtex.sqlite";

/// Where Zotero keeps a library.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Location {
    /// The data folder: `zotero.sqlite`, `storage/`, `cache/`.
    pub data: PathBuf,
    /// The folder linked files are relative to (`attachments:…`), when the person set one.
    pub linked_base: Option<PathBuf>,
}

impl Location {
    pub fn db(&self) -> PathBuf {
        self.data.join(DB)
    }
}

/// A profile's folders by `profiles.ini`, the default one first.
fn profiles(root: &Path) -> Vec<PathBuf> {
    let Ok(ini) = std::fs::read_to_string(root.join("profiles.ini")) else { return Vec::new() };
    let mut out: Vec<(bool, PathBuf)> = Vec::new();
    for section in ini.split("\n[").filter(|s| s.trim_start_matches('[').starts_with("Profile")) {
        let get = |k: &str| section.lines().find_map(|l| l.trim().strip_prefix(k)?.strip_prefix('='));
        let Some(path) = get("Path") else { continue };
        let dir = if get("IsRelative") == Some("0") { PathBuf::from(path) } else { root.join(path) };
        out.push((get("Default") == Some("1"), dir));
    }
    out.sort_by_key(|(default, _)| !default);
    out.into_iter().map(|(_, d)| d).collect()
}

/// A profile's preference `name`, from its `prefs.js` (`user_pref("name", value);` a line).
fn pref(prefs: &str, name: &str) -> Option<serde_json::Value> {
    let line = prefs.lines().find_map(|l| l.trim().strip_prefix("user_pref(\"")?.strip_prefix(name)?.strip_prefix("\","))?;
    serde_json::from_str(line.trim().strip_suffix(");")?.trim()).ok()
}

/// What a profile says of its library: the data folder (`None`: the usual one) and the linked
/// files' folder.
fn profile_location(profile: &Path) -> Option<(Option<PathBuf>, Option<PathBuf>)> {
    let prefs = std::fs::read(profile.join("prefs.js")).map(String::from_utf8_lossy_owned).ok()?;
    let path = |name: &str| pref(&prefs, name).and_then(|v| v.as_str().map(PathBuf::from)).filter(|p| p.is_absolute());
    let own = pref(&prefs, "extensions.zotero.useDataDir").and_then(|v| v.as_bool()).unwrap_or(false);
    Some((own.then(|| path("extensions.zotero.dataDir")).flatten(), path("extensions.zotero.baseAttachmentPath")))
}

/// Where Zotero keeps its profiles, for the home folder `home`.
fn profiles_root(home: &Path) -> PathBuf {
    if cfg!(target_os = "macos") {
        home.join("Library").join("Application Support").join("Zotero")
    } else if cfg!(windows) {
        std::env::var_os("APPDATA").map_or_else(|| home.join("AppData").join("Roaming"), PathBuf::from).join("Zotero").join("Zotero")
    } else {
        home.join(".zotero").join("zotero")
    }
}

/// The libraries on this computer, the default profile's first: each folder that has a database.
pub fn found() -> Vec<Location> {
    let Some(home) = std::env::home_dir().filter(|h| !h.is_empty()) else { return Vec::new() };
    let usual = home.join("Zotero");
    let mut out: Vec<Location> = Vec::new();
    let mut base = None;
    for p in profiles(&profiles_root(&home)) {
        let Some((data, linked_base)) = profile_location(&p) else { continue };
        base = base.or_else(|| linked_base.clone());
        out.push(Location { data: data.unwrap_or_else(|| usual.clone()), linked_base });
    }
    out.push(Location { data: usual, linked_base: base });
    let mut seen = HashSet::new();
    out.retain(|l| l.db().is_file() && seen.insert(l.data.clone()));
    out
}

/// The library at `path`: its data folder, its database file, or the profile that uses it.
pub fn at(path: &Path) -> Result<Location> {
    let path = std::path::absolute(path).map_err(|e| Error::io(path, e))?;
    let data = if path.is_file() && path.file_name().is_some_and(|n| n == DB) { path.parent().map_or_else(|| path.clone(), Path::to_path_buf) } else { path.clone() };
    if !data.join(DB).is_file() {
        if let Some((d, linked_base)) = profile_location(&path)
            && let Some(data) = d.or_else(|| Some(std::env::home_dir()?.join("Zotero")))
            && data.join(DB).is_file()
        {
            return Ok(Location { data, linked_base });
        }
        return Err(Error::zotero(ErrorKind::NoZotero, format!("no {DB} in {}", path.display()), Some(&path)));
    }
    // The folder alone doesn't say where linked files are: a profile that uses it does, else any.
    let known = std::env::home_dir().map_or_default(|h| profiles(&profiles_root(&h)));
    let all: Vec<_> = known.iter().filter_map(|p| profile_location(p)).collect();
    let own = all.iter().find(|(d, _)| d.as_deref() == Some(data.as_path())).or_else(|| all.iter().find(|(_, b)| b.is_some()));
    Ok(Location { linked_base: own.and_then(|(_, b)| b.clone()), data })
}

fn sql(e: rusqlite::Error, path: &Path) -> Error {
    let kind = match e.sqlite_error_code() {
        Some(rusqlite::ErrorCode::NotADatabase | rusqlite::ErrorCode::DatabaseCorrupt) => ErrorKind::Damaged,
        _ => ErrorKind::Io,
    };
    Error::zotero(kind, format!("Zotero's database: {e}"), Some(path))
}

/// An open copy of a database, removed with it, and where the database itself is.
struct Db {
    conn: Connection,
    path: PathBuf,
    _copy: PrivateDir,
}

fn connect(copy: &Path) -> rusqlite::Result<Connection> {
    // Read and write: the copy's journal is replayed into the copy.
    let conn = Connection::open_with_flags(copy, OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX)?;
    // A journal that can't be replayed shows at the first read.
    conn.query_row("SELECT count(*) FROM sqlite_master", [], |_| Ok(()))?;
    Ok(conn)
}

/// The files a copy of the database is made of, with what tells a change: each one's time and size.
fn state(db: &Path) -> Vec<(PathBuf, Option<(SystemTime, u64)>)> {
    ["", "-wal", "-journal"]
        .iter()
        .map(|s| {
            let mut n = db.as_os_str().to_owned();
            n.push(s);
            let p = PathBuf::from(n);
            let is = std::fs::metadata(&p).ok().and_then(|m| Some((m.modified().ok()?, m.len())));
            (p, is)
        })
        .collect()
}

/// `db` copied with its journals into a folder only this person can read.
fn copy(db: &Path) -> Result<PrivateDir> {
    let to = PrivateDir::new("lanti-zotero-").map_err(|e| Error::io(&std::env::temp_dir(), e))?;
    for (from, is) in state(db) {
        if is.is_some()
            && let Some(name) = from.file_name()
        {
            match std::fs::copy(&from, to.path().join(name)) {
                // Zotero deletes the journal as each write ends: `state` sees that it changed.
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                r => drop(r.map_err(|e| Error::io(&from, e))?),
            }
        }
    }
    Ok(to)
}

/// Open a copy of a database Zotero may be using, never the database itself: Zotero locks it for
/// as long as it runs, even a reader leaves a `-shm` file beside it, and Zotero doesn't start
/// while one has it open. A copy is complete when neither the database nor its journals changed
/// while they were copied, which is tried a few times, since Zotero writes only now and then.
fn open(db: &Path) -> Result<Db> {
    let mut last = None;
    for _ in 0..5 {
        let before = state(db);
        let dir = copy(db)?;
        if state(db) != before {
            std::thread::sleep(Duration::from_millis(300));
            continue;
        }
        let path = dir.path().join(db.file_name().unwrap_or_default());
        match connect(&path) {
            Ok(conn) => return Ok(Db { conn, path: db.to_path_buf(), _copy: dir }),
            Err(e) => last = Some(sql(e, db)),
        }
    }
    Err(last.unwrap_or_else(|| Error::zotero(ErrorKind::Busy, "Zotero is writing to its database: try again when it is idle, or close it", Some(db))))
}

/// A row's values, as text whatever type SQLite kept them in.
struct Row(Vec<Option<String>>);

impl Row {
    fn text(&self, i: usize) -> String {
        self.opt(i).unwrap_or_default()
    }
    fn opt(&self, i: usize) -> Option<String> {
        self.0.get(i).cloned().flatten()
    }
    fn int(&self, i: usize) -> i64 {
        self.opt_int(i).unwrap_or(0)
    }
    fn opt_int(&self, i: usize) -> Option<i64> {
        self.0.get(i).and_then(Option::as_deref).and_then(|s| s.parse().ok())
    }
}

impl Db {
    fn rows(&self, q: &str) -> Result<Vec<Row>> {
        let run = || -> rusqlite::Result<Vec<Row>> {
            let mut st = self.conn.prepare(q)?;
            let n = st.column_count();
            let mut rows = st.query([])?;
            let mut out = Vec::new();
            while let Some(r) = rows.next()? {
                let get = |i| {
                    Ok(match r.get_ref(i)? {
                        ValueRef::Null => None,
                        ValueRef::Integer(v) => Some(v.to_string()),
                        ValueRef::Real(v) => Some(v.to_string()),
                        ValueRef::Text(t) | ValueRef::Blob(t) => Some(String::from_utf8_lossy(t).into_owned()),
                    })
                };
                out.push(Row((0..n).map(get).collect::<rusqlite::Result<_>>()?));
            }
            Ok(out)
        };
        run().map_err(|e| sql(e, &self.path))
    }

    /// Whether `table` is there with these columns: older databases lack some.
    fn has(&self, table: &str, columns: &[&str]) -> bool {
        let there: HashSet<String> = self.rows(&format!("SELECT name FROM pragma_table_info('{table}')")).map_or_default(|r| r.iter().map(|r| r.text(0)).collect());
        !there.is_empty() && columns.iter().all(|c| there.contains(*c))
    }

    /// The rows of a query on a table an older database may lack: none then.
    fn rows_if(&self, table: &str, columns: &[&str], q: &str) -> Result<Vec<Row>> {
        if self.has(table, columns) { self.rows(q) } else { Ok(Vec::new()) }
    }
}

/// What Zotero calls the person's own library.
pub const MINE: &str = "My Library";

/// A person's library or a group's.
#[derive(Clone, Debug)]
pub struct Library {
    /// Its number in this database. A group has another, the same on every computer ([`Group::id`]).
    pub id: i64,
    /// `None`: the person's own.
    pub group: Option<Group>,
}

#[derive(Clone, Debug)]
pub struct Group {
    /// Its number on zotero.org.
    pub id: i64,
    pub name: String,
}

impl Library {
    /// The group's name, or what Zotero calls the person's own library, `My Library`.
    pub fn name(&self) -> &str {
        self.group.as_ref().map_or(MINE, |g| &g.name)
    }

    /// The path of its items in Zotero's own links.
    pub(crate) fn path(&self) -> String {
        self.group.as_ref().map_or_else(|| "library".to_string(), |g| format!("groups/{}", g.id))
    }
}

#[derive(Clone, Debug)]
pub struct Collection {
    pub id: i64,
    pub library: i64,
    pub parent: Option<i64>,
    pub name: String,
}

/// What every object of Zotero's has.
#[derive(Clone, Debug, Default)]
pub struct Object {
    pub id: i64,
    pub library: i64,
    pub key: String,
    /// UTC, `2026-12-20T10:00:00Z`.
    pub added: String,
    pub modified: String,
    pub tags: Vec<Tag>,
}

#[derive(Clone, Debug)]
pub struct Tag {
    pub name: String,
    /// Zotero added it by itself: one of the paper's keywords.
    pub automatic: bool,
}

#[derive(Clone, Debug)]
pub struct Creator {
    pub first: String,
    pub last: String,
    /// A one-field name: an institution.
    pub single: bool,
    pub kind: String,
}

#[derive(Clone, Debug)]
pub struct Item {
    pub object: Object,
    pub kind: String,
    /// Zotero's field names, in the order Zotero has the fields.
    pub fields: Vec<(String, String)>,
    pub creators: Vec<Creator>,
    /// The collections it is in.
    pub collections: Vec<i64>,
    /// The keys of related items, as their paths (`library/items/ABCD2345`).
    pub related: Vec<String>,
}

impl Item {
    pub fn field(&self, name: &str) -> Option<&str> {
        self.fields.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
    }
}

/// How Zotero holds an attachment (`linkMode`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Held {
    /// In `storage/<key>/`: a file the person added, or one saved from the web.
    Stored,
    /// A file where it is on the disk.
    Linked,
    /// A web address alone.
    Url,
    /// A picture in a note.
    Embedded,
}

#[derive(Clone, Debug)]
pub struct Attachment {
    pub object: Object,
    pub parent: Option<i64>,
    pub held: Held,
    pub mime: String,
    /// As Zotero has it: `storage:name`, `attachments:relative/path`, or a full path.
    pub path: String,
    pub title: String,
    pub url: String,
    /// The note written on the attachment itself (HTML), if any.
    pub note: String,
    pub collections: Vec<i64>,
    /// Where it was last read at.
    pub read_at: Option<LastRead>,
}

/// Where a file was left in Zotero's reader.
#[derive(Clone, Debug)]
pub enum LastRead {
    /// 0-based.
    Page(u32),
    /// A book (EPUB), which has no pages of its own.
    InBook(Cfi),
}

#[derive(Clone, Debug)]
pub struct Note {
    pub object: Object,
    pub parent: Option<i64>,
    pub title: String,
    pub html: String,
    pub collections: Vec<i64>,
}

#[derive(Clone, Debug)]
pub struct Annotation {
    pub object: Object,
    /// The attachment it is on.
    pub parent: i64,
    /// Zotero's number for its type (`annotations.js`): 1 highlight, 2 note, 3 image, 4 ink,
    /// 5 underline, 6 text.
    pub kind: i64,
    pub author: String,
    pub text: String,
    pub comment: String,
    pub color: String,
    pub page_label: String,
    pub position: String,
}

/// A Zotero database's contents: every library but the feeds, without what is in the trash.
#[derive(Clone, Debug)]
pub struct Data {
    /// Where it was read, and its files are.
    pub at: Location,
    /// The person's own first.
    pub libraries: Vec<Library>,
    pub(crate) collections: Vec<Collection>,
    pub(crate) items: Vec<Item>,
    pub(crate) attachments: Vec<Attachment>,
    pub(crate) notes: Vec<Note>,
    pub(crate) annotations: Vec<Annotation>,
    /// How many items are in each library's trash, and stay there, by [`Library::id`].
    pub trashed: HashMap<i64, usize>,
    /// Better BibTeX's keys by library and item key.
    pub(crate) bbt_keys: HashMap<(i64, String), String>,
}

impl Data {
    /// How many items an import of the library `id` ([`Library::id`]) has to make: its items, and the files that
    /// are in none.
    pub fn items_in(&self, id: i64) -> usize {
        self.items.iter().filter(|i| i.object.library == id).count() + self.attachments.iter().filter(|a| a.object.library == id && a.parent.is_none() && a.held != Held::Embedded).count()
    }

    /// The ids of the libraries `names` name, each a library's name without case or a group's
    /// number; an empty one is the person's own. Two groups of one name are both meant.
    pub fn libraries_named(&self, names: &[String]) -> Result<Vec<i64>> {
        let mut out = Vec::new();
        for n in names {
            let own = n.trim().is_empty() || n.eq_ignore_ascii_case(MINE);
            let before = out.len();
            out.extend(self.libraries.iter().filter(|l| l.group.as_ref().map_or(own, |g| g.name.eq_ignore_ascii_case(n) || g.id.to_string() == *n)).map(|l| l.id));
            if out.len() == before {
                let there: Vec<&str> = self.libraries.iter().map(Library::name).collect();
                return Err(Error::zotero(ErrorKind::NoSuchLibrary, format!("Zotero has no library {n:?}: it has {}", there.join(", ")), None));
            }
        }
        Ok(out)
    }

    /// Whether files are linked from a folder of the person's that no profile names
    /// ([`Location::linked_base`]).
    pub fn lacks_linked_base(&self) -> bool {
        self.at.linked_base.is_none() && self.attachments.iter().any(|a| a.held == Held::Linked && a.path.starts_with(BASE))
    }
}

/// SQLite's `2026-12-20 10:00:00` (UTC) as the library writes times.
fn utc(s: &str) -> String {
    match s.split_once(' ') {
        Some((d, t)) => format!("{d}T{}Z", t.split_once('.').map_or(t, |(t, _)| t)),
        None => s.to_string(),
    }
}

/// A date field's text: Zotero keeps `2020-03-15 March 15, 2020`, a sortable date and what the
/// person wrote (`Zotero.Date.multipartToStr`). The sortable one can be wrong (`2021年3月` is
/// `2021-00-03`), so the text it is, but for `1/2/2019`: whether that is in January or in
/// February, Zotero knew from the language it ran in.
fn date_text(s: &str) -> &str {
    let Some((sorted, text)) = s.split_at_checked(10).and_then(|(d, rest)| Some((d, rest.strip_prefix(' ')?))) else { return s };
    if !sorted.bytes().enumerate().all(|(i, c)| if i == 4 || i == 7 { c == b'-' } else { c.is_ascii_digit() }) {
        return s;
    }
    let parts: Vec<&str> = text.trim().split(['/', '.', '-']).collect();
    let short = |p: &&str| (1..=2).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_digit());
    let ambiguous = matches!(parts.as_slice(), [a, b, y] if short(a) && short(b) && y.bytes().all(|b| b.is_ascii_digit())) && !sorted.contains("-00") && !sorted.starts_with("0000");
    if ambiguous { sorted } else { text }
}

/// The path of an item in one of Zotero's web addresses for it
/// (`http://zotero.org/users/1/items/KEY` → `library/items/KEY`, `…/groups/7/items/KEY`).
pub fn uri_path(uri: &str) -> Option<String> {
    let (_, rest) = uri.split_once("zotero.org/")?;
    let (lib, key) = rest.split_once("/items/")?;
    let lib = if lib.starts_with("groups/") { lib } else { "library" };
    Some(format!("{lib}/items/{}", key.split(['?', '#', '/']).next()?))
}

/// The person's library, then their groups.
fn libraries(db: &Db) -> Result<Vec<Library>> {
    let groups: HashMap<i64, Group> = db.rows_if("groups", &["groupID", "libraryID", "name"], "SELECT libraryID, groupID, name FROM groups")?.iter().map(|r| (r.int(0), Group { id: r.int(1), name: r.text(2) })).collect();
    let mut out = Vec::new();
    for r in db.rows("SELECT libraryID, type FROM libraries ORDER BY type != 'user', libraryID")? {
        let id = r.int(0);
        match r.text(1).as_str() {
            "user" => out.push(Library { id, group: None }),
            "group" => out.push(Library { id, group: Some(groups.get(&id).cloned().unwrap_or_else(|| Group { id, name: format!("Group {id}") })) }),
            // Feeds, and "My Publications" of old: copies of what is elsewhere.
            _ => {}
        }
    }
    Ok(out)
}

/// The collections of the `known` libraries that aren't in the trash.
fn collections(db: &Db, known: &HashSet<i64>) -> Result<Vec<Collection>> {
    let gone_collections: HashSet<i64> = db.rows_if("deletedCollections", &["collectionID"], "SELECT collectionID FROM deletedCollections")?.iter().map(|r| r.int(0)).collect();
    let mut collections = Vec::new();
    for r in db.rows("SELECT collectionID, libraryID, parentCollectionID, collectionName FROM collections ORDER BY collectionID")? {
        collections.push(Collection { id: r.int(0), library: r.int(1), parent: r.opt_int(2), name: r.text(3) });
    }
    // A collection in the trash takes those inside it along.
    let parents: HashMap<i64, Option<i64>> = collections.iter().map(|c| (c.id, c.parent)).collect();
    collections.retain(|c| {
        let mut at = Some(c.id);
        let mut steps = 0;
        while let Some(id) = at {
            steps += 1;
            if gone_collections.contains(&id) || steps > 1000 {
                return false;
            }
            at = parents.get(&id).copied().flatten();
        }
        known.contains(&c.library)
    });
    Ok(collections)
}

/// Each item's fields, in Zotero's order.
fn fields(db: &Db) -> Result<HashMap<i64, Vec<(String, String)>>> {
    let mut fields: HashMap<i64, Vec<(String, String)>> = HashMap::new();
    let q = "SELECT d.itemID, f.fieldName, v.value FROM itemData d JOIN fieldsCombined f ON f.fieldID = d.fieldID JOIN itemDataValues v ON v.valueID = d.valueID ORDER BY d.itemID, d.fieldID";
    for r in db.rows(q)? {
        let (name, value) = (r.text(1), r.text(2));
        // `accessDate` is a time, not a date with what was typed after it.
        let value = if is_date_field(&name) && name != "accessDate" { date_text(&value).to_string() } else { value };
        fields.entry(r.int(0)).or_default().push((name, value));
    }
    Ok(fields)
}

/// Where each file was left at, by library (`u`, `g123`) and key.
fn places(db: &Db) -> Result<HashMap<(String, String), LastRead>> {
    let mut places = HashMap::new();
    for r in db.rows_if("syncedSettings", &["setting", "value"], "SELECT setting, value FROM syncedSettings WHERE setting LIKE 'lastPageIndex%'")? {
        // `lastPageIndex_u_KEY`, `lastPageIndex_g123_KEY`.
        let name = r.text(0);
        let mut parts = name.split('_').skip(1);
        if let (Some(lib), Some(key)) = (parts.next(), parts.next()) {
            let value = r.text(1);
            let value = value.trim_matches('"');
            let at = value.parse().map_or_else(|_| Cfi::parse(value).map(LastRead::InBook), |page| Some(LastRead::Page(page)));
            places.extend(at.map(|at| ((lib.to_string(), key.to_string()), at)));
        }
    }
    Ok(places)
}

/// Read the database at `at`.
pub fn read(at: &Location) -> Result<Data> {
    let path = at.db();
    let db = open(&path)?;
    if !db.has("libraries", &["libraryID", "type"]) || !db.has("items", &["itemID", "libraryID", "key", "dateAdded"]) || !db.has("itemAttachments", &["parentItemID", "linkMode"]) {
        return Err(Error::zotero(ErrorKind::Unsupported, "this isn't a Zotero 5 or newer database: open it once with a current Zotero, which brings it up to date", Some(&path)));
    }
    let mut data = Data {
        at: at.clone(),
        libraries: libraries(&db)?,
        collections: Vec::new(),
        items: Vec::new(),
        attachments: Vec::new(),
        notes: Vec::new(),
        annotations: Vec::new(),
        trashed: HashMap::new(),
        bbt_keys: HashMap::new(),
    };
    let known: HashSet<i64> = data.libraries.iter().map(|l| l.id).collect();

    let gone: HashSet<i64> = db.rows("SELECT itemID FROM deletedItems")?.iter().map(|r| r.int(0)).collect();
    data.collections = collections(&db, &known)?;

    let mut tags: HashMap<i64, Vec<Tag>> = HashMap::new();
    for r in db.rows("SELECT it.itemID, t.name, it.type FROM itemTags it JOIN tags t USING (tagID) ORDER BY t.name")? {
        tags.entry(r.int(0)).or_default().push(Tag { name: r.text(1), automatic: r.int(2) == 1 });
    }
    let mut fields = fields(&db)?;
    let mut creators: HashMap<i64, Vec<Creator>> = HashMap::new();
    let q = "SELECT ic.itemID, c.firstName, c.lastName, c.fieldMode, t.creatorType FROM itemCreators ic JOIN creators c USING (creatorID) JOIN creatorTypes t USING (creatorTypeID) ORDER BY ic.itemID, ic.orderIndex";
    for r in db.rows(q)? {
        creators.entry(r.int(0)).or_default().push(Creator { first: r.text(1), last: r.text(2), single: r.int(3) == 1, kind: r.text(4) });
    }
    let mut within: HashMap<i64, Vec<i64>> = HashMap::new();
    for r in db.rows("SELECT itemID, collectionID FROM collectionItems ORDER BY collectionID")? {
        within.entry(r.int(0)).or_default().push(r.int(1));
    }
    let mut related: HashMap<i64, Vec<String>> = HashMap::new();
    for r in db.rows_if("itemRelations", &["object"], "SELECT r.itemID, r.object FROM itemRelations r JOIN relationPredicates p USING (predicateID) WHERE p.predicate = 'dc:relation' ORDER BY r.itemID, r.object")? {
        related.entry(r.int(0)).or_default().extend(uri_path(&r.text(1)));
    }
    let places = places(&db)?;

    let mut objects: HashMap<i64, (Object, String)> = HashMap::new();
    let mut order: Vec<i64> = Vec::new();
    let q = "SELECT i.itemID, i.libraryID, i.key, i.dateAdded, i.dateModified, t.typeName FROM items i LEFT JOIN itemTypesCombined t USING (itemTypeID) ORDER BY i.dateAdded, i.itemID";
    for r in db.rows(q)? {
        let (id, library) = (r.int(0), r.int(1));
        if !known.contains(&library) {
            continue;
        }
        let kind = r.text(5);
        if gone.contains(&id) {
            if !matches!(kind.as_str(), "note" | "attachment" | "annotation") {
                *data.trashed.entry(library).or_default() += 1;
            }
            continue;
        }
        order.push(id);
        objects.insert(id, (Object { id, library, key: r.text(2), added: utc(&r.text(3)), modified: utc(&r.text(4)), tags: tags.remove(&id).unwrap_or_default() }, kind));
    }
    let title_of = |f: &[(String, String)], name: &str| f.iter().find(|(k, _)| k == name).map_or_default(|(_, v)| v.clone());

    let notes: HashMap<i64, (Option<i64>, String, String)> = db.rows("SELECT itemID, parentItemID, title, note FROM itemNotes")?.iter().map(|r| (r.int(0), (r.opt_int(1), r.text(2), r.text(3)))).collect();
    let mut attached: HashMap<i64, Row> = db.rows("SELECT itemID, parentItemID, linkMode, contentType, path FROM itemAttachments")?.into_iter().map(|r| (r.int(0), r)).collect();
    let mut marks: HashMap<i64, Row> = db.rows_if("itemAnnotations", &["type", "text", "comment", "color", "pageLabel", "position", "isExternal"], "SELECT itemID, parentItemID, type, text, comment, color, pageLabel, position, isExternal FROM itemAnnotations")?.into_iter().map(|r| (r.int(0), r)).collect();
    let authors: HashMap<i64, String> = db.rows_if("itemAnnotations", &["authorName"], "SELECT itemID, authorName FROM itemAnnotations WHERE authorName != ''")?.iter().map(|r| (r.int(0), r.text(1))).collect();
    // In a group, who made something is the member's name.
    let members: HashMap<i64, String> = db.rows_if("groupItems", &["createdByUserID"], "SELECT g.itemID, u.name FROM groupItems g JOIN users u ON u.userID = g.createdByUserID WHERE u.name != ''")?.iter().map(|r| (r.int(0), r.text(1))).collect();

    for id in &order {
        let Some((object, kind)) = objects.remove(id) else { continue };
        let within = within.remove(id).unwrap_or_default();
        match kind.as_str() {
            "attachment" => {
                let Some(r) = attached.remove(id) else { continue };
                let f = fields.remove(id).unwrap_or_default();
                let held = match r.int(2) {
                    2 => Held::Linked,
                    3 => Held::Url,
                    4 => Held::Embedded,
                    _ => Held::Stored,
                };
                let lib = data.libraries.iter().find(|l| l.id == object.library).and_then(|l| l.group.as_ref()).map_or_else(|| "u".to_string(), |g| format!("g{}", g.id));
                let read_at = places.get(&(lib, object.key.clone())).cloned();
                let note = notes.get(id).map_or_default(|n| n.2.clone());
                data.attachments.push(Attachment { parent: r.opt_int(1), held, mime: r.text(3), path: r.text(4), title: title_of(&f, "title"), url: title_of(&f, "url"), note, collections: within, read_at, object });
            }
            "note" => {
                let (parent, title, html) = notes.get(id).cloned().unwrap_or_default();
                data.notes.push(Note { object, parent, title, html, collections: within });
            }
            "annotation" => {
                let Some(r) = marks.remove(id) else { continue };
                // What Zotero read from the PDF itself: it is in the file already.
                if r.int(8) != 0 {
                    continue;
                }
                let author = authors.get(id).or_else(|| members.get(id)).cloned().unwrap_or_default();
                data.annotations.push(Annotation { parent: r.int(1), kind: r.int(2), author, text: r.text(3), comment: r.text(4), color: r.text(5), page_label: r.text(6), position: r.text(7), object });
            }
            _ => data.items.push(Item { kind, fields: fields.remove(id).unwrap_or_default(), creators: creators.remove(id).unwrap_or_default(), collections: within, related: related.remove(id).unwrap_or_default(), object }),
        }
    }

    // An extra: a library without it, or with one this can't read, keeps its other keys.
    let bbt = at.data.join(BBT_DB);
    if bbt.is_file()
        && let Ok(b) = open(&bbt)
        && let Ok(rows) = b.rows_if("citationkey", &["itemKey", "libraryID", "citationKey"], "SELECT libraryID, itemKey, citationKey FROM citationkey")
    {
        data.bbt_keys = rows.iter().map(|r| ((r.int(0), r.text(1)), r.text(2))).filter(|(_, k)| !k.is_empty()).collect();
    }
    Ok(data)
}
