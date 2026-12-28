//! `van der`, `de la`: which words of a name are particles (`CSL.parseParticles`).

use crate::item::Person;

fn small(s: &str) -> bool {
    let skip = |c: char| matches!(c, '-' | '\'' | '\u{2bb}' | '\u{2019}') || c.is_whitespace();
    s.chars().find(|c| !skip(*c)).is_some_and(|c| c.to_uppercase().ne([c]))
}

/// Where the first word of a family name ends: at a space, or after an apostrophe or hyphen in it.
fn first_word(s: &str) -> Option<usize> {
    let word = s.find(' ').unwrap_or(s.len());
    if word == 0 {
        return None;
    }
    let after = |i: usize| s.get(i..).map(|r| i + r.len() - r.trim_start_matches(' ').len()).filter(|i| *i < s.len());
    if word < s.len() && let Some(end) = after(word) {
        return Some(end);
    }
    let w = s.get(..word)?;
    w.char_indices().rev().filter(|(i, c)| *i > 0 && matches!(c, '-' | '\'' | '\u{2bb}' | '\u{2019}')).find_map(|(i, c)| after(i + c.len_utf8()))
}

/// Takes the particles out of a name that has a family and a given name.
pub fn parse(p: &mut Person) {
    let mut at = 0;
    while let Some(rest) = p.family.get(at..)
        && let Some(end) = first_word(rest)
        && rest.get(..end).is_some_and(small)
    {
        at += end;
    }
    let family = p.family.split_off(at);
    let particle = std::mem::replace(&mut p.family, family);
    let trimmed = particle.trim();
    if !trimmed.is_empty() {
        trimmed.clone_into(&mut p.non_dropping);
        if particle.ends_with(' ') && trimmed.ends_with(['\'', '\u{2019}']) {
            p.non_dropping.push(' ');
        }
    }
    if p.suffix.is_empty() && let Some(comma) = p.given.find(',') {
        let after = p.given.get(comma + 1..).unwrap_or_default();
        let suffix = after.trim_start_matches('!');
        let marks = after.len() - suffix.len();
        let suffix = suffix.trim_start().to_owned();
        if suffix.replace('.', "") == "et al" && p.dropping.is_empty() {
            p.dropping = suffix;
        } else {
            p.comma_suffix |= marks == 1;
            p.suffix = suffix;
        }
        p.given.truncate(comma);
        p.given.truncate(p.given.trim_end().len());
    }
    let mut end = p.given.len();
    while let Some(rest) = p.given.get(..end)
        && let Some(space) = rest.rfind(' ')
        && space + 1 < rest.len()
        && rest.get(space..).is_some_and(small)
        && let Some(before) = rest.get(..space).map(|r| r.trim_end_matches(' ').len()).filter(|n| *n > 0)
    {
        end = before;
    }
    let dropping = p.given.split_off(end);
    if !dropping.trim().is_empty() {
        dropping.trim().clone_into(&mut p.dropping);
    }
}
