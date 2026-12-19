//! What the library keeps between launches: the table's sort and column widths, and the project
//! last shown. In the machine's state file (`state.json`, beside the session), under one key:
//! it's this machine's view of the library, not a setting to carry to another.

use reader_library::listing::Column;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

const KEY: &str = "library";

pub struct Prefs {
    pub sort: Column,
    pub descending: bool,
    pub widths: Vec<(String, f32)>,
    pub project: Option<PathBuf>,
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Stored {
    sort: String,
    descending: bool,
    widths: Vec<(String, f32)>,
    project: Option<PathBuf>,
}

/// As last saved; newest added first (`added`, descending) the first time.
pub fn load() -> Prefs {
    match crate::config::state().get::<Stored>(KEY) {
        Some(s) => Prefs { sort: Column::from_id(&s.sort).unwrap_or(Column::Added), descending: s.descending, widths: s.widths.into_iter().filter(|(_, w)| w.is_finite() && *w > 0.0).collect(), project: s.project },
        None => Prefs { sort: Column::Added, descending: true, widths: Vec::new(), project: None },
    }
}

pub fn save(p: &Prefs) {
    let stored = Stored { sort: p.sort.id().to_string(), descending: p.descending, widths: p.widths.clone(), project: p.project.clone() };
    if let Err(e) = crate::config::state().set(KEY, &stored) {
        tracing::warn!("couldn't keep the library's view: {e}");
    }
}
