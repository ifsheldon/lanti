//! What the library may use the network for (spec 7.3): Settings ▸ General ▸ Network has a switch
//! for each kind of thing that leaves the computer. Off means it isn't sent, asked for again or
//! not: what needs it says which switch is off. Each is on unless switched off. The one for
//! updates is beside them and kept by the updater. The CLI has none of this: a command typed is
//! asked for.

use super::platform;
use lanti_library::ids::Identifier;
use lanti_library::ingest::{Request, Services};
use lanti_library::net::{DownloadOptions, Downloaded, Downloader, Net, NetError, NetErrorKind, Recognized, Recognizer, RecognizerInput, Resolved, Resolver};
use reader_i18n::t;
use rune::El;
use rune_kit::{Kit, Switch};
use std::path::Path;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Use {
    /// A PDF's first pages to Zotero's recogniser.
    Recognize,
    /// A DOI, an arXiv id or an ISBN to doi.org, arXiv and library catalogues.
    LookUp,
    /// A paper's PDF from the site that has it.
    Download,
}

impl Use {
    /// The settings file's.
    const fn key(self) -> &'static str {
        match self {
            Use::Recognize => "library.recognize-pdfs",
            Use::LookUp => "library.look-up",
            Use::Download => "library.download-pdfs",
        }
    }

    fn name(self) -> &'static str {
        match self {
            Use::Recognize => t::library_recognize(),
            Use::LookUp => t::library_lookup(),
            Use::Download => t::library_download(),
        }
    }

    pub fn is_on(self) -> bool {
        crate::config::switch(self.key()).unwrap_or(true)
    }

    pub fn set(self, on: bool) {
        // Only what differs from the default is written.
        crate::config::set(self.key(), (!on).then_some(false));
    }

    /// Its switch, `id` in the tree.
    pub fn switch(self, id: &'static str, k: &Kit) -> El {
        let on = self.is_on();
        Switch::new(on).label(self.name()).hide_label().on_toggle(move |_: &mut crate::app::App| self.set(!on)).build(crate::chrome::switch_kit(k.dark)).key(id)
    }
}

/// A service whose switch is off: it says so and sends nothing.
struct Off(Use);

impl Off {
    fn why<T>(&self) -> Result<T, NetError> {
        Err(NetError::new(NetErrorKind::SwitchedOff, t::library_switched_off(self.0.name(), t::library_network())))
    }
}

impl Recognizer for Off {
    fn recognize(&self, _: &RecognizerInput) -> Result<Option<Recognized>, NetError> {
        self.why()
    }
}

impl Resolver for Off {
    fn resolve(&self, _: &Identifier) -> Result<Resolved, NetError> {
        self.why()
    }
}

impl Downloader for Off {
    fn download(&self, _: &str, _: &DownloadOptions, _: &Path) -> Result<Downloaded, NetError> {
        self.why()
    }
}

/// What ingest works through, as the switches are now. `req` is what the person is adding, if they
/// are: a PDF's own address is fetched whatever the switch says, being what they asked for.
pub fn services<'a>(net: &'a Net, req: Option<&Request>) -> Services<'a> {
    let given = req.is_some_and(Request::is_pdf_url);
    Services {
        recognizer: if Use::Recognize.is_on() { net.recognizer.as_ref() } else { &Off(Use::Recognize) },
        resolver: if Use::LookUp.is_on() { net.resolver.as_ref() } else { &Off(Use::LookUp) },
        downloader: if given || Use::Download.is_on() { net.downloader.as_ref() } else { &Off(Use::Download) },
        pdf: platform::pdf(),
    }
}

/// Settings ▸ General ▸ Network.
pub fn settings(k: &Kit) -> El {
    use crate::settings::{section, setting};
    let mut rows = vec![
        setting(k, "recognize-pdfs", t::library_recognize(), Some(t::library_recognize_sends()), Some(Use::Recognize.switch("library-recognize-switch", k))),
        setting(k, "look-up", t::library_lookup(), Some(t::library_lookup_about()), Some(Use::LookUp.switch("library-look-up-switch", k))),
        setting(k, "download-pdfs", t::library_download(), Some(t::library_download_about()), Some(Use::Download.switch("library-download-switch", k))),
    ];
    rows.extend(crate::updater::view::check_setting(k));
    section(k, "network", Some(t::library_network()), rows)
}
