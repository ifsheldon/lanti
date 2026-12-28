//! What a finished text is written as: HTML, RTF, plain text or Markdown
//! (`CSL.Output.Formats`; Markdown is ours).

use std::fmt::Write as _;

use crate::blob::Decor;
use crate::chars::space;
use crate::markup::Quotes;

/// What texts are written as. What items and styles hold is escaped for it.
#[non_exhaustive]
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Format {
    /// HTML, each entry of a bibliography in a `<div class="csl-entry">`.
    #[default]
    Html,
    /// What goes inside an RTF document: the braces around the whole are the caller's.
    Rtf,
    /// Plain text.
    Text,
    /// Markdown.
    Markdown,
}

/// The letter a raised character stands for.
const fn raised(c: char) -> Option<&'static str> {
    Some(match c {
        '\u{2070}' => "0",
        '\u{b9}' => "1",
        '\u{b2}' => "2",
        '\u{b3}' => "3",
        '\u{2074}' => "4",
        '\u{2075}' => "5",
        '\u{2076}' => "6",
        '\u{2077}' => "7",
        '\u{2078}' => "8",
        '\u{2079}' => "9",
        '\u{aa}' | '\u{1d43}' => "a",
        '\u{ba}' | '\u{1d52}' => "o",
        '\u{2b0}' => "h",
        '\u{2b1}' => "\u{266}",
        '\u{2b2}' => "j",
        '\u{2b3}' => "r",
        '\u{2b4}' => "\u{279}",
        '\u{2b5}' => "\u{27b}",
        '\u{2b6}' => "\u{281}",
        '\u{2b7}' => "w",
        '\u{2b8}' => "y",
        '\u{2e0}' => "\u{263}",
        '\u{2e1}' => "l",
        '\u{2e2}' => "s",
        '\u{2e3}' => "x",
        '\u{2e4}' | '\u{2c1}' => "\u{295}",
        '\u{1d2c}' => "A",
        '\u{1d2d}' => "\u{c6}",
        '\u{1d2e}' => "B",
        '\u{1d30}' => "D",
        '\u{1d31}' => "E",
        '\u{1d32}' => "\u{18e}",
        '\u{1d33}' => "G",
        '\u{1d34}' => "H",
        '\u{1d35}' => "I",
        '\u{1d36}' => "J",
        '\u{1d37}' => "K",
        '\u{1d38}' => "L",
        '\u{1d39}' => "M",
        '\u{1d3a}' => "N",
        '\u{1d3c}' => "O",
        '\u{1d3d}' => "\u{222}",
        '\u{1d3e}' => "P",
        '\u{1d3f}' => "R",
        '\u{1d40}' => "T",
        '\u{1d41}' => "U",
        '\u{1d42}' => "W",
        '\u{1d44}' => "\u{250}",
        '\u{1d45}' => "\u{251}",
        '\u{1d46}' => "\u{1d02}",
        '\u{1d47}' => "b",
        '\u{1d48}' => "d",
        '\u{1d49}' => "e",
        '\u{1d4a}' => "\u{259}",
        '\u{1d4b}' => "\u{25b}",
        '\u{1d4c}' => "\u{25c}",
        '\u{1d4d}' => "g",
        '\u{1d4f}' => "k",
        '\u{1d50}' => "m",
        '\u{1d51}' => "\u{14b}",
        '\u{1d53}' => "\u{254}",
        '\u{1d54}' => "\u{1d16}",
        '\u{1d55}' => "\u{1d17}",
        '\u{1d56}' => "p",
        '\u{1d57}' => "t",
        '\u{1d58}' => "u",
        '\u{1d59}' => "\u{1d1d}",
        '\u{1d5a}' => "\u{26f}",
        '\u{1d5b}' => "v",
        '\u{1d5c}' => "\u{1d25}",
        '\u{1d5d}' => "\u{3b2}",
        '\u{1d5e}' => "\u{3b3}",
        '\u{1d5f}' => "\u{3b4}",
        '\u{1d60}' => "\u{3c6}",
        '\u{1d61}' => "\u{3c7}",
        '\u{2071}' => "i",
        '\u{207a}' => "+",
        '\u{207b}' => "\u{2212}",
        '\u{207c}' => "=",
        '\u{207d}' => "(",
        '\u{207e}' => ")",
        '\u{207f}' => "n",
        '\u{2120}' => "SM",
        '\u{2122}' => "TM",
        '\u{3192}' => "\u{4e00}",
        '\u{3193}' => "\u{4e8c}",
        '\u{3194}' => "\u{4e09}",
        '\u{3195}' => "\u{56db}",
        '\u{3196}' => "\u{4e0a}",
        '\u{3197}' => "\u{4e2d}",
        '\u{3198}' => "\u{4e0b}",
        '\u{3199}' => "\u{7532}",
        '\u{319a}' => "\u{4e59}",
        '\u{319b}' => "\u{4e19}",
        '\u{319c}' => "\u{4e01}",
        '\u{319d}' => "\u{5929}",
        '\u{319e}' => "\u{5730}",
        '\u{319f}' => "\u{4eba}",
        '\u{2c0}' => "\u{294}",
        '\u{6e5}' => "\u{648}",
        '\u{6e6}' => "\u{64a}",
        _ => return None,
    })
}

