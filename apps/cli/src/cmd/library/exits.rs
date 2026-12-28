//! What a command of the library ends with when something goes wrong: the exit status of each kind
//! of failure, the library's, the store's, the Zotero importer's and this program's own. A kind
//! that is added has to be given one here before it compiles, and `commands` lists it.

use crate::meta::ExitDoc;
use lanti_library::ErrorKind as Library;
use lanti_library_zotero::ErrorKind as Zotero;
use lanti_state::ErrorKind as State;

/// A kind of failure: its word, and the exit status it gives a command.
pub(crate) trait Exit: Copy + 'static {
    const ALL: &'static [Self];
    fn word(self) -> &'static str;
    fn exit(self) -> u8;
}

/// The failures only a command has.
#[derive(Clone, Copy)]
pub(crate) enum Own {
    ProblemsFound,
    OtherVersion,
    SkillExists,
    WouldLose,
    BadLinks,
    NothingToCite,
    NoMatch,
    WouldOverwriteInput,
    NoGlobalProject,
    LibraryAttachment,
    ReadOnly,
    NotInAnnotationFile,
    LibraryFile,
    QuoteNotFound,
    QuoteAmbiguous,
    AnnotationsDiffer,
    PortInUse,
}

impl Own {
    fn code(self) -> &'static str {
        match self {
            Own::ProblemsFound => "problems_found",
            Own::OtherVersion => "other_version",
            Own::SkillExists => "skill_exists",
            Own::WouldLose => "would_lose",
            Own::BadLinks => "bad_links",
            Own::NothingToCite => "nothing_to_cite",
            Own::NoMatch => "no_match",
            Own::WouldOverwriteInput => "would_overwrite_input",
            Own::NoGlobalProject => "no_global_project",
            Own::LibraryAttachment => "library_attachment",
            Own::ReadOnly => "read_only",
            Own::NotInAnnotationFile => "not_in_annotation_file",
            Own::LibraryFile => "library_file",
            Own::QuoteNotFound => "quote_not_found",
            Own::QuoteAmbiguous => "quote_ambiguous",
            Own::AnnotationsDiffer => "annotations_differ",
            Own::PortInUse => "port_in_use",
        }
    }
}

/// The list and the `match` from one table, so that neither can lack a kind the other has.
macro_rules! exits {
    ($of:ident: $($exit:literal => $($kind:ident)|+,)+) => {
        impl Exit for $of {
            const ALL: &'static [$of] = &[$($($of::$kind),+),+];

            fn word(self) -> &'static str {
                self.code()
            }

            fn exit(self) -> u8 {
                match self {
                    $($($of::$kind)|+ => $exit,)+
                }
            }
        }
    };
}

exits! { Own:
    1 => ProblemsFound | OtherVersion | SkillExists | WouldLose | BadLinks | NothingToCite | NoMatch,
    2 => WouldOverwriteInput | NoGlobalProject | LibraryAttachment | ReadOnly | NotInAnnotationFile | LibraryFile | QuoteNotFound | QuoteAmbiguous | AnnotationsDiffer,
    3 => PortInUse,
}

exits! { Library:
    1 => Duplicate | NotFound | Unrecognized | NoText | NoUrl | HashMismatch,
    2 => InvalidArgument | UnbalancedBraces | PageOutOfRange | NotAProject | ProjectExists | IsProject | InsideProject | NoSuchItem | InvalidKey | KeyExists | NoSuchAnnotation | NotIncomplete | AttachmentMissing | NoSuchCollection | NotInCollection | OutsideProject | IntoItself,
    3 => Io | ReadOnlyFile | Trash | Changed | ProjectBusy,
    4 => InvalidPdf | Truncated | Unparseable | InvalidProject | InvalidRegistry | DuplicateKey | NotAPdf | Unreadable | InvalidXfdf,
    5 => Encrypted,
    6 => RenderFailed | Unsupported | Cancelled | LinkBroken | LinkFailed | Limit | SwitchedOff | Internal,
    8 => Network | Unavailable | Rejected | TooLarge,
}

