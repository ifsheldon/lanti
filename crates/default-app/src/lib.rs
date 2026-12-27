//! Which app the system opens a kind of file with, and making it this one: PDF, and the files that
//! hold nothing but references. Each kind is its own choice.
//!
//! macOS and Linux let an app make itself the default (macOS once the person has said yes to its
//! question, so these calls can wait minutes: not for a UI's thread), and it gives the file back to the app that
//! had it when told to: that app is written down first ([`Kept`]). Windows lets only the person
//! choose, in its settings ([`CHOOSES`]).
//!
//! The app's own row for PDF is upstream's (`apps/desktop/src/default_app.rs`): it asks the system
//! itself, and sets through here.

#[cfg_attr(target_os = "macos", path = "system/macos.rs")]
#[cfg_attr(windows, path = "system/windows.rs")]
#[cfg_attr(not(any(target_os = "macos", windows)), path = "system/linux.rs")]
mod system;

#[cfg(not(windows))]
use lanti_library::{fsio, guard};
#[cfg(not(windows))]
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

/// What came of asking for a kind of file, or of giving it back. An error is something that went
/// wrong, which none of these is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    Done,
    /// The person said no to macOS' question: the files stay with the app that has them.
    Declined,
    /// The system's settings are open, for the person to choose there ([`CHOOSES`]).
    Choosing,
    /// Not given back: no app is known to have had them, or it is gone. Another has to be chosen in
    /// the system's settings.
    Orphan,
}

/// What went wrong with asking for a kind of file, or with giving it back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// A file couldn't be read or written: the one that says who had the files before ([`Kept`]), or
    /// the one macOS is asked about.
    File { path: PathBuf, why: String },
    /// The system didn't do it, or can't: its own words where it has some.
    System(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::File { path, why } => write!(f, "{}: {why}", path.display()),
            Error::System(why) => f.write_str(why),
        }
    }
}

impl std::error::Error for Error {}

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
pub fn choose(app: App) -> Result<(), Error> {
    system::choose(app)
}

/// The apps that had the files before this one did, in a file of their own: the app and the command
/// line both write it. A system can go by more than the extension (Linux has two types for `.bib`,
/// each with an app of its own), so they are kept by what it goes by (`system::types`).
pub struct Kept {
    #[cfg_attr(windows, expect(dead_code, reason = "nothing is given back there: only the person chooses"))]
    path: PathBuf,
}

/// Whether `handler`, the system's name for an app, is this one.
#[cfg(not(windows))]
fn ours(app: App, handler: &str) -> bool {
    handler.strip_suffix(".desktop").unwrap_or(handler).eq_ignore_ascii_case(app.id)
}

/// Whether this app has `of`, one of the kind's types.
#[cfg(not(windows))]
fn has(app: App, kind: &Kind, of: &str) -> bool {
    system::handler(kind, of).is_some_and(|h| ours(app, &h))
}

impl Kept {
    /// In `folder`, where the app keeps what changes by itself.
    pub fn new(folder: PathBuf) -> Kept {
        Kept { path: folder.join("default-app-before.tsv") }
    }
}

#[cfg(windows)]
impl Kept {
    /// The system's settings open: the person chooses there.
    pub fn take(&self, app: App, _: &Kind) -> Result<Answer, Error> {
        choose(app).map(|()| Answer::Choosing)
    }

    /// The same.
    pub fn give_back(&self, app: App, kind: &Kind) -> Result<Answer, Error> {
        self.take(app, kind)
    }
}

#[cfg(not(windows))]
impl Kept {
    /// One a line: the type, a tab, the system's name for the app. A file that doesn't read is an
    /// error: taken for an empty one, the next change would write over it.
    fn read(&self) -> Result<BTreeMap<String, String>, Error> {
        let text = fsio::read_opt(&self.path).map_err(|e| self.why(e))?.unwrap_or_default();
        Ok(text.lines().filter_map(|l| l.split_once('\t')).map(|(e, a)| (e.to_string(), a.to_string())).collect())
    }

    /// The file changed by `f` as it is by then, held meanwhile: the app and the command line both
    /// write it. Not held while the system asks the person, who has two minutes.
    fn change(&self, f: impl FnOnce(&mut BTreeMap<String, String>)) -> Result<(), Error> {
        let _held = guard::beside(&self.path).map_err(|e| self.why(e))?;
        let mut all = self.read()?;
        f(&mut all);
        let text: String = all.iter().map(|(e, a)| format!("{e}\t{a}\n")).collect();
        fsio::save(&self.path, text.as_bytes()).map_err(|e| self.why(e))
    }

    fn why(&self, e: lanti_library::Error) -> Error {
        Error::File { path: self.path.clone(), why: e.message }
    }

    /// This app opens files of `kind` from now on. The ones that did are kept first; when that
    /// can't be written down nothing changes, for there would be no way back.
    pub fn take(&self, app: App, kind: &Kind) -> Result<Answer, Error> {
        if status(app, kind) == Status::Ours {
            return Ok(Answer::Done);
        }
        let had: Vec<Option<String>> = system::types(kind).iter().map(|of| system::handler(kind, of)).collect();
        self.change(|all| {
            for (of, before) in system::types(kind).iter().zip(had) {
                match before {
                    // Had already, with the other type someone else's: what was kept of it stays.
                    Some(before) if ours(app, &before) => {}
                    Some(before) => drop(all.insert((*of).to_string(), before)),
                    None => drop(all.remove(*of)),
                }
            }
        })?;
        let set = set_each(system::types(kind).iter().map(|of| (*of, app.id)), kind);
        // Some versions answer that it is done and go on as before.
        let set = set.and_then(|a| if a == Answer::Done && status(app, kind) != Status::Ours { Err(Error::System("the system kept the app it had".into())) } else { Ok(a) });
        if set != Ok(Answer::Done) {
            // What wasn't taken isn't to be given back; the reason above is what matters.
            let not_taken: Vec<&str> = system::types(kind).iter().copied().filter(|of| !has(app, kind, of)).collect();
            drop(self.change(|all| all.retain(|of, _| !not_taken.contains(&of.as_str()))));
        }
        set
    }

    /// The apps that had files of `kind` before open them again.
    pub fn give_back(&self, app: App, kind: &Kind) -> Result<Answer, Error> {
        // Asked of each type: one may have been given back already, and the other not.
        let has = |of: &&str| has(app, kind, of);
        let types = system::types(kind);
        if !types.iter().any(has) {
            return Ok(Answer::Done);
        }
        let all = self.read()?;
        let before = |of: &&str| all.get(*of).filter(|b| system::exists(b));
        // A type nothing is known of goes with the other: nothing takes an app away from one.
        let Some(any) = types.iter().find_map(before) else { return Ok(Answer::Orphan) };
        let set = set_each(types.iter().filter(|of| has(of)).map(|of| (*of, before(of).unwrap_or(any).as_str())), kind)?;
        if set != Answer::Done {
            return Ok(set);
        }
        self.change(|all| all.retain(|of, _| !types.contains(&of.as_str())))?;
        Ok(if types.iter().any(has) { Answer::Orphan } else { Answer::Done })
    }
}

/// Each type of `kind` opened with the app beside it, up to the first that isn't.
#[cfg(not(windows))]
fn set_each<'a>(each: impl Iterator<Item = (&'a str, &'a str)>, kind: &Kind) -> Result<Answer, Error> {
    for (of, id) in each {
        let answer = system::set(kind, of, id)?;
        if answer != Answer::Done {
            return Ok(answer);
        }
    }
    Ok(Answer::Done)
}
