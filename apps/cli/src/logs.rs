//! How long the log keeps its lines: the app's setting (`logs.keep-days` in its settings file), for
//! `cli.log` lies beside the app's own.

/// The days set there, asked on the log's thread and only by a run that has something to log. Without
/// the file or the setting the default holds. A file that doesn't read keeps the most, as in the app:
/// lines taken out by mistake don't come back.
pub fn keep_days() -> Option<u32> {
    let text = match std::fs::read_to_string(crate::cmd::library::paths::settings()?) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
        Err(_) => return Some(reader_log::MOST_DAYS),
    };
    let Ok(doc) = text.parse::<toml_edit::DocumentMut>() else { return Some(reader_log::MOST_DAYS) };
    doc.get("logs")?.get("keep-days")?.as_integer().map(reader_log::days)
}
