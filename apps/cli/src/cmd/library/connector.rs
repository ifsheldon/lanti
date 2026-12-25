//! `lib connector`: the service a browser extension saves papers through (`lanti-connector`),
//! run for one project until it is stopped. What it did is reported as it happens: a line each,
//! or with `--json` a `lanti.lib-connector/1` document each (JSON Lines).

use super::common::rel;
use super::{ProjectArgs, project, schema};
use crate::Global;
use crate::out::{BIN, Fail, err_line, line, note, print_json};
use clap::Args;
use lanti_connector::{Event, Host, Place, What};
use lanti_library::ingest::Services;
use lanti_library::net::Net;
use lanti_library::{Project, collection, transfer};
use schemars::JsonSchema;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

#[derive(Args, Debug)]
pub struct ConnectorArgs {
    /// Put what is saved in this collection (`transformers/vision`), unless the browser picks another.
    #[arg(long, value_name = "PATH")]
    pub collection: Option<String>,
    /// Listen on this port of 127.0.0.1 (0: any free one, reported when it listens).
    #[arg(long, value_name = "PORT", default_value_t = lanti_connector::PORT)]
    pub port: u16,
    /// Report what would be saved, but write nothing.
    #[arg(long)]
    pub dry_run: bool,
}

/// `lanti.lib-connector/1`: one a line.
#[derive(Serialize, JsonSchema)]
pub struct LibConnectorDoc {
    schema: String,
    /// `listening` first; then `added`, `attached` (a PDF, to an item), `replaced` (an item's PDF), `moved`, `tagged`, `duplicate` (there already; nothing changed), `failed` or `warning`.
    event: String,
    /// The project's root.
    project: String,
    dry_run: bool,
    /// For `listening`: the address the browser extension is given.
    #[serde(skip_serializing_if = "Option::is_none")]
    address: Option<String>,
    /// For `listening`: the collection what is saved goes into, unless the browser picks another; empty for the top.
    #[serde(skip_serializing_if = "Option::is_none")]
    collection: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    key: Option<String>,
    /// The item's folder, relative to the project's root.
    #[serde(skip_serializing_if = "Option::is_none")]
    path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    message: Option<String>,
}

struct Cli {
    project: Project,
    collection: Vec<String>,
    dry_run: bool,
    json: bool,
    net: Net,
    /// The state store's connection, which is one thread's at a time.
    remember: Mutex<crate::library_state::Remember>,
}

impl Cli {
    fn remember(&self, f: impl FnOnce(&crate::library_state::Remember)) {
        f(&self.remember.lock().unwrap_or_else(std::sync::PoisonError::into_inner));
    }
}

impl Host for Cli {
    fn marker(&self) -> &str {
        crate::brand::PROJECT_FILE
    }

    fn target(&self) -> Option<Place> {
        Some(Place { root: self.project.root.clone(), collection: self.collection.clone() })
    }

    fn projects(&self) -> Vec<PathBuf> {
        vec![self.project.root.clone()]
    }

    fn services(&self) -> Services<'_> {
        super::ingest::services(&self.net)
    }

    fn dry_run(&self) -> bool {
        self.dry_run
    }

    fn fetched(&self, root: &Path, key: &str, bibtex: &str) {
        self.remember(|r| r.fetched(root, key, bibtex));
    }

    fn carried(&self, from: &Path, old: &str, to: &Path, new: &str) {
        self.remember(|r| r.carried(from, old, to, new, true));
    }

    fn event(&self, e: &Event) {
        let path = Some(rel(&self.project.root, &e.dir)).filter(|p| !p.is_empty() && !e.key.is_empty());
        let said = if self.json {
            print_json(&LibConnectorDoc {
                schema: schema("lib-connector"),
                event: e.what.code().into(),
                project: e.root.to_string_lossy().into_owned(),
                dry_run: self.dry_run,
                address: None,
                collection: None,
                key: (!e.key.is_empty()).then(|| e.key.clone()),
                path,
                message: e.message.clone(),
            })
        } else {
            let key = &e.key;
            let would = if self.dry_run { "would have " } else { "" };
            let why = e.message.as_deref().unwrap_or_default();
            match e.what {
                What::Added => line(format!("{would}added {key}  {}", path.unwrap_or_default())),
                What::Attached => line(format!("{would}attached {key}.pdf")),
                What::Replaced => line(format!("{would}replaced the PDF of {key}")),
                What::Moved => line(format!("{would}moved {key}  {}", path.unwrap_or_default())),
                What::Tagged => line(format!("{would}tagged {key}")),
                What::Duplicate => line(format!("{key} is there already: nothing changed")),
                What::Failed | What::Warning => {
                    let said = format!("{}: {why}", if key.is_empty() { e.what.code() } else { key });
                    if e.what == What::Failed { err_line(&said) } else { note(said) }
                    Ok(())
                }
            }
        };
        // Whoever read the report stopped reading: saving goes on.
        said.unwrap_or_default();
    }
}

pub fn run(a: &ConnectorArgs, at: &ProjectArgs, g: &Global) -> Result<(), Fail> {
    let project = project(at)?;
    let collection = transfer::parse_collection(a.collection.as_deref().unwrap_or_default()).map_err(super::fail)?;
    // Before it listens: one that can't be made would fail every save. Spelled as its folders are.
    let collection = collection::target(&project, &collection).map_err(super::fail)?.parts;
    let (root, into) = (project.root.to_string_lossy().into_owned(), collection.join("/"));
    let host = Cli { project, collection, dry_run: a.dry_run, json: g.json, net: Net::from_env(), remember: Mutex::default() };
    let running = lanti_connector::serve(a.port, Arc::new(host)).map_err(|e| {
        if e.kind() == std::io::ErrorKind::AddrInUse {
            Fail::of("port_in_use", format!("port {} is taken: the app, another `{BIN} lib connector` or another program listens there", a.port)).hint("--port picks another; the browser extension has to be given it too")
        } else {
            Fail::io(format!("can't listen on port {}: {e}", a.port))
        }
    })?;
    let address = format!("http://127.0.0.1:{}/", running.port());
    if g.json {
        print_json(&LibConnectorDoc { schema: schema("lib-connector"), event: "listening".into(), project: root, dry_run: a.dry_run, address: Some(address), collection: Some(into), key: None, path: None, message: None })?;
    } else {
        let into = if into.is_empty() { into } else { format!(", collection {into},") };
        line(format!("saving into {root}{into} what the browser sends to {address} (Ctrl-C stops it)"))?;
    }
    running.wait();
    Ok(())
}
