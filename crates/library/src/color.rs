//! A mark's colour: `#rrggbb` in the annotation file (spec 5.1), what the mark is on paper. The
//! command line takes a name too, and so does a file written by hand: a name is one of the app's
//! own colours, in the shade the app gives that kind of mark.

/// The names, each with its two shades: a highlight's and a note's, which is light, and a line's
/// or a letter's, which is dark enough to read. The first six are the app's tools' (as
/// `edit/markup.rs` draws them from its theme), the last two those the app offers to begin with as
/// colours of one's own.
pub const NAMED: [(&str, [u8; 3], [u8; 3]); 8] = [
    ("yellow", [0xff, 0xb7, 0x02], [0xff, 0xb7, 0x02]),
    ("green", [0x02, 0x95, 0x00], [0x00, 0x3d, 0x00]),
    ("blue", [0x00, 0x48, 0xff], [0x00, 0x24, 0xb5]),
    ("purple", [0x63, 0x16, 0x6c], [0x4d, 0x0e, 0x55]),
    ("red", [0xf8, 0x16, 0x0b], [0xb3, 0x08, 0x02]),
    ("black", [0x42, 0x45, 0x45], [0x03, 0x04, 0x04]),
    ("orange", ORANGE, ORANGE),
    ("pink", PINK, PINK),
];

pub const ORANGE: [u8; 3] = [0xff, 0x72, 0x04];
pub const PINK: [u8; 3] = [0xf2, 0x4b, 0x9a];

/// Which of a named colour's two is meant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shade {
    Light,
    Dark,
}

impl Shade {
    /// The one a mark of `kind` has.
    pub fn of(kind: &str) -> Shade {
        if matches!(kind, "highlight" | "note") { Shade::Light } else { Shade::Dark }
    }
}

/// `#rrggbb` (or `#rgb`), or a name, in its `shade`.
pub fn parse(s: &str, shade: Shade) -> Option<[u8; 3]> {
    let s = s.trim();
    if let Some(h) = s.strip_prefix('#') {
        if !h.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let v = u32::from_str_radix(h, 16).ok()?;
        let [_, r, g, b] = v.to_be_bytes();
        return match h.len() {
            6 => Some([r, g, b]),
            3 => Some([g & 15, b >> 4, b & 15].map(|d| d * 17)),
            _ => None,
        };
    }
    NAMED.iter().find(|n| n.0.eq_ignore_ascii_case(s)).map(|n| match shade {
        Shade::Light => n.1,
        Shade::Dark => n.2,
    })
}

/// As the file writes it.
pub fn hex([r, g, b]: [u8; 3]) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// What a colour can be, for an error.
pub fn accepted() -> String {
    format!("#rrggbb, or one of {}", NAMED.map(|n| n.0).join(", "))
}
