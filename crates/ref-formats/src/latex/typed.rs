//! A value that was shown as plain text ([`clean`]) and typed over, as LaTeX again. Whoever typed it
//! need know nothing of LaTeX: what they left is as it was written, its commands, its math and its
//! braces; what they typed is escaped, its capitals in braces where a style could make them small.
//! LaTeX they did type, or pasted from a `.bib` file, stays LaTeX.

use super::{Kind, accent_mark, clean, clean_group, command, command_name, escape, escape_at, letter, mark, math_end, nfc, symbol};
use crate::bibtex::balanced;
use crate::names::is_han;
use crate::text::{collapse_ws, in_common};
use std::ops::Range;
use unicode_normalization::char::is_combining_mark;

/// `was`, LaTeX that a person read as [`clean`] has it, once they made that text `now`. `capitals`:
/// the words they typed keep theirs whatever a style does with the rest (a title's), as Zotero's
/// export has it. Braces in what they typed say so themselves, and then no others are added.
pub fn retyped(was: &str, now: &str, capitals: bool) -> String {
    let now = nfc(collapse_ws(now));
    if clean(was) == now {
        return was.to_string();
    }
    let typed = Typed::read(&now);
    let afresh = || {
        let all = 0..typed.words.len();
        let keep = if !capitals || typed.has_braces(&all) { Keep::None } else { Keep::All };
        Some(typed.latex(all, keep)).filter(|s| balanced(s))
    };
    Shown::read(was).and_then(|s| s.over(&typed, capitals)).or_else(afresh).unwrap_or_else(|| escape(&now))
}

/// What some LaTeX shows, its blanks at the ends too.
fn prose(c: &[char]) -> String {
    let mut out = String::new();
    clean_group(c, &mut 0, &mut out, Kind::Prose, false, 0);
    out
}

/// `text` in its words and, each by itself, the characters between them. A script that has no blanks
/// between its words is taken a character at a time.
fn words(text: &str) -> Vec<&str> {
    let in_word = |c: char| is_combining_mark(c) || c.is_alphanumeric() && !is_han(c) && !('\u{3040}'..='\u{30ff}').contains(&c);
    let (mut out, mut rest) = (Vec::new(), text);
    while let Some(first) = rest.chars().next() {
        let end = if in_word(first) { rest.find(|c| !in_word(c)).unwrap_or(rest.len()) } else { first.len_utf8() };
        let (word, after) = rest.split_at(end);
        out.push(word);
        rest = after;
    }
    out
}

/// Which of the words typed go in braces.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Keep {
    None,
    /// Those with a capital further in, which no style can make small rightly (`mRNA`, `GPUs`).
    Further,
    /// Every one with a capital, but for the value's first where only its first letter is one.
    All,
}

