//! While files are dragged over the library, a layer says where a drop goes (spec 10): one zone
//! per column. The sidebar: its collections (all unfolded) and, in the tags' place, the other
//! projects. The table: the open project, or the collection picked, or the item under the
//! pointer when one PDF would become its attachment. The details column: open only, in a reader
//! tab, nothing added; offered only when everything dragged is named as a PDF.
//!
//! The zone under the pointer has the selection's tint and the focus ring's outline; the others
//! stay readable under a veil. A pane that's put away shows anyway for the drag, as a layer at
//! its remembered width over the table, which isn't laid out again.
//!
//! Which column the pointer is over comes from `El::on_drop_hover_within` on each column, which
//! Rune calls only when the drag crosses into or out of it, never per pointer move; the row under
//! it from the rows' own `on_drop_hover` (`State::drop_at`). Each change builds the view again as
//! any state change does; the table keeps its layout and builds only the rows in view. With no
//! drag, `State::drag` is `None` and none of this is built.
//!
//! The zones are decoration for a pointer gesture: nothing in them takes focus or is reachable by
//! Tab. Their outcomes are reachable without dragging: Add… (the open project), switching project
//! then Add…, and File ▸ Open (a PDF in a tab, not added).

use super::{Pick, ingest};
use crate::app::App;
use crate::tokens;
use reader_i18n::t;
use rune::{Align, El, Tx, col, el, row, text};
use rune_kit::Kit;
use std::path::{Path, PathBuf};

/// A column of the layer.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Zone {
    Side = 0,
    Table = 1,
    Open = 2,
}

/// Files being dragged over the library.
pub struct Drag {
    /// Every file is named as a PDF: they can be opened without adding them. Judged by name, as
    /// `ingest::classify` judges a reference file, and once per drag (no file is read while it
    /// moves); a PDF named otherwise is still added where it's dropped, sniffed then.
    pub pdfs: bool,
    /// Every file is named as XFDF: annotations for the item they're dropped on.
    pub xfdf: bool,
    /// Every file can be opened without adding it: a PDF, or a reference file.
    pub opens: bool,
    /// How many files: one PDF on an item without an attachment becomes its attachment.
    pub count: usize,
    /// Over which columns the drag is, by [`Zone`]: the open zone lies over the table's column.
    over: [bool; 3],
}

impl Drag {
    pub fn zone(&self) -> Option<Zone> {
        if self.over[Zone::Open as usize] {
            Some(Zone::Open)
        } else if self.over[Zone::Side as usize] {
            Some(Zone::Side)
        } else if self.over[Zone::Table as usize] {
            Some(Zone::Table)
        } else {
            None
        }
    }
}

/// The drag that just came in, once: none when it carries nothing the library takes, and the
/// window does what it did without the layer.
pub fn begin(s: &mut App, tx: &Tx) {
    if s.library.drag.is_some() {
        return;
    }
    let Some(paths) = tx.drag_paths() else { return };
    if !ingest::accepts(paths) {
        return;
    }
    let pdfs = paths.iter().all(|p| crate::files::has_pdf_extension(&p.to_string_lossy()));
    let opens = paths.iter().all(|p| crate::files::has_pdf_extension(&p.to_string_lossy()) || super::reffile::named(p));
    s.library.drag = Some(Drag { pdfs, opens, xfdf: super::exchange::all_xfdf(paths), count: paths.len(), over: [false; 3] });
    s.library.drop_named = None;
}

/// Whether a drop on the item row `id` goes to that item: only when the layer last named it;
/// otherwise the drop does what the table does, which is what the layer then says. Rune clears the hover
/// (`on_drop_hover(false)`, the body's too) before it delivers the drop, so the row named is kept
/// apart from `drop_at`. The hover and the drop are separate hit tests: a row the drop lands on
/// that the hover never reached (seen in headless runs on the virtual clock, a 3,006-item project
/// read in after the drag came in) is not attached to while the layer says "Add to <project>".
pub fn named(s: &mut App, id: &str) -> bool {
    s.library.drop_named.take().is_some_and(|n| n == id)
}

/// The drag the layer shows for: only while the library can take files (a project read, not the
/// one before a switch, no Settings over it), judged as it's drawn, so a drag that came in while
/// the project was still being read shows the layer once it's in.
pub fn drag(s: &App) -> Option<&Drag> {
    s.library.drag.as_ref().filter(|_| super::can_add(s) && !s.settings.open)
}

/// The library's body: the layer comes with a drag into it and goes, at once, when the drag
/// leaves it, is dropped or cancelled. A column's call can come first (innermost first), so
/// each starts the drag too.
pub fn body(e: El) -> El {
    e.on_drop_hover_within(|s: &mut App, over: bool, tx: &mut Tx| {
        tx.instant();
        if over {
            begin(s, tx);
        } else {
            s.library.drag = None;
            s.library.drop_at = None;
        }
    })
}

/// A column of the layer: whether the drag is over it.
pub fn zone(e: El, z: Zone) -> El {
    e.on_drop_hover_within(move |s: &mut App, over: bool, tx: &mut Tx| {
        tx.instant();
        if over {
            begin(s, tx);
        }
        if let Some(d) = &mut s.library.drag {
            d.over[z as usize] = over;
        }
    })
}

