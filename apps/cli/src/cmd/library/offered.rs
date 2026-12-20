//! Which of upstream's commands Lanti offers. Applied where
//! the clap command tree is built (`Cli`'s `mut_subcommands`), so parsing (the command line and
//! `batch`), help, "did you mean", `commands` and `schema` all go by the same list, and upstream's
//! command definitions stay as they are: a weekly merge doesn't conflict here, and offering a
//! command again is one line below.

use clap::Command;

/// Upstream's commands Lanti offers, by upstream's names. It is a list of what is offered, not of
/// what is left out, so a command a merge brings in stays out until someone decides; the test at
/// the bottom fails until it is named here or in [`NOT_OFFERED`].
const OFFERED: &[&str] = &[
    // Inspect
    "info", "outline", "links", "annotations", "forms", "form", "scripts", "script", "attachments", "media", "fonts", "runs", "blocks", "images", "models", "layers", "destinations", "labels", "standards",
    // Text
    "text", "words", "export", "chars", "search", "find", "grep", "ocr",
    // Render
    "render", "print", "diff", "textdiff",
    // Transform
    "split", "merge", "pages", "rotate", "crop", "resize", "nup", "booklet", "margins", "watermarks", "header-footer", "greyscale", "pdfa", "compress", "optimize", "decrypt", "repair", "encrypt", "metadata", "layer", "attach", "dest", "page-labels", "viewer", "transition", "stamp", "link", "annotate", "number", "images-to-pdf", "create", "draw", "add-text", "add-image", "edit-image", "edit-text", "replace", "accessibility-repair", "scan", "redact",
    // The library
    "lib",
    // Self-description and many commands in one process
    "commands", "schema", "batch",
];

/// Upstream's commands Lanti leaves out, each with why. Not parsed, shown or suggested. Only the
/// test reads it: what isn't offered is left out either way; this says it was meant.
#[cfg(test)]
const NOT_OFFERED: &[&str] = &[
    // Lanti ships no MCP: agents use the command line.
    "mcp",
];

/// What a left-out command is parked under. Clap can't take a subcommand out of the tree, so it
/// is swapped for an empty hidden one under a name of DEL characters: nobody types it, and "did you
/// mean" (which goes by similarity of letters) never proposes it. Each parked command takes one
/// more DEL than the last; 32 are more than upstream's whole list could need.
const PARKED: &str = "\u{7f}\u{7f}\u{7f}\u{7f}\u{7f}\u{7f}\u{7f}\u{7f}\u{7f}\u{7f}\u{7f}\u{7f}\u{7f}\u{7f}\u{7f}\u{7f}\u{7f}\u{7f}\u{7f}\u{7f}\u{7f}\u{7f}\u{7f}\u{7f}\u{7f}\u{7f}\u{7f}\u{7f}\u{7f}\u{7f}\u{7f}\u{7f}";

/// The change to each of `Cli`'s subcommands: a command not offered is parked, the rest kept as
/// upstream wrote them (in upstream's order).
pub fn shape() -> impl FnMut(Command) -> Command {
    let mut parked = 0;
    move |c| {
        let name = c.get_name();
        if !OFFERED.contains(&name) {
            parked += 1;
            return Command::new(PARKED.get(..parked).unwrap_or(PARKED)).hide(true);
        }
        c
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// After a merge from upstream: every command of upstream's is either offered or left out on
    /// purpose, and the lists name only commands that exist. Upstream's tree, before [`shape`].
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
    }
}
