//! Reading a paper, and changing its PDF. A tab showing a library attachment keeps the toolbar to
//! what reading needs (marks, notes, drawing, text boxes: `annotation.jsonc`'s own); the tools that change
//! the PDF itself wait behind the Edit button, which puts them in a row of their own under the
//! toolbar. A PDF from anywhere else has the reader's toolbar as it is.

use crate::library::annotations;
use crate::app::App;
use crate::commands::{self, Command};
use crate::edit::markup::{self, Tool};
use crate::tools;
use reader_i18n::t;
use rune::{El, el, icon, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, IconButton, IconButtonVariant, Kit};
use rune_theme_opencode::icons as ic;

/// The row's tools; those below that the person has in their own toolbar follow them.
const ROW: [&str; 8] = ["edit-text", "image", "sign", "stamps", "redact", "crop", "rotate-left", "rotate-right"];
/// The others that change the PDF.
const REST: [&str; 22] = [
    "stamp", "insert", "scan", "split", "header-footer", "number", "flatten", "encrypt", "reduce", "replace-pages", "reverse-pages", "page-size", "trim-margins", "add-margins", "arrange-on-sheets", "make-booklet",
    "convert-to-greyscale", "remove-watermarks", "remove-metadata", "repair-accessibility", "restrict-permissions", "format-painter",
];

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

/// Whether the row shows: another mode's row (Crop, Scan) takes its place, and reading mode has
/// none. Customising the toolbar shows it whether or not Edit is on, its tools to drag too.
pub fn shown(s: &App) -> bool {
    s.tab().is_some_and(|t| t.doc.is_some() && t.error.is_none() && !t.reading.on) && (customizing(s) || open(s)) && !s.edit.cr.on && !crate::scan::shown(s)
}

/// The toolbar is being customised with a paper open: this row with it.
pub fn customizing(s: &App) -> bool {
    s.custom.open && annotations::active(s)
}

/// Whether tool `id` belongs in this row rather than the toolbar's group.
pub fn takes(s: &App, id: &str) -> bool {
    annotations::active(s) && edits(id)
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
    if !crate::library::home(s) && reading(s) && (s.edit.cr.on || ROW.iter().chain(&REST).any(|id| markup::pressed(s, id)) || crate::edit::stamping::placing(s)) {
        set(s, true);
    }
}

/// The toolbar's own group: the person's tools, those that change the PDF in the row instead.
pub fn group(s: &App, tools: Vec<&'static Command>) -> Vec<&'static Command> {
    // In the browser too, where every PDF is a paper someone is trying the app on.
    if !annotations::active(s) && crate::library::ON_DISK {
        return tools;
    }
    tools.into_iter().filter(|c| c.tool.is_none_or(|(id, _)| !edits(id))).collect()
}

/// The Edit button after the toolbar's group.
pub fn button(s: &App, k: &Kit, labels: bool) -> Option<El> {
    let on = open(s);
    annotations::active(s).then(|| {
        let k = if on { crate::chrome::toolbar_on_kit(k.dark, s.large_icons) } else { k };
        let b = if labels {
            Button::new(t::library_edit()).variant(ButtonVariant::GhostMuted).control_size(ControlSize::Large).icon(&ic::EDIT).pressed(on).help(t::library_edit_pdf()).on_press(toggle).build(k).px(tools::TOOL_PAD)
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
    // The group's gap, then the rule with its margins and its own gap.
    tools::TOOL_GAP + 15.0 + if labels { tools::button_content_w(k, t::library_edit()) + 2.0 * tools::TOOL_PAD } else { tools::icon_side(k) }
}

/// The row's tools in order: the person's list, or [`default_tools`].
fn tools_of(s: &App) -> Vec<&'static Command> {
    match &s.edit_tool_ids {
        Some(own) => own.iter().filter(|id| edits(id)).filter_map(|id| commands::tool(id)).collect(),
        None => default_tools(s),
    }
}

/// The row until it's customised: `ROW`, then those the person put in their own toolbar.
fn default_tools(s: &App) -> Vec<&'static Command> {
    default_ids(s.tool_ids.iter().flatten().map(String::as_str)).filter_map(commands::tool).collect()
}

/// [`default_tools`]' ids, with `toolbar` the toolbar's own list.
pub fn default_ids<'a>(toolbar: impl IntoIterator<Item = &'a str>) -> impl Iterator<Item = &'static str> {
    let own = toolbar.into_iter().filter_map(|id| REST.iter().find(|r| **r == id));
    ROW.iter().chain(own).copied()
}

fn ids_of(tools: Vec<&'static Command>) -> Vec<&'static str> {
    tools.into_iter().filter_map(|c| c.tool.map(|(id, _)| id)).collect()
}

/// The row's tool ids in order.
pub fn ids(s: &App) -> Vec<&'static str> {
    ids_of(tools_of(s))
}

