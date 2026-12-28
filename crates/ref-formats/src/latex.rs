//! LaTeX in BibTeX values. Four jobs:
//! - [`clean`]: plain Unicode text for display and search: escapes become characters,
//!   protective braces and formatting commands go, `--` becomes an en dash.
//! - [`unescape`]: the canonical form `ref.bib` is written in (spec 4.4: UTF-8 written directly):
//!   only accent and letter escapes (`{\"u}`, `\ss`) become characters; everything else
//!   (`\&`, math, case-protecting braces) stays as written, since LaTeX needs it.
//! - [`escape`]: plain text as LaTeX. A port of `escapeSpecialCharacters` in Zotero's "BibTeX"
//!   translator (`BibTeX.js`), "Copyright (C) 2019 CHNM, Simon Kornblith, Richard Karnesky and
//!   Emiliano heyns". Licensed under the GNU Affero General Public License, version 3 or later.
//! - [`retyped`]: LaTeX that a person read as plain text and changed, as LaTeX again.

mod typed;
pub use typed::retyped;

use crate::text::collapse_ws;
use unicode_normalization::UnicodeNormalization;

fn accent_mark(name: &str) -> Option<char> {
    Some(match name {
        "'" => '\u{301}',
        "`" => '\u{300}',
        "^" => '\u{302}',
        "\"" => '\u{308}',
        "~" => '\u{303}',
        "=" => '\u{304}',
        "." => '\u{307}',
        "u" => '\u{306}',
        "v" => '\u{30C}',
        "H" => '\u{30B}',
        "c" => '\u{327}',
        "k" => '\u{328}',
        "r" => '\u{30A}',
        "d" => '\u{323}',
        "b" => '\u{331}',
        _ => return None,
    })
}

fn letter(name: &str) -> Option<&'static str> {
    Some(match name {
        "ss" => "ß",
        "o" => "ø",
        "O" => "Ø",
        "ae" => "æ",
        "AE" => "Æ",
        "oe" => "œ",
        "OE" => "Œ",
        "aa" => "å",
        "AA" => "Å",
        "l" => "ł",
        "L" => "Ł",
        "i" => "ı",
        "j" => "ȷ",
        "dh" => "ð",
        "DH" => "Ð",
        "dj" => "đ",
        "DJ" => "Đ",
        "th" => "þ",
        "TH" => "Þ",
        "ng" => "ŋ",
        "NG" => "Ŋ",
        _ => return None,
    })
}

/// Commands that stand for text in clean output (and are kept as written in canonical form).
fn symbol(name: &str) -> Option<&'static str> {
    Some(match name {
        "textendash" => "–",
        "textemdash" => "—",
        "ldots" | "dots" | "textellipsis" => "…",
        "S" => "§",
        "P" => "¶",
        "copyright" | "textcopyright" => "©",
        "textregistered" => "®",
        "texttrademark" => "™",
        "textquoteleft" => "‘",
        "textquoteright" => "’",
        "textquotedblleft" => "“",
        "textquotedblright" => "”",
        "guillemotleft" => "«",
        "guillemotright" => "»",
        "textasciitilde" => "~",
        "textbackslash" => "\\",
        "textasciicircum" => "^",
        "textless" => "<",
        "textgreater" => ">",
        "textbar" => "|",
        "textunderscore" => "_",
        "textquotesingle" => "'",
        "textdegree" => "°",
        "pounds" => "£",
        "euro" => "€",
        "LaTeX" => "LaTeX",
        "TeX" => "TeX",
        "BibTeX" => "BibTeX",
        "alpha" => "α",
        "beta" => "β",
        "gamma" => "γ",
        "delta" => "δ",
        "epsilon" | "varepsilon" => "ε",
        "zeta" => "ζ",
        "eta" => "η",
        "theta" | "vartheta" => "θ",
        "iota" => "ι",
        "kappa" => "κ",
        "lambda" => "λ",
        "mu" => "μ",
        "nu" => "ν",
        "xi" => "ξ",
        "pi" => "π",
        "rho" => "ρ",
        "sigma" => "σ",
        "tau" => "τ",
        "upsilon" => "υ",
        "phi" | "varphi" => "φ",
        "chi" => "χ",
        "psi" => "ψ",
        "omega" => "ω",
        "Gamma" => "Γ",
        "Delta" => "Δ",
        "Theta" => "Θ",
        "Lambda" => "Λ",
        "Xi" => "Ξ",
        "Pi" => "Π",
        "Sigma" => "Σ",
        "Upsilon" => "Υ",
        "Phi" => "Φ",
        "Psi" => "Ψ",
        "Omega" => "Ω",
        "ell" => "ℓ",
        "infty" => "∞",
        "times" => "×",
        "pm" => "±",
        "cdot" => "·",
        "leq" | "le" => "≤",
        "geq" | "ge" => "≥",
        "neq" | "ne" => "≠",
        "approx" => "≈",
        "to" | "rightarrow" => "→",
        _ => return None,
    })
}

