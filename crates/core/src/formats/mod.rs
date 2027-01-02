//! Built-in non-PDF format plugins: the deterministic test format and EPUB.

#[cfg(feature = "format-epub")]
pub mod epub;
#[cfg(feature = "format-epub")]
mod marks;
#[cfg(any(test, feature = "test-format"))]
pub mod test_format;