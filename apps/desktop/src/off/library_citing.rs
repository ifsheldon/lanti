//! Citing in a style in the browser build: the styles are 2.3 MB the page would have to load, for
//! one paper to look at. The names the rest of the library uses, doing nothing; the real module is
//! src/library/citing.

use crate::app::App;
use crate::library::backend::moves::{Restyle, Restyled};
use crate::library::export::Scope;
use crate::own_menu::Item as MenuItem;
use lanti_library::Item;
use reader_i18n::t;
use rune::{El, Tx};
use rune_kit::Kit;

#[derive(Default)]
pub struct State;

impl State {
    pub fn open(&self) -> bool {
        false
    }
    pub fn composing(&self) -> bool {
        false
    }
    pub fn close(&mut self) {}
}

pub fn loading(_s: &App) -> bool {
    false
}
pub fn poll(_s: &mut App, _tx: &mut Tx) -> bool {
    false
}
pub fn window_open(_: &App) -> bool {
    false
}

pub fn dialog(_s: &App, _k: &Kit, _layer: &mut Vec<El>, _window_w: f32) -> bool {
    false
}
pub fn entry(_s: &App, _item: &Item, _k: &Kit, _dark: bool) -> Option<El> {
    None
}
pub fn setting(_s: &App, _k: &Kit) -> Option<El> {
    None
}
pub fn copy_bibliography(_s: &mut App, _tx: &mut Tx) {}
pub fn copy_citation(_s: &mut App, _tx: &mut Tx) {}
pub fn create(_s: &mut App, _tx: &mut Tx) {}
pub fn can_create(_s: &App) -> bool {
    false
}
pub fn change_style(_s: &mut App, _tx: &mut Tx) {}
/// Never shown: the menus that have it are for a library on a disk.
pub fn scope_row() -> MenuItem {
    MenuItem::new("create-bibliography", t::library_create_bibliography())
}
pub fn picked(_s: &mut App, _picked: &str, _scope: impl FnOnce(&App) -> Scope) -> bool {
    false
}

/// Nothing here asks for it.
pub fn restyle(_r: &Restyle) -> Result<Restyled, String> {
    Err(String::new())
}