/// Plain text: what a person reads in the table and what search matches.
pub fn clean(s: &str) -> String {
    if !s.contains(['{', '}', '\\', '$', '~', '-', '`', '\'', '\n', '\t', '\r']) && !s.contains("  ") {
        return s.trim().to_string();
    }
    read(s, Kind::Prose)
}

/// An address or an identifier as LaTeX writes it, plain: `\_`, `{<}`, `\~{}`, `$\sim$`, `\url{…}`.
/// Not [`clean`], which is for prose: there `~` is a space and `--` a dash.
pub fn plain(s: &str) -> String {
    if !s.contains(['{', '}', '\\', '$', '\n', '\t', '\r']) && !s.contains("  ") {
        return s.trim().to_string();
    }
    read(s, Kind::Address)
}

/// What a value holds, which says how its characters are read.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// `~` is a space, `--` a dash, and `$` is no text.
    Prose,
    /// The same, with what is set differently marked, for [`rich`].
    Marked,
    /// Every character is itself, and one escaped is that character. Only commands are read.
    Address,
}

fn read(s: &str, kind: Kind) -> String {
    let c: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    clean_group(&c, &mut i, &mut out, kind, false, 0);
    nfc(collapse_ws(&out))
}

/// The marks [`rich`] puts around what is set differently, before they are tags. No text has them:
/// they are Unicode's noncharacters.
mod mark {
    pub const ITALIC: char = '\u{FDD0}';
    pub const BOLD: char = '\u{FDD1}';
    pub const SMALL_CAPS: char = '\u{FDD2}';
    pub const SUPER: char = '\u{FDD3}';
    pub const SUB: char = '\u{FDD4}';
    /// In braces: its capitals and small letters stay.
    pub const KEPT: char = '\u{FDD5}';
    pub const END: char = '\u{FDD6}';

    pub fn is(c: char) -> bool {
        (ITALIC..=END).contains(&c)
    }

    /// The tags Zotero's titles have for it.
    pub fn tags(c: char) -> (&'static str, &'static str) {
        match c {
            ITALIC => ("<i>", "</i>"),
            BOLD => ("<b>", "</b>"),
            SMALL_CAPS => ("<span style=\"font-variant:small-caps;\">", "</span>"),
            SUPER => ("<sup>", "</sup>"),
            SUB => ("<sub>", "</sub>"),
            KEPT => ("<span class=\"nocase\">", "</span>"),
            _ => ("", ""),
        }
    }

    /// What a command sets: its argument, or all after it in its group.
    pub fn of(command: &str) -> Option<char> {
        Some(match command {
            "textit" | "emph" | "textsl" | "mkbibemph" | "mkbibitalic" | "mathit" | "it" | "itshape" | "em" | "sl" | "slshape" => ITALIC,
            "textbf" | "mkbibbold" | "mathbf" | "bf" | "bfseries" => BOLD,
            "textsc" | "sc" | "scshape" => SMALL_CAPS,
            "textsuperscript" | "mkbibsuperscript" => SUPER,
            "textsubscript" | "mkbibsubscript" => SUB,
            "mbox" | "NoCaseChange" => KEPT,
            _ => return None,
        })
    }
}

