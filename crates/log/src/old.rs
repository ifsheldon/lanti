//! Log lines past their time, taken out of the files. A line starts with its time in UTC
//! (`2026-12-24T06:26:19.202965Z`), which sorts as text; one that doesn't (a panic's backtrace)
//! goes with the line over it.

use std::io::{BufRead, BufReader, BufWriter, Write};
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The length of a time's day, `2026-12-24`.
pub const DAY: usize = 10;

/// Today, as a line's time starts.
pub fn today() -> String {
    day(SystemTime::now())
}

/// `t`'s day in UTC (days to a date: Howard Hinnant's `civil_from_days`).
fn day(t: SystemTime) -> String {
    let z = t.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() / 86_400) + 719_468;
    let (era, doe) = (z / 146_097, z % 146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    format!("{:04}-{m:02}-{:02}", yoe + era * 400 + u64::from(m <= 2), doy - (153 * mp + 2) / 5 + 1)
}

/// The time at the start of `line`, to the second.
fn time(line: &[u8]) -> Option<&[u8]> {
    let t = line.get(..DAY + 9)?;
    let shaped = t.iter().enumerate().all(|(i, b)| match i {
        4 | 7 => *b == b'-',
        DAY => *b == b'T',
        13 | 16 => *b == b':',
        _ => b.is_ascii_digit(),
    });
    shaped.then_some(t)
}

/// Every log in `dir` without its lines older than `days` days. A file is rewritten once its first
/// line is from an earlier day than any it keeps, so at most once a day: the CLI logs its failures,
/// and a script's thousand failures mustn't each rewrite the file. A line stays up to a day longer
/// for it.
pub fn clear(dir: &Path, days: u32) {
    let since = Duration::from_secs(u64::from(days) * 86_400);
    let Some(from) = SystemTime::now().checked_sub(since) else { return };
    let secs = from.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() % 86_400);
    let from = format!("{}T{:02}:{:02}:{:02}", day(from), secs / 3600, secs / 60 % 60, secs % 60);
    // One process at a time: two would each put its own copy in the other's place. Waited for, so that
    // the caller opens its file after that and not before. Without locks here (some network disks) it
    // goes on.
    let lock = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(dir.join("clear.lock"));
    let _held = lock.as_ref().is_ok_and(|f| f.lock().is_ok());
    let Ok(files) = std::fs::read_dir(dir) else { return };
    for f in files.flatten().map(|f| f.path()).filter(|p| p.extension().is_some_and(|e| e == "log")) {
        if let Err(e) = clear_file(&f, from.as_bytes()) {
            eprintln!("can't take old lines out of {}: {e}", f.display());
        }
    }
}

/// `path` without its lines before `from`, through a new file. Another process that has the old one
/// open opens the new one before its first line of the day (`file::run`).
fn clear_file(path: &Path, from: &[u8]) -> std::io::Result<()> {
    let mut old = BufReader::with_capacity(64 << 10, std::fs::File::open(path)?);
    let mut line = Vec::new();
    old.read_until(b'\n', &mut line)?;
    // Not a log of ours, or nothing in it is old enough.
    if time(&line).is_none_or(|t| t[..DAY] >= from[..DAY]) {
        return Ok(());
    }
    let new = path.with_extension(format!("{}.tmp", std::process::id()));
    let done = (|| {
        let mut o = std::fs::OpenOptions::new();
        o.create(true).write(true).truncate(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
        let mut out = BufWriter::with_capacity(64 << 10, o.open(&new)?);
        // They are in order: from the first one kept, the rest is copied as it is.
        while !line.is_empty() {
            if time(&line).is_some_and(|t| t >= from) {
                out.write_all(&line)?;
                std::io::copy(&mut old, &mut out)?;
                break;
            }
            line.clear();
            old.read_until(b'\n', &mut line)?;
        }
        out.flush()?;
        // Windows replaces no file that is open here.
        drop(old);
        if out.get_ref().metadata()?.len() == 0 {
            std::fs::remove_file(&new)?;
            return std::fs::remove_file(path);
        }
        drop(out);
        std::fs::rename(&new, path)
    })();
    if done.is_err() {
        let _ = std::fs::remove_file(&new);
    }
    done
}
