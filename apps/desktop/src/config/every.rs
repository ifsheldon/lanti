//! Every setting there is, written into the settings file with its default and a line on what it
//! takes, so that the file shows what can be set. One left at its default reads the same as one
//! that isn't there; the callers know nothing of this list.

use super::KNOWN;
use crate::commands;
use crate::keymap;
use crate::library::hooks::edit_mode;
use crate::tools;
use rune::KeyPlatform;
use toml_edit::{DocumentMut, Item, Table, Value};

/// A setting's key, its default as the file writes it, and the comment over it.
struct Setting(&'static str, &'static str, &'static str);

/// The two whose defaults are lists of tools kept with the tools (`default`).
const TOOLS: &str = "toolbar.tools";
const EDIT_TOOLS: &str = "toolbar.edit-tools";

/// `TOOLS`' default until 0.1.3, when Underline and Strike-through were in Highlight's menu.
const TOOLS_WERE: [&str; 7] = ["highlight", "note", "draw", "edit-text", "text-box", "sign", "stamps"];

/// The first setting that came with the default after that one.
const SINCE: &str = "signatures.eutl";

/// In the file's order: those with no table first, then a table at a time.
const EVERY: &[Setting] = &[
    Setting("version", "1", "Every setting, with its default until you change it. The app reads this file again when you come\nback to its window. A line you delete comes back with its default.\n\nThe version of this file's format."),
    Setting("language", "\"system\"", "The language of the interface: \"system\", or one of \"en\", \"zh-Hans\", \"zh-Hant\", \"ja\", \"ko\", \"de\",\n\"fr\", \"es\", \"it\", \"pt-BR\", \"ru\", \"tr\", \"ar\", \"hi\" and \"id\"."),
    Setting("theme", "\"system\"", "\"system\", \"light\" or \"dark\"."),
    Setting("theme-color", "\"indigo\"", "The accent colour: \"indigo\", \"verdigris\", \"harbor\", \"lagoon\", \"sage\", \"lavender\", \"rose\", \"clay\",\n\"slate\", \"heather\" or \"black-and-white\"."),
    Setting("page-color", "\"original\"", "The paper PDFs are read on: \"original\", \"follow-app\" (dark while the app is), \"dark\", \"black\",\n\"snow\", \"sepia\", or a paper and an ink of your own, such as \"#e4eddb/#22301f\"."),
    Setting("page-colors", "[]", "Papers and inks of your own that the menu offers."),
    Setting("preserve-images", "true", "Keep the colours of photographs and figures on dark pages."),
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
    Setting("smooth-scroll", "true", "Glide between a mouse wheel's steps."),
    Setting("arrow-key-navigation", "false", "Left and Right go to the previous and next page, Up and Down glide."),
    Setting("auto-save", "false", "Save changes to PDFs outside the library without being asked."),
    Setting("print.auto-orientation", "true", "Turn the paper to suit each page."),
    Setting("auto-ocr", "true", "Recognize the text of scanned pages as they are shown."),
    Setting("tool-palette", "false", "Show Saved tools in the sidebar."),
    Setting("reading.size", "0", "Reading mode's text size, in steps from -3 to 8."),
    Setting("reading.sans", "false", "A typeface without serifs."),
    Setting("reading.theme", "\"auto\"", "\"auto\", \"light\", \"sepia\" or \"dark\"."),
    Setting("book.size", "12", "A book's text (EPUB): its size in points, from 9 to 24."),
    Setting("book.font", "\"publisher\"", "\"publisher\" for the book's own typeface, \"serif\", \"sans\" or \"mono\"."),
    Setting("book.spacing", "\"normal\"", "The space between lines: \"compact\", \"normal\" or \"relaxed\"."),
    Setting("book.margins", "\"normal\"", "\"narrow\", \"normal\" or \"wide\"."),
    Setting("book.align", "\"publisher\"", "\"publisher\" as the book has it, \"start\" or \"justify\"."),
    Setting("book.hyphenate", "true", "Hyphenate words at the end of a line."),
    Setting("book.styles", "true", "Keep the book's own colours and styles."),
    Setting("formats.epub", "true", "Open EPUB books."),
    Setting("tabs.position", "\"top\"", "\"top\", \"bottom\", \"left\" or \"right\"."),
    Setting("tabs.title", "\"title\"", "What a paper's tab is called: its \"title\", its citation \"key\" or its \"file\" name."),
    Setting("toolbar.position", "\"top\"", "\"top\" or \"bottom\"."),
    Setting("toolbar.labels", "true", "Words beside the tools' icons."),
    Setting("toolbar.large-icons", "false", "Larger icons."),
    Setting(TOOLS, "", "The tools in order, by name. Customize toolbar shows them all."),
    Setting(EDIT_TOOLS, "", "The same for the row of editing tools. A tool that changes the PDF shows only here on a paper of the\nlibrary, so one added to the list above goes here too."),
    Setting("signatures.eutl", "false", "Check EU qualified signatures against the EU Trusted List: downloads it from the European Commission\nand the member states."),
    Setting("signatures.allow-non-document-certs", "false", "Let certificates sign that aren't marked for signing documents, such as those for signing in or email."),
    Setting("library.recognize-pdfs", "true", "Recognize PDFs you add: sends the text of the first pages to Zotero's service."),
    Setting("library.look-up", "true", "Look up a paper's details online."),
    Setting("library.download-pdfs", "true", "Download the free PDF of a paper you add."),
    Setting("library.drop-other-project", "\"switch\"", "After files are dropped on another project: \"switch\" to it, or \"stay\"."),
    Setting("library.citation-style", "\"\"", "The citation style used where a project names none, by its id: \"apa\". Empty: the usual one for your language."),
    Setting("library.citation-language", "\"\"", "The language of styles that have none of their own: \"en-GB\". Empty: American English."),
    Setting("library.fields-left-out", "[\"abstract\", \"file\"]", "The BibTeX fields left out of what you copy, by name. An export asks, with these ticked."),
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

/// Settings the file isn't given: only stable is published, so the channel isn't read (`updater`);
/// and the formats that aren't built in yet, which there is nothing of to turn off (`FormatRegistry`).
const UNLISTED: &[&str] = &["updates.channel", "formats.djvu", "formats.ofd"];

const SHORTCUTS: &str = "Keyboard shortcuts on this platform: keys such as \"mod+shift+k\", or \"none\". \"mod\" is Cmd on macOS and\nCtrl elsewhere, and \"a, b\" gives two. For the same keys on every platform, move the line to a\n[shortcuts] table.";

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

/// `key`'s default, as the file writes it.
pub fn default(doc: &DocumentMut, key: &str) -> Option<Value> {
    match key {
        TOOLS => Some(super::array(tools::DEFAULT.iter().copied()).into()),
        // It takes in tools of the toolbar's own list.
        EDIT_TOOLS => {
            let own: Vec<&str> = super::item(doc, TOOLS).and_then(Item::as_array).into_iter().flatten().filter_map(Value::as_str).collect();
            Some(super::array(edit_mode::default_ids(own)).into())
        }
        _ => EVERY.iter().find(|s| s.0 == key && here(key)).and_then(|s| s.1.parse().ok()),
    }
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

/// A file from before a default changed has the old one written out, though nobody chose it: it gets
/// today's, and is saved with the settings it lacks (`complete`). In a file that has `SINCE` the
/// same list is someone's own.
pub fn renew(doc: &mut DocumentMut) {
    let was = super::item(doc, TOOLS).and_then(Item::as_array).is_some_and(|a| a.iter().map(Value::as_str).eq(TOOLS_WERE.map(Some)));
    if !was || super::item(doc, SINCE).is_some() {
        return;
    }
    let now = default(doc, TOOLS);
    if let (Some(now), Some(at)) = (now, doc.get_mut("toolbar").and_then(|t| t.get_mut("tools"))) {
        *at = Item::Value(now);
    }
}

/// `doc` with every setting in it: what isn't there is added with its default, and nothing the
/// person wrote is touched. True when it changed.
pub fn fill(doc: &mut DocumentMut, shortcuts: &[(&'static str, String)]) -> bool {
    let mut changed = false;
    for Setting(key, ..) in EVERY.iter().filter(|s| here(s.0)) {
        let (at, leaf) = key.split_once('.').unwrap_or(("", key));
        if super::item(doc, key).is_some() {
            continue;
        }
        let Some(value) = default(doc, key) else { continue };
        let t = if at.is_empty() { Some(doc.as_table_mut()) } else { table(doc, at) };
        // `toolbar = { … }`, on one line: the person's own way, left at that.
        let Some(t) = t else { continue };
        t.insert(leaf, Item::Value(value));
        changed = true;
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

/// This platform's keys go in its own table, as the defaults differ between platforms: the file
/// copied to another gets that one's beside these. An entry for a command a new version drops is
/// reported as unknown (`keymap::problems`), like a misspelt one.
fn fill_shortcuts(doc: &mut DocumentMut, all: &[(&'static str, String)]) -> bool {
    let shared = doc.as_table_mut().entry("shortcuts").or_insert_with(|| {
        let mut t = Table::new();
        t.set_implicit(true);
        Item::Table(t)
    });
    let Some(shared) = shared.as_table_mut() else { return false };
    // Set for every platform: here it would be over that.
    let missing: Vec<_> = all.iter().filter(|(id, _)| !shared.contains_key(id)).collect();
    let Some(t) = shared.entry(keymap::platform()).or_insert_with(|| Item::Table(Table::new())).as_table_mut() else { return false };
    let mut changed = false;
    for (id, keys) in missing {
        if !t.contains_key(id) {
            let mut v = Value::from(keys);
            // "none" alone would say that nothing quits the app.
            if let Some(k) = commands::by_id(id).map(|c| c.system_keys().on(KeyPlatform::current())).filter(|k| !k.is_empty()) {
                v.decor_mut().set_suffix(format!("  # {k} is the system's own, and always works."));
            }
            t.insert(id, Item::Value(v));
            changed = true;
        }
    }
    if changed && t.decor().prefix().and_then(|p| p.as_str()).is_none_or(|p| !p.contains('#')) {
        t.decor_mut().set_prefix(format!("\n{}", comment(SHORTCUTS)));
    }
    changed
}
