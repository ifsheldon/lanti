//! What the two lists of colours of one's own share: the marks' (`mark_color.rs`) and the pages'
//! (`page_color.rs`).

use reader_i18n::t;
use rune_kit::ColorPickerLabel;
use std::sync::Mutex;

/// A name with a number or a code in it, as a label or a command's title that lasts as long as the
/// app: one is made for each.
pub fn lasting(words: String) -> &'static str {
    static MADE: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());
    let mut made = MADE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(w) = made.iter().find(|w| **w == words) {
        return w;
    }
    let words: &'static str = words.leak();
    made.push(words);
    words
}

/// The picker's parts in words.
pub fn picker_label(l: ColorPickerLabel) -> Option<String> {
    match l {
        ColorPickerLabel::Square => Some(t::page_colour_shade().into()),
        ColorPickerLabel::SquareValue { saturation, brightness } => Some(format!("{saturation}%, {brightness}%")),
        ColorPickerLabel::Hue => Some(t::page_colour_hue().into()),
        ColorPickerLabel::Hex => Some(t::page_colour_code().into()),
        _ => None,
    }
}
