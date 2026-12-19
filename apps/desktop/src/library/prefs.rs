//! What the library keeps between launches: the table's sort and column widths, the panes'
//! widths and whether they show, and the project last shown. In the machine's state file (`state.json`, beside the session), under one key:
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
    pub panes: Panes,
}

/// The sidebar and the details pane: their widths within design.md 7's ranges, and whether each
/// shows (both can be put away).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Panes {
    pub side: f32,
    pub detail: f32,
    pub side_open: bool,
    pub detail_open: bool,
}

/// design.md 7: the sidebar 240 (200–320), the details pane 320 (280–420).
pub const SIDE: (f32, f32, f32) = (240.0, 200.0, 320.0);
pub const DETAIL: (f32, f32, f32) = (320.0, 280.0, 420.0);

impl Default for Panes {
    fn default() -> Panes {
        Panes { side: SIDE.0, detail: DETAIL.0, side_open: true, detail_open: true }
    }
}

impl Panes {
    fn clamped(self) -> Panes {
        let fit = |w: f32, (d, lo, hi): (f32, f32, f32)| if w.is_finite() { w.clamp(lo, hi) } else { d };
        Panes { side: fit(self.side, SIDE), detail: fit(self.detail, DETAIL), ..self }
    }
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Stored {
    sort: String,
    descending: bool,
    widths: Vec<(String, f32)>,
    project: Option<PathBuf>,
    panes: Option<Panes>,
}

/// As last saved; newest added first (`added`, descending) the first time.
pub fn load() -> Prefs {
    match crate::config::state().get::<Stored>(KEY) {
        Some(s) => Prefs { sort: Column::from_id(&s.sort).unwrap_or(Column::Added), descending: s.descending, widths: s.widths.into_iter().filter(|(_, w)| w.is_finite() && *w > 0.0).collect(), project: s.project, panes: s.panes.unwrap_or_default().clamped() },
        None => Prefs { sort: Column::Added, descending: true, widths: Vec::new(), project: None, panes: Panes::default() },
    }
}

pub fn save(p: &Prefs) {
    let stored = Stored { sort: p.sort.id().to_string(), descending: p.descending, widths: p.widths.clone(), project: p.project.clone(), panes: Some(p.panes) };
    if let Err(e) = crate::config::state().set(KEY, &stored) {
        tracing::warn!("couldn't keep the library's view: {e}");
    }
}
