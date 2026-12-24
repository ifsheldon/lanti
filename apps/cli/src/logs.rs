//! How long the log keeps its lines: the app's setting (`logs.keep-days` in its settings file), for
//! `cli.log` lies beside the app's own.

use crate::brand;

/// The days set there, asked on the log's thread and only by a run that has something to log. A file
/// that isn't there or doesn't read says nothing: the default holds, as in the app.
pub fn keep_days() -> Option<u32> {
    let file = lanti_library::dirs::app_config_dir(brand::BUNDLE_ID)?.join("settings.toml");
    let doc = std::fs::read_to_string(file).ok()?.parse::<toml_edit::DocumentMut>().ok()?;
    doc.get("logs")?.get("keep-days")?.as_integer().map(|n| n.clamp(1, 3650) as u32)
}
