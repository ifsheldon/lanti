//! What Settings ▸ General has of the library's, each part with the work behind it.

pub mod cli_and_skill;
#[cfg_attr(not(feature = "fs"), path = "../../off/library_default_files.rs")]
pub mod default_files;
pub mod network;

use super::{citing, first_run};
use crate::app::App;
use rune::{El, col};
use rune_kit::Kit;

/// The Library section, the command line and the agents' skill, and what may use the network.
pub fn general(s: &App, k: &Kit) -> El {
    col().w_full().gap(24.0).child(first_run::settings(s, k)).children(citing::setting(s, k)).child(cli_and_skill::settings(k)).child(network::settings(k))
}
