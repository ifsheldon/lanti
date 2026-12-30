//! Text recognition without the `ocr-native` feature (the browser build: no Vision, Windows OCR
//! or models on disk): no page is recognised. The real module is src/ocr.rs. `wake` is the app's
//! waker for other modules too, so it stays real.

use crate::app::App;
use reader_core::{CancelToken, Document};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Queued,
    Running,
    Done(usize),
    Nothing,
    Unavailable,
    Failed,
}

#[derive(Default)]
pub struct Ocr;

impl Ocr {
    pub fn state(&self, _doc: u64, _page: usize) -> Option<State> {
        None
    }
    pub fn preparing(&self) -> bool {
        false
    }
    pub fn busy(&self) -> bool {
        false
    }
    pub fn release_idle_engine(&self, _force: bool) -> bool {
        false
    }
    pub fn carry(&mut self, _old: u64, _new: u64, _pages: &[(usize, usize)]) {}
    pub fn forget(&mut self, _doc: u64) {}
    pub fn warm_up(&mut self, _headless: bool) {}
    pub fn recognizer(&self) -> Recognizer {
        Recognizer
    }
}

/// What the browser build asks of its own recogniser (src/ocr_web.rs), which the trial is without.
#[cfg(target_arch = "wasm32")]
impl Ocr {
    pub fn referenced_paths(&self) -> Vec<std::path::PathBuf> {
        Vec::new()
    }
    pub fn save_active(&self) -> bool {
        false
    }
    pub fn recognize_document(&mut self, _doc: Document) {}
    pub fn prompt(&self) -> Option<WebOcrPrompt> {
        None
    }
    pub fn stop_download(&mut self) {}
    pub fn stop_batch(&mut self) {}
    pub fn retry(&mut self, _doc: Option<Document>) {}
    pub fn dismiss(&mut self) {}
    pub fn view(&mut self, _doc: &Document, _vis: std::ops::Range<usize>) {}
    pub fn advance(&mut self) -> Vec<(u64, usize)> {
        Vec::new()
    }
}

#[derive(Clone)]
pub struct Recognizer;

impl Recognizer {
    pub fn recognize(&self, _doc: &Document, _page: usize, _cancel: &CancelToken) {}
}

/// Ask for a frame (news to show).
pub fn wake() {
    crate::windows::wake();
}

/// The recogniser's models changed: there are none here to retry with.
pub fn notify_models_changed() {}

pub fn visible(_s: &mut App, _doc: &Document, _vis: std::ops::Range<usize>) {}
pub fn finished(_s: &mut App) -> Vec<(u64, usize)> {
    Vec::new()
}
pub(crate) fn trim_heap() {}

// -------------------------------------------------------------------------------------------------
// The browser build's prompt (src/ocr_web.rs): with no recogniser here, there is nothing to ask.

pub use crate::ocr_types::{DoneKind, WebOcrErrorKind, WebOcrPrompt};

pub fn web_prompt(_s: &App) -> Option<WebOcrPrompt> {
    None
}

pub fn cancel_download(_s: &mut App) {}
pub fn batch_in(_s: &App, _tab: &crate::tab::Tab) -> bool {
    false
}
pub fn cancel_batch(_s: &mut App) {}
pub fn retry_error(_s: &mut App) {}
pub fn dismiss_error(_s: &mut App) {}
pub fn toggle_error_details(_s: &mut App) {}
pub fn recognize_all(_s: &mut App) {}
pub fn recognize_page(_s: &mut App) {}
pub fn models_changed(_s: &App) -> bool {
    false
}
pub fn can_recognize_page(_s: &App) -> bool {
    false
}
pub fn recognize_for_search(_s: &mut App) {}
pub fn save_searchable_pdf(_s: &mut App, _tx: &mut rune::Tx) {}

pub fn has_unread_scans(_s: &App) -> bool {
    false
}

pub use crate::ocr_types::{AUTO_SETTING, auto_enabled};

pub fn set_auto_enabled(s: &mut App, on: bool) {
    crate::config::set(AUTO_SETTING, (!on).then_some(false));
    reread(s);
}

pub fn reread(_s: &mut App) {}

pub fn done_toast(_s: &App) -> Option<(DoneKind, &str, &crate::chrome::Countdown)> {
    None
}

pub fn hover_done(_s: &mut App, _over: bool, _tx: &mut rune::Tx) {}

pub fn dismiss_done(_s: &mut App) {}

pub fn tick(_s: &mut App, _tx: &mut rune::Tx) -> bool {
    false
}