impl Format {
    pub(crate) fn escape(self, s: &str) -> String {
        let mut out = String::with_capacity(s.len());
        self.escape_to(s, &mut out);
        out
    }

    pub(crate) fn escape_to(self, s: &str, out: &mut String) {
        match self {
            Self::Text => out.push_str(s),
            Self::Html => html(s, out),
            Self::Rtf => rtf(s, out),
            Self::Markdown => {
                for (i, c) in s.char_indices() {
                    if matches!(c, '\\' | '*' | '_' | '`' | '[' | ']' | '<' | '>') || c == '&' && s.get(i + 1..).is_some_and(entity) {
                        out.push('\\');
                    }
                    out.push(c);
                }
            }
        }
    }

    pub(crate) fn decorate(self, d: Decor, s: String, q: &Quotes) -> String {
        match d {
            Decor::Quotes => return self.quoted(&q.open, &s, &q.close),
            Decor::InnerQuotes => return self.quoted(&q.inner_open, &s, &q.inner_close),
            _ => {}
        }
        let (before, after) = match self {
            Self::Html => match d {
                Decor::Italic => ("<i>", "</i>"),
                Decor::Oblique => ("<em>", "</em>"),
                Decor::Upright => ("<span style=\"font-style:normal;\">", "</span>"),
                Decor::SmallCaps => ("<span style=\"font-variant:small-caps;\">", "</span>"),
                Decor::FullCaps => ("<span style=\"font-variant:normal;\">", "</span>"),
                Decor::Bold => ("<b>", "</b>"),
                Decor::Regular => ("<span style=\"font-weight:normal;\">", "</span>"),
                Decor::NoUnderline => ("<span style=\"text-decoration:none;\">", "</span>"),
                Decor::Underline => ("<span style=\"text-decoration:underline;\">", "</span>"),
                Decor::Sup => ("<sup>", "</sup>"),
                Decor::Sub => ("<sub>", "</sub>"),
                Decor::Baseline => ("<span style=\"vertical-align:baseline;\">", "</span>"),
                Decor::Entry => ("  <div class=\"csl-entry\">", "</div>\n"),
                Decor::Block => ("\n\n    <div class=\"csl-block\">", "</div>\n"),
                Decor::LeftMargin => ("\n    <div class=\"csl-left-margin\">", "</div>"),
                Decor::RightInline => ("<div class=\"csl-right-inline\">", "</div>\n  "),
                Decor::Indent => ("<div class=\"csl-indent\">", "</div>\n  "),
                _ => return s,
            },
            Self::Rtf => match d {
                Decor::Italic | Decor::Oblique => ("{\\i{}", "}"),
                Decor::Upright => ("{\\i0{}", "}"),
                Decor::SmallCaps => ("{\\scaps ", "}"),
                Decor::FullCaps => ("{\\scaps0{}", "}"),
                Decor::Bold => ("{\\b{}", "}"),
                Decor::Regular => ("{\\b0{}", "}"),
                Decor::Underline => ("{\\ul{}", "}"),
                Decor::Sup => ("\\super ", "\\nosupersub{}"),
                Decor::Sub => ("\\sub ", "\\nosupersub{}"),
                Decor::Block => ("\\line{}", "\\line\r\n"),
                Decor::LeftMargin => ("", "\\tab "),
                Decor::RightInline => ("", "\r\n"),
                Decor::Indent => ("\n\\tab ", "\\line\r\n"),
                _ => return s,
            },
            Self::Text => match d {
                Decor::Entry => ("", "\n"),
                Decor::Block => ("\n", ""),
                Decor::LeftMargin => ("", " "),
                Decor::Indent => ("\n    ", ""),
                _ => return s,
            },
            Self::Markdown => match d {
                Decor::Italic | Decor::Oblique => return around("*", &s),
                Decor::Bold => return around("**", &s),
                // Inside `*…*` another pair ends it.
                Decor::Upright => return around("*", &s),
                Decor::Regular => return around("**", &s),
                Decor::Sup => ("<sup>", "</sup>"),
                Decor::Sub => ("<sub>", "</sub>"),
                Decor::Entry => ("", "\n"),
                Decor::Block | Decor::Indent => ("  \n", ""),
                Decor::LeftMargin => ("", " "),
                _ => return s,
            },
        };
        format!("{before}{s}{after}")
    }

