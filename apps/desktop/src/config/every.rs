//! Every setting there is, written into the settings file with its default and a line on what it
//! takes, so that the file shows what can be set. One left at its default reads the same as one
//! that isn't there; the callers know nothing of this list.

use super::KNOWN;
use crate::commands;
use crate::keymap;
use rune::KeyPlatform;
use toml_edit::{DocumentMut, Item, Table, Value};

/// A setting's key, its default as the file writes it, and the comment over it.
struct Setting(&'static str, &'static str, &'static str);

/// In a list's or a shortcut's place: the app's own, which a new version may change.
pub const DEFAULT: &str = "default";

/// In the file's order: those with no table first, then a table at a time.
const EVERY: &[Setting] = &[
    Setting("version", "1", "Every setting, with its default until you change it. The app reads this file again when you come\nback to its window. A line you delete comes back with its default.\n\nThe version of this file's format."),
    Setting("language", "\"system\"", "The language of the interface: \"system\", or one of \"en\", \"zh-Hans\", \"zh-Hant\", \"ja\", \"ko\", \"de\",\n\"fr\", \"es\", \"it\", \"pt-BR\", \"ru\", \"tr\", \"ar\", \"hi\" and \"id\"."),
    Setting("theme", "\"system\"", "\"system\", \"light\" or \"dark\"."),
    Setting("theme-color", "\"indigo\"", "The accent colour: \"indigo\", \"verdigris\", \"harbor\", \"lagoon\", \"sage\", \"lavender\", \"rose\", \"clay\",\n\"slate\", \"heather\" or \"black-and-white\"."),
    Setting("page-color", "\"original\"", "The paper PDFs are read on: \"original\", \"dark\", \"black\", \"snow\", \"sepia\", or a paper and an ink of\nyour own, such as \"#e4eddb/#22301f\"."),
    Setting("page-colors", "[]", "Papers and inks of your own that the menu offers."),
    Setting("mark-colors", "[\"#ff7204\", \"#f24b9a\"]", "Colours for marks and drawings, after the six that are always there. Up to 12."),
    Setting("annotation-name", "\"\"", "The name on the annotations you add. Empty for none."),
    Setting("stamp-name", "\"\"", "The name on standard stamps. Empty for none."),
    Setting("show-notes", "true", "Show the markers of notes on the pages."),
    Setting("scripts", "true", "Run the scripts in PDFs."),
    Setting("media", "true", "Play the sound and video in PDFs."),
    Setting("models-3d", "true", "Show the 3D models in PDFs."),
    Setting("open-3d-automatically", "false", "Open a 3D model with its page, when the PDF asks for it."),
    Setting("reopen-documents", "true", "Open the tabs of last time when the app starts."),
    Setting("recent-files", "true", "Keep a list of the files closed last."),
    Setting("auto-save", "false", "Save changes to PDFs outside the library without being asked."),
    Setting("print.auto-orientation", "true", "Turn the paper to suit each page."),
    Setting("reading.size", "0", "Reading mode's text size, in steps from -3 to 8."),
    Setting("reading.sans", "false", "A typeface without serifs."),
    Setting("reading.theme", "\"auto\"", "\"auto\", \"light\", \"sepia\" or \"dark\"."),
    Setting("tabs.position", "\"top\"", "\"top\", \"bottom\", \"left\" or \"right\"."),
    Setting("tabs.title", "\"title\"", "What a paper's tab is called: its \"title\", its citation \"key\" or its \"file\" name."),
    Setting("toolbar.position", "\"top\"", "\"top\" or \"bottom\"."),
    Setting("toolbar.labels", "true", "Words beside the tools' icons."),
    Setting("toolbar.large-icons", "false", "Larger icons."),
    Setting("toolbar.tools", "\"default\"", "The tools in order, by name (Customize toolbar writes them), or \"default\"."),
    Setting("toolbar.edit-tools", "\"default\"", "The same for the row of editing tools."),
    Setting("library.recognize-pdfs", "true", "Recognize PDFs you add: sends the text of the first pages to Zotero's service."),
    Setting("library.look-up", "true", "Look up a paper's details online."),
    Setting("library.download-pdfs", "true", "Download the free PDF of a paper you add."),
    Setting("library.drop-other-project", "\"switch\"", "After files are dropped on another project: \"switch\" to it, or \"stay\"."),
    Setting("library.stay-in-background", "false", "Stay in the background once the last window closes, for saving from the browser."),
    Setting("library.explain-copies", "true", "Say what a copy is before making one."),
    Setting("library.explain-links", "true", "Say what a link is before making one."),
    Setting("synctex.enabled", "true", "Jump between a PDF and its TeX source."),
    Setting("synctex.editor", "\"\"", "\"vscode\", \"cursor\", \"zed\", \"sublime\", \"emacs\", \"vimtex\" or \"custom\". Empty until you choose."),
    Setting("synctex.editor-program", "\"\"", "The program of a \"custom\" editor."),
    Setting("synctex.editor-args", "[]", "What it is started with: %line, %column and %file stand for the place, as in [\"+%line\", \"%file\"]."),
    Setting("agents.opencode", "false", "Connect to OpenCode."),
    Setting("agents.local", "false", "Let agents on this computer connect."),
    Setting("updates.check", "true", "Look for a new version once a day."),
    Setting("updates.download", "true", "Download a new version by itself."),
    Setting("updates.install", "\"quit\"", "Install it when the app quits (\"quit\"), when you say so (\"ask\"), or at once (\"now\")."),
    Setting("logs.debug", "true", "More detail in the log, to help find a problem."),
    Setting("logs.keep-days", "3", "How many days the log keeps what it says. Older entries are taken out."),
];

/// Settings the file isn't given: only stable is published, so the channel isn't read (`updater`).
const UNLISTED: &[&str] = &["updates.channel"];

const SHORTCUTS: &str = "Keyboard shortcuts on every platform. Each is \"default\" (its keys here are beside it), \"none\", or keys\nsuch as \"mod+shift+k\": \"mod\" is Cmd on macOS and Ctrl elsewhere, and \"a, b\" gives two. For one platform\nalone, use [shortcuts.macos], [shortcuts.windows] or [shortcuts.linux].";

// A setting added to one list and not the other doesn't build.
const _: () = {
    const fn same(a: &str, b: &str) -> bool {
        let (a, b) = (a.as_bytes(), b.as_bytes());
        let mut i = 0;
        while i < a.len() && i < b.len() && a[i] == b[i] {
            i += 1;
        }
        i == a.len() && i == b.len()
    }
    let mut i = 0;
    while i < KNOWN.len() {
        let (mut found, mut j) = (0, 0);
        while j < EVERY.len() {
            found += same(KNOWN[i].0, EVERY[j].0) as usize;
            j += 1;
        }
        j = 0;
        while j < UNLISTED.len() {
            found += same(KNOWN[i].0, UNLISTED[j]) as usize;
            j += 1;
        }
        assert!(found == 1, "a setting in KNOWN is missing from EVERY, or there twice");
        i += 1;
    }
    assert!(KNOWN.len() == EVERY.len() + UNLISTED.len(), "a setting in EVERY is missing from KNOWN");
};

/// Whether this build has the setting.
fn here(key: &str) -> bool {
    match key.split_once('.') {
        Some(("agents", _)) => cfg!(feature = "agents"),
        Some(("print", _)) => cfg!(feature = "printing"),
        Some(("updates", _)) => cfg!(feature = "updates"),
        _ => true,
    }
}

/// `key`'s default, for one put back to it.
pub fn default(key: &str) -> Option<Value> {
    EVERY.iter().find(|s| s.0 == key && here(key)).and_then(|s| s.1.parse().ok())
}

/// The commands whose keys can be set, each with its own keys here ("none" for none).
pub fn shortcuts() -> Vec<(&'static str, String)> {
    let p = KeyPlatform::current();
    let keys = |c: &commands::Command| match c.default_keys().on(p) {
        "" => "none".to_string(),
        k => k.to_string(),
    };
    commands::all().iter().filter(|c| c.is_command() && c.exists()).map(|c| (c.id(), keys(c))).collect()
}

/// `about` as comment lines.
fn comment(about: &str) -> String {
    about.lines().map(|l| if l.is_empty() { "#\n".to_string() } else { format!("# {l}\n") }).collect()
}

/// Puts `about` over `key` in `t`, a blank line above it unless it's the table's first.
fn say(t: &mut Table, key: &str, about: &str) {
    let first = t.iter().next().is_some_and(|(k, _)| k == key);
    if let Some(mut k) = t.key_mut(key) {
        k.leaf_decor_mut().set_prefix(format!("{}{}", if first { "" } else { "\n" }, comment(about)));
    }
}

/// Whether anything is written over `key` already.
fn said(t: &Table, key: &str) -> bool {
    t.key(key).and_then(|k| k.leaf_decor().prefix()).and_then(|p| p.as_str()).is_some_and(|p| p.contains('#'))
}

/// The table at `name`, made if it isn't there; none when something else is.
fn table<'a>(doc: &'a mut DocumentMut, name: &str) -> Option<&'a mut Table> {
    doc.as_table_mut().entry(name).or_insert_with(|| Item::Table(Table::new())).as_table_mut()
}

