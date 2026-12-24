//! Which app the system opens a kind of file with, and making it this one: PDF, and the files that
//! hold nothing but references. Each kind is its own choice.
//!
//! macOS and Linux let an app make itself the default (macOS once the person has said yes to its
//! question, so these calls can wait minutes: not for a UI's thread), and it gives the file back to the app that
//! had it when told to: that app is written down first ([`Kept`]). Windows lets only the person
//! choose, in its settings ([`CHOOSES`]).
//!
//! The app's own row for PDF is upstream's (`apps/desktop/src/default_app.rs`), left as it is; what
//! it does is here again for the command line, which has no UI to ask it through.

#[cfg_attr(target_os = "macos", path = "system/macos.rs")]
#[cfg_attr(windows, path = "system/windows.rs")]
#[cfg_attr(not(any(target_os = "macos", windows)), path = "system/linux.rs")]
mod system;

use std::collections::BTreeMap;
use std::path::PathBuf;

/// The app the files are to be opened with: `brand.rs`'s, through the caller.
#[derive(Clone, Copy, Debug)]
pub struct App {
    /// The macOS bundle's identifier; the Linux desktop entry's name.
    pub id: &'static str,
    /// What Windows lists it as.
    pub name: &'static str,
}

/// A kind of file, by its extension.
#[derive(Debug, PartialEq, Eq)]
pub struct Kind {
    pub ext: &'static str,
    /// Its types on Linux, those of `packaging/linux`; the others go by the extension.
    mimes: &'static [&'static str],
}

pub static PDF: Kind = Kind { ext: "pdf", mimes: &["application/pdf"] };

/// The extensions that are references and nothing else. `.xml`, `.json` and `.txt` can hold them
/// too, and are too common to be asked for.
pub static REFERENCES: [Kind; 5] = [
    Kind { ext: "bib", mimes: &["text/x-bibtex", "application/x-bibtex"] },
    Kind { ext: "ris", mimes: &["application/x-research-info-systems"] },
    Kind { ext: "nbib", mimes: &["application/nbib"] },
    Kind { ext: "enw", mimes: &["application/x-endnote-refer"] },
    Kind { ext: "ciw", mimes: &["application/x-inst-for-scientific-info"] },
];

/// What Windows' registry calls files of `kind` once this app has them: one class for the PDFs, one
/// for every kind of reference file. The setup writes them (`apps/setup/src/register.rs`).
pub fn class(id: &str, kind: &Kind) -> String {
    format!("{id}.{}", if kind.ext == PDF.ext { "pdf" } else { "references" })
}

pub fn all() -> impl Iterator<Item = &'static Kind> {
    std::iter::once(&PDF).chain(&REFERENCES)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status {
    /// This app.
    Ours,
    /// Another, by the name people know it by.
    Other(String),
    /// None: the system asks.
    Nothing,
}

/// Whether only the person can choose, in the system's settings, which [`choose`] opens.
pub const CHOOSES: bool = cfg!(windows);

/// Whether the system knows this app at all, installed: a portable copy or one built from source
/// can't be a file's app.
pub fn installed(app: App) -> bool {
    system::installed(app)
}

pub fn status(app: App, kind: &Kind) -> Status {
    system::status(app, kind)
}

/// The system's settings on this app's files, for the person to choose there. An error where
/// there's no such page ([`CHOOSES`]).
pub fn choose(app: App) -> Result<(), String> {
    system::choose(app)
}

/// The apps that had the files before this one did, in a file of their own: the app and the command
/// line both write it. A system can go by more than the extension (Linux has two types for `.bib`,
/// each with an app of its own), so they are kept by what it goes by (`system::types`).
pub struct Kept {
    path: PathBuf,
}

/// Whether `handler`, the system's name for an app, is this one.
fn ours(app: App, handler: &str) -> bool {
    handler.strip_suffix(".desktop").unwrap_or(handler).eq_ignore_ascii_case(app.id)
}

impl Kept {
    /// In `folder`, where the app keeps what changes by itself.
    pub fn new(folder: PathBuf) -> Kept {
        Kept { path: folder.join("default-app-before.tsv") }
    }

    /// One a line: the type, a tab, the system's name for the app.
    fn read(&self) -> BTreeMap<String, String> {
        std::fs::read_to_string(&self.path).unwrap_or_default().lines().filter_map(|l| l.split_once('\t')).map(|(e, a)| (e.to_string(), a.to_string())).collect()
    }

    fn write(&self, all: &BTreeMap<String, String>) -> std::io::Result<()> {
        if let Some(folder) = self.path.parent() {
            std::fs::create_dir_all(folder)?;
        }
        std::fs::write(&self.path, all.iter().map(|(e, a)| format!("{e}\t{a}\n")).collect::<String>())
    }

    /// This app opens files of `kind` from now on. The ones that did are kept first; when that
    /// can't be written down nothing changes, for there would be no way back.
    pub fn take(&self, app: App, kind: &Kind) -> Result<(), String> {
        if CHOOSES {
            return choose(app);
        }
        if status(app, kind) == Status::Ours {
            return Ok(());
        }
        let mut all = self.read();
        for of in system::types(kind) {
            match system::handler(kind, of) {
                // Had already, with the other type someone else's: what was kept of it stays.
                Some(before) if ours(app, &before) => {}
                Some(before) => drop(all.insert((*of).to_string(), before)),
                None => drop(all.remove(*of)),
            }
        }
        self.write(&all).map_err(|e| format!("{}: {e}", self.path.display()))?;
        let set = system::types(kind).iter().try_for_each(|of| system::set(kind, of, app.id));
        // Some versions answer that it is done and go on as before.
        let set = set.and_then(|()| if status(app, kind) == Status::Ours { Ok(()) } else { Err("the system kept the app it had".into()) });
        if set.is_err() {
            // What wasn't taken isn't to be given back; the reason above is what matters.
            for of in system::types(kind) {
                if !system::handler(kind, of).is_some_and(|h| ours(app, &h)) {
                    all.remove(*of);
                }
            }
            drop(self.write(&all));
        }
        set
    }

    /// The apps that had files of `kind` before open them again. `false`: none is known, or they
    /// are gone, and another has to be chosen in the system's settings.
    pub fn give_back(&self, app: App, kind: &Kind) -> Result<bool, String> {
        if CHOOSES {
            return choose(app).map(|()| false);
        }
        if status(app, kind) != Status::Ours {
            return Ok(true);
        }
        let mut all = self.read();
        let before: Vec<Option<String>> = system::types(kind).iter().map(|of| all.remove(*of).filter(|b| system::exists(b))).collect();
        // A type nothing is known of goes with the other: nothing takes an app away from one.
        let Some(any) = before.iter().flatten().next() else { return Ok(false) };
        for (of, before) in system::types(kind).iter().zip(&before) {
            system::set(kind, of, before.as_ref().unwrap_or(any))?;
        }
        self.write(&all).map_err(|e| format!("{}: {e}", self.path.display()))?;
        Ok(status(app, kind) != Status::Ours)
    }
}