    /// `text`, which is `raw` as the format has it, as a link to where `raw` leads.
    pub(crate) fn link(self, d: Decor, raw: &str, text: String) -> String {
        let to = address(d, raw);
        match self {
            Self::Html => format!("<a href=\"{}\">{text}</a>", to.replace('&', "&#38;").replace('<', "&#60;").replace('>', "&#62;").replace('"', "&#34;")),
            Self::Markdown => {
                let to: String = to.chars().map(|c| match c {
                    '(' | ')' | '<' | '>' | '\\' | '\0'..=' ' | '\u{7f}' => format!("%{:02X}", u32::from(c)),
                    c => c.to_string(),
                }).collect();
                format!("[{text}]({to})")
            }
            Self::Rtf | Self::Text => text,
        }
    }

    fn quoted(self, open: &str, s: &str, close: &str) -> String {
        // The marks are the style's own words: citeproc-js puts them in a page as they are, tags and all.
        format!("{}{s}{}", self.escape(open), self.escape(close))
    }
}

/// Whether what is after an `&` makes a character of it: `lt;`, `#38;`.
fn entity(after: &str) -> bool {
    let name = after.trim_start_matches('#');
    let end = name.find(|c: char| !c.is_ascii_alphanumeric()).unwrap_or(name.len());
    end > 0 && name.get(end..).is_some_and(|s| s.starts_with(';'))
}

/// Markdown's marks must touch what they hold: a space at either end stays outside.
fn around(mark: &str, s: &str) -> String {
    let inner = s.trim_matches(space);
    if inner.is_empty() {
        return s.to_owned();
    }
    let start = s.len() - s.trim_start_matches(space).len();
    let before = s.get(..start).unwrap_or_default();
    let after = s.get(start + inner.len()..).unwrap_or_default();
    format!("{before}{mark}{inner}{mark}{after}")
}

/// Where an address leads. A URL without a scheme is a web page, not a DOI as citeproc-js has it.
fn address(d: Decor, s: &str) -> String {
    if s.starts_with("http://") || s.starts_with("https://") {
        return s.to_owned();
    }
    let before = if d == Decor::Doi { "https://doi.org/" } else { "http://" };
    format!("{before}{s}")
}

fn html(s: &str, out: &mut String) {
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '&' => out.push_str("&#38;"),
            '<' => out.push_str("&#60;"),
            '>' => out.push_str("&#62;"),
            c if space(c) && chars.peek().is_some_and(|n| space(*n)) => {
                chars.next();
                out.push_str("\u{a0} ");
            }
            c => match (!c.is_ascii()).then(|| raised(c)).flatten() {
                Some(r) => {
                    out.push_str("<sup>");
                    out.push_str(r);
                    out.push_str("</sup>");
                }
                None => out.push(c),
            },
        }
    }
}

fn rtf(s: &str, out: &mut String) {
    let coded = |c: char, out: &mut String| {
        if u32::from(c) < 0x7f {
            out.push(c);
        } else {
            for u in c.encode_utf16(&mut [0; 2]) {
                write!(out, "\\uc0\\u{u}{{}}").unwrap_or_default();
            }
        }
    };
    for c in s.chars() {
        match c {
            '\\' | '{' | '}' => {
                out.push('\\');
                out.push(c);
            }
            '\t' => out.push_str("\\tab{}"),
            c => match raised(c) {
                Some(r) => {
                    out.push_str("\\super ");
                    r.chars().for_each(|c| coded(c, out));
                    out.push_str("\\nosupersub{}");
                }
                None => coded(c, out),
            },
        }
    }
}
