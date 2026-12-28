//! Laid text on the screen: what the engine writes as HTML, as one text with its slants, weights and
//! raised numbers, and an entry's number in a column of its own.

use rune::{Align, Color, Direction, El, Span, SpanStyle, TextStyle, col, row, text};
use rune_kit::Kit;

/// A piece's look, beside the text's own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Look {
    italic: bool,
    bold: bool,
    underline: bool,
    /// Capitals the size of small letters: the interface's face has none, so they are its capitals, smaller.
    small_caps: bool,
    rise: Rise,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Rise {
    #[default]
    None,
    Up,
    Down,
}

/// A text with its looks, each over the bytes from one place to another.
#[derive(Clone, Debug, Default)]
pub struct Rich {
    pub text: String,
    looks: Vec<(usize, usize, Look)>,
}

/// An entry of a list: its number, when the style has them in a column, and the rest.
#[derive(Clone, Debug, Default)]
pub struct Line {
    /// Which of the entries laid out it is.
    pub item: usize,
    pub number: Option<Rich>,
    pub words: Rich,
}

/// Which way `text` reads, by its first letter, whatever the interface's language: an English entry
/// in the Arabic interface begins on the left (`reading::view::direction` is a page's).
fn direction(text: &str) -> Direction {
    let rtl = |c: char| matches!(u32::from(c), 0x0590..=0x08FF | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFF);
    if text.chars().find(|c| c.is_alphabetic()).is_some_and(rtl) { Direction::Rtl } else { Direction::Ltr }
}

/// `line`, of these words, in its own direction, but where the interface's lines begin.
pub fn beside(line: El, words: &str) -> El {
    let own = direction(words);
    if own == crate::i18n::direction() { line } else { line.dir(own).align(Align::End) }
}

/// A character of Chinese, Japanese or Korean, which have no italics: a slanted one is a fault to
/// their readers, whatever the style asks of titles.
fn upright(c: char) -> bool {
    matches!(u32::from(c), 0x2E80..=0x9FFF | 0xAC00..=0xD7AF | 0xF900..=0xFAFF | 0xFF00..=0xFFEF | 0x20000..=0x3FFFF)
}

/// What an entity stands for: the engine writes a few by number.
fn entity(name: &str) -> Option<char> {
    if let Some(n) = name.strip_prefix('#') {
        let n = n.strip_prefix(['x', 'X']).map_or_else(|| n.parse().ok(), |hex| u32::from_str_radix(hex, 16).ok());
        return n.and_then(char::from_u32);
    }
    Some(match name {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => '\u{a0}',
        _ => return None,
    })
}

