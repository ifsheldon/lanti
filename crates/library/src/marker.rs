//! The marker file read (spec 2): what the project says of itself. A person edits it by hand, and Git
//! leaves its conflict markers in it, so it is read as far as it goes: an entry that is wrong isn't
//! used, the others are, and what is wrong is said with its line ([`Fault`]). The project opens
//! either way. Written, though, it is only when all of its syntax was understood ([`Marker`]).
//!
//! `related` is kept last in the file: it changes most, so a conflict is mostly at the end, where
//! what comes before it is read all the same.

use crate::cited::Cited;
use crate::fsio::{self, is_safe_relative};
use crate::project::Project;
use crate::related::Related;
use crate::{Error, ErrorKind, Result, Run, guard};
use std::fmt;
use std::path::PathBuf;
use toml::Spanned;
use toml::de::{DeTable, DeValue};
use toml_edit::DocumentMut;

pub const DEFAULT_REFS: &str = "refs";

/// What the marker file says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectConfig {
    pub name: Option<String>,
    /// Relative to the root, `/`-separated.
    pub refs: Vec<String>,
    pub related: Related,
    pub cited: Cited,
    /// What in the file is wrong; empty for a sound one.
    pub faults: Vec<Fault>,
}

/// Something wrong in the marker file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fault {
    /// Counted from 1.
    pub line: usize,
    pub wrong: Wrong,
    /// The project may have reference directories that aren't among [`ProjectConfig::refs`] for it.
    pub hides_refs: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Wrong {
    /// Git's conflict markers: both sides are read.
    Conflict,
    /// It isn't TOML there, and how.
    Syntax(String),
    /// `name` isn't text.
    Name,
    /// `style` or `locale`, by its name, isn't text.
    Text(&'static str),
    /// `refs` isn't a list of texts.
    Refs,
    /// One of `refs` isn't a folder inside the project.
    RefsOutside(String),
    /// `related` isn't a list of lists of keys, or one in it isn't.
    Related,
}

impl Fault {
    fn is_syntax(&self) -> bool {
        matches!(self.wrong, Wrong::Conflict | Wrong::Syntax(_))
    }
}

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: ", self.line)?;
        match &self.wrong {
            Wrong::Conflict => write!(f, "Git's conflict markers are still there, and both sides are read; keep what should stay and delete the lines of <<<<<<<, ======= and >>>>>>>"),
            Wrong::Syntax(why) => write!(f, "{}; the rest is read as far as it can be", why.trim_end().replace('\n', ", ")),
            Wrong::Name => write!(f, "name must be text (name = \"My research\"); it isn't used"),
            Wrong::Text(key) => write!(f, "{key} must be text; it isn't used"),
            Wrong::Refs => write!(f, "refs must be a list of folder paths (refs = [\"{DEFAULT_REFS}\"]); what isn't one isn't used"),
            Wrong::RefsOutside(r) => write!(f, "refs: {r:?} must be a folder inside the project; it isn't used"),
            Wrong::Related => write!(f, "related must be a list of lists of citation keys (related = [[\"one\", \"other\"]]); what isn't one isn't used"),
        }
    }
}

/// The marker file as it is on disk, held, for whoever changes a part of it (`related`, `cited`).
pub(crate) struct Marker {
    path: PathBuf,
    pub text: String,
    pub config: ProjectConfig,
    run: Run,
    _project: Option<guard::Projects>,
}

impl Marker {
    /// A dry run holds nothing, and [`Self::save`] does nothing in it.
    pub(crate) fn hold(project: &Project, run: Run) -> Result<Marker> {
        let held = run.is_real().then(|| guard::projects([project.root.as_path()])).transpose()?;
        let path = project.marker_path();
        let text = fsio::read_opt(&path)?.unwrap_or_default();
        Ok(Marker { config: ProjectConfig::parse(&text), path, text, run, _project: held })
    }

    /// `InvalidProject`, for `why`.
    pub(crate) fn unsound(&self, why: String) -> Error {
        Error::new(ErrorKind::InvalidProject, why).at(&self.path)
    }

