//! A title and its subtitle (`CSL.TITLE_SPLIT`, `extractTitleAndSubtitle`).

use std::sync::LazyLock;

use regex::Regex;

use crate::case::ends_in_letter;
use crate::chars;
use crate::item::Item;

static SPLIT: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"\.\s+|!\s+|\?\s+|\s*::*\s+|\s*—\s*|\s+-\s+|\s*---*\s*").ok());

/// Words that are written with a full stop and hardly ever end a sentence.
const SHORT: &[&str] = &[
    "al", "approx", "ca", "cf", "ch", "dr", "ed", "eds", "esp", "etc", "fig", "figs", "incl", "mr", "mrs", "ms", "prof", "resp", "sp", "spp", "ssp", "st", "subsp", "var", "viz", "vol", "vols", "vs",
];

/// It ends in a word cut short, whose full stop isn't an end: `vs.`
fn cut_short(s: &str) -> bool {
    let word = s.rsplit(|c: char| !c.is_alphabetic()).next().unwrap_or_default().to_lowercase();
    SHORT.contains(&word.as_str())
}

/// The title in pieces, what joins them between; a capital before a joint, as in `J. Doe`, isn't an end,
/// nor is a letter by itself or a word cut short before a small one: `e. coli`, `vs. placebo`.
pub fn split(title: &str) -> Vec<String> {
    let Some(p) = SPLIT.as_ref() else { return vec![title.to_owned()] };
    let mut parts: Vec<&str> = Vec::new();
    let mut joints: Vec<&str> = Vec::new();
    let mut at = 0;
    for m in p.find_iter(title) {
        parts.push(title.get(at..m.start()).unwrap_or_default());
        joints.push(m.as_str());
        at = m.end();
    }
    parts.push(title.get(at..).unwrap_or_default());
    let mut out: Vec<String> = Vec::new();
    for (i, part) in parts.iter().enumerate() {
        let part = if i < joints.len() { part.trim() } else { part };
        let capital = |s: &str| s.chars().next_back().is_some_and(|c| c.to_lowercase().ne([c]));
        // What went before ended in a capital: it goes on.
        if let Some(j) = i.checked_sub(1).and_then(|i| joints.get(i)) {
            let short = |p: &str| j.starts_with('.') && (ends_in_letter(p) || cut_short(p)) && part.starts_with(char::is_lowercase);
            if parts.get(i - 1).is_some_and(|p| capital(p.trim()) || short(p.trim())) {
                if let Some(l) = out.last_mut() {
                    l.push_str(j);
                    l.push_str(part);
                    continue;
                }
            } else {
                out.push((*j).to_owned());
            }
        }
        out.push(part.to_owned());
    }
    out
}

/// What joins a title and its subtitle in print.
fn joint(s: &str, narrow: &str) -> String {
    if s.contains(['-', '—']) {
        "—".to_owned()
    } else if s.contains(':') {
        format!("{narrow}: ")
    } else {
        s.to_owned()
    }
}

/// Finds an entry's subtitle; a short title says where the title ends.
pub fn find(item: &mut Item, french: bool) {
    let Some(title) = item.text("title").map(str::to_owned) else { return };
    let narrow = if french { "\u{202f}" } else { "" };
    let short = item.text("title-short").unwrap_or_default().to_owned();
    let mut parts = [title.clone(), String::new(), String::new()];
    if short.is_empty() || short.to_lowercase() != title.to_lowercase() {
        let mut found = None;
        if !short.is_empty() {
            let n = chars::len(short.trim_end_matches(['?', '!']));
            let at = title.char_indices().nth(n).map_or(title.len(), |(i, _)| i);
            let tail = title.get(at..).unwrap_or_default();
            let marks = tail.trim_start_matches(['?', '!']);
            let top = if marks.is_empty() { title.trim() } else { title.get(..title.len() - marks.len()).unwrap_or_default().trim() };
            if top.to_lowercase() == short.to_lowercase() && let Some(m) = SPLIT.as_ref().and_then(|p| p.find(tail)).filter(|m| m.start() == 0) {
                let j = m.as_str().trim_start_matches(['?', '!']);
                found = Some([top.to_owned(), j.to_owned(), tail.get(m.end()..).unwrap_or_default().to_owned()]);
                item.set("title-short", top.to_owned());
            }
        }
        if found.is_none() && let Ok(p) = <[String; 3]>::try_from(split(&title)) {
            found = Some(p);
        }
        if let Some(p) = found {
            parts = p;
        }
    }
    let [main, sub, _] = &mut parts;
    if sub.contains(['?', '!']) {
        main.push_str(narrow);
        main.push_str(sub.trim());
        *sub = sub.get(sub.trim_end().len()..).unwrap_or_default().to_owned();
    }
    *sub = joint(sub, narrow);
    item.split = Some(parts);
}

/// A title whose parts all begin with a capital.
pub fn capitals(title: &str, french: bool, up: impl Fn(&str) -> String) -> String {
    let narrow = if french { "\u{202f}" } else { "" };
    let mut out = String::new();
    for (i, p) in split(title).iter().enumerate() {
        if i % 2 == 0 {
            out.push_str(&up(p));
        } else if p.contains(['-', '—']) {
            out.push('—');
        } else if let Some(at) = [": ", "? ", "! "].iter().find_map(|m| p.find(m)) {
            out.push_str(narrow);
            out.push_str(p.get(at..at + 2).unwrap_or_default());
        } else {
            out.push_str(p);
        }
    }
    out
}