/// `doc` with every setting in it: what isn't there is added with its default, and nothing the
/// person wrote is touched. True when it changed.
pub fn fill(doc: &mut DocumentMut, shortcuts: &[(&'static str, String)]) -> bool {
    let mut changed = false;
    for Setting(key, value, _) in EVERY.iter().filter(|s| here(s.0)) {
        let (at, leaf) = key.split_once('.').unwrap_or(("", key));
        let t = if at.is_empty() { Some(doc.as_table_mut()) } else { table(doc, at) };
        // `toolbar = { … }`, on one line: the person's own way, left at that.
        let Some(t) = t else { continue };
        if !t.contains_key(leaf)
            && let Ok(v) = value.parse::<Value>()
        {
            t.insert(leaf, Item::Value(v));
            changed = true;
        }
    }
    // With what it lacked, each gets its comment: also those a file from before this had. A comment
    // taken out of a whole file stays out.
    if changed {
        for Setting(key, _, about) in EVERY.iter().filter(|s| here(s.0)) {
            let (at, leaf) = key.split_once('.').unwrap_or(("", key));
            let t = if at.is_empty() { Some(doc.as_table_mut()) } else { doc.get_mut(at).and_then(Item::as_table_mut) };
            if let Some(t) = t.filter(|t| !said(t, leaf)) {
                say(t, leaf, about);
            }
        }
    }
    fill_shortcuts(doc, shortcuts) || changed
}

fn fill_shortcuts(doc: &mut DocumentMut, all: &[(&'static str, String)]) -> bool {
    let Some(t) = table(doc, "shortcuts") else { return false };
    let mut changed = false;
    // One a newer version no longer has.
    let gone: Vec<String> = t.iter().filter(|(id, v)| v.as_str() == Some(DEFAULT) && commands::by_id(id).is_none()).map(|(id, _)| id.to_string()).collect();
    for id in gone {
        t.remove(&id);
        changed = true;
    }
    for (id, keys) in all {
        if !t.contains_key(id) {
            t.insert(id, toml_edit::value(DEFAULT));
        }
        let Some(v) = t.get_mut(id).and_then(Item::as_value_mut).filter(|v| v.as_str() == Some(DEFAULT)) else { continue };
        // The keys beside it, unless the person has written something of their own there.
        let beside = v.decor().suffix().and_then(|s| s.as_str()).unwrap_or_default().trim().trim_start_matches('#').trim();
        if beside != keys && (beside.is_empty() || keymap::parse(beside).is_some()) {
            v.decor_mut().set_suffix(format!(" # {keys}"));
            changed = true;
        }
    }
    if changed && t.decor().prefix().and_then(|p| p.as_str()).is_none_or(|p| !p.contains('#')) {
        t.decor_mut().set_prefix(format!("\n{}", comment(SHORTCUTS)));
    }
    changed
}
