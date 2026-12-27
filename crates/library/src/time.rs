//! UTC timestamps as RFC 3339 text (`2026-12-20T10:00:00Z`), and the day one is on this computer.

use ref_formats::date::civil;
use std::time::{SystemTime, UNIX_EPOCH};

/// Now, in seconds since 1970.
pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

/// Now, to the second, in UTC.
pub fn now_utc() -> String {
    format_utc(now())
}

/// Seconds since 1970 as `YYYY-MM-DDTHH:MM:SSZ`.
pub fn format_utc(secs: i64) -> String {
    let (rem, (y, m, d)) = (secs.rem_euclid(86_400), civil(secs.div_euclid(86_400)));
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", rem / 3600, rem / 60 % 60, rem % 60)
}

/// The year, month and day on this computer's clock at `secs` since 1970, by its time zone as the
/// zone was then (summer time).
#[cfg(not(windows))]
pub(crate) fn local_day(secs: i64) -> Option<(u32, u32, u32)> {
    let d = jiff::tz::TimeZone::system().to_datetime(jiff::Timestamp::from_second(secs).ok()?).date();
    Some((u32::try_from(d.year()).ok()?, u32::try_from(d.month()).ok()?, u32::try_from(d.day()).ok()?))
}

#[cfg(windows)]
#[expect(unsafe_code, reason = "Windows' own rules for the zone are only a system call away")]
pub(crate) fn local_day(secs: i64) -> Option<(u32, u32, u32)> {
    use windows_sys::Win32::Foundation::SYSTEMTIME;
    use windows_sys::Win32::System::Time::SystemTimeToTzSpecificLocalTimeEx;
    let (rem, (y, m, d)) = (secs.rem_euclid(86_400), civil(secs.div_euclid(86_400)));
    let part = |n: i64| u16::try_from(n).ok();
    let utc = SYSTEMTIME { wYear: u16::try_from(y).ok()?, wMonth: u16::try_from(m).ok()?, wDayOfWeek: 0, wDay: u16::try_from(d).ok()?, wHour: part(rem / 3600)?, wMinute: part(rem / 60 % 60)?, wSecond: part(rem % 60)?, wMilliseconds: 0 };
    let mut local = utc;
    // SAFETY: a null zone means the current one; both times are valid for the call, which only
    // reads the first and fills the second.
    let ok = unsafe { SystemTimeToTzSpecificLocalTimeEx(std::ptr::null(), &utc, &mut local) };
    (ok != 0).then_some((u32::from(local.wYear), u32::from(local.wMonth), u32::from(local.wDay)))
}

/// An RFC 3339 date-time (`2026-12-20T10:00:00Z`, `2026-12-20 18:00:00.5+08:00`) as seconds
/// since 1970, a fraction of a second dropped. `None` for anything else, including a date-time
/// without an offset (TOML's local date-time) or a date alone: which instant they mean isn't known.
pub fn parse_utc(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    let num = |r: std::ops::Range<usize>| -> Option<i64> {
        let d = b.get(r)?;
        if d.iter().all(u8::is_ascii_digit) { std::str::from_utf8(d).ok()?.parse().ok() } else { None }
    };
    if b.len() < 20 || b[4] != b'-' || b[7] != b'-' || !matches!(b[10], b'T' | b't' | b' ') || b[13] != b':' || b[16] != b':' {
        return None;
    }
    let (y, m, d, hh, mm, ss) = (num(0..4)?, num(5..7)?, num(8..10)?, num(11..13)?, num(14..16)?, num(17..19)?);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) || hh > 23 || mm > 59 || ss > 60 {
        return None;
    }
    let mut i = 19;
    if b[i] == b'.' {
        i += 1;
        let start = i;
        while b.get(i).is_some_and(u8::is_ascii_digit) {
            i += 1;
        }
        if i == start {
            return None;
        }
    }
    let offset = match b.get(i..)? {
        [b'Z' | b'z'] => 0,
        [sign @ (b'+' | b'-'), _, _, b':', _, _] => {
            let o = num(i + 1..i + 3)? * 3600 + num(i + 4..i + 6)? * 60;
            if *sign == b'+' { o } else { -o }
        }
        _ => return None,
    };
    // Howard Hinnant's days_from_civil, the inverse of `format_utc`'s.
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some(days * 86_400 + hh * 3600 + mm * 60 + ss - offset)
}
