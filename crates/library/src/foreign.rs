//! What reading another program's marks takes, whether from an XFDF file (`xfdf`) or from a PDF's
//! pages (`lanti-library-pdf`): both write dates, fonts and a text box's look alike.

use crate::annotation::{Annotation, Json};
use crate::color::{self, Shade};
use std::fmt::Write as _;

/// What marks another program was told not to show are counted under.
pub const UNSEEN: &str = "hidden";

/// Whether `name` is an id as `annotate::new_id` makes them, so ours.
pub fn is_own_id(name: &str) -> bool {
    (4..=8).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_digit() || b.is_ascii_lowercase()) && !name.bytes().all(|b| b.is_ascii_digit())
}

/// A reply's words at the end of what it answers, the record having one comment and no replies.
pub fn join_reply(parent: &mut Annotation, by: Option<&str>, words: &str) {
    let mut all = parent.get("comment").and_then(Json::as_str).map_or_default(|c| format!("{c}\n\n"));
    if let Some(by) = by.filter(|b| !b.is_empty()) {
        write!(all, "{by}: ").unwrap_or_default();
    }
    all.push_str(words);
    parent.set("comment", Json::Str(all));
}

/// `2026-12-20T10:00:00Z` (or `+08:00`) as `D:20261220100000Z` (or `+08'00'`).
pub(crate) fn pdf_date(s: &str) -> Option<String> {
    let (date, rest) = s.split_once(['T', ' '])?;
    let digits = |s: &str| s.chars().filter(char::is_ascii_digit).collect::<String>();
    let (time, zone) = rest.split_at(rest.find(['Z', '+', '-']).unwrap_or(rest.len()));
    let time = digits(time.split('.').next().unwrap_or_default());
    let date = digits(date);
    if date.len() != 8 || time.len() != 6 {
        return None;
    }
    let zone = match zone.split_at_checked(1) {
        Some((sign @ ("+" | "-"), z)) => {
            let z = digits(z);
            format!("{sign}{}'{}'", z.get(..2)?, z.get(2..4).unwrap_or("00"))
        }
        _ => "Z".to_string(),
    };
    Some(format!("D:{date}{time}{zone}"))
}

/// The other way; a date with no zone is taken as UTC, there being nothing to tell it by.
pub fn iso_date(s: &str) -> Option<String> {
    let s = s.trim().trim_prefix("D:");
    let n = s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len());
    let (digits, zone) = s.split_at(n);
    if n < 8 {
        return None;
    }
    let part = |at: usize| digits.get(at..at + 2).unwrap_or("00");
    let z: String = zone.chars().filter(char::is_ascii_digit).collect();
    let zone = match zone.chars().next() {
        Some(sign @ ('+' | '-')) if z.bytes().any(|b| b != b'0') => format!("{sign}{}:{}", z.get(..2)?, z.get(2..4).unwrap_or("00")),
        _ => "Z".to_string(),
    };
    Some(format!("{}-{}-{}T{}:{}:{}{zone}", digits.get(..4)?, part(4), part(6), part(8), part(10), part(12)))
}

/// The standard fonts as a text box's appearance names them, and as the record does.
pub(crate) const STANDARD: [(&str, &str); 12] = [
    ("Helv", "Helvetica"),
    ("HeBo", "Helvetica-Bold"),
    ("HeOb", "Helvetica-Oblique"),
    ("HeBO", "Helvetica-BoldOblique"),
    ("TiRo", "Times-Roman"),
    ("TiBo", "Times-Bold"),
    ("TiIt", "Times-Italic"),
    ("TiBI", "Times-BoldItalic"),
    ("Cour", "Courier"),
    ("CoBo", "Courier-Bold"),
    ("CoOb", "Courier-Oblique"),
    ("CoBO", "Courier-BoldOblique"),
];