/// Text with the tags Zotero's titles have for what is set differently (`<i>`, `<sup>`), as
/// [`clean`] reads it otherwise. `keep`: words in braces are marked to keep their capitals and small
/// letters, those a style could change (`{mRNA}`, `{de novo}`; not `{London}`), and only when the
/// braces aren't around the whole text, as many exports put them.
pub fn rich(s: &str, keep: bool) -> String {
    if !s.contains(['{', '\\', '$']) {
        return clean(s);
    }
    let c: Vec<char> = s.chars().filter(|c| !mark::is(*c)).collect();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    clean_group(&c, &mut i, &mut out, Kind::Marked, false, 0);
    end_marks(&mut out, 0);
    if out.contains(mark::is) { tagged(&nfc(out), keep) } else { nfc(collapse_ws(&out)) }
}

/// Ends the marks open since `from`.
fn end_marks(out: &mut String, from: usize) {
    let open = out.get(from..).unwrap_or_default().chars().filter(|c| mark::is(*c)).fold(0usize, |n, c| if c == mark::END { n.saturating_sub(1) } else { n + 1 });
    out.extend(std::iter::repeat_n(mark::END, open));
}

/// Whether braces around `word` say anything: not when it is only a capital and small letters.
fn could_change(word: &[(char, bool)]) -> bool {
    word.iter().any(|(_, kept)| *kept) && (word.first().is_some_and(|(c, _)| c.is_lowercase()) || word.iter().skip(1).any(|(c, _)| c.is_uppercase()))
}

/// The marks of `s` as tags, its white space run together.
fn tagged(s: &str, keep: bool) -> String {
    // Each character and whether it is in braces; the marks but `KEPT` stand for themselves.
    let mut all: Vec<(char, bool)> = Vec::new();
    let mut open: Vec<(char, usize)> = Vec::new();
    let mut kept = 0usize;
    for c in s.chars() {
        if c == mark::END {
            let Some((which, at)) = open.pop() else { continue };
            if which == mark::KEPT {
                kept -= 1;
            } else if at + 1 == all.len() {
                all.pop();
            } else {
                all.push((mark::END, false));
            }
        } else if mark::is(c) {
            open.push((c, all.len()));
            if c == mark::KEPT {
                kept += 1;
            } else {
                all.push((c, false));
            }
        } else if !c.is_whitespace() {
            all.push((c, kept > 0));
        } else if all.iter().rev().find(|(c, _)| !mark::is(*c)).is_some_and(|(c, _)| *c != ' ') {
            all.push((' ', kept > 0));
        }
    }
    let text = |(c, _): &&(char, bool)| !mark::is(*c) && *c != ' ';
    let keep = keep && !all.iter().filter(text).all(|(_, kept)| *kept);
    let last = all.iter().rposition(|x| text(&x)).map_or(0, |i| i + 1);
    let mut out = String::with_capacity(s.len() + 16);
    let mut tags: Vec<char> = Vec::new();
    let mut i = 0;
    while let Some(&(c, _)) = all.get(i) {
        if c.is_alphanumeric() {
            let word = all[i..].split(|(c, _)| !(c.is_alphanumeric() || unicode_normalization::char::is_combining_mark(*c))).next().unwrap_or_default();
            let (before, after) = if keep && could_change(word) { mark::tags(mark::KEPT) } else { ("", "") };
            out.push_str(before);
            out.extend(word.iter().map(|(c, _)| *c));
            out.push_str(after);
            i += word.len();
            continue;
        }
        if c == mark::END {
            out.push_str(tags.pop().map_or("", |c| mark::tags(c).1));
        } else if mark::is(c) {
            tags.push(c);
            out.push_str(mark::tags(c).0);
        } else if c != ' ' || i < last {
            out.push(c);
        }
        i += 1;
    }
    out
}

/// What is between two `$`, its raised and lowered parts marked: `^{2}`, `_2`.
fn math(c: &[char], i: &mut usize, out: &mut String, end: usize, depth: usize) {
    while *i < end {
        let ch = c[*i];
        match ch {
            '^' | '_' => {
                *i += 1;
                skip_spaces(c, i);
                out.push(if ch == '^' { mark::SUPER } else { mark::SUB });
                out.push_str(&clean_arg(c, i, Kind::Marked, depth + 1));
                out.push(mark::END);
            }
            '\\' => {
                *i += 1;
                command(c, i, out, Kind::Marked, depth + 1);
            }
            '{' | '}' | '$' => *i += 1,
            _ => {
                out.push(if ch == '~' { ' ' } else { ch });
                *i += 1;
            }
        }
    }
}

