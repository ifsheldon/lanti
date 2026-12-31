//! The BibTeX fields that copies go without (spec 10): a publisher's entry has the abstract in it, and
//! others the path of a file on this computer, which no bibliography has a use for. One setting for
//! every project, a row in Settings ▸ General whose button opens the list of them. Before an export the
//! same kind of list has the fields its items have, with the setting's ticked, and a button that opens
//! this one over it (`export`).

use super::field_editor::{self, Typed};
use super::{ask, export, first_run};
use crate::app::App;
use crate::chrome::TNUM;
use crate::settings::setting;
use lanti_library::bibliography::Which;
use lanti_library::bibtex::{is_field_name, same_field};
use lanti_library::export::Target;
use lanti_library::without::{Without, can_go};
use reader_i18n::t;
use rune::{El, ScrollSpec, Tx, col, el, icon, row, text};
use rune_kit::{Button, ButtonVariant, Checkbox, ControlSize, Kit, ScrollBar};
use rune_theme_opencode::icons as ic;

/// The settings file's.
const KEY: &str = "library.fields-left-out";
/// Unless it is set.
const FIRST: [&str; 2] = ["abstract", "file"];
/// What people take out of the entries they get, those most have first; the last ones are DBLP's.
const OFFERED: [&str; 20] = [
    "abstract", "file", "keywords", "note", "annote", "url", "urldate", "doi", "eprint", "archiveprefix", "primaryclass", "isbn", "issn", "language", "month", "publisher", "address", "timestamp", "biburl", "bibsource",
];

const NEW: &str = "library-without-new";
const LIST: &str = "library-without-list";

/// The fields copies go without.
pub fn usual() -> Without {
    crate::config::list(KEY).map_or_else(|| Without::new(FIRST), Without::new)
}

/// A field in a list to tick.
pub struct Tick {
    pub name: String,
    pub on: bool,
    /// How many items have it, where that says something.
    pub count: Option<usize>,
}

/// Those ticked.
pub fn ticked(rows: &[Tick]) -> impl Iterator<Item = &str> {
    rows.iter().filter(|r| r.on).map(|r| r.name.as_str())
}

/// The setting's list, open.
pub struct Choosing {
    rows: Vec<Tick>,
    /// Another field's name.
    new: Typed,
}

impl Choosing {
    pub fn composing(&self) -> bool {
        self.new.edit.is_composing()
    }

    /// The name typed is ticked too: false when it can't be, and the field says why.
    fn take(&mut self) -> bool {
        let name = self.new.words().to_ascii_lowercase();
        if name.is_empty() {
            return true;
        }
        if !is_field_name(&name) {
            self.new.fail(t::library_file_field_name_wrong().to_string());
            return false;
        }
        if !can_go(&name) {
            self.new.fail(t::library_field_needed(name));
            return false;
        }
        match self.rows.iter_mut().find(|r| same_field(&r.name, &name)) {
            Some(r) => r.on = true,
            None => self.rows.insert(0, Tick { name, on: true, count: None }),
        }
        self.new = Typed::default();
        true
    }
}

pub fn open(s: &mut App) {
    let usual = usual();
    // What the project's entries have besides: there may be a program's own field among them.
    let here = s.library.data.as_ref().and_then(|d| d.lib.fields(Which::All, Target::Bibtex).ok()).unwrap_or_default();
    let mut rows: Vec<Tick> = usual.names().iter().map(|n| Tick { name: n.clone(), on: true, count: None }).collect();
    for name in OFFERED.into_iter().chain(here.iter().map(|(name, _)| name.as_str())) {
        if !rows.iter().any(|r| same_field(&r.name, name)) {
            rows.push(Tick { name: name.to_string(), on: false, count: None });
        }
    }
    s.library.choosing = Some(Choosing { rows, new: Typed::default() });
}

fn close(s: &mut App) {
    s.library.choosing = None;
}

