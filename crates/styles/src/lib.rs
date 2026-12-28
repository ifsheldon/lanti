//! The citation styles: those that come with the program, those the person added, and entries laid
//! out in one of them.
//!
//! The engine (`ref-styles`) knows a style by its text and entries by CSL's data. Here is what is
//! around it: where a style is and which one is meant ([`Styles`]), an entry of a bibliography as
//! that data, and the text whole, as HTML, RTF, Markdown or plain ([`render`]).

mod abbreviations;
mod check;
mod find;
mod pack;
pub mod render;
mod shelf;

pub use check::{MOST, Problem, check};
pub use find::{COMMON, Filter, search};
pub use pack::{Entry, Kind, Pack};
pub use ref_styles::Format;
pub use shelf::{Added, LARGEST, Shared, Style, Styles, Unread, file_name, id_now, is_file, read};

/// What went wrong: a word for programs, and a sentence.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    pub code: &'static str,
    pub message: String,
}

impl Error {
    pub(crate) fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self { code, message: message.into() }
    }

    /// The same, said of the style `id`.
    fn of(self, id: &str) -> Self {
        Self { message: format!("{id}: {}", self.message), ..self }
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for Error {}

pub type Result<T> = std::result::Result<T, Error>;