exits! { State:
    2 => InvalidArgument | NoSuchTask,
    3 => Io | Locked,
    4 => Corrupt | NewerSchema,
    6 => Engine,
}

exits! { Zotero:
    2 => NoZotero | NoSuchLibrary,
    3 => Io | Busy,
    4 => Damaged | Unsupported,
}

/// Words `lanti-styles` has for its errors, and those of the reader's commands that their own table
/// leaves out.
const WORDS: [(u8, &[&str]); 4] = [
    (2, &["no_such_tag", "no_such_style", "style_comes_with", "style_outside", "password_file", "plugin_package", "no_session", "session_exists"]),
    (3, &["no_config_dir"]),
    (4, &["invalid_style", "no_parent_style", "style_too_old"]),
    (6, &["redaction_incomplete", "plugin_denied", "plugin_limit", "plugin_script", "plugin_shader", "plugin_protocol", "plugin_unavailable", "plugin_proposal", "no_proposal", "no_texture"]),
];

/// What an exit status means where the library adds to it.
const MEANINGS: [(u8, &str); 5] = [
    (1, "grep and lib style search found nothing; diff and textdiff found differences; a form's validation rejected a value; signature verification failed or unsupported; lib check and lib style check found errors; lib add, complete, fetch and import folder: the project has the paper already (for import folder that is no failure), or another arXiv version of it, no source knows it, it isn't recognised, a folder has no PDFs, lock.toml gives no URL, or the bytes aren't the ones lock.toml lists; skill install: a skill of that name that isn't this one is there; lib file convert and lib bib --strict: something would be lost; lib cite: none of the items reads, or there are none; lib rename, move, unlink, delete, merge and collection rename: it is done, but links to it couldn't be put right"),
    (2, "bad arguments or signing identity (and a library attachment or a file the library keeps itself, which are never written, nor its own annotations; what an annotation file has no place for; a quote that matches no place or several; a PDF whose XFDF and pages differ)"),
    (3, "reading or writing a file failed, or it changed meanwhile; the system's trash didn't take it; another program kept changing the project past the wait; lib connector's port is taken; the app-state store was kept busy by another process past the wait; Zotero kept writing to its library"),
    (4, "not a PDF the engine can read, or one cut short before any of its pages; a library file that doesn't read, or a key two items hold; an app-state store that doesn't read or is a newer version's; an XFDF file that doesn't read; a Zotero library of a version this can't read; a citation style that can't be used"),
    (8, "the network or an online service failed, refused the request, or sent more than the limit (lib add, complete, fetch; update): try again later"),
];

/// Every kind's word and its exit status.
fn kinds() -> impl Iterator<Item = (&'static str, u8)> {
    fn of<E: Exit>() -> impl Iterator<Item = (&'static str, u8)> {
        E::ALL.iter().map(|k| (k.word(), k.exit()))
    }
    let words = WORDS.iter().flat_map(|(exit, words)| words.iter().map(|w| (*w, *exit)));
    of::<Library>().chain(of::<Own>()).chain(of::<State>()).chain(of::<Zotero>()).chain(words)
}

/// The exit status of `word`: 6 for one no table has.
pub(crate) fn exit_of(word: &str) -> u8 {
    kinds().find(|(w, _)| *w == word).map_or(6, |(_, exit)| exit)
}

/// The reader's table of exit statuses, which `commands` prints, with the library's in it. A word of
/// theirs that a kind here gives another status goes there.
pub(crate) fn with_ours(mut table: Vec<ExitDoc>) -> Vec<ExitDoc> {
    if table.iter().all(|row| row.exit != 8) {
        table.push(ExitDoc { exit: 8, codes: Vec::new(), meaning: "" });
    }
    for row in &mut table {
        row.codes.retain(|w| kinds().all(|(word, exit)| word != *w || exit == row.exit));
        for (word, _) in kinds().filter(|(_, exit)| *exit == row.exit) {
            if !row.codes.contains(&word) {
                row.codes.push(word);
            }
        }
        if let Some((_, meaning)) = MEANINGS.iter().find(|(exit, _)| *exit == row.exit) {
            row.meaning = meaning;
        }
    }
    table
}
