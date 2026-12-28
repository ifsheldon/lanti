//! What Settings ▸ General has of the library's, each part with the work behind it.

pub mod cli_and_skill;
#[cfg_attr(not(feature = "fs"), path = "../../off/library_default_files.rs")]
pub mod default_files;
pub mod network;

use super::{citing, first_run, without};
use crate::app::App;
use crate::settings::section;
use reader_i18n::t;
use rune::{El, col};
use rune_kit::Kit;

/// The Library section, citing, the command line and the agents' skill, and what may use the network.
pub fn general(s: &App, k: &Kit) -> El {
    let citations = section(k, "citations", Some(t::library_cite_settings()), citing::setting(s, k).into_iter().chain([without::setting_row(k)]).collect());
    col().w_full().gap(24.0).child(first_run::settings(s, k)).child(citations).child(cli_and_skill::settings(k)).child(network::settings(k))
}
