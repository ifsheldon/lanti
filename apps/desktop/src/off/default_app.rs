//! Being the default PDF reader, without the `fs` feature (the browser build: the system's file
//! associations aren't the page's to change): never offered. The real module is src/default_app.rs.

use crate::app::App;
use rune::El;
use rune_kit::Kit;

pub fn news() -> bool {
    false
}
pub fn refresh() {}
pub fn settle(_s: &mut App) {}
pub fn opened(_s: &mut App) {}
pub fn focused(_s: &mut App) {}
pub fn acted(_s: &mut App) {}
pub fn toast(_s: &App, _k: &Kit, _window_w: Option<f32>) -> Option<El> {
    None
}

pub fn can_ask() -> bool {
    false
}

pub fn asked(_: &mut App, _: bool) {}
