//! Regular expressions written in the source, compiled once.

use regex::Regex;
use std::sync::OnceLock;

/// `pat` compiled once into `cell`. It is a constant in the source, never input, so one that doesn't
/// compile is a bug there, found the first time its code runs.
#[expect(clippy::expect_used, reason = "the pattern is a constant in the source, not input: failing to compile is a bug there")]
pub(crate) fn re(cell: &'static OnceLock<Regex>, pat: &str) -> &'static Regex {
    cell.get_or_init(|| Regex::new(pat).expect("a valid pattern"))
}
