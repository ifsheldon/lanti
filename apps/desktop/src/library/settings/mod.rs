//! What Settings ▸ General has of the library's, each part with the work behind it.

pub mod cli_and_skill;
#[cfg_attr(not(feature = "fs"), path = "../../off/library_default_files.rs")]
pub mod default_files;
pub mod network;