/// The setting's key in settings.toml.
const KEY: &str = "toolbar.edit-tools";

pub fn load(s: &mut App) {
    let default = default_ids(s.tool_ids.iter().flatten().map(String::as_str));
    s.edit_tool_ids = crate::config::list(KEY).filter(|ids| !default.eq(ids.iter().map(String::as_str)));
}

/// The toolbar's list changed: until it's customised, the row takes in what's there.
pub fn follow(s: &App) {
    if s.edit_tool_ids.is_none() {
        crate::config::set(KEY, None::<bool>);
    }
}

/// The row as customised, into the settings file (`None`: the default).
pub fn save(s: &mut App, ids: Vec<&'static str>) {
    let own = ids != ids_of(default_tools(s));
    crate::config::set(KEY, own.then(|| crate::config::array(ids.iter().copied())));
    s.edit_tool_ids = own.then(|| ids.into_iter().map(String::from).collect());
}

/// Whether Reset to default has something to undo here.
pub fn changed(s: &App) -> bool {
    annotations::active(s) && s.edit_tool_ids.is_some()
}

pub fn reset(s: &mut App) {
    if changed(s) {
        s.edit_tool_ids = None;
        crate::config::set(KEY, None::<bool>);
    }
}

/// The toolbar's whole list, for its setting, from the part of it a paper shows: the tools that
/// change the PDF stay where they were in `whole`, each after the tool it followed. They're the
/// toolbar's still for a PDF from anywhere else.
pub fn with_hidden(s: &App, whole: &[&'static str], shown: Vec<&'static str>) -> Vec<&'static str> {
    let mut all = shown;
    for (i, id) in whole.iter().enumerate().filter(|(_, id)| takes(s, id)) {
        let after = whole[..i].iter().rev().find_map(|p| all.iter().position(|a| a == p));
        all.insert(after.map_or(0, |a| a + 1), *id);
    }
    all
}

/// Whether the row has room for its tools' words, and for the note that says where changes go.
fn fit(s: &App, k: &Kit, tools: &[&'static Command]) -> (bool, bool) {
    let done = rune::text::measure(t::done(), &[], k.ty.ui, None).0 + 2.0 * tools::btn_metrics(k).padding_x;
    let room = s.canvas[0] - 20.0 - done;
    let note = rune::text::measure(t::library_edit_note(), &[], k.ty.small, None).0 + 40.0;
    let used = |labels: bool| tools.iter().map(|c| tools::tool_w(k, c, labels) + tools::TOOL_GAP).sum::<f32>();
    let labels = !s.hide_labels && (s.canvas[0] <= 0.0 || used(true) <= room);
    (labels, used(labels) + note <= room)
}

/// The width the row's tools have while it's customised: what its note leaves them. A drag that took
/// more would push the note to a line of its own, and the grid under the pointer down with it.
pub fn customizing_room(s: &App, k: &Kit) -> f32 {
    // The row's padding, the gap before the note and the note's own padding (`chrome::mode_row`).
    s.canvas[0] - 12.0 - 8.0 - 12.0 - rune::text::measure(t::tools_edit_row_note(), &[], k.ty.small, None).0.ceil()
}

pub fn row_el(s: &App, k: &Kit) -> Option<El> {
    if !shown(s) {
        return None;
    }
    // The toolbar's own sizes: its tools are the same buttons in either row.
    let k = crate::chrome::toolbar_kit(k.dark, s.large_icons);
    let c = &k.c;
    if customizing(s) {
        let lead = row().padding(2.0).radius(9.0).border(1.0, c.border_strong).child(tools::edit_row(s, k, true));
        let note = text(t::tools_edit_row_note()).font(k.ty.small).color(c.text_muted);
        return Some(crate::chrome::mode_row("library-edit-row", k, lead, row().px(6.0).center_y().child(note)));
    }
    let tools = tools_of(s);
    let (labels, note) = fit(s, k, &tools);
    let lead = row().gaps(tools::TOOL_GAP, 2.0).center_y().flex_wrap().shrink().min_w(0.0).children(tools.iter().map(|e| tools::tool_button(s, k, e, labels)));
    let note = note.then(|| {
        row().gap(6.0).center_y().child(icon(&ic::INFO, 16.0).color(c.icon_muted)).child(text(t::library_edit_note()).font(k.ty.small).color(c.text_muted))
    });
    let done = Button::new(t::done()).control_size(ControlSize::Large).on_press(toggle).build(k).key("library-edit-done").preserve_focus_on_press(true);
    Some(crate::chrome::mode_row("library-edit-row", k, lead, row().gap(12.0).center_y().children(note).child(done)))
}
