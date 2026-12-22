//! The page colour: the paper and the ink PDFs are read in (`reader_core::PageTheme`). Not the
//! app's theme, and named so that nobody takes it for that: it changes the pages alone.
//!
//! One setting for every PDF and window, `page-color` in settings.toml: absent for the original,
//! `dark`, `black`, `snow`, `sepia`, or `custom`, two colours of one's own kept in
//! `page-color-custom` (`#e4eddb/#22301f`) whether or not they are the ones chosen. Picked in the
//! toolbar's page layout popover, Settings ▸ Reader, View ▸ Page colour and the palette. View ▸
//! Use dark pages is for one document, until its tab closes (`App::set_dark_pages`); picking a
//! colour ends that.

use crate::app::App;
use reader_core::PageTheme;
use reader_i18n::t;
use rune::{Color, El, TextEdit, Tx, col, row, text};
use rune_kit::{Button, ButtonVariant, ColorPicker, ColorPickerLabel, ControlSize, Hsv, Kit};
use reader_view_core::tiles::solid_color;

pub const KEY: &str = "page-color";
pub const CUSTOM_KEY: &str = "page-color-custom";

/// The colours offered: the named ones, then one's own.
pub const COUNT: usize = PageTheme::NAMED.len() + 1;
const CUSTOM: usize = PageTheme::NAMED.len();

/// One's own before any was picked: the pale green many readers of Chinese set for their eyes.
const START: PageTheme = PageTheme::new([0xe4, 0xed, 0xdb], [0x22, 0x30, 0x1f]);

/// A card's width; three of them and their gaps are as wide as the popover.
const CARD: f32 = 84.0;
const GAP: f32 = 8.0;
pub const W: f32 = CARD * 3.0 + GAP * 2.0;

/// One's own two colours as they are being picked.
pub struct State {
    paper: Picked,
    ink: Picked,
}

#[derive(Default)]
struct Picked {
    hsv: Hsv,
    hex: TextEdit,
}

impl Picked {
    fn put(&mut self, rgb: [u8; 3]) {
        // A gray keeps the hue it was picked with.
        if self.hsv.to_srgb8() != rgb {
            self.hsv = Hsv::from_srgb8(rgb);
        }
        ColorPicker::sync_hex(&mut self.hex, self.hsv);
    }
}

impl State {
    /// As the settings hold them.
    pub fn read() -> State {
        let mut st = State { paper: Picked::default(), ink: Picked::default() };
        st.put(custom());
        st
    }

    fn put(&mut self, c: PageTheme) {
        let rgb = |[r, g, b, _]: [u8; 4]| [r, g, b];
        self.paper.put(rgb(c.paper()));
        self.ink.put(rgb(c.type_color()));
    }

    fn theme(&self) -> PageTheme {
        PageTheme::new(self.paper.hsv.to_srgb8(), self.ink.hsv.to_srgb8())
    }
}

fn custom() -> PageTheme {
    crate::config::string(CUSTOM_KEY).and_then(|c| PageTheme::parse(&c)).unwrap_or(START)
}

/// Which one the settings hold; a name this version doesn't know is the original, and kept.
fn chosen() -> usize {
    match crate::config::string(KEY).as_deref() {
        None => 0,
        Some("custom") => CUSTOM,
        Some(name) => PageTheme::NAMED.iter().position(|n| n.0 == name).unwrap_or(0),
    }
}

fn theme(n: usize) -> PageTheme {
    PageTheme::NAMED.get(n).map_or_else(custom, |c| c.1)
}

/// What a document opens in.
pub fn default() -> PageTheme {
    theme(chosen())
}

/// Colour `n`'s id, the setting's value and its command's ("page-colour-sepia").
pub fn id(n: usize) -> &'static str {
    PageTheme::NAMED.get(n).map_or("custom", |c| c.0)
}

pub fn name(n: usize) -> &'static str {
    match id(n) {
        "original" => t::page_colour_original(),
        "dark" => t::reading_theme_dark(),
        "black" => t::page_colour_black(),
        "snow" => t::page_colour_snow(),
        "sepia" => t::reading_theme_sepia(),
        _ => t::page_colour_custom(),
    }
}

/// The settings changed: one's own colours as they hold them.
pub fn reread(s: &mut App) {
    let c = custom();
    if s.page_color.theme() != c {
        s.page_color.put(c);
    }
}

/// Every PDF in colour `n`, this one too if it had been put in its own.
pub fn set(s: &mut App, n: usize, tx: &mut Tx) {
    crate::config::set(KEY, (n != 0).then(|| id(n)));
    let i = s.active;
    if let Some(tab) = s.tabs.get_mut(i) {
        tab.page_theme_override = None;
    }
    s.apply_page_theme_default();
    tx.instant();
}

