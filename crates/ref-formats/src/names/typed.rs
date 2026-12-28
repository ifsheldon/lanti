//! A list of names as a person reads and types it: `Ashish Vaswani; Noam Shazeer; et al.`

use super::{and_others, is_han, is_suffix, person, split};
use crate::bibtex::balanced;
use crate::bibtex_item::person as written;
use crate::item::Creator;
use crate::latex;

/// What stands for the names a list leaves out, BibTeX's `and others`.
const OTHERS: &str = "et al.";

/// The names of an `author` or `editor` value, as they read.
pub fn shown(latex_text: &str) -> String {
    let mut names: Vec<String> = split(latex_text).into_iter().map(|n| person(n).display()).collect();
    if and_others(latex_text) {
        names.push(OTHERS.to_string());
    }
    names.join("; ")
}

/// `was`, an `author` or `editor` value that a person read as [`shown`] has it, once they made that
/// text `now`. A name they left is as it was written; one they changed keeps its family name, of
/// several words perhaps, where that is still there. They may have typed a name with its family name
/// first (`Vaswani, Ashish`), and put `and`, commas or line ends between names.
pub fn retyped(was: &str, now: &str) -> String {
    let now = now.trim();
    if now == shown(was) {
        return was.to_string();
    }
    let mut old: Vec<(&str, String)> = split(was).into_iter().map(|n| (n, person(n).display())).collect();
    // A name with an `and` of its own (`Food and Agriculture Organization`): only semicolons are sure.
    let (names, others) = names(now, !old.iter().any(|(_, shown)| shown.contains(" and ")));
    if names.is_empty() {
        return String::new();
    }
    let left: Vec<Option<&str>> = names.iter().map(|n| old.iter().position(|(_, shown)| shown == n).map(|i| old.remove(i).0)).collect();
    let gone: Vec<Gone> = old.iter().map(|(n, _)| Gone::read(n)).collect();
    let mut out: Vec<String> = names.iter().zip(left).map(|(n, left)| left.map_or_else(|| name(n, &gone), str::to_string)).collect();
    if others {
        out.push("others".to_string());
    }
    out.join(" and ")
}

/// The names of a list as someone typed it, and whether it says that there are others. `and`: that word is
/// between names.
fn names(text: &str, and: bool) -> (Vec<String>, bool) {
    let (text, mut others) = without_others(text);
    let mut names: Vec<String> = text.split([';', '；', '、', '\n', '\r']).map(str::trim).filter(|n| !n.is_empty()).map(str::to_string).collect();
    if let [all] = names.as_slice() && and {
        // BibTeX's own way, or a sentence's: `Ashish Vaswani, Noam Shazeer, and Niki Parmar`.
        let several = between(all);
        if several.len() > 1 {
            names = several;
        }
    }
    names.retain(|n| {
        let more = without_others(n).0.is_empty();
        others |= more;
        !more
    });
    (names, others)
}

/// `text` without the words at its end that say there are other names, and whether it had them.
fn without_others(text: &str) -> (&str, bool) {
    let text = text.trim();
    let cut = |words: &str| {
        let at = text.len().checked_sub(words.len())?;
        let (before, end) = text.split_at_checked(at)?;
        let apart = words.starts_with('等') || before.is_empty() || before.ends_with(|c: char| c.is_whitespace() || ";；,，、".contains(c));
        (end.eq_ignore_ascii_case(words) && apart).then(|| before.trim_end_matches(|c: char| c.is_whitespace() || ";；,，、".contains(c)))
    };
    ["and others", "et al.", "et al", "others", "等人", "等"].into_iter().find_map(cut).map_or((text, false), |t| (t, true))
}

