//! What kinds of annotation there are, and what each is like when its record doesn't say: the one
//! list that whatever makes, reads, draws, names or exports a mark goes by.

use crate::color::{self, Shade};

/// The kind of a mark: the word a record has under `kind` (spec 5.1). One with another word, a later
/// version's or another program's, is kept in the file as it is, and not drawn:
/// [`Annotation::kind_word`](crate::Annotation::kind_word) gives that.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MarkKind {
    Highlight,
    Underline,
    Squiggly,
    StrikeOut,
    /// An icon, whose comment is what it is for.
    Note,
    /// Handwriting.
    Ink,
    Square,
    Circle,
    /// A line, with an arrow's head or without.
    Line,
    Polygon,
    /// Lines from one point to the next, not closed.
    PolyLine,
    Caret,
    /// A text box.
    FreeText,
}

impl MarkKind {
    /// Every kind, those made from a quote first.
    pub const ALL: [MarkKind; 13] = [
        MarkKind::Highlight,
        MarkKind::Underline,
        MarkKind::Squiggly,
        MarkKind::StrikeOut,
        MarkKind::Note,
        MarkKind::Ink,
        MarkKind::Square,
        MarkKind::Circle,
        MarkKind::Line,
        MarkKind::Polygon,
        MarkKind::PolyLine,
        MarkKind::Caret,
        MarkKind::FreeText,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            MarkKind::Highlight => "highlight",
            MarkKind::Underline => "underline",
            MarkKind::Squiggly => "squiggly",
            MarkKind::StrikeOut => "strikeout",
            MarkKind::Note => "note",
            MarkKind::Ink => "ink",
            MarkKind::Square => "square",
            MarkKind::Circle => "circle",
            MarkKind::Line => "line",
            MarkKind::Polygon => "polygon",
            MarkKind::PolyLine => "polyline",
            MarkKind::Caret => "caret",
            MarkKind::FreeText => "freetext",
        }
    }

    pub fn parse(s: &str) -> Option<MarkKind> {
        MarkKind::ALL.into_iter().find(|k| k.as_str() == s)
    }

    /// Its `/Subtype` in a PDF.
    pub fn subtype(self) -> &'static str {
        match self {
            MarkKind::Highlight => "Highlight",
            MarkKind::Underline => "Underline",
            MarkKind::Squiggly => "Squiggly",
            MarkKind::StrikeOut => "StrikeOut",
            MarkKind::Note => "Text",
            MarkKind::Ink => "Ink",
            MarkKind::Square => "Square",
            MarkKind::Circle => "Circle",
            MarkKind::Line => "Line",
            MarkKind::Polygon => "Polygon",
            MarkKind::PolyLine => "PolyLine",
            MarkKind::Caret => "Caret",
            MarkKind::FreeText => "FreeText",
        }
    }

    pub fn of_subtype(s: &str) -> Option<MarkKind> {
        MarkKind::ALL.into_iter().find(|k| k.subtype() == s)
    }

    /// Whether it is on text: its place is `quads`, and its `quote` the text under them.
    pub fn on_text(self) -> bool {
        matches!(self, MarkKind::Highlight | MarkKind::Underline | MarkKind::Squiggly | MarkKind::StrikeOut)
    }

    /// Whether it can be made from a quote ([`annotate::add`](crate::annotate::add)): a mark on
    /// text, or a note, which goes over it.
    pub fn takes_quote(self) -> bool {
        self.on_text() || self == MarkKind::Note
    }

    /// Whether it is drawn with a line, which has a width.
    pub fn has_line(self) -> bool {
        matches!(self, MarkKind::Ink | MarkKind::Square | MarkKind::Circle | MarkKind::Line | MarkKind::Polygon | MarkKind::PolyLine)
    }

    /// Which of a named colour's two it has.
    pub fn shade(self) -> Shade {
        if matches!(self, MarkKind::Highlight | MarkKind::Note) { Shade::Light } else { Shade::Dark }
    }

    /// Its colour when nothing says another, in its shade: yellow for a mark on text and a note,
    /// black for what is drawn.
    pub fn usual_color(self) -> [u8; 3] {
        color::parse(if self.takes_quote() { "yellow" } else { "black" }, self.shade()).unwrap_or_default()
    }

    /// How opaque it is when nothing says otherwise: a highlight lets its text through, the rest
    /// don't.
    pub fn usual_opacity(self) -> f64 {
        if self == MarkKind::Highlight { 0.4 } else { 1.0 }
    }
}

/// The words of `kinds`, for a message.
pub fn words(kinds: impl IntoIterator<Item = MarkKind>) -> String {
    kinds.into_iter().map(MarkKind::as_str).collect::<Vec<_>>().join(", ")
}
