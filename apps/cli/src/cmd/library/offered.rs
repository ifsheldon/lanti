//! Which of upstream's commands Lanti offers, and which of them take one file only. Applied where
//! the clap command tree is built (`Cli`'s `mut_subcommands`), so parsing (the command line and
//! `batch`), help, "did you mean", `commands` and `schema` all go by the same list, and upstream's
//! command definitions stay as they are: merging upstream doesn't conflict here, and offering a
//! command again is one line below.

use clap::builder::{StringValueParser, TypedValueParser};
use clap::error::ErrorKind;
use clap::{Arg, ArgAction, Command};
use std::ffi::OsStr;

/// Upstream's commands Lanti offers, by upstream's names. It is a list of what is offered, not of
/// what is left out, so a command a merge brings in stays out until someone decides; the test at
/// the bottom fails until it is named here or in [`NOT_OFFERED`].
const OFFERED: &[&str] = &[
    // Inspect
    "info", "outline", "links", "annotations", "forms", "form", "scripts", "script", "attachments", "media", "fonts", "runs", "blocks", "images", "models", "layers", "destinations", "labels", "standards", "synctex", "verify", "signatures",
    // Text
    "text", "words", "export", "chars", "hidden", "search", "find", "grep", "ocr",
    // Render
    "render", "print", "printers", "diff", "textdiff", "overlay",
    // Measurements
    "takeoff", "scale", "measure",
    // Transform
    "split", "merge", "pages", "rotate", "crop", "resize", "nup", "booklet", "margins", "watermarks", "header-footer", "greyscale", "pdfa", "compress", "optimize", "decrypt", "repair", "encrypt", "metadata", "layer", "attach", "dest", "page-labels", "viewer", "transition", "stamp", "link", "annotate", "number", "images-to-pdf", "create", "draw", "add-text", "add-image", "edit-image", "edit-text", "move-text", "edit-table", "replace", "replace-pages", "accessibility-repair", "scan", "redact", "sign", "certs",
    // Upstream's plugins, which the app has too (local packages of confined JavaScript and
    // shaders; they reach no network and call no model)
    "plugin",
    // The library
    "lib", "skill", "default-app", "paths",
    // Self-description and many commands in one process
    "commands", "schema", "batch",
    // The newest release of ours, in this CLI's place
    "update",
];

/// Upstream's commands Lanti leaves out, each with why. Not parsed, shown or suggested. Only the
/// test reads it: what isn't offered is left out either way; this says it was meant.
#[cfg(test)]
const NOT_OFFERED: &[&str] = &[
    // Lanti ships no MCP: agents use the command line.
    "mcp",
    // Makes a PDF of other formats, and none is built in yet: it could only rewrite PDFs, which
    // `optimize` does. Offered with the first format that comes.
    "convert",
];

/// Commands whose arguments point at a place or at content in one particular document (a page
/// and a box, a run's number, an image's place, a match to replace): the same arguments on another
/// document point at something else, so they take one file. The rest keep upstream's many files.
/// `annotate`'s actions each take one; its bare `annotate @KEY --quote` form takes one already.
const ONE_FILE: &[&str] = &["annotate", "draw", "add-text", "add-image", "edit-image", "edit-text", "move-text", "edit-table", "measure", "replace", "crop"];

/// The positional the one-file commands share (upstream's `EditFiles`).
const FILES: &str = "files";
/// A hidden positional after it that catches a second file, to refuse it in our words rather than
/// clap's "unexpected argument".
const MORE: &str = "more_files";

/// What a left-out command is parked under. Clap can't take a subcommand out of the tree, so it
/// is swapped for an empty hidden one under a name of DEL characters: nobody types it, and "did you
/// mean" (which goes by similarity of letters) never proposes it. Each parked command takes one
/// more DEL than the last; 32 are more than upstream's whole list could need.
const PARKED: &str = "\u{7f}\u{7f}\u{7f}\u{7f}\u{7f}\u{7f}\u{7f}\u{7f}\u{7f}\u{7f}\u{7f}\u{7f}\u{7f}\u{7f}\u{7f}\u{7f}\u{7f}\u{7f}\u{7f}\u{7f}\u{7f}\u{7f}\u{7f}\u{7f}\u{7f}\u{7f}\u{7f}\u{7f}\u{7f}\u{7f}\u{7f}\u{7f}";

