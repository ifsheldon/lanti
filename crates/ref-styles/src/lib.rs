#![doc = include_str!("../README.md")]
//!
//! # How it is used
//!
//! A [`Style`] is read once and kept. An [`Engine`] is a style in one language and one format, with the [`Item`]s it is run
//! over; it writes [`Citation`]s and a [`Bibliography`]. The words of the languages come from [`Locales`], the caller's.
//!
//! The code is a port of citeproc-js by Frank Bennett (CPAL 1.0 or AGPL 3), whose names stand in the comments.

mod blob;
mod case;
mod chars;
mod cite;
mod dates;
mod disambig;
mod engine;
mod format;
mod item;
mod locale;
mod markup;
mod names;
mod nodes;
mod numbers;
mod particles;
mod punct;
mod queue;
mod registry;
mod style;
mod title;

pub use cite::{Bibliography, Citation, Entry, Part};
pub use engine::{Engine, Locales, Options};
pub use format::Format;
pub use item::{Cite, Item, ItemError, Particles};
pub use locale::primary_locale;
pub use numbers::parse_locator;
pub use style::{Error, Info, Position, SecondField, Style};
