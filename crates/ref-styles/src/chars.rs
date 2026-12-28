//! Characters as JavaScript's patterns see them: citeproc-js decides by them where a space goes and
//! what a word is.

/// `\s` of a JavaScript pattern.
pub fn space(c: char) -> bool {
    matches!(c, '\t'..='\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}')
}

/// The length JavaScript gives it.
pub fn len(s: &str) -> usize {
    if s.is_ascii() { s.len() } else { s.chars().map(char::len_utf16).sum() }
}

/// A letter of an alphabet whose words are set apart by spaces and slanted for emphasis
/// (`ROMANESQUE` without its digits).
pub fn alphabetic(c: char) -> bool {
    matches!(c, 'a'..='z' | 'A'..='Z'
        | '\u{e01}'..='\u{e5b}' | '\u{c0}'..='\u{17f}' | '\u{370}'..='\u{3ff}' | '\u{400}'..='\u{52f}'
        | '\u{590}'..='\u{5d4}' | '\u{5d6}'..='\u{5ff}' | '\u{1f00}'..='\u{1fff}' | '\u{600}'..='\u{6ff}'
        | '\u{200c}'..='\u{200e}' | '\u{218}'..='\u{21b}' | '\u{202a}'..='\u{202e}')
}

/// `ROMANESQUE_REGEXP`'s class.
pub fn romanesque(c: char) -> bool {
    alphabetic(c) || c.is_ascii_digit() || c == '-'
}

/// Whether what follows a term is set apart from it by a space.
pub fn starts_romanesque(s: &str) -> bool {
    s.chars().next().is_some_and(|c| c == '&' || alphabetic(c))
}

pub fn ends_romanesque(s: &str) -> bool {
    s.chars().next_back().is_some_and(|c| matches!(c, '.' | ';' | ':' | '&') || alphabetic(c))
}

/// Punctuation that two pieces next to each other may both bring.
pub fn punct(c: char) -> bool {
    matches!(c, '!' | '?' | '.' | ':' | ',' | ';')
}

/// Without its first character.
pub fn rest(s: &str) -> &str {
    let mut c = s.chars();
    c.next();
    c.as_str()
}

/// JavaScript's `trim`.
pub fn trim(s: &str) -> &str {
    s.trim_matches(space)
}

/// The first whole number in it, as `parseInt` reads one.
pub fn parse_int(s: &str) -> Option<i64> {
    let s = s.trim_start_matches(space);
    let (neg, digits) = match s.strip_prefix('-') {
        Some(d) => (true, d),
        None => (false, s.trim_prefix('+')),
    };
    let end = digits.find(|c: char| !c.is_ascii_digit()).unwrap_or(digits.len());
    let n: i64 = digits.get(..end)?.parse().ok()?;
    Some(if neg { -n } else { n })
}