/// `s` in NFC: itself when it already is, as nearly all text is (the check is a table lookup a
/// character, composing builds a new string).
fn nfc(s: String) -> String {
    if unicode_normalization::is_nfc(&s) { s } else { s.nfc().collect() }
}

/// How deep groups and commands' arguments are cleaned. Each level is a recursion, and a field
/// of 100 000 braces overflowed the stack (the process aborts); real titles nest a few deep.
/// Below this the text is kept as written.
const MAX_DEPTH: usize = 64;

/// Copy the rest of a group (just after its `{`) as written, up to and past its `}`.
fn raw_rest(c: &[char], i: &mut usize, out: &mut String) {
    let mut depth = 1usize;
    while *i < c.len() {
        let ch = c[*i];
        *i += 1;
        match ch {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return;
                }
            }
            _ => {}
        }
        out.push(ch);
    }
}

/// Whether the `$` at `i` has no other to make a formula with (`$<$`, `$\sim$`): it is the address's own.
/// Looked for outwards from `i`, so that asking it of every `$` of a value reads the value twice at most.
fn lone_dollar(c: &[char], i: usize) -> bool {
    let another = |k: usize| c[k] == '$' && (k == 0 || c[k - 1] != '\\');
    !(i + 1..c.len()).any(another) && !(0..i).rev().any(another)
}

fn clean_group(c: &[char], i: &mut usize, out: &mut String, kind: Kind, nested: bool, depth: usize) {
    if nested && depth >= MAX_DEPTH {
        raw_rest(c, i, out);
        return;
    }
    let start = out.len();
    while *i < c.len() {
        let ch = c[*i];
        match ch {
            '{' => {
                *i += 1;
                let (at, escape) = (out.len(), c.get(*i) == Some(&'\\'));
                clean_group(c, i, out, kind, true, depth + 1);
                // `{\"o}` is only how the letter is written.
                if kind == Kind::Marked && !(escape && out.get(at..).is_some_and(|t| t.chars().filter(|c| !unicode_normalization::char::is_combining_mark(*c)).count() < 2)) {
                    out.insert(at, mark::KEPT);
                    out.push(mark::END);
                }
            }
            '}' => {
                *i += 1;
                if nested {
                    break;
                }
            }
            '\\' => {
                *i += 1;
                command(c, i, out, kind, depth + 1);
            }
            '~' | '-' | '`' | '\'' if kind == Kind::Address => {
                out.push(ch);
                *i += 1;
            }
            '$' => {
                if kind == Kind::Address && lone_dollar(c, *i) {
                    out.push(ch);
                }
                *i += 1;
                if kind == Kind::Marked && let Some(end) = math_end(c, *i) {
                    math(c, i, out, end, depth + 1);
                    *i = (*i).max(end + 1);
                }
            }
            '~' => {
                out.push(' ');
                *i += 1;
            }
            '-' => {
                let mut n = 0;
                while *i < c.len() && c[*i] == '-' && n < 3 {
                    n += 1;
                    *i += 1;
                }
                out.push_str(match n {
                    1 => "-",
                    2 => "–",
                    _ => "—",
                });
            }
            '`' if c.get(*i + 1) == Some(&'`') => {
                out.push('“');
                *i += 2;
            }
            '\'' if c.get(*i + 1) == Some(&'\'') => {
                out.push('”');
                *i += 2;
            }
            _ if ch.is_whitespace() => {
                out.push(' ');
                *i += 1;
            }
            _ => {
                out.push(ch);
                *i += 1;
            }
        }
    }
    if kind == Kind::Marked {
        end_marks(out, start);
    }
}

/// Where the `$` is that ends what `c[from]` is in.
fn math_end(c: &[char], from: usize) -> Option<usize> {
    (from..c.len()).find(|&k| c[k] == '$' && (k == 0 || c[k - 1] != '\\'))
}