/// The names of a list without semicolons: at each `and`, and at the commas where what is between them
/// is whole names. One name, when it can't be told.
fn between(text: &str) -> Vec<String> {
    let whole = |n: &str| n.contains(char::is_whitespace) || n.contains([',', '，']) || n.chars().all(is_han);
    let with_and = text.replace(" & ", " and ");
    let at_and: Vec<&str> = split(&with_and);
    // `National Institute of Standards and Technology` has a word alone beside its `and`.
    let parts = if at_and.len() > 1 && (at_and.iter().all(|n| whole(n)) || !is_organisation(text)) { at_and } else { vec![text] };
    let mut out: Vec<String> = Vec::new();
    for part in parts {
        let mut names: Vec<String> = Vec::new();
        for piece in part.split([',', '，']).map(str::trim).filter(|p| !p.is_empty()) {
            match names.last_mut() {
                // `Martin Luther King, Jr.`
                Some(last) if is_suffix(piece) => last.extend([", ", piece]),
                _ => names.push(piece.to_string()),
            }
        }
        // A given name of one word, initials, or a family name that begins in small letters
        // (`van der Berg, Jan Willem`): one name, its family name first.
        let initials = |n: &str| n.split_whitespace().all(|w| w.ends_with('.') || w.chars().count() == 1);
        let all = names.iter().all(|n| n.chars().all(is_han) || n.contains(char::is_whitespace) && !initials(n) && !n.starts_with(char::is_lowercase));
        if all { out.append(&mut names) } else { out.push(part.trim().to_string()) }
    }
    out
}

/// Words that only organisations have in their names.
const ORGANISATIONS: &[&str] = &[
    "agency", "association", "bureau", "center", "centre", "co.", "collaboration", "commission", "committee", "company", "consortium", "corp.", "corporation", "council", "department", "foundation", "gmbh", "group", "inc", "inc.", "institut", "institute", "instituto", "international",
    "istituto", "lab", "laboratories", "laboratory", "labs", "llc", "ltd", "ltd.", "ministry", "national", "network", "office", "organisation", "organization", "programme", "project", "research", "society", "team", "universidad", "universidade", "università", "universität",
    "université", "university",
];

/// Whether `name` is an organisation's by its words, a small `of`, `for`, `the` and `and` among them.
fn is_organisation(name: &str) -> bool {
    name.split([' ', ',']).any(|w| matches!(w, "of" | "for" | "the" | "The" | "and" | "&") || ORGANISATIONS.contains(&w.to_lowercase().as_str()))
}

/// A name that was there and isn't any more.
struct Gone {
    /// With its `von`.
    family: String,
    given: String,
}

impl Gone {
    fn read(latex_text: &str) -> Self {
        let p = person(latex_text);
        Gone { family: if p.von.is_empty() { p.family } else { format!("{} {}", p.von, p.family) }, given: p.given }
    }
}

/// One name typed, as BibTeX has it: perhaps one of those `gone`, corrected.
fn name(typed: &str, gone: &[Gone]) -> String {
    // A comma in front of all of it says nothing.
    let typed = typed.trim_start_matches(|c: char| c.is_whitespace() || c == ',').split_whitespace().collect::<Vec<_>>().join(" ");
    // LaTeX typed on purpose: `{World Health Organization}`.
    if typed.contains(['{', '\\']) && balanced(&typed) {
        return latex::retyped("", &typed, false);
    }
    let one = |name: &str| written(&Creator::institution(Some(name.to_string()), ""));
    if typed.chars().all(is_han) {
        // Longer than any person's.
        return if typed.chars().count() > 4 { one(&typed) } else { latex::escape(&typed) };
    }
    let was_one = gone.iter().any(|g| g.given.is_empty() && g.family.split(' ').filter(|w| typed.split(' ').any(|t| t == *w)).count() > 1);
    // A comma after all of it: that is the whole family name.
    if let Some(name) = typed.strip_suffix(',').or_else(|| (was_one || is_organisation(&typed)).then_some(typed.as_str())) {
        return one(name);
    }
    let mut p = person(&latex::escape(&typed));
    if !typed.contains(',') {
        let kept = gone.iter().filter(|g| g.family.contains(' ')).find_map(|Gone { family, given }| {
            // `Gabriel García Márquez`: the end of it that was the family name, or all after the
            // given name that is still there.
            let rest = typed.strip_suffix(family.as_str()).and_then(|given| given.strip_suffix(' ')).map(|given| (given.to_string(), family.clone()));
            rest.or_else(|| typed.strip_prefix(given.as_str()).and_then(|f| f.strip_prefix(' ')).filter(|_| !given.is_empty()).map(|family| (given.clone(), family.to_string())))
        });
        if let Some((given, family)) = kept {
            p = super::Person { given, family, ..Default::default() };
        }
    }
    if p.given.is_empty() {
        return latex::escape(&typed);
    }
    let last = if p.von.is_empty() { p.family } else { format!("{} {}", p.von, p.family) };
    let first = if p.suffix.is_empty() { p.given } else { format!("{}, {}", p.given, p.suffix) };
    written(&Creator::person(Some(first), Some(last), ""))
}