fn keep(s: &mut App, tx: &mut Tx) {
    let Some(c) = &mut s.library.choosing else { return };
    if !c.take() {
        return tx.focus(NEW, false);
    }
    let (was, now) = (usual(), Without::new(ticked(&c.rows)));
    crate::config::set(KEY, Some(crate::config::array(now.names().iter().map(String::as_str))));
    close(s);
    export::changed(s, &was, &now);
}

/// The row in Settings.
pub fn setting_row(k: &Kit) -> El {
    let usual = usual();
    let words = if usual.is_empty() { t::library_fields_out_none().to_string() } else { usual.names().join(", ") };
    let button = Button::new(words.clone())
        .label_with(move |font, ink| row().gap(4.0).center_y().child(text(words).font(font).color(ink).truncate().max_w(220.0)).child(icon(&ic::CHEVRON_DOWN, 12.0).color(ink)))
        .variant(ButtonVariant::Neutral)
        .control_size(ControlSize::Small)
        .on_press(open)
        .build(k)
        .key("library-fields-left-out")
        .hit_slop_xy(0.0, 2.0);
    setting(k, "fields-left-out", t::library_fields_out(), Some(t::library_fields_out_about()), Some(button))
}

/// The list over the window, while it's open.
pub fn dialog(s: &App, k: &Kit, layer: &mut Vec<El>) -> bool {
    let Some(c) = &s.library.choosing else { return false };
    let toggle = |s: &mut App, i: usize| {
        if let Some(r) = s.library.choosing.as_mut().and_then(|c| c.rows.get_mut(i)) {
            r.on = !r.on;
        }
    };
    let new = first_run::field(&c.new.edit, NEW, t::library_file_add_field(), c.new.error().is_some(), k).placeholder(t::library_file_add_field().to_string(), k.c.text_faint);
    let new = field_editor::typing(new, |s| s.library.choosing.as_mut().map(|c| &mut c.new)).w_full().on_submit(|s: &mut App, tx: &mut Tx| {
        let Some(c) = &mut s.library.choosing else { return };
        if c.new.words().is_empty() {
            keep(s, tx);
        } else if c.take() {
            tx.scroll_to_instant(LIST, 0.0, 0.0);
        }
    });
    let new = field_editor::with_error(new, "library-without-error", &c.new, k);
    let buttons = ask::buttons().child(el().grow(1.0)).child(ask::cancel("library-without-cancel", close, k)).child(ask::submit("library-without-done", t::done(), keep, k));
    ask::dialog("library-without", t::library_fields_out(), Some(t::library_fields_out_about().into()), close, k)
        .child(list(&c.rows, toggle, k))
        .child(row().w_full().px(16.0).pt(12.0).child(new))
        .child(buttons)
        .build(k, layer);
    true
}

/// How tall a row is, and how many show before the list scrolls: half a row says that there are more.
const ROW_H: f32 = 28.0;
const SHOWN: f32 = 9.5;

/// Fields to tick, of which `toggle` turns one over by its place. The whole line is the box's. It is
/// what gives way in a low window, not the buttons under it.
pub fn list(rows: &[Tick], toggle: fn(&mut App, usize), k: &Kit) -> El {
    let c = &k.c;
    let rows_of = rows.iter().enumerate().map(|(i, r)| {
        let (name, mono) = (r.name.clone(), k.ty.mono);
        let mut tick = Checkbox::new(r.on).label(r.name.clone()).label_with(move |_, ink| text(name).font(mono).color(ink).truncate()).on_toggle(move |s: &mut App| toggle(s, i));
        if let Some(n) = r.count {
            tick = tick.description(t::library_items(n as u64)).hide_description();
        }
        tick.build(k)
            .key(format!("{LIST}-{}", r.name))
            .w_full()
            .h(ROW_H)
            .px(8.0)
            .radius(k.radius.md)
            .hover(c.hover)
            .child(el().grow(1.0))
            .children(r.count.map(|n| text(n.to_string()).font(k.ty.small.features(TNUM)).color(c.text_faint).a11y_hidden()))
    });
    col().key(LIST).w_full().shrink().min_h(0.0).max_h(SHOWN * ROW_H).scroll(ScrollSpec::default()).child(col().w_full().px(8.0).children(rows_of)).scroll_bar(k)
}