fn skip_spaces(c: &[char], i: &mut usize) {
    while *i < c.len() && c[*i].is_whitespace() {
        *i += 1;
    }
}

fn command_name(c: &[char], i: &mut usize) -> (String, bool) {
    if *i >= c.len() {
        return (String::new(), false);
    }
    if c[*i].is_ascii_alphabetic() {
        let start = *i;
        while *i < c.len() && c[*i].is_ascii_alphabetic() {
            *i += 1;
        }
        (c[start..*i].iter().collect(), true)
    } else {
        *i += 1;
        (c[*i - 1].to_string(), false)
    }
}

fn eat_empty_group(c: &[char], i: &mut usize) {
    if c.get(*i) == Some(&'{') && c.get(*i + 1) == Some(&'}') {
        *i += 2;
    }
}

/// A command's argument, cleaned: a group, a command, or one character.
fn clean_arg(c: &[char], i: &mut usize, kind: Kind, depth: usize) -> String {
    let mut s = String::new();
    match c.get(*i) {
        Some('{') => {
            *i += 1;
            clean_group(c, i, &mut s, kind, true, depth + 1);
        }
        Some('\\') => {
            *i += 1;
            command(c, i, &mut s, kind, depth + 1);
        }
        Some(&ch) => {
            s.push(ch);
            *i += 1;
        }
        None => {}
    }
    s
}

fn raw_arg(c: &[char], i: &mut usize) -> String {
    if c.get(*i) != Some(&'{') {
        return String::new();
    }
    *i += 1;
    let (start, mut depth) = (*i, 1);
    while *i < c.len() {
        match c[*i] {
            // `\vphantom{\}}`: one that is escaped is no brace.
            '\\' => *i += 1,
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
            _ => {}
        }
        *i += 1;
    }
    let s: String = c[start..(*i).min(c.len())].iter().collect();
    *i = (*i + 1).min(c.len());
    s
}

/// The argument of a command that takes an address as it is. One that is escaped in it all the same
/// (`\url{a\_b}`) is read, for no address has a backslash.
fn address_arg(c: &[char], i: &mut usize, depth: usize) -> String {
    let start = *i;
    let raw = raw_arg(c, i);
    if !raw.contains('\\') {
        return raw;
    }
    *i = start;
    clean_arg(c, i, Kind::Address, depth)
}

/// Whether the command `name` before `i` puts an accent on a letter of an address (`caf\'{e}`), and
/// isn't an escaped character of it: `\~{}me`, `\~me`, `id\=5`, `e\.org`.
fn accents_letter(c: &[char], i: usize, name: &str) -> bool {
    let letter = |at: usize| c.get(at).is_some_and(|ch| ch.is_alphabetic() || *ch == '\\');
    accent_mark(name).is_some() && if c.get(i) == Some(&'{') { letter(i + 1) } else { !matches!(name, "~" | "=" | ".") && letter(i) }
}

fn accented(arg: &str, mark: char) -> String {
    let mut chars = arg.chars();
    let mut s = String::new();
    if let Some(b) = chars.next() {
        // A dotless i or j under an accent is the plain letter accented.
        s.push(match b {
            'ı' => 'i',
            'ȷ' => 'j',
            b => b,
        });
        s.push(mark);
    }
    s.extend(chars);
    s
}