fn decoded(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some((before, after)) = rest.split_once('&') {
        out.push_str(before);
        match after.split_once(';').and_then(|(name, tail)| Some((entity(name)?, tail))) {
            Some((c, tail)) => {
                out.push(c);
                rest = tail;
            }
            None => {
                out.push('&');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

impl Look {
    /// What `tag` makes of it.
    fn within(mut self, tag: &str) -> Look {
        let name = tag.split_whitespace().next().unwrap_or_default();
        match name {
            "i" | "em" => self.italic = true,
            "b" | "strong" => self.bold = true,
            "u" => self.underline = true,
            "sup" => self.rise = Rise::Up,
            "sub" => self.rise = Rise::Down,
            "span" => {
                let has = |what: &str| tag.contains(what);
                self.italic &= !has("font-style:normal");
                self.bold &= !has("font-weight:normal");
                self.underline = has("text-decoration:underline") || self.underline && !has("text-decoration:none");
                self.small_caps = has("font-variant:small-caps") || self.small_caps && !has("font-variant:normal");
                if has("baseline") {
                    self.rise = Rise::None;
                }
            }
            _ => {}
        }
        self
    }
}

impl Rich {
    pub fn plain(words: impl Into<String>) -> Rich {
        Rich { text: words.into(), looks: Vec::new() }
    }

    /// The engine's HTML as one text.
    pub fn read(html: &str) -> Rich {
        Line::read(0, html).words
    }

    /// `template` with `parts` in the places it has marked by their control characters, from U+0001
    /// on: a translation has them in its own order.
    pub fn filled(template: &str, parts: &[Rich]) -> Rich {
        let mut out = Rich::default();
        for c in template.chars() {
            match usize::try_from(u32::from(c)).ok().and_then(|n| parts.get(n.checked_sub(1)?)) {
                Some(p) => out.push(p),
                None => out.text.push(c),
            }
        }
        out
    }

    /// In a sentence of another direction: its brackets and its spaces stay its own.
    pub fn isolated(&self) -> Rich {
        let mut out = Rich::plain("\u{2068}");
        out.push(self);
        out.push(&Rich::plain("\u{2069}"));
        out
    }

    pub fn is_empty(&self) -> bool {
        self.text.trim().is_empty()
    }

    /// It begins with a raised number, which stands right at the word before it.
    pub fn raised(&self) -> bool {
        self.looks.first().is_some_and(|(at, _, l)| *at == 0 && l.rise == Rise::Up)
    }

    pub fn push(&mut self, other: &Rich) {
        let at = self.text.len();
        self.text.push_str(&other.text);
        self.looks.extend(other.looks.iter().map(|(a, b, l)| (a + at, b + at, *l)));
    }

    /// Without spaces at its end, nor looks that reach over them: they would lie over what is put
    /// after it.
    fn trim_end(&mut self) {
        let len = self.text.trim_end().len();
        self.text.truncate(len);
        self.looks.retain_mut(|(from, to, _)| {
            *to = len.min(*to);
            from < to
        });
    }

    fn add(&mut self, words: &str, look: Look) {
        // In runs of one look: capitals beside small letters, and letters that don't slant beside
        // those that do.
        let of = |c: char| {
            let small = look.small_caps && c.is_lowercase();
            Look { italic: look.italic && !upright(c), small_caps: small, ..look }
        };
        for c in words.chars() {
            let (now, from) = (of(c), self.text.len());
            if now.small_caps { self.text.extend(c.to_uppercase()) } else { self.text.push(c) }
            if now == Look::default() {
                continue;
            }
            let to = self.text.len();
            match self.looks.last_mut() {
                Some((_, end, l)) if *end == from && *l == now => *end = to,
                _ => self.looks.push((from, to, now)),
            }
        }
    }

    /// The text in `font`, `ink` its colour.
    pub fn el(&self, font: TextStyle, ink: Color) -> El {
        let mut spans = Vec::with_capacity(self.looks.len());
        let mut raised = Vec::new();
        let len = self.text.len();
        for (a, b, l) in self.looks.iter().map(|(a, b, l)| (*a, len.min(*b), l)).filter(|(a, b, _)| a < b) {
            let mut s = Span::new(a, b);
            if l.italic {
                s = s.italic();
            }
            if l.bold {
                s = s.weight(600.0);
            }
            if l.underline {
                s = s.underline(ink);
            }
            if l.small_caps {
                s = s.size(font.size * 0.8);
            }
            if l.rise != Rise::None {
                s = s.size(font.size * 0.72);
                raised.push(SpanStyle::new(a, b).baseline_offset(font.size * if l.rise == Rise::Up { 0.34 } else { -0.16 }));
            }
            spans.push(s);
        }
        text(self.text.clone()).font(font).color(ink).spans(spans).span_styles(raised).dir(direction(&self.text))
    }

    /// How wide it is on one line.
    fn width(&self, font: TextStyle) -> f32 {
        rune::text::measure(&self.text, &[], font, None).0.ceil()
    }
}

impl Line {
    /// An entry as the engine writes it: with `<div>`s for the number and what stands beside it.
    pub fn read(item: usize, html: &str) -> Line {
        let mut out = Line { item, ..Line::default() };
        let mut open: Vec<(Look, bool)> = Vec::new();
        let mut rest = html;
        while !rest.is_empty() {
            let (words, after) = rest.split_once('<').map_or((rest, None), |(w, a)| (w, Some(a)));
            let (look, number) = open.last().copied().unwrap_or_default();
            // Between the `<div>`s the engine breaks and indents its lines.
            if !(words.contains('\n') && words.trim().is_empty()) {
                let into = if number { out.number.get_or_insert_default() } else { &mut out.words };
                into.add(&decoded(words), look);
            }
            let Some((tag, tail)) = after.and_then(|a| a.split_once('>')) else { break };
            rest = tail;
            if tag.starts_with('/') {
                open.pop();
            } else if !tag.ends_with('/') {
                if tag.starts_with("div") && (tag.contains("csl-block") || tag.contains("csl-indent")) && !out.words.is_empty() {
                    out.words.text.push('\n');
                }
                open.push((look.within(tag), number || tag.contains("csl-left-margin")));
            } else if tag.starts_with("br") {
                out.words.text.push('\n');
            }
        }
        if let Some(n) = &mut out.number {
            n.trim_end();
        }
        out.words.trim_end();
        out
    }

    /// The entry over as many lines as it takes: beside its number, in a column `numbers` wide, or its
    /// later lines set in.
    pub fn el(&self, numbers: f32, hanging: bool, font: TextStyle, ink: Color, k: &Kit) -> El {
        let words = self.words.el(font, ink).wrap_anywhere().selectable(true).selection_color(k.selection()).shrink().min_w(0.0).grow(1.0);
        let words = if hanging { words.hanging_indent(font.size * 2.0) } else { words };
        match &self.number {
            None => words.w_full(),
            Some(n) => row().w_full().gap(8.0).items_start().dir(direction(&self.words.text)).child(col().w(numbers).items_end().child(n.el(font, ink).nowrap().selectable(true).selection_color(k.selection()))).child(words),
        }
    }
}

/// How wide the column of the numbers of `lines` is: as its widest.
pub fn numbers(lines: &[Line], font: TextStyle) -> f32 {
    let mut widest: Vec<&Rich> = lines.iter().filter_map(|l| l.number.as_ref()).collect();
    // One of the longest is it: measuring thousands of them is felt.
    widest.sort_by_key(|n| std::cmp::Reverse(n.text.len()));
    widest.into_iter().take(8).map(|n| n.width(font)).fold(0.0, f32::max)
}