/// Whether the zone `z` is the one under the pointer.
fn active(s: &App, z: Zone) -> bool {
    drag(s).and_then(Drag::zone) == Some(z)
}

/// The sidebar's column during a drag: blank space in it takes the drop and does nothing (no
/// zone there says what would happen), and its outline marks it while the pointer is in it.
pub fn sidebar(e: El, s: &App, k: &Kit) -> El {
    let e = zone(e, Zone::Side);
    if drag(s).is_none() {
        return e;
    }
    let e = e.on_drop_files(|_: &mut App, _: &[PathBuf], _: &mut Tx| {}).accepts_files(|_| false).on_drop_rejected(|_: &mut App, _: &[PathBuf], _: &mut Tx| {});
    if !active(s, Zone::Side) {
        return e;
    }
    e.child(outline("library-drop-side-ring", k))
}

/// The zone's outline: the focus ring's colour (visual.md 2.2: `accent-text`), a card's corners.
fn outline(key: &'static str, k: &Kit) -> El {
    // Raised: an attach row is raised over the veil, and the ring paints over it, unbroken.
    el().key(key).pin(Some(2.0), Some(2.0), Some(2.0), Some(2.0)).radius(8.0).border(2.0, k.c.border_focus).a11y_hidden().raise()
}

/// The sidebar put away: shown for the drag anyway, at its remembered width, over the table's
/// left edge (`side` points in from the body's) without laying the table out again.
pub fn floating_sidebar(s: &App, k: &Kit) -> Option<El> {
    drag(s)?;
    let inset = crate::chrome::INSET;
    let side = super::sidebar::sidebar(s, k);
    let side = sidebar(side, s, k);
    // Raised: an item row raised over the table's veil (`row_raised`) stays under it.
    let layer = col().key("library-drop-sidebar").pin(Some(0.0), Some(inset), None, Some(inset)).w(s.library.panes.side).fill(k.c.bg_deep).child(side).raise();
    Some(k.elevate(layer, &k.elevation.raised))
}

/// Over the table and details frame: the table's veil and, when everything dragged is a PDF, the
/// open-only zone over the details column (put away or not). `left`: the points a floating
/// sidebar covers at the frame's start.
pub fn frame_layer(s: &App, k: &Kit, dark: bool, left: f32) -> Vec<El> {
    let Some(d) = drag(s) else { return Vec::new() };
    let tk = tokens::tokens(dark);
    let detail = s.library.panes.detail;
    let right = if d.opens { detail } else { 0.0 };
    let words = table_words(s);
    let on = active(s, Zone::Table);
    let table = col().key("library-drop-table").pin(Some(left), Some(0.0), Some(right), Some(0.0));
    // Where the table meets the open zone, its columns are cut mid-glyph (the table clips what
    // overflows its width), and a raised attach row runs to that edge: fade both into the zone.
    let table = if d.opens { table.child(edge_fade(dark)) } else { table };
    let table = veil(table, on, dark, k).child(table_label(&words, on, dark, tk));
    let mut out = vec![table];
    if d.opens {
        let open = col()
            .key("library-drop-open")
            .pin(None, Some(0.0), Some(0.0), Some(0.0))
            .w(detail)
            .on_drop_files(|s: &mut App, files: &[PathBuf], _tx: &mut Tx| open_files(s, files))
            // Only PDFs and reference files: a drag carrying anything else never shows this zone.
            .accepts_drag(|s: &App, _: &[PathBuf]| drag(s).is_some_and(|d| d.opens))
            .raise();
        // Opaque: the details under it aren't what the zone is about, and their words would run
        // into its own.
        let open = veil(zone(open, Zone::Open), active(s, Zone::Open), dark, k).fill(tk.bg_surface).border_sides([1.0, 0.0, 0.0, 0.0], tk.border_weak);
        out.push(open.child(label("library-drop-open-label", t::library_drop_open(), Some(t::library_drop_open_about()), active(s, Zone::Open), tk, k)));
    }
    out
}

/// The table zone's last points before the open zone: from clear to the surface the veil makes
/// over the table, so what the table cuts at its edge, the attach row included, fades out instead
/// of ending in a stub. Raised, over the raised row; the tint and the outline, raised after it,
/// lie over the fade as over the rest of the zone.
fn edge_fade(dark: bool) -> El {
    let surface = tokens::tokens(dark).bg_surface;
    // 24: the zone's side padding, so the fade never reaches the words. Solid for its last 8
    // points: a gradient ending exactly at the edge left the row a few percent visible under the
    // outline and in the 2 points beyond it.
    el().key("fade").pin(None, Some(0.0), Some(0.0), Some(0.0)).w(24.0).linear_gradient(std::f32::consts::FRAC_PI_2, [(0.0, surface.alpha(0.0)), (0.67, surface), (1.0, surface)]).raise()
}