    /// The file to be changed. Not before a person has put right what is wrong in its syntax, or in
    /// the part that is changed (`part`): a program changing what it didn't understand would lose what
    /// they wrote. `then`: what they can do after that, for the message.
    pub(crate) fn edit(&self, part: impl Fn(&Wrong) -> bool, then: &str) -> Result<DocumentMut> {
        let first = |why: String| self.unsound(format!("{why}. Put it right first, then {then}"));
        if let Some(f) = self.config.faults.iter().find(|f| f.is_syntax() || part(&f.wrong)) {
            return Err(first(f.to_string()));
        }
        self.text.parse().map_err(|e: toml_edit::TomlError| first(e.message().to_string()))
    }

    /// `doc` as text, its lines ended as the file's are: `toml_edit` ends them all with `\n`, and to Git
    /// a file whose line ends changed is another one from top to bottom.
    pub(crate) fn text_of(&self, doc: &DocumentMut) -> String {
        let text = doc.to_string();
        let of_windows = self.text.split_once('\n').is_some_and(|(first, _)| first.ends_with('\r'));
        let text = if of_windows { text.replace("\r\n", "\n").replace('\n', "\r\n") } else { text };
        // Notepad's mark, which goes the same way.
        if self.text.starts_with('\u{feff}') { format!("\u{feff}{}", text.trim_start_matches('\u{feff}')) } else { text }
    }

    pub(crate) fn save(&self, text: &str) -> Result<()> {
        if self.run.is_real() { fsio::write_atomic(&self.path, text.as_bytes()) } else { Ok(()) }
    }
}

/// The line of byte `at` of `src`, counted from 1.
fn line(src: &str, at: usize) -> usize {
    1 + src.bytes().take(at).filter(|b| *b == b'\n').count()
}

/// The texts of a list, and where the values are that aren't text.
fn texts<'a>(list: &'a [Spanned<DeValue<'_>>]) -> (Vec<(&'a str, usize)>, Vec<usize>) {
    let (mut out, mut bad) = (Vec::new(), Vec::new());
    for v in list {
        match v.get_ref().as_str() {
            Some(t) => out.push((t, v.span().start)),
            None => bad.push(v.span().start),
        }
    }
    (out, bad)
}

/// `src` without Git's conflict markers, as each side has it, its lines where they were; and the
/// line of the first marker. `None` where there is none.
fn sides(src: &str) -> Option<(usize, [String; 2])> {
    #[derive(Clone, Copy, PartialEq)]
    enum At {
        Both,
        Ours,
        /// What both came from, between them where Git is set to show it (`diff3`).
        Base,
        Theirs,
    }
    let mut at = At::Both;
    let mut first = None;
    let (mut ours, mut theirs) = (String::new(), String::new());
    for (n, l) in src.split_inclusive('\n').enumerate() {
        let marks = |m: &str| l.strip_prefix(m).is_some_and(|rest| rest.trim_end_matches(['\r', '\n']).is_empty() || rest.starts_with(' '));
        let marker = if marks("<<<<<<<") {
            Some(At::Ours)
        } else if marks("|||||||") {
            Some(At::Base)
        } else if marks("=======") {
            Some(At::Theirs)
        } else if marks(">>>>>>>") {
            Some(At::Both)
        } else {
            None
        };
        if let Some(now) = marker {
            at = now;
            first.get_or_insert(n + 1);
        }
        for (side, text) in [(At::Ours, &mut ours), (At::Theirs, &mut theirs)] {
            text.push_str(if marker.is_none() && (at == At::Both || at == side) { l } else { "\n" });
        }
    }
    Some((first?, [ours, theirs]))
}

impl ProjectConfig {
    /// A new project's.
    pub fn new(name: Option<String>, refs: Vec<String>) -> ProjectConfig {
        ProjectConfig { name, refs, related: Related::default(), cited: Cited::default(), faults: Vec::new() }
    }