fn command(c: &[char], i: &mut usize, out: &mut String, kind: Kind, depth: usize) {
    if depth >= MAX_DEPTH {
        // `\'\'\'…` chains a command per level: past the limit the backslash stays as written.
        out.push('\\');
        return;
    }
    let (name, word) = command_name(c, i);
    if kind == Kind::Address && !word && !accents_letter(c, *i, &name) {
        eat_empty_group(c, i);
        // Two backslashes, a line's end, are one that was escaped twice (`8\\_24`).
        if name != "\\" {
            out.push_str(&name);
        }
        return;
    }
    if let Some(mark) = accent_mark(&name) {
        if word {
            skip_spaces(c, i);
        }
        // A letter: nothing in it is set differently.
        let arg = clean_arg(c, i, if kind == Kind::Marked { Kind::Prose } else { kind }, depth);
        out.push_str(&accented(&arg, mark));
        return;
    }
    if let Some(l) = letter(&name) {
        if c.get(*i) == Some(&'{') {
            eat_empty_group(c, i);
        } else {
            skip_spaces(c, i);
        }
        out.push_str(l);
        return;
    }
    match name.as_str() {
        "&" | "%" | "$" | "#" | "_" | "{" | "}" => out.push_str(&name),
        "\\" | " " | "," | ";" | ":" => out.push(' '),
        "-" | "/" | "@" | "!" | "" => {}
        // Space the size of its argument: Zotero writes it to pair an escaped brace.
        "vphantom" | "hphantom" | "phantom" => {
            raw_arg(c, i);
        }
        "href" if kind == Kind::Address => {
            let to = address_arg(c, i, depth);
            let shown = clean_arg(c, i, kind, depth);
            // Where it goes, unless what shows is the identifier in it: a DOI, linked to its page.
            out.push_str(if !shown.is_empty() && to.ends_with(&shown) { &shown } else { &to });
        }
        "href" => {
            raw_arg(c, i);
            out.push_str(&clean_arg(c, i, kind, depth));
        }
        "url" | "path" | "nolinkurl" if kind == Kind::Address => out.push_str(&address_arg(c, i, depth)),
        "url" | "path" => out.push_str(&raw_arg(c, i)),
        // A formula's functions are named by their commands: `$n \log n$`.
        "log" | "ln" | "lg" | "exp" | "sin" | "cos" | "tan" | "tanh" | "min" | "max" | "inf" | "sup" | "lim" | "det" | "dim" | "deg" | "gcd" | "arg" | "ker" | "Pr" => out.push_str(&name),
        "enquote" | "mkbibquote" => {
            out.push('“');
            out.push_str(&clean_arg(c, i, kind, depth));
            out.push('”');
        }
        _ => {
            if let Some(s) = symbol(&name).or_else(|| (kind == Kind::Address && name == "sim").then_some("~")) {
                if c.get(*i) == Some(&'{') {
                    eat_empty_group(c, i);
                } else if kind == Kind::Address {
                    skip_spaces(c, i);
                }
                out.push_str(s);
            } else if c.get(*i) == Some(&'{') {
                // \emph{x}, \textbf{x}, \mbox{x} and any other command: its text.
                *i += 1;
                let set = if kind == Kind::Marked { mark::of(&name) } else { None };
                out.extend(set);
                clean_group(c, i, out, kind, true, depth + 1);
                out.extend(set.map(|_| mark::END));
            } else if kind == Kind::Marked && let Some(m) = mark::of(&name) {
                // `{\it x}`: the rest of the group, whose end ends it.
                skip_spaces(c, i);
                out.push(m);
            } else if kind == Kind::Address {
                // \allowbreak: the space after it is its end, not the address's.
                skip_spaces(c, i);
            }
        }
    }
}