/// The change to each of `Cli`'s subcommands: a command not offered is parked, a one-file command
/// narrowed, the rest kept as upstream wrote them (in upstream's order).
pub fn shape() -> impl FnMut(Command) -> Command {
    let mut parked = 0;
    move |c| {
        let name = c.get_name();
        if !OFFERED.contains(&name) {
            parked += 1;
            return Command::new(PARKED.get(..parked).unwrap_or(PARKED)).hide(true);
        }
        if !ONE_FILE.contains(&name) {
            return c;
        }
        if c.has_subcommands() { c.mut_subcommands(|a| one_file(a, "The PDF file, or a library item (@KEY)")) } else { one_file(c, "The PDF file") }
    }
}

/// `<FILE>` instead of `<FILE>...`, one value checked for a glob or folder of several, and a
/// second one refused.
fn one_file(c: Command, help: &'static str) -> Command {
    if !c.get_arguments().any(|a| a.get_id() == FILES) {
        return c;
    }
    c.mut_arg(FILES, |a| a.num_args(1).action(ArgAction::Set).help(help).value_parser(OneFile))
        .arg(Arg::new(MORE).num_args(1..).action(ArgAction::Append).hide(true).value_parser(Second))
}

/// The why, said the same way for a second file and for a glob or folder of several.
const WHY: &str = "its arguments point at places in one document";

fn refuse(cmd: &Command, message: String) -> clap::Error {
    clap::Error::raw(ErrorKind::TooManyValues, format!("{message}\n")).with_cmd(cmd)
}

fn bin_name(cmd: &Command) -> &str {
    cmd.get_bin_name().unwrap_or_else(|| cmd.get_name())
}

/// The one file: as upstream's, and a glob or folder that comes to several PDFs is refused here,
/// while parsing, before anything is read or written. `-`, an `@KEY` and a single path pass as
/// they are; a pattern that matches nothing is left for the command to report as it does.
#[derive(Clone)]
struct OneFile;

impl TypedValueParser for OneFile {
    type Value = String;

    fn parse_ref(&self, cmd: &Command, arg: Option<&Arg>, value: &OsStr) -> Result<String, clap::Error> {
        let v = StringValueParser::new().parse_ref(cmd, arg, value)?;
        if v == "-" || super::item_ref::parse(&v).is_some() {
            return Ok(v);
        }
        match crate::input::expand(std::slice::from_ref(&v)) {
            Ok(found) if found.len() > 1 => {
                let has = if std::path::Path::new(&v).is_dir() { "holds" } else { "matches" };
                Err(refuse(cmd, format!("`{v}` {has} {} PDFs, and {} takes one file: {WHY}. Name one of them; nothing was read or written", found.len(), bin_name(cmd))))
            }
            _ => Ok(v),
        }
    }
}

/// A file after the first: always refused.
#[derive(Clone)]
struct Second;

impl TypedValueParser for Second {
    type Value = String;

    fn parse_ref(&self, cmd: &Command, _arg: Option<&Arg>, value: &OsStr) -> Result<String, clap::Error> {
        Err(refuse(cmd, format!("{} takes one file, and `{}` is a second: {WHY}. Run it once for each file; nothing was read or written", bin_name(cmd), value.to_string_lossy())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// After a merge from upstream: every command of upstream's is either offered or left out on
    /// purpose, the lists name only commands that exist, and each one-file command still has the
    /// positional this narrows. Upstream's tree, before [`shape`].
    #[test]
    fn every_upstream_command_is_decided() {
        let tree = <crate::Command as clap::Subcommand>::augment_subcommands(Command::new("upstream"));
        let names: Vec<&str> = tree.get_subcommands().map(Command::get_name).collect();
        for n in &names {
            assert!(OFFERED.contains(n) || NOT_OFFERED.contains(n), "upstream's `{n}` is new: add it to OFFERED or NOT_OFFERED in offered.rs");
        }
        for n in OFFERED.iter().chain(NOT_OFFERED) {
            assert!(names.contains(n), "`{n}` is in offered.rs but upstream has no such command now");
        }
        assert!(NOT_OFFERED.len() < PARKED.len());
        for n in ONE_FILE {
            // `annotate export` and `import` are ours, with arguments of their own.
            let theirs = |c: &&Command| !matches!(c.get_name(), "export" | "import");
            let c = tree.find_subcommand(n).map(|c| if c.has_subcommands() { c.get_subcommands().filter(theirs).collect() } else { vec![c] });
            assert!(c.is_some_and(|cs| cs.iter().all(|c| c.get_arguments().any(|a| a.get_id() == FILES))), "one-file `{n}` has no `{FILES}` positional now");
        }
    }
}
