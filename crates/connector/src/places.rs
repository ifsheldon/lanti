//! Where a save goes: the projects and collections the extension is shown, and the numbers it knows
//! them by.

use crate::Place;
use crate::http::Reply;
use crate::service::{Answered, Service};
use crate::session::lock;
use lanti_library::{Collection, Error, ErrorKind, Project, scan};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::path::Path;

/// Places kept as "recent" for the popup.
const RECENT: usize = 5;

impl Service {
    /// The same whenever this runs: the popup stays open until the person has chosen, and
    /// meanwhile the app can take over from the background or be started again. Numbers given in
    /// turn would then name another collection. 48 bits, which JavaScript holds exactly.
    fn number(&self, p: &Place) -> u64 {
        let mut h = blake3::Hasher::new();
        h.update(p.root.as_os_str().as_encoded_bytes());
        for c in p.collection.iter() {
            h.update(b"\0").update(c.as_bytes());
        }
        let n = h.finalize().as_bytes().iter().take(6).fold(0, |n, b| n << 8 | u64::from(*b));
        lock(&self.places).entry(n).or_insert_with(|| p.clone());
        n
    }

    /// The extension's id for a place: `L` and a number for a project, `C` for a collection.
    pub(super) fn id(&self, p: &Place) -> String {
        format!("{}{}", if p.collection.is_empty() { 'L' } else { 'C' }, self.number(p))
    }

    /// The place an id stands for, when saves may go there now.
    pub(super) fn place(&self, id: &str) -> Result<Place, Reply> {
        let n: u64 = id.strip_prefix(['L', 'C']).and_then(|n| n.parse().ok()).ok_or_else(gone)?;
        let named = || lock(&self.places).get(&n).cloned();
        let p = named().or_else(|| {
            // Named by the one that ran before this.
            for root in self.host.projects() {
                let Ok(p) = Project::open(&root, self.host.marker()) else { continue };
                for collection in std::iter::once(Collection::default()).chain(scan::scan(&p).collections) {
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
    pub(super) fn still(&self, p: &Place) -> Result<(), Reply> {
        self.takes(p).ok_or_else(gone)
    }

    /// [`Service::still`], for the library to ask once a paper is looked up: that takes seconds.
    pub(super) fn still_then(&self, p: &Place) -> Result<(), Error> {
        self.takes(p).ok_or_else(|| Error::new(ErrorKind::NoSuchCollection, GONE))
    }

    fn takes(&self, p: &Place) -> bool {
        (!self.host.deleted(p) && p.on_disk(self.host.marker())) || self.host.target().as_ref() == Some(p)
    }

    pub(super) fn used(&self, p: &Place) {
        let mut r = lock(&self.recent);
        r.retain(|x| x != p);
        r.insert(0, p.clone());
        r.truncate(RECENT);
    }

    pub(super) fn target(&self) -> Result<Place, Reply> {
        self.host.target().ok_or_else(|| Reply::json(500, &json!({ "error": "no_project", "message": "there is no library yet: open Lanti and make one", "libraryEditable": false })))
    }

    pub(super) fn open(&self, root: &Path) -> Result<Project, Reply> {
        Project::open(root, self.host.marker()).map_err(|e| Reply::json(500, &json!({ "error": e.code(), "message": e.message, "libraryEditable": false })))
    }

    pub(super) fn selected(&self, v: &Value) -> Answered {
        // Ours sends its session, so the popup names where the save went even when the person
        // has looked at another project since.
        let of_session = v.get("sessionID").and_then(Value::as_str).and_then(|id| self.sessions.get(id)).and_then(|s| lock(&s).place.clone());
        let at = of_session.map_or_else(|| self.target(), Ok)?;
        let here = self.open(&at.root)?;
        let top = Place { root: at.root.clone(), collection: Collection::default() };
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
            let mut row = |collection: Collection, name: String| {
                let (level, place) = (collection.len(), Place { root: root.clone(), collection });
                let mut t = json!({ "id": self.id(&place), "name": name, "level": level, "filesEditable": true });
                if recent.contains(&place) {
                    t["recent"] = json!(true);
                }
                targets.push(t);
                self.id(&place)
            };
            let id = row(Collection::default(), p.display_name());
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

    /// Where the person said, else where the app is.
    pub(super) fn wanted(&self, to: Option<&str>) -> Result<Place, Reply> {
        to.map_or_else(|| self.target(), |id| self.place(id))
    }
}

const GONE: &str = "there is no such project or collection any more";

fn gone() -> Reply {
    Reply::error(400, "COLLECTION_NOT_FOUND", GONE)
}