/// Plain text as LaTeX: its special characters escaped. A brace gets an invisible partner
/// (`\vphantom`) so it balances, and the partners are dropped again where the text's own braces
/// already pair up.
///
/// The translator drops the partners with a regex in a loop, `\\vphantom{\\}}((?:.(?!\\vphantom
/// {\\}}))*)\\vphantom{\\{}` → `$1` until it stops matching: the first `{` whose partner can
/// reach a `}`'s without passing another `{` or a line break pairs with the last such `}`. That
/// is a stack per line: a run of `}` (no `{` between) pairs its last ones with the `{` still
/// open, innermost first. One pass, the same output as the loop (which was quadratic: 4 s for
/// a 20 KB title of `{`s then `}`s).
pub fn escape(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    let mut paired = vec![false; chars.len()];
    let mut open: Vec<usize> = Vec::new();
    let mut run: Vec<usize> = Vec::new();
    let flush = |open: &mut Vec<usize>, run: &mut Vec<usize>, paired: &mut [bool]| {
        let k = run.len().min(open.len());
        for &i in &run[run.len() - k..] {
            paired[i] = true;
        }
        for i in open.drain(open.len() - k..) {
            paired[i] = true;
        }
        run.clear();
    };
    for (i, c) in chars.iter().enumerate() {
        match c {
            '{' => {
                flush(&mut open, &mut run, &mut paired);
                open.push(i);
            }
            '}' => run.push(i),
            '\n' | '\r' | '\u{2028}' | '\u{2029}' => {
                flush(&mut open, &mut run, &mut paired);
                open.clear();
            }
            _ => {}
        }
    }
    flush(&mut open, &mut run, &mut paired);
    let mut out = String::with_capacity(s.len());
    for (i, &c) in chars.iter().enumerate() {
        match c {
            '|' => out.push_str("{\\textbar}"),
            '<' => out.push_str("{\\textless}"),
            '>' => out.push_str("{\\textgreater}"),
            '~' => out.push_str("{\\textasciitilde}"),
            '^' => out.push_str("{\\textasciicircum}"),
            '\\' => out.push_str("{\\textbackslash}"),
            '{' if paired[i] => out.push_str("\\{"),
            '{' => out.push_str("\\{\\vphantom{\\}}"),
            '}' if paired[i] => out.push_str("\\}"),
            '}' => out.push_str("\\vphantom{\\{}\\}"),
            '#' | '$' | '%' | '&' | '_' => {
                out.push('\\');
                out.push(c);
            }
            c => out.push(c),
        }
    }
    out
}

/// An address as the value of a `url` field, which is no LaTeX: as it is, but for braces, which aren't
/// valid in one and could end the field early. They are percent-encoded.
pub fn escape_url(url: &str) -> String {
    url.replace('{', "%7B").replace('}', "%7D")
}

/// The canonical form of a value's text: accent and letter escapes as UTF-8 characters, the
/// rest as written. `{\"u}` and `\"{u}` both become `ü`.
pub fn unescape(s: &str) -> String {
    if !s.contains('\\') {
        return s.to_string();
    }
    let c: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < c.len() {
        if c[i] == '{'
            && c.get(i + 1) == Some(&'\\')
            && let Some((txt, end)) = escape_at(&c, i + 1)
            && c.get(end) == Some(&'}')
        {
            out.push_str(&txt);
            i = end + 1;
            continue;
        }
        if c[i] == '\\' {
            if let Some((txt, end)) = escape_at(&c, i) {
                out.push_str(&txt);
                i = end;
                continue;
            }
            // Copy a control symbol whole (`\\`, `\&`), so its second character never starts one.
            out.push('\\');
            if let Some(&n) = c.get(i + 1) {
                out.push(n);
            }
            i += 2;
            continue;
        }
        out.push(c[i]);
        i += 1;
    }
    nfc(out)
}

/// An accent or letter escape starting at `c[i] == '\\'`: its text and where it ends.
fn escape_at(c: &[char], i: usize) -> Option<(String, usize)> {
    let mut j = i + 1;
    let (name, word) = command_name(c, &mut j);
    if let Some(mark) = accent_mark(&name) {
        if word {
            skip_spaces(c, &mut j);
        }
        let base = match c.get(j)? {
            '{' => {
                let close = (j + 1..c.len()).find(|&k| c[k] == '}')?;
                let inner = &c[j + 1..close];
                j = close + 1;
                match inner {
                    [b] if b.is_alphabetic() => *b,
                    ['\\', 'i'] => 'i',
                    ['\\', 'j'] => 'j',
                    _ => return None,
                }
            }
            '\\' if matches!(c.get(j + 1), Some('i' | 'j')) && !c.get(j + 2).is_some_and(char::is_ascii_alphabetic) => {
                let b = c[j + 1];
                j += 2;
                b
            }
            b if b.is_alphabetic() => {
                j += 1;
                *b
            }
            _ => return None,
        };
        let s: String = [base, mark].iter().collect();
        return Some((s.nfc().collect(), j));
    }
    if word && let Some(l) = letter(&name) {
        if c.get(j) == Some(&'{') && c.get(j + 1) == Some(&'}') {
            j += 2;
        } else {
            skip_spaces(c, &mut j);
        }
        return Some((l.to_string(), j));
    }
    None
}
