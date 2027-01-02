//! The store itself, on a thread of its own: what it is sent, what it answers.

use super::{Cmd, InBook, Kept, Reply};
use crate::tab::Fit;
use lanti_state::{BookPlace, Opened};
use reader_core::DocLocation;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender};

/// The open store, on its thread.
struct Keeper {
    /// `None` once it can't be had.
    store: Option<lanti_state::Store>,
    /// It was damaged and has been replaced in this run. Once: a new one damaged as well is the
    /// disk's doing, and another wouldn't last either.
    renewed: bool,
    tx: Sender<Reply>,
}

impl Keeper {
    fn open(path: Option<PathBuf>, tx: Sender<Reply>) -> Keeper {
        let mut k = Keeper { store: None, renewed: false, tx };
        match path.ok_or_else(|| lanti_state::Error::new(lanti_state::ErrorKind::Io, "no state folder")).and_then(|p| lanti_state::Store::open_or_reset(&p)) {
            Ok(Opened { store, set_aside }) => {
                k.store = Some(store);
                if let Some(m) = set_aside {
                    k.renew(&m);
                }
            }
            Err(e) => k.lost(&e),
        }
        k
    }

    fn reply(&self, r: Reply) {
        // Not sent: the window has closed its end (it is quitting).
        if self.tx.send(r).is_ok() {
            crate::library::wake();
        }
    }

    /// The status the store has of the attachment `now`, to the question `asked`.
    fn status(&self, asked: u64, now: Option<lanti_state::AttachmentState>) {
        if let Some((hash, kept)) = now.map(row) {
            self.reply(Reply::Status { asked, hash, kept });
        }
    }

    fn renew(&mut self, moved: &Path) {
        tracing::warn!("the app's state store was damaged: moved aside to {}, starting a new one", moved.display());
        self.renewed = true;
        self.reply(Reply::Renewed);
    }

    fn lost(&mut self, e: &lanti_state::Error) {
        tracing::warn!("running without the app's state store ({}): {e}", e.code());
        self.store = None;
        self.reply(Reply::Unavailable);
    }

    /// `f` on the store: `None` without one, or when it fails, which the log says (`what`: what
    /// it was about). When it comes upon damage the store is replaced, and `f` done on the new one.
    fn with<T>(&mut self, what: &str, f: impl Fn(&lanti_state::Store) -> lanti_state::Result<T>) -> Option<T> {
        let mut r = f(self.store.as_ref()?);
        if let Err(e) = &r
            && e.kind == lanti_state::ErrorKind::Corrupt
        {
            tracing::warn!("{what} in the app's state store: {e}");
            if self.renewed {
                self.lost(e);
                return None;
            }
            match self.store.take()?.reset() {
                Ok(Opened { store, set_aside }) => {
                    let path = set_aside.unwrap_or_else(|| store.path().to_path_buf());
                    r = f(&store);
                    self.store = Some(store);
                    self.renew(&path);
                }
                Err(e) => {
                    self.lost(&e);
                    return None;
                }
            }
        }
        r.inspect_err(|e| tracing::warn!("{what} in the app's state store: {e}")).ok()
    }
}

/// An attachment's row, as the UI keeps it.
fn row(a: lanti_state::AttachmentState) -> (String, Kept) {
    let book = a.book.map(|b| InBook { at: DocLocation::Flow { spine: b.chapter, block: b.block, char_offset: b.char, anchor: b.anchor }, pages: b.pages });
    (a.hash, Kept { place: a.position.map(|p| (p.page, p.offset)), book, zoom: a.zoom.map(|z| (Fit::parse(z.fit.as_str()), z.factor)), status: a.status, opened: a.opened_at })
}

/// The same of a book's place, as the store keeps it.
fn in_store(b: InBook) -> Option<BookPlace> {
    match b.at {
        DocLocation::Flow { spine, block, char_offset, anchor } => Some(BookPlace { chapter: spine, block, char: char_offset, anchor, pages: b.pages }),
        DocLocation::Page { .. } | DocLocation::Named(_) => None,
    }
}