/// A zone's surface: a veil the table's rows show faintly through; under the pointer, the
/// selection's tint over it and the outline.
fn veil(e: El, on: bool, dark: bool, k: &Kit) -> El {
    let tk = tokens::tokens(dark);
    // The surface at 85%: rows stay faintly readable under the words (no token names a veil).
    let e = e.fill(tk.bg_surface.alpha(0.85)).center().px(24.0).a11y_hidden();
    if !on {
        return e;
    }
    // The tint raised too: over the edge's fade, so the zone is one colour to its edge.
    e.child(el().key("tint").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).fill(tokens::selected(dark)).raise()).child(outline("ring", k))
}

/// A zone's words: what a drop does, and a second line under it; in the accent's ink while it's
/// the zone under the pointer. One line each, cut at the end when the column is too narrow.
fn label(key: &'static str, words: &str, about: Option<&str>, on: bool, tk: &tokens::Tokens, k: &Kit) -> El {
    // The empty state's headline (visual.md 4: 20/28, 600): the zone is the view while it shows.
    let head = text(words.to_string()).font(rune::TextStyle::new(20.0, 600.0).lh(28.0)).color(if on { tk.accent_text } else { tk.text_muted }).truncate().align(Align::Center).w_full().min_w(0.0);
    let about = about.map(|a| text(a.to_string()).font(k.ty.ui).color(tk.text_muted).truncate().align(Align::Center).w_full().min_w(0.0));
    col().key(key).w_full().min_w(0.0).items_center().gap(4.0).child(head).children(about)
}

/// The table zone's words, on a plate of the zone's own colour and raised: rows run under the
/// middle of the zone, and an attach row raised there would otherwise hide them or tangle its
/// text with theirs. Not selectable and with no handlers, so the plate takes no hit: the row
/// under it can still be the drop's target.
fn table_label(words: &str, on: bool, dark: bool, tk: &tokens::Tokens) -> El {
    let head = text(words.to_string()).font(rune::TextStyle::new(20.0, 600.0).lh(28.0)).color(if on { tk.accent_text } else { tk.text_muted }).selectable(false).truncate().min_w(0.0);
    let tint = tokens::selected(dark);
    let plate = row().key("plate").shrink().min_w(0.0).px(12.0).py(4.0).radius(8.0).fill(tk.bg_surface).child(head);
    // The tint over the surface, as the veil has it while the zone is under the pointer.
    let plate = if on { plate.gradient(tint, tint) } else { plate };
    row().key("library-drop-table-label").w_full().min_w(0.0).justify_center().child(plate).raise()
}

/// What a drop on the table does, in words: attached to the row under the pointer (which is
/// highlighted then), or added. Over another row, files go into that row's collection, as a drop
/// beside it does (`ingest::drop_on_item`).
fn table_words(s: &App) -> String {
    let st = &s.library;
    let Some(data) = &st.data else { return String::new() };
    let project = data.lib.project.display_name();
    let under = st.drop_at.as_deref().and_then(|id| data.by_id.get(id)).map(|&i| &data.lib.items[i]);
    if let Some(item) = under {
        if annotates(s, item) {
            return t::library_drop_annotations(&item.key);
        }
        if attaches(s, item) {
            return t::library_drop_attach(&item.key);
        }
        return add_to(&project, &ingest::beside(s, item));
    }
    if drag(s).is_some_and(|d| d.xfdf) {
        return t::library_drop_annotations_where().to_string();
    }
    let picked = match &st.pick {
        Pick::Collection(c) => c.as_str(),
        _ => "",
    };
    add_to(&project, picked)
}

/// "Add to <project>", or "… › <collection> › <sub-collection>".
fn add_to(project: &str, collection: &str) -> String {
    if collection.is_empty() {
        return t::library_drop_add(project);
    }
    t::library_drop_add_in(project, super::links::shown(&super::collections::parts(collection)))
}

/// Whether a drop on `item`'s row makes the file its attachment: one PDF, on an item that has
/// none (`ingest::drop_on_item`).
pub fn attaches(s: &App, item: &lanti_library::Item) -> bool {
    drag(s).is_some_and(|d| d.pdfs && d.count == 1) && item.wants_pdf()
}

/// Whether it adds annotations to `item`: XFDF files, on an item with a PDF (`exchange`).
pub fn annotates(s: &App, item: &lanti_library::Item) -> bool {
    drag(s).is_some_and(|d| d.xfdf) && super::main_attachment(item).is_some()
}

/// Dropped on the open-only zone: each PDF opened in a tab as one dropped on a reader tab is
/// (`App::open_path`, the window's own drop), nothing added to the library.
fn open_files(s: &mut App, files: &[PathBuf]) {
    s.drop_hover = false;
    s.library.drop_at = None;
    s.library.drag = None;
    // As `files::is_pdf_file`, which the browser build doesn't have.
    let opens = |f: &Path| crate::files::has_pdf_extension(&f.to_string_lossy()) || matches!(crate::files::probe(f), crate::files::Probe::Pdf) || super::reffile::named(f);
    for f in files.iter().filter(|f| opens(f)) {
        s.open_path(f.clone());
    }
}
