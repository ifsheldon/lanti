//! What macOS keeps the app away from until the person allows it: folders (Documents, Desktop,
//! Downloads, other volumes) and the local network. macOS asks once, and never again after a no,
//! so whatever was refused says so and offers the way to System Settings.

use crate::app::App;
use reader_i18n::t;
use rune::{El, Tx};
use rune_kit::{Button, ButtonVariant, Kit};
use std::path::Path;

/// A page of System Settings ▸ Privacy & Security. Local Network's has no address of its own
/// (macOS 27): it opens the list the page is in, so what's said beside the button names it.
#[derive(Clone, Copy)]
pub enum Pane {
    Files,
    LocalNetwork,
}

/// macOS doesn't let the app read `path`: it says EPERM, where a file's own permissions say
/// EACCES.
pub fn refuses(path: &Path) -> bool {
    std::fs::File::open(path).is_err_and(|e| lanti_library::Error::io(path, e).is_privacy())
}

/// The button to System Settings.
pub fn button(pane: Pane, key: &'static str, k: &Kit) -> El {
    Button::new(t::privacy_open_settings()).variant(ButtonVariant::Neutral).on_press(move |_: &mut App, _tx: &mut Tx| open(pane)).build(k).key(key)
}

/// Not `open_url::open`: that is for a document's links, and its list of schemes stays as narrow
/// as it is.
#[cfg(target_os = "macos")]
fn open(pane: Pane) {
    use objc2_app_kit::NSWorkspace;
    use objc2_foundation::{NSString, NSURL};
    let at = match pane {
        Pane::Files => "x-apple.systempreferences:com.apple.preference.security?Privacy_FilesAndFolders",
        Pane::LocalNetwork => "x-apple.systempreferences:com.apple.preference.security?Privacy_LocalNetwork",
    };
    let opened = NSURL::URLWithString(&NSString::from_str(at)).is_some_and(|url| NSWorkspace::sharedWorkspace().openURL(&url));
    if !opened {
        tracing::warn!("couldn't open {at}");
    }
}

/// Nowhere to go: nothing is refused this way elsewhere, so no button leads here.
#[cfg(not(target_os = "macos"))]
fn open(_: Pane) {}
