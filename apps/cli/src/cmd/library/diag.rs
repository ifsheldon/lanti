//! `lib diag` (hidden): the key rule and the files' write paths, driven by tests.

use super::common::{fail, project, read_all};
use super::{ProjectArgs, schema};
use crate::out::{Fail, line, print_json};
use crate::{Global, brand};
use clap::{Args, Subcommand};
use lanti_library::item::{ANNOTATION_FILE, BIB_FILE, LOCK_FILE, METADATA_FILE};
use lanti_library::{Entry, ErrorKind, Project, fsio, guard, item, key};
use std::path::PathBuf;

#[derive(Args, Debug)]
pub struct DiagArgs {
    #[command(subcommand)]
    pub command: DiagCommand,
}

#[derive(Subcommand, Debug)]
pub enum DiagCommand {
    /// The citation key a BibTeX entry would get in this project (the first entry of FILE, or of stdin).
    Key {
        file: Option<PathBuf>,
        /// The attachment's original file name, the last resort for a key.
        #[arg(long)]
        file_name: Option<String>,
    },
    /// Ask the resolver for an identifier: the BibTeX as it came and in the canonical form
    /// (`doi`, `arxiv` or `isbn`, then the identifier; arXiv's own DOIs stay DOIs here).
    Resolve { kind: String, id: String },
    /// arXiv's stamp up page 1's margin of a PDF: the paper and version it says it is, if any.
    Stamp { file: PathBuf },
    /// Read an item's files and write them back through the library: which come out different.
    Roundtrip {
        dir: PathBuf,
        /// Write the results to the files.
        #[arg(long)]
        write: bool,
    },
}

pub(super) fn diag(a: &DiagArgs, at: &ProjectArgs, g: &Global) -> Result<(), Fail> {
    match &a.command {
        DiagCommand::Key { file, file_name } => {
            let src = match file {
                Some(f) => std::fs::read_to_string(f).map_err(|e| Fail::io(e.to_string()).file(&f.to_string_lossy()))?,
                None => std::io::read_to_string(std::io::stdin()).map_err(|e| Fail::io(e.to_string()))?,
            };
            let parsed = lanti_library::bibtex::parse_file(&src).map_err(|e| Fail::of(ErrorKind::Unparseable, e.to_string()))?;
            let entry = parsed.entries.first();
            // Collisions against the project when there is one (a key is unique project-wide).
            let lib = if at.project.is_some() || at.global_project { Some(read_all(&project(at)?)) } else { std::env::current_dir().ok().and_then(|d| Project::find(&d, brand::PROJECT_FILE).ok()).map(|p| read_all(&p)) };
            let base = key::base(entry, file_name.as_deref());
            let k = key::generate(entry, file_name.as_deref(), |k| lib.as_ref().is_some_and(|l| l.is_taken(k)));
            if g.json {
                return print_json(&serde_json::json!({"schema": schema("lib-diag-key"), "key": k, "base": base}));
            }
            line(k)
        }
        DiagCommand::Resolve { kind, id } => {
            use lanti_library::ids::{self, Identifier};
            let parsed = match kind.as_str() {
                "doi" => ids::parse_doi(id).map(Identifier::Doi),
                "arxiv" => ids::parse_arxiv(id).map(Identifier::Arxiv),
                "isbn" => ids::parse_isbn(id).map(Identifier::Isbn),
                _ => return Err(Fail::usage(format!("{kind}: not doi, arxiv or isbn"))),
            };
            let parsed = parsed.ok_or_else(|| Fail::usage(format!("not a {kind}: {id}")))?;
            let net = lanti_library::net::Net::from_env();
            let r = net.resolver.resolve(&parsed).map_err(|e| Fail::of(ErrorKind::from(e.kind), e.message))?;
            let mut e = Entry::parse_one(&r.bibtex).map_err(|e| Fail::of(ErrorKind::Unparseable, e.to_string()))?;
            e.key = "key".into();
            let canonical = e.to_canonical();
            if g.json {
                return print_json(&serde_json::json!({"schema": schema("lib-diag-resolve"), "bibtex": r.bibtex, "canonical": canonical}));
            }
            line(canonical.trim_end())
        }
        DiagCommand::Stamp { file } => {
            let s = lanti_library_pdf::stamp::read(file);
            if g.json {
                let stamp = s.as_ref().map(|s| serde_json::json!({"id": s.id, "version": s.version, "date": s.date}));
                return print_json(&serde_json::json!({"schema": schema("lib-diag-stamp"), "stamp": stamp}));
            }
            line(s.map(|s| format!("arXiv:{} {}", s.versioned(), s.date)).unwrap_or_else(|| "no stamp".into()))
        }
        DiagCommand::Roundtrip { dir, write } => {
            let _held = write.then(|| guard::item(dir)).transpose().map_err(fail)?;
            let mut results = Vec::new();
            let read = |name: &str| fsio::read_opt(&dir.join(name)).map_err(fail);
            if let Some(s) = read(BIB_FILE)? {
                let e = Entry::parse_one(&s).map_err(|e| Fail::of(ErrorKind::Unparseable, e.to_string()))?;
                let out = e.to_canonical();
                if *write {
                    item::write_bib(dir, &e).map_err(fail)?;
                }
                results.push((BIB_FILE, out == s));
            }
            if let Some(s) = read(METADATA_FILE)? {
                let mut m = lanti_library::Metadata::parse(&s).map_err(|e| Fail::of(ErrorKind::Unparseable, e))?;
                if m.has("tags") {
                    m.set_tags(&m.tags());
                }
                if m.has("track") {
                    m.set_track(&m.track());
                }
                if *write {
                    item::write_metadata(dir, &m).map_err(fail)?;
                }
                results.push((METADATA_FILE, m.to_string() == s));
            }
            if let Some(s) = read(LOCK_FILE)? {
                let mut l = lanti_library::Lock::parse(&s).map_err(|e| Fail::of(ErrorKind::Unparseable, e))?;
                for e in l.entries() {
                    l.upsert(&e);
                }
                if *write {
                    item::write_lock(dir, &l).map_err(fail)?;
                }
                results.push((LOCK_FILE, l.to_string() == s));
            }
            if let Some(s) = read(ANNOTATION_FILE)? {
                let af = lanti_library::AnnotationFile::parse(&s).map_err(|e| Fail::of(ErrorKind::Unparseable, e))?;
                if *write {
                    item::write_annotations(dir, &af).map_err(fail)?;
                }
                results.push((ANNOTATION_FILE, af.to_string() == s));
            }
            if g.json {
                let files: serde_json::Map<String, serde_json::Value> = results.iter().map(|(f, same)| (f.to_string(), serde_json::json!({"identical": same}))).collect();
                return print_json(&serde_json::json!({"schema": schema("lib-diag-roundtrip"), "files": files}));
            }
            for (f, same) in results {
                line(format!("{f}: {}", if same { "identical" } else { "changed" }))?;
            }
            Ok(())
        }
    }
}
