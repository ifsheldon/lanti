//! Regular expressions written in this crate's source, compiled once.

use regex::Regex;
use std::sync::OnceLock;

/// A pattern of this crate's own, compiled. It is a constant here, never input, so one that
/// doesn't compile is a bug in this crate, found the first time its code runs (every pattern's
/// code is on a path the tests take).
#[expect(clippy::expect_used, reason = "the pattern is a constant of this crate, not input: failing to compile is a bug here")]
pub(crate) fn compile(pat: &str) -> Regex {
    Regex::new(pat).expect("a valid pattern")
}

/// [`compile`]d once into `cell`.
pub(crate) fn re(cell: &'static OnceLock<Regex>, pat: &str) -> &'static Regex {
    cell.get_or_init(|| compile(pat))
}
