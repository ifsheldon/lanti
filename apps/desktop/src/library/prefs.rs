//! What the library keeps between launches: the table's sort, its columns (which, their order
//! and widths), the details pane's fields, the panes' widths and whether they show, and the
//! project last shown. In the machine's state file (`state.json`, beside the session), under one key:
//! it's this machine's view of the library, not a setting to carry to another.

use super::details::shown_fields::Fields;
use lanti_library::columns::Column;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

const KEY: &str = "library";

pub struct Prefs {
    pub sort: Column,
    pub descending: bool,
    pub widths: Vec<(String, f32)>,
    /// The columns that show.
    pub shown: Vec<Column>,
    /// The columns' ids in the order the person dragged them to; empty: as declared.
    pub order: Vec<String>,
    pub fields: Fields,
    pub project: Option<PathBuf>,
    pub panes: Panes,
}

/// The sidebar and the details pane: their widths within visual.md 7's ranges, and whether each
/// shows (both can be put away). `tags`: the most the tags at the sidebar's foot take of its
/// height, and `tags_open` whether they are unfolded.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Panes {
    pub side: f32,
    pub detail: f32,
    pub side_open: bool,
    pub detail_open: bool,
    pub tags: f32,
    pub tags_open: bool,
}

/// visual.md 7: the sidebar 240 (200–320), the details pane 320 (280–420).
pub const SIDE: (f32, f32, f32) = (240.0, 200.0, 320.0);
pub const DETAIL: (f32, f32, f32) = (320.0, 280.0, 420.0);
/// The tags: their heading and seven rows and a half, the half one saying that there are more; at
/// least the heading and two.
pub const TAGS: (f32, f32) = (242.0, 88.0);

impl Default for Panes {
    fn default() -> Panes {
        Panes { side: SIDE.0, detail: DETAIL.0, side_open: true, detail_open: true, tags: TAGS.0, tags_open: true }
    }
}

impl Panes {
    fn clamped(self) -> Panes {
        let fit = |w: f32, (d, lo, hi): (f32, f32, f32)| if w.is_finite() { w.clamp(lo, hi) } else { d };
        let tags = if self.tags.is_finite() { self.tags.max(TAGS.1) } else { TAGS.0 };
        Panes { side: fit(self.side, SIDE), detail: fit(self.detail, DETAIL), tags, ..self }
    }
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Stored {
    sort: String,
    descending: bool,
    widths: Vec<(String, f32)>,
    /// `None` until the columns could be picked: the default ones.
    shown: Option<Vec<String>>,
    order: Vec<String>,
    fields: Fields,
    project: Option<PathBuf>,
    panes: Option<Panes>,
}

/// As last saved; newest added first (`added`, descending) the first time.
pub fn load() -> Prefs {
    match crate::config::state().get::<Stored>(KEY) {
        Some(s) => Prefs { sort: Column::from_id(&s.sort).unwrap_or(Column::Added), descending: s.descending, widths: s.widths.into_iter().filter(|(_, w)| w.is_finite() && *w > 0.0).collect(), shown: s.shown.map_or_else(|| Column::DEFAULT.to_vec(), |l| l.iter().filter_map(|id| Column::from_id(id)).collect()), order: s.order, fields: s.fields, project: s.project, panes: s.panes.unwrap_or_default().clamped() },
        None => Prefs { sort: Column::Added, descending: true, widths: Vec::new(), shown: Column::DEFAULT.to_vec(), order: Vec::new(), fields: Fields::default(), project: None, panes: Panes::default() },
    }
}

pub fn save(p: &Prefs) {
    let stored = Stored { sort: p.sort.id().to_string(), descending: p.descending, widths: p.widths.clone(), shown: Some(p.shown.iter().map(|c| c.id().to_string()).collect()), order: p.order.clone(), fields: p.fields.clone(), project: p.project.clone(), panes: Some(p.panes) };
    if let Err(e) = crate::config::state().set(KEY, &stored) {
        tracing::warn!("couldn't keep the library's view: {e}");
    }
}
