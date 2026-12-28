//! What a style writes, as a tree: citeproc-js' blobs. Each is a text or a list, with what goes
//! before, after and between, and how it looks.

use crate::case::Case;
use crate::locale::Gender;

/// One way a text is made to look, or a job its place in the entry gives it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Decor {
    Italic,
    Oblique,
    Upright,
    SmallCaps,
    FullCaps,
    Bold,
    Regular,
    Light,
    Underline,
    NoUnderline,
    Sup,
    Sub,
    Baseline,
    Quotes,
    InnerQuotes,
    NoQuotes,
    /// Periods were taken out when it was written.
    StripPeriods,
    Block,
    LeftMargin,
    RightInline,
    Indent,
    /// One entry of a bibliography.
    Entry,
    /// The text is an address, and a link to it.
    Url,
    /// The text is a DOI, whose link is made of it.
    Doi,
    /// Text the entry says keeps its own look.
    Bare,
}

/// The attribute a decoration is a value of.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Attr {
    Style,
    Variant,
    Weight,
    Underline,
    Align,
    Quotes,
    Strip,
    Display,
    Entry,
    Link,
    Class,
}

impl Decor {
    pub const fn attr(self) -> Attr {
        match self {
            Self::Italic | Self::Oblique | Self::Upright => Attr::Style,
            Self::SmallCaps | Self::FullCaps => Attr::Variant,
            Self::Bold | Self::Regular | Self::Light => Attr::Weight,
            Self::Underline | Self::NoUnderline => Attr::Underline,
            Self::Sup | Self::Sub | Self::Baseline => Attr::Align,
            Self::Quotes | Self::InnerQuotes | Self::NoQuotes => Attr::Quotes,
            Self::StripPeriods => Attr::Strip,
            Self::Block | Self::LeftMargin | Self::RightInline | Self::Indent => Attr::Display,
            Self::Entry => Attr::Entry,
            Self::Url | Self::Doi => Attr::Link,
            Self::Bare => Attr::Class,
        }
    }

    /// The value `normal`: it says something only inside what isn't.
    pub const fn normal(self) -> bool {
        matches!(self, Self::Upright | Self::FullCaps | Self::Regular)
    }

    /// What holds the whole entry or a column of it: it goes outside the prefix and suffix.
    pub const fn outer(self) -> bool {
        matches!(self.attr(), Attr::Display | Attr::Entry)
    }

    /// What it is on leads somewhere.
    pub const fn link(self) -> bool {
        matches!(self, Self::Url | Self::Doi)
    }

    pub const fn quotes(self) -> bool {
        matches!(self, Self::Quotes | Self::InnerQuotes)
    }
}

/// How a piece of a style looks: its affixes, delimiter, case and decorations.
#[derive(Clone, Default, Debug)]
pub struct Look {
    pub prefix: String,
    pub suffix: String,
    pub delimiter: Option<String>,
    pub case: Option<Case>,
    pub decor: Vec<Decor>,
}

#[derive(Clone, Debug)]
pub enum Body {
    Text(String),
    Many(Vec<Blob>),
}

impl Default for Body {
    fn default() -> Self {
        Self::Many(Vec::new())
    }
}

/// Where a number stands in a run of numbers.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Status {
    #[default]
    Start,
    End,
    Successor,
    SuccessorOfSuccessor,
    Suppress,
    Seen,
}

/// How a number is written.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Numeral {
    #[default]
    Plain,
    Roman,
    Ordinal,
    LongOrdinal,
    /// `a`, `b`, … after a year.
    Suffix,
}

/// A number that may join its neighbours in a range.
#[derive(Clone, Debug, Default)]
pub struct Num {
    pub num: i64,
    pub particle: String,
    pub numeral: Numeral,
    pub gender: Option<Gender>,
    pub status: Status,
    pub successor: String,
    pub range: Option<String>,
    pub splice: String,
    pub no_splice: bool,
    /// The delimiter before it has been written.
    pub delimited: bool,
}

/// What kind of name it is, which decides what joins it to the next.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Who {
    #[default]
    Other,
    Institution,
    /// Family name first.
    Inverted,
}

#[derive(Clone, Default, Debug)]
pub struct Blob {
    pub body: Body,
    pub num: Option<Box<Num>>,
    pub prefix: String,
    pub suffix: String,
    pub delimiter: Option<String>,
    pub case: Option<Case>,
    pub decor: Vec<Decor>,
    /// Its own and its ancestors' decorations when it was put in its place, its own first.
    pub alldecor: Vec<Decor>,
    /// The language its terms are in (an index into the engine's locales).
    pub locale: Option<usize>,
    /// The entry whose first field it is, set in a column of its own.
    pub first_field: Option<usize>,
    /// Found again by it, when what was written is to change.
    pub mark: u32,
    pub who: Who,
    /// The full stop after it ends a sentence, and gives way to a comma.
    pub stop: bool,
}

impl Blob {
    pub fn new(body: Body, look: &Look) -> Self {
        Self {
            body,
            prefix: look.prefix.clone(),
            suffix: look.suffix.clone(),
            delimiter: look.delimiter.clone(),
            case: look.case,
            decor: look.decor.clone(),
            alldecor: look.decor.clone(),
            ..Self::default()
        }
    }

    pub fn text(s: impl Into<String>) -> Self {
        Self { body: Body::Text(s.into()), ..Self::default() }
    }

    pub const fn kids(&self) -> Option<&Vec<Self>> {
        match &self.body {
            Body::Many(k) => Some(k),
            Body::Text(_) => None,
        }
    }

    pub const fn kids_mut(&mut self) -> Option<&mut Vec<Self>> {
        match &mut self.body {
            Body::Many(k) => Some(k),
            Body::Text(_) => None,
        }
    }

    pub fn is_empty(&self) -> bool {
        match &self.body {
            _ if self.num.is_some() => false,
            Body::Many(k) => k.is_empty(),
            Body::Text(t) => t.is_empty(),
        }
    }

    /// Puts a blob in it, which takes its decorations as an ancestor's.
    pub fn push(&mut self, mut b: Self) {
        b.alldecor.extend_from_slice(&self.alldecor);
        if let Body::Many(k) = &mut self.body {
            k.push(b);
        }
    }

    /// The blob marked so, in it.
    pub fn find(&mut self, mark: u32) -> Option<&mut Self> {
        if self.mark == mark {
            return Some(self);
        }
        self.kids_mut()?.iter_mut().find_map(|k| k.find(mark))
    }

    /// Takes out what came out empty.
    pub fn purge(&mut self) {
        if let Body::Many(k) = &mut self.body {
            k.retain_mut(|b| {
                b.purge();
                !b.is_empty()
            });
        }
    }
}
