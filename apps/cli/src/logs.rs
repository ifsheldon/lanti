//! How long the log keeps its lines: the app's setting (`logs.keep-days` in its settings file), for
//! `cli.log` lies beside the app's own.

use crate::brand;

/// The most days that can be set.
const MOST: u32 = 3650;

/// The days set there, asked on the log's thread and only by a run that has something to log. Without
/// the file or the setting the default holds. A file that doesn't read keeps the most, as in the app:
/// lines taken out by mistake don't come back.
pub fn keep_days() -> Option<u32> {
    let file = lanti_library::dirs::app_config_dir(brand::BUNDLE_ID)?.join("settings.toml");
    let text = match std::fs::read_to_string(file) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
        Err(_) => return Some(MOST),
    };
    let Ok(doc) = text.parse::<toml_edit::DocumentMut>() else { return Some(MOST) };
    doc.get("logs")?.get("keep-days")?.as_integer().map(|n| n.clamp(1, MOST.into()) as u32)
}
