//! Regular expressions written in the source, compiled once: this crate's, and the library's, which
//! this is public for.

use regex::Regex;
use std::sync::OnceLock;

/// A pattern compiled. It is a constant in the source, never input, so one that doesn't compile
/// is a bug there, found the first time its code runs (every pattern's code is on a path the tests
/// take).
#[expect(clippy::expect_used, reason = "the pattern is a constant in the source, not input: failing to compile is a bug there")]
pub fn compile(pat: &str) -> Regex {
    Regex::new(pat).expect("a valid pattern")
}

/// [`compile`]d once into `cell`.
pub fn re(cell: &'static OnceLock<Regex>, pat: &str) -> &'static Regex {
    cell.get_or_init(|| compile(pat))
}