/// How a text box's words are set: its style, then its appearance, then its rich text's style,
/// the first that says each thing.
#[derive(Default)]
pub struct Style {
    pub color: Option<[u8; 3]>,
    /// Its frame's colour.
    pub edge: Option<[u8; 3]>,
    pub size: Option<f64>,
    /// None for Helvetica.
    pub font: Option<String>,
}

impl Style {
    /// From the annotation's `/DS` and `/DA` in a PDF.
    pub fn of_pdf(css: Option<&str>, da: Option<&str>) -> Style {
        let mut s = Style::default();
        if let Some(css) = css {
            s.css(css);
        }
        if let Some(da) = da {
            s.appearance(da);
        }
        s.checked()
    }

    pub(crate) fn checked(mut self) -> Style {
        self.size = self.size.filter(|v| v.is_finite() && *v > 0.0).map(|v| v.clamp(4.0, 144.0));
        self
    }

    pub(crate) fn css(&mut self, css: &str) {
        let points = |v: &str| v.trim().strip_suffix("pt").and_then(|v| v.trim().parse::<f64>().ok());
        for (k, v) in css.split(';').filter_map(|d| d.split_once(':')) {
            let v = v.trim();
            match k.trim().to_ascii_lowercase().as_str() {
                "color" => self.color = self.color.or_else(|| color::parse(v, Shade::Dark)),
                "font-size" => self.size = self.size.or_else(|| points(v)),
                "font-family" => self.family(v),
                // `12pt Helvetica`, `Helvetica 12pt`, and `'Times New Roman',serif 9pt`.
                "font" => {
                    let size = v.split_whitespace().find_map(points);
                    self.size = self.size.or(size);
                    let name: Vec<&str> = v.split_whitespace().filter(|w| points(w).is_none() && !matches!(*w, "bold" | "italic" | "normal")).collect();
                    self.family(&name.join(" "));
                }
                _ => {}
            }
        }
    }

    fn family(&mut self, name: &str) {
        let name = name.split(',').next().unwrap_or_default().trim().trim_matches(['\'', '"']);
        if self.font.is_none() && !name.is_empty() && name.len() < 100 {
            self.font = record_font(name);
        }
    }

    /// `1 0 0 RG 0 0 1 rg /Helv 12 Tf`.
    pub(crate) fn appearance(&mut self, da: &str) {
        let w: Vec<&str> = da.split_whitespace().collect();
        let shade = |op: &str, n: usize| {
            let at = w.iter().position(|x| *x == op)?;
            let v: Vec<f64> = w.get(at.checked_sub(n)?..at)?.iter().filter_map(|x| x.parse::<f64>().ok()).filter(|v| (0.0..=1.0).contains(v)).collect();
            (v.len() == n).then(|| [v[0], v[n / 2], v[n - 1]].map(byte))
        };
        self.color = self.color.or_else(|| shade("rg", 3)).or_else(|| shade("g", 1));
        self.edge = self.edge.or_else(|| shade("RG", 3)).or_else(|| shade("G", 1));
        if let Some(at) = w.iter().position(|x| *x == "Tf").filter(|at| *at >= 2) {
            self.size = self.size.or_else(|| w[at - 1].parse().ok());
            if self.font.is_none()
                && let Some(f) = STANDARD.iter().find(|f| w[at - 2].trim_start_matches('/') == f.0)
            {
                self.font = record_font(f.1);
            }
        }
    }
}

#[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "0 to 1 checked by the caller")]
fn byte(v: f64) -> u8 {
    (v * 255.0).round() as u8
}

/// A font as the record names it: none for Helvetica, which a text box is in when nothing is said.
fn record_font(name: &str) -> Option<String> {
    match name {
        "Helvetica" | "Helv" | "Arial" => None,
        "Times" | "Times New Roman" | "TimesNewRoman" | "TiRo" => Some("Times-Roman".into()),
        "Courier New" | "Cour" => Some("Courier".into()),
        n => Some(n.to_string()),
    }
}