/// Whether the page being read is in colour `n`.
pub fn is_on(s: &App, n: usize) -> bool {
    n == shown(s)
}

/// The one the page being read is in: its own (dark pages for this document) or the settings'.
fn shown(s: &App) -> usize {
    match s.tab().and_then(|t| t.page_theme_override) {
        Some(own) => PageTheme::NAMED.iter().position(|n| n.1 == own).unwrap_or(CUSTOM),
        None => chosen(),
    }
}

/// Letters to see a paper and its text colour by: a specimen, the same in every language.
const SPECIMEN: &str = "Aa";

/// The colours as small pages, three to a row, the one on ringed: a roving group, as the theme
/// colours' swatches.
fn cards(s: &App, k: &Kit, now: usize) -> El {
    let card = |n: usize| {
        let on = n == now;
        let theme = if n == CUSTOM { s.page_color.theme() } else { theme(n) };
        let paper = row()
            .w_full()
            .h(40.0)
            .center_y()
            .justify_center()
            .radius(6.0)
            .fill(solid_color(Some(theme.paper())))
            .border(1.0, k.c.border_base)
            .child(text(SPECIMEN).font(k.ty.ui_medium).color(solid_color(Some(theme.type_color()))));
        let label = text(name(n)).font(k.ty.small).color(if on { k.c.text_base } else { k.c.text_muted }).truncate();
        col()
            .key(format!("page-colour-{}", id(n)))
            .w(CARD)
            .gap(4.0)
            .role("radio")
            .checked(on)
            .label(name(n))
            .focusable(true)
            .press_on_return()
            .focus_selected(on)
            .cursor(rune::Cursor::Pointer)
            .child(rune::el().w_full().padding(2.0).radius(10.0).border(2.0, if on { k.c.text_base } else { Color::TRANSPARENT }).child(paper))
            .child(row().w_full().justify_center().child(label))
            .on_press(move |s: &mut App, tx: &mut Tx| set(s, n, tx))
    };
    let rows = [0..3, 3..COUNT].map(|r| row().gap(GAP).children(r.map(card).collect::<Vec<_>>()));
    col().key("page-colours").role("radiogroup").label(t::page_colour()).w(W).gap(GAP).focus_group().children(rows)
}

/// The page layout popover's part.
pub fn section(s: &App, k: &Kit) -> El {
    let now = shown(s);
    let change = (now == CUSTOM).then(|| {
        Button::new(t::page_colour_change())
            .variant(ButtonVariant::Ghost)
            .control_size(ControlSize::Small)
            .on_press(|s: &mut App, tx: &mut Tx| {
                s.layout_open = false;
                crate::settings::open_at(s, "reader", tx);
            })
            .build(k)
            .key("page-colour-change")
    });
    col().gap(8.0).child(text(t::page_colour()).font(k.ty.small).color(k.c.text_muted)).child(cards(s, k, now)).children(change)
}

/// Settings ▸ Reader's rows: the colours, and under them one's own two while they are on.
pub fn settings(s: &App, k: &Kit) -> Vec<El> {
    let now = chosen();
    let mut rows = vec![crate::settings::setting(k, "page-colour", t::page_colour(), Some(t::page_colour_about()), Some(cards(s, k, now)))];
    if now == CUSTOM {
        let of = |st: &State, label: &str, which: fn(&mut State) -> &mut Picked, ink: bool| {
            let p = if ink { &st.ink } else { &st.paper };
            ColorPicker::new(p.hsv)
                .label(label)
                .size(220.0, 110.0)
                .labels(|l| match l {
                    ColorPickerLabel::Square => Some(t::page_colour_shade().into()),
                    ColorPickerLabel::SquareValue { saturation, brightness } => Some(format!("{saturation}%, {brightness}%")),
                    ColorPickerLabel::Hue => Some(t::page_colour_hue().into()),
                    ColorPickerLabel::Hex => Some(t::page_colour_code().into()),
                    _ => None,
                })
                .on_change(move |s: &mut App, hsv, _: &mut Tx| which(&mut s.page_color).hsv = hsv)
                // The pages follow when the pointer lets go: each colour draws them anew.
                .on_commit(|s: &mut App, _, _: &mut Tx| {
                    crate::config::set(CUSTOM_KEY, Some(s.page_color.theme().custom_code()));
                    s.apply_page_theme_default();
                })
                .hex_field(&p.hex, move |s: &mut App| &mut which(&mut s.page_color).hex)
                .build(k)
        };
        let paper = of(&s.page_color, t::page_colour_paper(), |st| &mut st.paper, false);
        let ink = of(&s.page_color, t::page_colour_text(), |st| &mut st.ink, true);
        rows.push(row().key("page-colour-own").w_full().py(12.0).gap(24.0).child(paper.key("own-paper")).child(ink.key("own-text")));
    }
    rows
}