/// `s`, escaped, with braces around those of its words that `keep` says. `first`: a value begins with it.
fn kept(s: &str, keep: Keep, first: bool) -> String {
    if keep == Keep::None {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    for (i, w) in words(s).into_iter().enumerate() {
        let further = w.chars().skip(1).any(char::is_uppercase);
        let begins = keep == Keep::All && !(first && i == 0) && w.starts_with(char::is_uppercase);
        if further || begins {
            out.extend(["{", w, "}"]);
        } else {
            out.push_str(w);
        }
    }
    out
}

/// What a person typed.
struct Typed {
    c: Vec<char>,
    /// Each word and where in `c` it is.
    words: Vec<(String, Range<usize>)>,
    /// Where it is LaTeX already, in order.
    latex: Vec<Range<usize>>,
    /// Where of these are braces that a person put around words.
    braces: Vec<usize>,
}

impl Typed {
    fn read(text: &str) -> Typed {
        let c: Vec<char> = text.chars().collect();
        let (mut latex, mut braces) = (Vec::new(), Vec::new());
        // The braces open at `i`, and whether each has a command's argument in it.
        let mut open: Vec<(usize, bool)> = Vec::new();
        let mut i = 0;
        let mut argument = false;
        while i < c.len() {
            let of_command = std::mem::take(&mut argument);
            let end = match c[i] {
                '\\' => known(&c, i),
                '$' => math(&c, i),
                _ => None,
            };
            if let Some(end) = end {
                argument = c[i] == '\\' && c.get(end) == Some(&'{');
                latex.push(i..end);
                i = end;
                continue;
            }
            match c[i] {
                '{' => open.push((i, of_command)),
                '}' => {
                    if let Some((from, of_command)) = open.pop()
                        && (of_command || is_group(&c[from + 1..i]))
                    {
                        latex.extend([from..from + 1, i..i + 1]);
                        if !of_command {
                            braces.push(from);
                        }
                    }
                }
                _ => {}
            }
            i += 1;
        }
        latex.sort_by_key(|r| r.start);
        let mut at = 0;
        let words = words(text)
            .into_iter()
            .map(|w| {
                let from = at;
                at += w.chars().count();
                (w.to_string(), from..at)
            })
            .collect();
        Typed { c, words, latex, braces }
    }

    /// Where these words are.
    fn place(&self, words: &Range<usize>) -> Range<usize> {
        let of = |i: usize| self.words.get(i).map(|w| &w.1);
        match (of(words.start), words.end.checked_sub(1).and_then(of)) {
            (Some(a), Some(b)) if !words.is_empty() => a.start..b.end,
            _ => 0..0,
        }
    }

    fn has_braces(&self, words: &Range<usize>) -> bool {
        let place = self.place(words);
        self.braces.iter().any(|b| place.contains(b))
    }

    /// These words as LaTeX. What is LaTeX already and only in part among them is text.
    fn latex(&self, words: Range<usize>, keep: Keep) -> String {
        let place = self.place(&words);
        let (mut out, mut at) = (String::new(), place.start);
        let text = |range: Range<usize>| {
            let first = range.start == 0;
            kept(&escape(&self.c[range].iter().collect::<String>()), keep, first)
        };
        for r in self.latex.iter().filter(|r| place.start <= r.start && r.end <= place.end) {
            out.push_str(&text(at..r.start));
            out.extend(&self.c[r.clone()]);
            at = r.end;
        }
        out.push_str(&text(at..place.end));
        out
    }
}

/// The end of the LaTeX the backslash at `i` begins, when it is some that is known: an accent, a
/// letter, an escaped character, a symbol, or a command that sets what is in the braces after it.
fn known(c: &[char], i: usize) -> Option<usize> {
    if let Some((_, end)) = escape_at(c, i) {
        return Some(end);
    }
    let mut end = i + 1;
    let (name, word) = command_name(c, &mut end);
    if !word {
        return matches!(name.as_str(), "&" | "%" | "$" | "#" | "_" | "{" | "}").then_some(end);
    }
    if symbol(&name).is_some() {
        return Some(if c.get(end) == Some(&'{') && c.get(end + 1) == Some(&'}') { end + 2 } else { end });
    }
    let sets = mark::of(&name).is_some() || matches!(name.as_str(), "url" | "href" | "enquote" | "mkbibquote" | "textrm" | "textsf" | "texttt" | "ensuremath");
    (sets && c.get(end) == Some(&'{')).then_some(end)
}

/// The end of the math that begins at `i`, by Pandoc's rule, which leaves `$5 and $10` alone: no blank
/// just inside either dollar, and no digit after the last.
fn math(c: &[char], i: usize) -> Option<usize> {
    let end = math_end(c, i + 1)?;
    let inside = c.get(i + 1..end)?;
    let sound = inside.first().is_some_and(|f| !f.is_whitespace()) && inside.last().is_some_and(|l| !l.is_whitespace()) && !c.get(end + 1).is_some_and(char::is_ascii_digit);
    (sound && balanced(&inside.iter().collect::<String>())).then_some(end + 1)
}

/// Whether braces around `c` are LaTeX's, not the text's own, as in `{0,1}-matrices`.
fn is_group(c: &[char]) -> bool {
    c.iter().any(|c| c.is_uppercase() || *c == '\\') || c.split(|c| !c.is_alphabetic()).any(|w| w.len() > 2)
}

/// A piece of a value: what it shows, and where that is written.
struct Piece {
    text: String,
    at: Range<usize>,
}

/// Braces in a value and the pieces in them.
struct Group {
    at: Range<usize>,
    pieces: Range<usize>,
    /// They are a command's (`\emph{…}`), which does more than keep capitals.
    command: bool,
}

/// A word a value shows, and the pieces it is made of.
struct Word {
    text: String,
    pieces: Range<usize>,
}

/// A value, and how what it shows is written.
struct Shown {
    c: Vec<char>,
    pieces: Vec<Piece>,
    /// The outer before those in them.
    groups: Vec<Group>,
    words: Vec<Word>,
}

/// More braces than this no value has that a person wrote.
const MOST_GROUPS: usize = 2000;

impl Shown {
    /// `None` when the pieces don't add up to what the value shows: it is then written anew.
    fn read(latex: &str) -> Option<Shown> {
        let c: Vec<char> = latex.chars().collect();
        let mut out = Shown { pieces: Vec::new(), groups: Vec::new(), words: Vec::new(), c: Vec::new() };
        let mut open: Vec<usize> = Vec::new();
        let mut i = 0;
        while i < c.len() {
            let from = i;
            let group = |command: bool| Group { at: from..c.len(), pieces: 0..0, command };
            let begins = match c[i] {
                '{' if letter_end(&c, i).is_none() => {
                    i += 1;
                    Some(group(false))
                }
                '\\' => argument_of(&c, i).map(|start| {
                    i = start;
                    group(true)
                }),
                _ => None,
            };
            if let Some(mut g) = begins {
                if out.groups.len() == MOST_GROUPS {
                    return None;
                }
                g.pieces = out.pieces.len()..out.pieces.len();
                open.push(out.groups.len());
                out.groups.push(g);
                continue;
            }
            i = match c[i] {
                '}' => {
                    if let Some(g) = open.pop().and_then(|g| out.groups.get_mut(g)) {
                        g.at.end = i + 1;
                        g.pieces.end = out.pieces.len();
                    }
                    i += 1;
                    continue;
                }
                '{' => letter_end(&c, i)?,
                '\\' => {
                    let mut end = i + 1;
                    command(&c, &mut end, &mut String::new(), Kind::Prose, 0);
                    end
                }
                '$' => math_end(&c, i + 1).map_or(i + 1, |end| end + 1),
                '-' => i + c[i..].iter().take(3).take_while(|c| **c == '-').count(),
                quote @ ('`' | '\'') if c.get(i + 1) == Some(&quote) => i + 2,
                _ => i + 1,
            };
            out.push(&prose(&c[from..i]), from..i);
        }
        while let Some(last) = out.pieces.last_mut().filter(|p| p.text.ends_with(' ')) {
            last.text.pop();
            if last.text.is_empty() {
                out.pieces.pop();
            }
        }
        let all = out.pieces.len();
        for g in &mut out.groups {
            g.pieces = g.pieces.start.min(all)..g.pieces.end.min(all);
        }
        out.c = c;
        out.take_words().filter(|text| *text == clean(latex)).map(|_| out)
    }

    fn push(&mut self, text: &str, at: Range<usize>) {
        let blank = |c: char| c.is_whitespace();
        let mut one = collapse_ws(text);
        if text.starts_with(blank) && !self.pieces.last().is_none_or(|p| p.text.ends_with(' ')) {
            one.insert(0, ' ');
        }
        if text.ends_with(blank) && !one.is_empty() && !one.ends_with(' ') {
            one.push(' ');
        }
        match self.pieces.last_mut() {
            _ if one.is_empty() => {}
            Some(last) if one.starts_with(is_combining_mark) => {
                last.text = nfc(format!("{}{one}", last.text));
                last.at.end = at.end;
            }
            _ => self.pieces.push(Piece { text: nfc(one), at }),
        }
    }

    /// The text the pieces make, its words taken down.
    fn take_words(&mut self) -> Option<String> {
        let mut starts = Vec::with_capacity(self.pieces.len());
        let mut text = String::new();
        for p in &self.pieces {
            starts.push(text.len());
            text.push_str(&p.text);
        }
        let mut at = 0;
        for w in words(&text) {
            let end = at + w.len();
            let first = starts.partition_point(|s| *s <= at).checked_sub(1)?;
            self.words.push(Word { text: w.to_string(), pieces: first..starts.partition_point(|s| *s < end) });
            at = end;
        }
        Some(text)
    }

    /// Whether the word at `i` is in braces.
    fn in_braces(&self, i: usize) -> bool {
        self.words.get(i).is_some_and(|w| self.groups.iter().any(|g| contains(&g.pieces, &w.pieces)))
    }

    /// The value with what was typed in the place of what it was typed over. `None` when that doesn't
    /// come to what was typed: LaTeX typed across what stayed.
    fn over(&self, typed: &Typed, capitals: bool) -> Option<String> {
        let old: Vec<&str> = self.words.iter().map(|w| w.text.as_str()).collect();
        let new: Vec<&str> = typed.words.iter().map(|w| w.0.as_str()).collect();
        let mut stay = matching(&old, &new);
        // Words that only begin with a capital, and that a style may make small: a title from a page
        // that has every word so. One typed among them is as they are.
        let begins = |w: &str| w.starts_with(char::is_uppercase) && w.chars().count() > 1 && !w.chars().skip(1).any(char::is_uppercase);
        let named = old.iter().enumerate().skip(1).filter(|(_, w)| begins(w)).map(|(i, _)| self.in_braces(i));
        let (kept_ones, free) = named.fold((0, 0), |(a, b), braced| if braced { (a + 1, b) } else { (a, b + 1) });
        let mut keep = match () {
            () if !capitals => Keep::None,
            () if free > 0 && kept_ones == 0 => Keep::Further,
            () => Keep::All,
        };
        // The first word needs no braces while it is the first.
        if keep == Keep::All && let Some(first) = stay.first_mut() && first.is_some_and(|to| to > 0) && old.first().is_some_and(|w| w.starts_with(char::is_uppercase)) && !self.in_braces(0) {
            *first = None;
        }
        // What isn't whole by itself, of a word, of a command or of braces, is typed anew too.
        let changes = loop {
            let changes = changes(&stay, new.len());
            match changes.iter().find_map(|(old, _)| self.whole(old)) {
                Some(more) => stay.get_mut(more)?.fill(None),
                None => break changes,
            }
        };
        if changes.iter().any(|(_, new)| typed.has_braces(new)) {
            keep = Keep::None;
        }
        let (mut out, mut shows, mut at, mut word) = (String::new(), String::new(), 0, 0);
        for (old, new) in changes {
            let (place, braced) = self.place(&old, new.is_empty());
            let one = typed.latex(new, if braced { Keep::None } else { keep });
            out.extend(self.c.get(at..place.start)?);
            out.push_str(&one);
            self.words.get(word..old.start)?.iter().for_each(|w| shows.push_str(&w.text));
            shows.push_str(&prose(&one.chars().collect::<Vec<_>>()));
            (at, word) = (place.end, old.end);
        }
        out.extend(self.c.get(at..)?);
        self.words.get(word..)?.iter().for_each(|w| shows.push_str(&w.text));
        (balanced(&out) && clean(&out) == nfc(collapse_ws(&shows))).then_some(out)
    }

    /// The words to change with those at `old`, when these can't be by themselves: they are only a part
    /// of what a command gives, or of what some braces have in them and of what is outside.
    fn whole(&self, old: &Range<usize>) -> Option<Range<usize>> {
        let over = |p: &Range<usize>| {
            let from = self.words.partition_point(|w| w.pieces.end <= p.start);
            from..self.words.partition_point(|w| w.pieces.start < p.end).max(from)
        };
        let of = |i: usize| self.words.get(i).map(|w| w.pieces.clone());
        let Some((first, last)) = of(old.start).zip(old.end.checked_sub(1).and_then(of)).filter(|_| !old.is_empty()) else {
            // Typed between two words that one command gives.
            let (before, after) = (old.start.checked_sub(1).and_then(of)?, of(old.start)?);
            return (before.end > after.start).then(|| over(&(after.start..before.end)));
        };
        let pieces = first.start..last.end;
        let cut = self.groups.iter().map(|g| &g.pieces).find(|g| g.start < pieces.end && pieces.start < g.end && !contains(g, &pieces) && !contains(&pieces, g));
        let all = over(&cut.map_or_else(|| pieces.clone(), |g| g.start.min(pieces.start)..g.end.max(pieces.end)));
        (all != *old).then_some(all)
    }

    /// Where in the value the words at `old` are, their own braces with them, and whether that is in
    /// others. `gone`: nothing comes in their place.
    fn place(&self, old: &Range<usize>, gone: bool) -> (Range<usize>, bool) {
        let first = self.words.get(old.start).map_or(self.pieces.len(), |w| w.pieces.start);
        if old.is_empty() {
            let (before, after) = (first.checked_sub(1), Some(first).filter(|p| *p < self.pieces.len()));
            let has = |g: &Group, p: Option<usize>| p.is_some_and(|p| g.pieces.contains(&p));
            let outermost = |inside: Option<usize>, outside: Option<usize>| self.groups.iter().find(|g| has(g, inside) && !has(g, outside));
            let piece = |p: Option<usize>| p.and_then(|p| self.pieces.get(p));
            let at = match (outermost(before, after), outermost(after, before)) {
                (Some(left), _) => left.at.end,
                (None, Some(right)) => right.at.start,
                (None, None) => piece(before).map(|p| p.at.end).or_else(|| piece(after).map(|p| p.at.start)).unwrap_or_default(),
            };
            return (at..at, self.groups.iter().any(|g| has(g, before) && has(g, after)));
        }
        let pieces = first..self.words.get(old.end - 1).map_or(first, |w| w.pieces.end);
        let mut place = self.pieces.get(pieces.clone()).and_then(|p| Some(p.first()?.at.start..p.last()?.at.end)).unwrap_or_default();
        let mut braced = false;
        // The inner ones first.
        for g in self.groups.iter().rev().filter(|g| !g.pieces.is_empty()) {
            if g.pieces == pieces && (braced || g.command && !gone) || g.pieces != pieces && contains(&g.pieces, &pieces) {
                // What is typed over all a command sets is set so too.
                braced = true;
            } else if contains(&pieces, &g.pieces) {
                place = place.start.min(g.at.start)..place.end.max(g.at.end);
            }
        }
        (place, braced)
    }
}

fn contains(a: &Range<usize>, b: &Range<usize>) -> bool {
    a.start <= b.start && b.end <= a.end
}

/// Where the braces at `i` end when they only write a character (`{\"o}`, `{\&}`) or nothing.
fn letter_end(c: &[char], i: usize) -> Option<usize> {
    let mut depth = 0usize;
    let mut k = i;
    let end = loop {
        match c.get(k)? {
            '\\' => k += 1,
            '{' => depth += 1,
            '}' if depth == 1 => break k + 1,
            '}' => depth -= 1,
            _ => {}
        }
        k += 1;
    };
    let one = c.get(i + 1) == Some(&'\\') && prose(&c[i..end]).chars().filter(|c| !is_combining_mark(*c)).count() < 2;
    (one || end == i + 2).then_some(end)
}

/// Where what the command at `i` sets begins, when it sets the text in the braces after it
/// (`\emph{…}`, and any that isn't known).
fn argument_of(c: &[char], i: usize) -> Option<usize> {
    let mut end = i + 1;
    let (name, word) = command_name(c, &mut end);
    let other = accent_mark(&name).is_some() || letter(&name).is_some() || symbol(&name).is_some() || matches!(name.as_str(), "vphantom" | "hphantom" | "phantom" | "href" | "url" | "path" | "enquote" | "mkbibquote");
    (word && !other && c.get(end) == Some(&'{')).then_some(end + 1)
}

/// Which of the words typed each old one is. A blank or a comma that both happen to have is nothing
/// that stayed, without a word beside it.
fn matching(old: &[&str], new: &[&str]) -> Vec<Option<usize>> {
    let mut out = in_common(old, new);
    let mut i = 0;
    while i < out.len() {
        let run = 1 + out[i..].windows(2).take_while(|w| matches!(w, [Some(a), Some(b)] if *b == a + 1)).count();
        if out[i].is_some() && !old[i..i + run].iter().any(|w| w.starts_with(char::is_alphanumeric)) {
            out[i..i + run].fill(None);
        }
        i += run;
    }
    out
}

/// What is between the words that stayed: the old ones, and the new in their place.
fn changes(stay: &[Option<usize>], new: usize) -> Vec<(Range<usize>, Range<usize>)> {
    let (mut out, mut i, mut j) = (Vec::new(), 0, 0);
    let stayed = stay.iter().enumerate().filter_map(|(i, to)| Some((i, (*to)?)));
    for (at, to) in stayed.chain([(stay.len(), new)]) {
        if at > i || to > j {
            out.push((i..at, j..to));
        }
        (i, j) = (at + 1, to + 1);
    }
    out
}
