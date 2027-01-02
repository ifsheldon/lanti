//! What goes into an item's folder besides its entry: files, notes, annotations, each written
//! where the caller says. A file that can't be had is a problem of its own, and the rest goes on.

use super::{Outcome, ReadAt};
use crate::marks::{self, Open};
use crate::note::{Names, to_markdown};
use crate::plan::{FileJob, NoteJob, Plan, Problem, ProblemKind, TextJob, cited};
use crate::source::{Annotation as Mark, Attachment, LastRead};
use lanti_library::annotate::id_seed;
use lanti_files::clone::copy_file;
use lanti_library::fsio::write_atomic;
use lanti_library::ingest::copy_hashing;
use lanti_library::item::ASSETS_DIR;
use lanti_library::{Annotation, AnnotationFile, Error, LockEntry, Result};
use ref_formats::text::collapse_ws;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

/// What every part of an import looks at.
pub(super) struct Run<'a> {
    pub(super) plan: &'a Plan<'a>,
    /// Who made the annotations that don't say.
    pub(super) by: Option<&'a str>,
    /// The project's reference directories.
    pub(super) refs: Vec<PathBuf>,
    /// The disk is full: nothing more is started.
    pub(super) full: AtomicBool,
}

struct NoteNames<'a> {
    plan: &'a Plan<'a>,
    job: &'a NoteJob,
}

impl Names for NoteNames<'_> {
    fn image(&self, key: &str) -> Option<String> {
        self.job.pictures.iter().find(|p| p.key == key).map(|p| p.name.clone())
    }
    fn cited(&self, uri: &str) -> Option<String> {
        cited(self.plan, uri)
    }
}

/// Whether this is Zotero's own file, not one beside it, and was left somewhere.
fn left_at<'a>(c: &'a Came) -> Option<&'a LastRead> {
    c.of.read_at.as_ref().filter(|_| c.job.key == c.of.object.key)
}

/// One of an item's files, after it was to be copied.
pub(super) struct Came<'a> {
    pub(super) job: &'a FileJob,
    pub(super) of: &'a Attachment,
    /// Its content hash; `None` when it didn't come.
    pub(super) hash: Option<String>,
    /// What of it is still to come, as [`FileJob::places`] has it: the file, or some of those
    /// beside it.
    pub(super) left: BTreeMap<String, String>,
}

impl Came<'_> {
    /// How `lock.toml` lists it, when it does.
    pub(super) fn listed(&self) -> Option<LockEntry> {
        self.job.is_listed(self.hash.is_some()).then(|| LockEntry { name: self.job.name.clone(), hash: self.hash.clone(), url: self.job.url.clone() })
    }

    /// It, in the folder `dir`, when it came and something there is to be looked up: what marks are on,
    /// or where a book was left.
    pub(super) fn open(&self, dir: &Path) -> Option<Open> {
        let needed = self.job.marks || matches!(left_at(self), Some(LastRead::InBook(_)));
        self.hash.as_ref().filter(|_| needed).and_then(|_| Open::at(&dir.join(&self.job.name)))
    }

    /// Where it was last read at, its item added at `added`. `on`: it, open.
    pub(super) fn read_at(&self, on: Option<&Open>, added: &str) -> Option<ReadAt> {
        let (hash, added) = (self.hash.clone()?, lanti_library::time::parse_utc(added));
        match left_at(self)? {
            LastRead::Page(page) => Some(ReadAt { hash, page: *page, book: None, added }),
            LastRead::InBook(at) => {
                let (at, page, pages) = on?.book()?.location(at)?;
                Some(ReadAt { hash, page: u32::try_from(page).ok()?, book: Some((at, u32::try_from(pages).ok()?)), added })
            }
        }
    }

    /// Its path in `assets/`, when it is one that can be fetched again: those are tracked.
    pub(super) fn tracked(&self) -> Option<String> {
        self.listed().and_then(|e| Some(e.name.strip_prefix(ASSETS_DIR)?.strip_prefix('/')?.to_string()))
    }
}

fn parent_made(path: &Path) -> Result<()> {
    path.parent().map_or(Ok(()), |p| std::fs::create_dir_all(p).map_err(|e| Error::io(p, e)))
}

fn is_full(e: &std::io::Error) -> bool {
    matches!(e.kind(), std::io::ErrorKind::StorageFull | std::io::ErrorKind::QuotaExceeded)
}

