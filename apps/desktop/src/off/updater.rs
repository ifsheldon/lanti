//! Updates without the `updates` feature outside a browser (a build made only to check it): never
//! checked. The real module is src/updater; the browser build's is src/updater/web.rs.

pub const BUILT: bool = false;

pub fn on_quit(_relaunch: bool) -> bool {
    false
}

pub mod view {
    use crate::app::App;
    use rune::{El, Tx};
    use rune_kit::Kit;

    #[derive(Default)]
    pub struct Updates;

    impl Updates {
        pub fn forget(&mut self) {}
    }

    pub fn start() {}
    pub fn poll(_: &mut App, _: &mut Tx) -> bool {
        false
    }
    pub fn quit_cancelled(s: &App) {
        s.shared.restarting.set(false);
    }
    pub fn menu_title() -> &'static str {
        reader_i18n::t::check_for_updates()
    }
    pub fn menu_action(_: &mut App, _: &mut Tx) {}
    pub fn update_now(_: &mut App, _: &mut Tx) {}
    pub fn badge(_: &App, _: &Kit, button: El) -> El {
        button
    }
    pub fn popup_item() -> Option<crate::own_menu::Item> {
        None
    }
    pub fn has_toast(_: &App) -> bool {
        false
    }
    pub fn toast(_: &App, _: &Kit, _: Option<f32>) -> Option<El> {
        None
    }
    pub fn settings(_: &App, _: &Kit) -> Option<El> {
        None
    }

    pub fn check_setting(_: &Kit) -> Option<El> {
        None
    }
}