/// The store's thread: open it, hand the UI every attachment's row, then write what it's sent.
/// Without the store it goes on for the hashes, which still serve the table.
pub(super) fn worker(path: Option<PathBuf>, rx: Receiver<Cmd>, tx: Sender<Reply>) {
    use lanti_state::{Position, Store, Zoom};
    let fit = |f: Fit| lanti_state::Fit::parse(f.as_str()).unwrap_or(lanti_state::Fit::Width);
    let mut k = Keeper::open(path, tx);
    let t0 = rune::time::Instant::now();
    if let Some(all) = k.with("reading places and statuses", Store::attachments) {
        let kept: Vec<_> = all.into_iter().map(row).collect();
        tracing::debug!("state store: {} attachments read in {:.1} ms", kept.len(), t0.elapsed().as_secs_f64() * 1000.0);
        k.reply(Reply::Opened(kept));
    } else if k.store.is_some() {
        // It opened and doesn't read, though not for damage: nothing is known, and writing goes on.
        k.reply(Reply::Opened(Vec::new()));
    }
    while let Ok(c) = rx.recv() {
        // What is written answers nothing: `with` has said what went wrong.
        match c {
            Cmd::Place(h, page, offset, book) => {
                let (at, place) = (Position { page, offset }, book.and_then(in_store));
                k.with("a reading position", |s| match &place {
                    Some(place) => s.set_book_position(&h, at, place),
                    None => s.set_position(&h, at),
                })
            }
            Cmd::Zoom(h, f, factor) => k.with("a zoom", |s| s.set_zoom(&h, Zoom { fit: fit(f), factor })),
            Cmd::Status(h, st) => k.with("a reading status", |s| s.set_status(&h, st)),
            Cmd::Opened(h) => k.with("when an attachment was opened", |s| s.mark_opened(&h)),
            Cmd::Keep(kept) => k.with("an item's fetched BibTeX", |s| s.keep(&kept)),
            Cmd::ReadTo(root, pages) => {
                let kept = k.with("where files were read to in Zotero", |s| {
                    pages.iter().try_for_each(|r| s.read_to(&root, &r.hash, r.page, r.book.clone().and_then(|(at, pages)| in_store(InBook { at, pages })).as_ref(), r.added))?;
                    pages.iter().filter_map(|r| s.attachment(&r.hash).transpose()).collect::<lanti_state::Result<Vec<_>>>()
                });
                kept.map(|all| k.reply(Reply::ReadTo(all.into_iter().map(row).collect())))
            }
            Cmd::ReadAsFar { asked, root, of, to, stored } => {
                let done = k.with("how far a merged item was read", |s| Ok((s.read_as_far(&root, &of, &to)?, s.attachment(&to)?)));
                done.map(|(change, now)| {
                    stored.set(change).unwrap_or_default();
                    k.status(asked, now);
                })
            }
            Cmd::ReadAsBefore { asked, to, stored } => {
                let now = stored.get().and_then(|c| k.with("how far an item was read before a merge", |s| s.read_as_before(&to, *c).and_then(|()| s.attachment(&to))));
                now.map(|now| k.status(asked, now))
            }
            Cmd::Search(p, q) => k.with("a search", |s| s.record_search(&p, &q)),
            Cmd::Searches(p) => k.with("the recent searches", |s| s.recent_searches(&p)).map(|list| k.reply(Reply::Searches(p, list))),
            Cmd::Project(p, latest) => k.with("when a project was first seen", |s| s.first_seen(&p, latest)).map(|t| k.reply(Reply::FirstSeen(p, t))),
            Cmd::Hash(p) => {
                let hash = lanti_library::lock::hash_file(&p).inspect_err(|e| tracing::warn!("couldn't hash {}: {e}", p.display())).ok();
                k.reply(Reply::Hashed(p, hash));
                None
            }
            // Refused: quitting has waited long enough and gone.
            Cmd::Flush(done) => done.send(()).ok(),
        };
    }
}