impl Run<'_> {
    /// Where files on their way into the folder `dir` wait: its reference directory, which no one
    /// renames meanwhile, as they may a collection or an item.
    pub(super) fn waits(&self, dir: &'_ Path) -> PathBuf {
        self.refs.iter().find(|r| dir.starts_with(r)).map_or_else(|| dir.to_path_buf(), Clone::clone)
    }

    /// Whether `e` is a full disk, which ends the import.
    pub(super) fn ends(&self, e: &Error) -> bool {
        let full = e.os_error.is_some_and(|n| is_full(&std::io::Error::from_raw_os_error(n)));
        if full {
            self.full.store(true, Ordering::Relaxed);
        }
        full
    }

    /// What a copy came to: a full disk ends the import, any other failure is this file's alone.
    fn or_problem<T>(&self, r: std::io::Result<T>, from: &Path, problems: &mut Vec<Problem>) -> Result<Option<T>> {
        match r {
            Ok(v) => Ok(Some(v)),
            Err(e) if is_full(&e) => {
                self.full.store(true, Ordering::Relaxed);
                Err(Error::io(from, e))
            }
            Err(e) => {
                problems.push(Problem::new(ProblemKind::UnreadableFile(from.file_name().unwrap_or_default().to_string_lossy().into_owned()), format!("{}: {e}", from.display())));
                Ok(None)
            }
        }
    }

    /// Copy `files` into `dir`, each with those of its folder in Zotero.
    pub(super) fn files<'j>(&'j self, dir: &Path, files: &'j [FileJob], out: &mut Outcome) -> Result<Vec<Came<'j>>> {
        let mut all = Vec::with_capacity(files.len());
        for job in files {
            let Some(of) = self.plan.data.attachments.get(job.attachment) else { continue };
            let mut came = Came { job, of, hash: None, left: job.places().collect() };
            if let Some(from) = &job.from {
                let to = dir.join(&job.name);
                parent_made(&to)?;
                came.hash = self.or_problem(copy_hashing(from, &to), from, &mut out.problems)?;
                if came.hash.is_none() {
                    // Copied but not synced or read back: not to be trusted. Mostly it isn't there.
                    std::fs::remove_file(&to).unwrap_or_default();
                } else {
                    came.left.remove(&job.key);
                    out.files += 1;
                    out.bytes += std::fs::metadata(&to).map_or(0, |m| m.len());
                }
            }
            let folder = job.from.as_deref().and_then(Path::parent).filter(|_| came.hash.is_some());
            for ((key, name), from) in job.places().skip(1).zip(&job.rest).filter_map(|(p, r)| Some((p, folder?.join(r)))) {
                let to = dir.join(name);
                parent_made(&to)?;
                if let Some(n) = self.or_problem(copy_file(&from, &to), &from, &mut out.problems)? {
                    out.files += 1;
                    out.bytes += n;
                    came.left.remove(&key);
                }
            }
            all.push(came);
        }
        Ok(all)
    }

    /// The marks on `f`, which is `on` when it came, as records in `file`.
    pub(super) fn marks(&self, file: &mut AnnotationFile, f: &FileJob, on: Option<&Open>, out: &mut Outcome) {
        let writer = marks::Writer { file: &f.name, on, dry: false, by: self.by };
        marks::insert(file, records(self.plan, f, &writer, out), id_seed());
    }

    /// The marks on a file the annotation file has no places for, as `name` in the folder `dir`.
    pub(super) fn text(&self, dir: &Path, name: &str, t: &TextJob, out: &mut Outcome) -> Result<()> {
        let on = with_words(self.plan, t);
        std::fs::create_dir_all(dir).map_err(|e| Error::io(dir, e))?;
        write_atomic(&dir.join(name), marks::as_markdown(&t.of, &on).as_bytes())?;
        out.annotations += on.len();
        Ok(())
    }

    /// A note, as `name` in the folder `dir`, and its pictures; `end` goes after it. The pictures
    /// that didn't come, by their keys.
    pub(super) fn note(&self, dir: &Path, name: &str, job: &NoteJob, end: &str, problems: &mut Vec<Problem>) -> Result<BTreeMap<String, String>> {
        std::fs::create_dir_all(dir).map_err(|e| Error::io(dir, e))?;
        let mut left = BTreeMap::new();
        for p in &job.pictures {
            let came = match &p.from {
                Some(from) => self.or_problem(copy_file(from, &dir.join(&p.name)), from, problems)?,
                None => None,
            };
            if came.is_none() {
                left.insert(p.key.clone(), format!("{ASSETS_DIR}/{}", p.name));
            }
        }
        let mut text = to_markdown(&job.html, &NoteNames { plan: self.plan, job });
        text.push_str(end);
        write_atomic(&dir.join(name), text.as_bytes())?;
        Ok(left)
    }
}

/// The marks on `f` as `writer`'s records, counted in `out`; one that has no place is a problem.
pub(super) fn records(plan: &Plan, f: &FileJob, writer: &marks::Writer, out: &mut Outcome) -> Vec<Annotation> {
    let mut all = Vec::new();
    for m in plan.marks.get(&f.attachment).into_iter().flatten().filter(|_| f.marks) {
        let records = writer.records(m);
        if records.is_empty() {
            out.problems.push(Problem::new(ProblemKind::AnnotationSkipped(f.name.clone()), skipped(m, &f.name)));
            continue;
        }
        out.annotations += 1;
        all.extend(records);
    }
    all
}

/// The marks a note can have, of those on its file: the ones that say something.
pub(super) fn with_words<'a>(plan: &'a Plan<'_>, t: &TextJob) -> Vec<&'a Mark> {
    plan.marks.get(&t.attachment).into_iter().flatten().filter(|m| marks::has_words(m)).collect()
}

/// That a mark was left out, with its words: they are nowhere else here.
fn skipped(m: &Mark, on: &str) -> String {
    let comment = marks::comment_of(m);
    let said = [m.text.trim(), comment.trim()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" — ");
    let said = collapse_ws(&said);
    if said.is_empty() { format!("an annotation on {on} has no place this app reads") } else { format!("an annotation on {on} has no place this app reads: “{said}”") }
}