    /// The marker file, as much of it as can be read.
    pub(crate) fn parse(src: &str) -> ProjectConfig {
        let read = Self::one(src);
        if read.faults.iter().all(|f| !f.is_syntax()) {
            return read;
        }
        let Some((line, [ours, theirs])) = sides(src) else { return read };
        let (mut read, other) = (Self::one(&ours), Self::one(&theirs));
        read.name = read.name.or(other.name);
        read.cited.style = read.cited.style.or(other.cited.style);
        read.cited.locale = read.cited.locale.or(other.cited.locale);
        for r in other.refs {
            if !read.refs.contains(&r) {
                read.refs.push(r);
            }
        }
        read.related = Related::new(read.related.groups().iter().chain(other.related.groups()).cloned().collect());
        for f in other.faults {
            if !read.faults.contains(&f) {
                read.faults.push(f);
            }
        }
        read.faults.insert(0, Fault { line, wrong: Wrong::Conflict, hides_refs: false });
        read
    }

    fn one(src: &str) -> ProjectConfig {
        let (table, errors) = DeTable::parse_recoverable(src);
        let table = table.get_ref();
        // The first: those after it mostly come of it.
        let at = |e: &toml::de::Error| line(src, e.span().map_or(0, |s| s.start));
        // A mistake elsewhere leaves the list as it is written: it was read whole, or there is none.
        let said = src.lines().filter(|l| l.trim_start().strip_prefix("refs").is_some_and(|l| l.trim_start().starts_with('='))).count();
        let hides_refs = match (said, table.get("refs").map(Spanned::span)) {
            (0, None) => false,
            (1, Some(s)) => errors.iter().any(|e| (line(src, s.start)..=line(src, s.end)).contains(&at(e))),
            _ => true,
        };
        let mut faults: Vec<Fault> = errors.first().map(|e| Fault { line: at(e), wrong: Wrong::Syntax(e.message().to_string()), hides_refs }).into_iter().collect();
        let mut wrong = |at: usize, wrong: Wrong| faults.push(Fault { line: line(src, at), hides_refs: matches!(wrong, Wrong::Refs | Wrong::RefsOutside(_)), wrong });
        let mut text = |key: &str, not| {
            let v = table.get(key)?;
            let text = v.get_ref().as_str();
            if text.is_none() {
                wrong(v.span().start, not);
            }
            text.map(str::to_string)
        };
        let name = text("name", Wrong::Name);
        let cited = Cited { style: text("style", Wrong::Text("style")), locale: text("locale", Wrong::Text("locale")) };
        let refs = table.get("refs").and_then(|v| {
            let Some(list) = v.get_ref().as_array() else {
                wrong(v.span().start, Wrong::Refs);
                return None;
            };
            let (given, bad) = texts(list);
            bad.into_iter().for_each(|at| wrong(at, Wrong::Refs));
            let mut refs = Vec::new();
            for (r, at) in given {
                let r = r.trim_end_matches('/').to_string();
                if !is_safe_relative(&r) {
                    wrong(at, Wrong::RefsOutside(r));
                } else if !refs.contains(&r) {
                    refs.push(r);
                }
            }
            // An empty list says so; one with nothing right in it doesn't.
            (!refs.is_empty() || list.is_empty()).then_some(refs)
        });
        let mut groups = Vec::new();
        if let Some(v) = table.get("related") {
            match v.get_ref().as_array() {
                Some(list) => {
                    for g in list {
                        let (keys, bad) = g.get_ref().as_array().map_or_else(|| (Vec::new(), vec![g.span().start]), |g| texts(g));
                        bad.into_iter().for_each(|at| wrong(at, Wrong::Related));
                        groups.push(keys.into_iter().map(|(k, _)| k.to_string()).collect());
                    }
                }
                None => wrong(v.span().start, Wrong::Related),
            }
        }
        ProjectConfig { name, refs: refs.unwrap_or_else(|| vec![DEFAULT_REFS.to_string()]), related: Related::new(groups), cited, faults }
    }
}
