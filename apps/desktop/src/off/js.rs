//! Document scripts without the `scripts` feature (the trial in the browser): nothing runs, and
//! neither the engine nor its parser is in the build. The real module is src/js.rs.

use crate::app::App;
use reader_i18n::t;
use reader_ops::edit::forms::FormField;
use rune::{El, Tx, el};
use rune_kit::Kit;

#[derive(Default)]
pub struct Js;

#[derive(Default)]
pub struct Scripts {
    pub present: bool,
    pub error: Option<FieldError>,
    said: Option<&'static str>,
}

impl Scripts {
    pub(crate) fn holds_editor(&self) -> bool {
        false
    }
}

pub struct FieldError {
    pub field: String,
    pub words: String,
}

pub fn active(_s: &App) -> bool {
    false
}
pub fn handles(_f: &FormField, _trigger: &str) -> bool {
    false
}
pub fn poll(_s: &mut App, _tx: &mut Tx) -> bool {
    false
}
// What a document asks for and doesn't get is said, as in the real module. Sending a form's answers
// is asked about in that module's dialog, so without it none is sent.
pub(crate) fn follow_submit(s: &mut App, _url: &str, _fields: &[String], _flags: u32, _user_initiated: bool) {
    say(s, Some(t::action_submit_scheme_refused()));
}
pub(crate) fn refuse_link(s: &mut App) {
    say(s, Some(t::script_link_refused()));
}
pub(crate) fn refuse_launch(s: &mut App) {
    say(s, Some(t::script_launch_refused()));
}
fn say(s: &mut App, words: Option<&'static str>) {
    if let Some(tab) = s.tab_mut() {
        tab.js.said = words;
    }
}
pub fn opened(_tab: &mut crate::tab::Tab) {}
pub fn joined(_tab: &mut crate::tab::Tab, _page: usize) {}
pub fn found(tab: &mut crate::tab::Tab) {
    tab.js.present = true;
}
pub fn run_script(_s: &mut App, _source: &str) -> bool {
    false
}
pub fn focused(_s: &mut App, _field: &str) {}
pub fn blurred(_s: &mut App, _field: &str) {}
pub fn pressed(_s: &mut App, _field: &str, _down: bool) {}
pub fn hovered(_s: &mut App, _field: &str, _enter: bool) {}
pub fn keystroke(_s: &mut App, _fi: usize, _before: &str, _now: &str) -> Option<(bool, String)> {
    None
}
pub fn commit_text(_s: &mut App, _fi: usize, _text: &str, _key: i64) -> Option<bool> {
    None
}
pub fn toggled(_s: &mut App, _fi: usize, _radio_on: Option<String>) -> bool {
    false
}
pub fn chosen(_s: &mut App, _fi: usize, _picked: Vec<usize>) -> bool {
    false
}
pub fn clicked(_s: &mut App, _fi: usize) {}
pub fn will_save(_s: &mut App, _i: usize) {}
pub fn did_save(_s: &mut App, _i: usize) {}
pub fn will_print(_s: &mut App) {}
pub fn printed(_s: &mut App) {}
pub fn closing(_s: &mut App, _i: usize) {}
pub fn undone(_s: &mut App) {}
pub fn error_for<'a>(_s: &'a App, _name: &str) -> Option<&'a str> {
    None
}
pub fn reread(_s: &mut App) {}
pub fn enabled(_s: &App) -> bool {
    false
}
pub fn setting(_s: &App, _k: &Kit) -> El {
    el()
}
pub fn notice(_s: &App, _k: &Kit) -> Option<El> {
    None
}
pub fn pill(s: &App, k: &Kit) -> Option<El> {
    let title = s.tab()?.js.said?.to_string();
    Some(crate::chrome::error_pill(crate::chrome::Failed { key: "scripts-said", title, about: None, fix: None, details: None, close: |s: &mut App| say(s, None) }, k))
}
pub fn dialog_open(_s: &App) -> bool {
    false
}
pub fn dialogs(_s: &App, _k: &Kit, _layer: &mut Vec<El>) {}
