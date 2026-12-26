//! What was recognised on an attachment's scanned pages, kept beside it in its item's folder
//! (`<attachment>.ocr.json`, spec 4.2), where `lanti ocr @KEY` keeps it too: read before the first
//! page would be recognised, so a paper recognised once, by either or on another computer, isn't
//! again; and written with what the app recognises. All of it on the recogniser's threads
//! (`crate::ocr`) and one of its own: a paper with text never gets here.

use crate::library::backend::moved::Moved;
use crate::app::App;
use lanti_library_pdf::ocr::{self, Keep, PageOcr};
use reader_core::{Document, OcrPage};
use std::collections::BTreeMap;
use std::collections::btree_map::Entry;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, LazyLock, Mutex, PoisonError};
use std::time::Duration;

/// Pages are written once none has come for this long: the file is written whole each time, and a
/// scan being read gives a page a second.
const QUIET: Duration = Duration::from_secs(3);

/// The attachment a document is.
struct Paper {
    keep: Mutex<Keep>,
    /// Its OCR file has been read.
    read: Mutex<bool>,
}

impl Paper {
    /// As it is now, and not held: the window doesn't wait for what is read or written.
    fn keep(&self) -> Keep {
        self.keep.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }
}

/// The attachments being shown, by their documents' ids.
static PAPERS: Mutex<BTreeMap<u64, Arc<Paper>>> = Mutex::new(BTreeMap::new());

fn paper(doc: &Document) -> Option<Arc<Paper>> {
    PAPERS.lock().unwrap_or_else(PoisonError::into_inner).get(&doc.id()).cloned()
}

/// The tab in view shows `doc`: remembered when it is an attachment.
pub fn shows(s: &App, doc: &Document) {
    let Some(m) = crate::library::annotations::mode(s, s.active) else { return };
    if let Entry::Vacant(e) = PAPERS.lock().unwrap_or_else(PoisonError::into_inner).entry(doc.id())
        && let Some(keep) = Keep::of(&m.dir, &m.file, doc)
    {
        e.insert(Arc::new(Paper { keep: Mutex::new(keep), read: Mutex::new(false) }));
    }
}

/// Items are elsewhere now perhaps: what is recognised of their attachments is kept there.
pub fn follow_moved(moved: &Moved) {
    for p in PAPERS.lock().unwrap_or_else(PoisonError::into_inner).values() {
        let mut keep = p.keep.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(now) = moved.path(&keep.dir().join(keep.file()))
            && let (Some(dir), Some(file)) = (now.parent(), now.file_name())
        {
            keep.moved(dir, &file.to_string_lossy());
        }
    }
}

/// `doc` was closed.
pub fn forget(doc: u64) {
    PAPERS.lock().unwrap_or_else(PoisonError::into_inner).remove(&doc);
}

/// `doc` is an attachment whose OCR file hasn't been looked for yet.
pub fn unread(doc: &Document) -> bool {
    paper(doc).is_some_and(|p| p.read.try_lock().is_ok_and(|read| !*read))
}

/// How many words `page` has from the OCR file, when it has that page. The first page asked for
/// reads the file, whose words join all the pages it has: `each` hears of those.
pub fn known(doc: &Document, page: usize, mut each: impl FnMut(usize, usize)) -> Option<usize> {
    let p = paper(doc)?;
    let mut read = p.read.lock().unwrap_or_else(PoisonError::into_inner);
    if !*read {
        *read = true;
        let keep = p.keep();
        match ocr::apply(doc, keep.dir(), keep.file()) {
            Ok(done) => {
                if done.unread > 0 {
                    tracing::warn!("{}: {} lines can't be read", ocr::beside(keep.dir(), keep.file()).display(), done.unread);
                }
                done.pages.into_iter().for_each(|(page, words)| each(page, words));
            }
            Err(e) => tracing::warn!("its OCR text wasn't used: {e}"),
        }
    }
    drop(read);
    doc.ocr_page(page).map(|o| o.word_count())
}

/// A page that was recognised, and the paper it is of.
type Page = (Arc<Paper>, PageOcr);

/// `page` was recognised as `o`: written beside the attachment in a moment. What is still to be
/// written when the app quits is in the recogniser's own cache, and comes here again from there.
pub fn keep(doc: &Document, page: usize, o: &OcrPage) {
    static KEEPER: LazyLock<Option<Sender<Page>>> = LazyLock::new(|| {
        let (tx, rx) = channel();
        std::thread::Builder::new().name("ocr-beside".into()).spawn(move || write(&rx)).ok().map(|_| tx)
    });
    let Some(p) = paper(doc).filter(|_| !o.regions.is_empty()) else { return };
    if let (Some(tx), Ok(record)) = (&*KEEPER, PageOcr::of(doc, page, o, p.keep().file())) {
        _ = tx.send((p, record));
    }
}

fn write(rx: &Receiver<Page>) {
    let mut waiting: Vec<(Arc<Paper>, Vec<PageOcr>)> = Vec::new();
    loop {
        let next = if waiting.is_empty() { rx.recv().map_err(RecvTimeoutError::from) } else { rx.recv_timeout(QUIET) };
        match next {
            Ok((p, r)) => match waiting.iter_mut().find(|(q, _)| Arc::ptr_eq(q, &p)) {
                Some((_, of)) => of.push(r),
                None => waiting.push((p, vec![r])),
            },
            Err(RecvTimeoutError::Timeout) => {
                for (p, records) in waiting.drain(..) {
                    // Another program at the item, a folder that can't be written to: the cache has it.
                    if let Err(e) = p.keep().save(records) {
                        tracing::warn!("couldn't keep recognised text beside its attachment: {e}");
                    }
                }
            }
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}
