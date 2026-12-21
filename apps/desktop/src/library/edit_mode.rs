//! Reading a paper, and changing its PDF. A tab showing a library attachment keeps the toolbar to
//! what reading needs (marks, notes, the pen: `annotation.jsonc`'s own); the tools that change
//! the PDF itself wait behind the Edit button, which puts them in a row of their own under the
//! toolbar. A PDF from anywhere else has the reader's toolbar as it is.

use super::annotations;
use crate::app::App;
use crate::commands::{self, Command};
use crate::edit::markup::{self, Tool};
use crate::tools;
use reader_i18n::t;
use rune::{El, el, icon, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, IconButton, IconButtonVariant, Kit};
use rune_theme_opencode::icons as ic;

/// The row's tools; those below that the person has in their own toolbar follow them.
const ROW: [&str; 9] = ["edit-text", "text-box", "image", "sign", "stamps", "redact", "crop", "rotate-left", "rotate-right"];
/// The others that change the PDF.
const REST: [&str; 9] = ["stamp", "insert", "scan", "split", "header-footer", "number", "flatten", "encrypt", "reduce"];

fn edits(id: &str) -> bool {
    ROW.contains(&id) || REST.contains(&id)
}

/// The tab in view is a paper being read: the tools that change its PDF are put away.
pub fn reading(s: &App) -> bool {
    annotations::active(s) && !open(s)
}

/// Whether the tab in view is a paper with the editing tools out.
fn open(s: &App) -> bool {
    annotations::mode(s, s.active).is_some_and(|m| m.tools)
}

/// Whether the row shows: another mode's row (Crop, Scan) takes its place, and reading mode and
/// customising the toolbar have none.
pub fn shown(s: &App) -> bool {
    s.tab().is_some_and(|t| t.doc.is_some() && t.error.is_none() && !t.reading.on) && open(s) && !s.edit.cr.on && !crate::scan::shown(s) && !s.custom.open
}

pub fn toggle(s: &mut App) {
    let to = !open(s);
    set(s, to);
    // The tool in hand goes with its button.
    if !to {
        markup::set_tool(s, Tool::Select);
    }
}

fn set(s: &mut App, to: bool) {
    let i = s.active;
    if let Some(m) = annotations::mode_mut(s, i) {
        m.tools = to;
        s.mark_dirty();
    }
}

/// Once a frame: a tool that changes the PDF, taken up by its keys or from a menu, brings the
/// row out, so it's plain which mode this is and how to leave it.
pub fn poll(s: &mut App) {
    if !s.library.shown && reading(s) && (s.edit.cr.on || matches!(s.edit.mk.tool, Tool::Rect | Tool::Arrow) || ROW.iter().any(|id| markup::pressed(s, id)) || crate::edit::stamping::placing(s)) {
        set(s, true);
    }
}

/// The toolbar's own group: the person's tools, those that change the PDF in the row instead.
pub fn group(s: &App, tools: Vec<&'static Command>) -> Vec<&'static Command> {
    // In the browser too, where every PDF is a paper someone is trying the app on.
    if !annotations::active(s) && super::ON_DISK {
        return tools;
    }
    tools.into_iter().filter(|c| c.tool.is_none_or(|(id, _)| !edits(id))).collect()
}

/// The Edit button after the toolbar's group.
pub fn button(s: &App, k: &Kit, labels: bool) -> Option<El> {
    let on = open(s);
    annotations::active(s).then(|| {
        let k = if on { crate::chrome::on_kit(k.dark) } else { k };
        let b = if labels {
            Button::new(t::library_edit()).variant(ButtonVariant::GhostMuted).control_size(ControlSize::Large).icon(&ic::EDIT).pressed(on).help(t::library_edit_pdf()).on_press(toggle).build(k)
        } else {
            IconButton::new(&ic::EDIT).variant(IconButtonVariant::GhostMuted).control_size(ControlSize::Large).pressed(on).help(t::library_edit_pdf()).on_press(toggle).build(k)
        };
        row().gap(2.0).center_y().child(el().w(1.0).h(16.0).mx(6.0).fill(k.c.border_muted)).child(b.key("library-edit").preserve_focus_on_press(true))
    })
}

/// The width [`button`] takes from the group.
pub fn button_w(s: &App, k: &Kit, labels: bool) -> f32 {
    if !annotations::active(s) {
        return 0.0;
    }
    17.0 + if labels { tools::button_w(k, t::library_edit(), true) } else { 28.0 }
}

/// The row's tools in order.
fn tools_of(s: &App) -> Vec<&'static Command> {
    let own = s.tool_ids.iter().flatten().filter_map(|id| REST.iter().find(|r| *r == id));
    ROW.iter().chain(own).filter_map(|id| commands::tool(id)).collect()
}

/// Whether the row has room for its tools' words, and for the note that says where changes go.
fn fit(s: &App, k: &Kit, tools: &[&'static Command]) -> (bool, bool) {
    let room = s.canvas[0] - 20.0 - tools::button_w(k, t::done(), false);
    let note = rune::text::measure(t::library_edit_note(), &[], k.ty.small, None).0 + 40.0;
    let used = |labels: bool| tools.iter().map(|c| tools::tool_w(k, c, labels)).sum::<f32>();
    let labels = !s.hide_labels && (s.canvas[0] <= 0.0 || used(true) <= room);
    (labels, used(labels) + note <= room)
}

/// Whether the row's tools show their words (their ▾ menus draw against the button).
pub fn labels(s: &App, k: &Kit, id: &str) -> Option<bool> {
    (edits(id) && shown(s)).then(|| fit(s, k, &tools_of(s)).0)
}

pub fn row_el(s: &App, k: &Kit) -> Option<El> {
    if !shown(s) {
        return None;
    }
    let c = &k.c;
    let tools = tools_of(s);
    let (labels, note) = fit(s, k, &tools);
    let lead = row().gaps(2.0, 2.0).center_y().flex_wrap().shrink().min_w(0.0).children(tools.iter().map(|e| tools::tool_button(s, k, e, labels)));
    let note = note.then(|| {
        row().gap(6.0).center_y().child(icon(&ic::INFO, 16.0).color(c.icon_muted)).child(text(t::library_edit_note()).font(k.ty.small).color(c.text_muted))
    });
    let done = Button::new(t::done()).control_size(ControlSize::Large).on_press(toggle).build(k).key("library-edit-done").preserve_focus_on_press(true);
    Some(crate::chrome::mode_row("library-edit-row", k, lead, row().gap(12.0).center_y().children(note).child(done)))
}
