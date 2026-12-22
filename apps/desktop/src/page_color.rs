//! The page colour: the paper and the ink PDFs are read in (`reader_core::PageTheme`). Not the
//! app's theme, and named so that nobody takes it for that: it changes the pages alone.
//!
//! One setting for every PDF and window, `page-color` in settings.toml: absent for the original,
//! `dark`, `black`, `snow`, `sepia`, or a paper and an ink of one's own (`#e4eddb/#22301f`). As many
//! of those as one likes are kept in `page-colors`. Picked in the toolbar's View popover, Settings
//! ▸ Reader, View ▸ Page colour and the palette; one's own are added, changed and deleted in the
//! first two. View ▸ Use dark pages is for one document, until its tab closes (`App::set_dark_pages`); picking a
//! colour ends that.

use crate::app::App;
use reader_core::PageTheme;
use reader_i18n::t;
use rune::{Color, El, TextEdit, Tx, col, row, text};
use reader_view_core::tiles::solid_color;
use rune_kit::{Button, ButtonVariant, ColorPicker, ColorPickerLabel, ControlSize, Hsv, Kit};
use std::sync::Mutex;

pub const KEY: &str = "page-color";
pub const OWN_KEY: &str = "page-colors";

/// Colours are numbered: the named ones, then one's own from here.
const OWN: usize = PageTheme::NAMED.len();
/// How many of one's own can be added: each needs its command in the menu's table (`COMMANDS`).
const MOST: usize = 12;
/// The commands there are, for all that can be (`exists`).
pub const COMMANDS: usize = OWN + MOST;

/// The first of one's own: the pale green many readers of Chinese set for their eyes.
const START: PageTheme = PageTheme::new([0xe4, 0xed, 0xdb], [0x22, 0x30, 0x1f]);

/// Type on a card, to see the ink on the paper by; not words.
const SAMPLE: &str = "Aa";

/// A card's width; three of them and their gaps are as wide as the popover.
const CARD: f32 = 84.0;
const GAP: f32 = 8.0;
pub const W: f32 = CARD * 3.0 + GAP * 2.0;

/// The two colours of the one of one's own that is chosen, as they are being picked.
pub struct State {
    /// The popover shows the pickers.
    pub changing: bool,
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
        let mut st = State { changing: false, paper: Picked::default(), ink: Picked::default() };
        st.put(default());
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

/// The setting's colour when it is one of one's own and not a name.
fn own_chosen() -> Option<PageTheme> {
    crate::config::string(KEY).filter(|c| PageTheme::NAMED.iter().all(|n| n.0 != c)).and_then(|c| PageTheme::parse(&c))
}

/// One's own, in the order they were added; the chosen one too if the file has it only there.
fn own() -> Vec<PageTheme> {
    let mut all: Vec<PageTheme> = crate::config::list(OWN_KEY).unwrap_or_default().iter().filter_map(|c| PageTheme::parse(c)).collect();
    if let Some(c) = own_chosen().filter(|c| !all.contains(c)) {
        all.push(c);
    }
    all
}

/// One's own kept, and which colour is chosen.
fn keep(all: &[PageTheme], n: usize) {
    let codes: Vec<String> = all.iter().map(|c| c.custom_code()).collect();
    crate::config::set(OWN_KEY, (!all.is_empty()).then(|| crate::config::array(codes.iter().map(String::as_str))));
    choose(all, n);
}

fn choose(all: &[PageTheme], n: usize) {
    let value = match n {
        0 => None,
        _ => PageTheme::NAMED.get(n).map(|c| c.0.to_string()).or_else(|| all.get(n - OWN).map(|c| c.custom_code())),
    };
    crate::config::set(KEY, value);
}

/// Which one the settings hold; a name this version doesn't know is the original, and kept.
fn chosen() -> usize {
    match own_chosen() {
        Some(c) => OWN + own().iter().position(|o| *o == c).unwrap_or(0),
        None => crate::config::string(KEY).and_then(|name| PageTheme::NAMED.iter().position(|n| n.0 == name)).unwrap_or(0),
    }
}

/// What a document opens in.
pub fn default() -> PageTheme {
    own_chosen().unwrap_or_else(|| PageTheme::NAMED[chosen()].1)
}

/// How many colours there are now.
pub fn count() -> usize {
    OWN + own().len()
}

/// Colour `n`'s id, and its command's ("page-colour-sepia", "page-colour-custom-1").
pub fn id(n: usize) -> String {
    PageTheme::NAMED.get(n).map_or_else(|| format!("custom-{}", n + 1 - OWN), |c| c.0.to_string())
}

pub fn name(n: usize) -> &'static str {
    match PageTheme::NAMED.get(n).map(|c| c.0) {
        Some("original") => t::page_colour_original(),
        Some("dark") => t::reading_theme_dark(),
        Some("black") => t::page_colour_black(),
        Some("snow") => t::page_colour_snow(),
        Some("sepia") => t::reading_theme_sepia(),
        _ => lasting(t::page_colour_custom(n + 1 - OWN)),
    }
}

/// A command's title lasts as long as the app; one with a number in it is made once for each
/// number and language.
fn lasting(words: String) -> &'static str {
    static MADE: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());
    let mut made = MADE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(w) = made.iter().find(|w| **w == words) {
        return w;
    }
    let words: &'static str = words.leak();
    made.push(words);
    words
}

/// The settings changed: the chosen one's colours as they hold them.
pub fn reread(s: &mut App) {
    let c = default();
    if s.page_color.theme() != c {
        s.page_color.put(c);
    }
}

/// Every PDF in colour `n`, this one too if it had been put in its own.
pub fn set(s: &mut App, n: usize, tx: &mut Tx) {
    choose(&own(), n);
    chose(s, tx);
}

/// A new colour of one's own, chosen, to be changed from there: the first a pale green, each
/// after it as pale in another hue (the golden angle on, so that no two are near).
fn add(s: &mut App, tx: &mut Tx) {
    let mut all = own();
    let [paper, ink] = [START.paper(), START.type_color()].map(|[r, g, b, _]| Hsv::from_srgb8([r, g, b]));
    let turned = |c: Hsv, n: usize| Hsv::new(c.h + 137.5 * n as f32, c.s, c.v).to_srgb8();
    let fresh = (0..=all.len()).map(|n| if n == 0 { START } else { PageTheme::new(turned(paper, n), turned(ink, n)) }).find(|c| !all.contains(c));
    all.push(fresh.unwrap_or(START));
    keep(&all, OWN + all.len() - 1);
    s.page_color.changing = true;
    chose(s, tx);
}

/// The chosen one of one's own gone; the one that takes its place chosen, else the last, else
/// the original.
fn delete(s: &mut App, tx: &mut Tx) {
    let (mut all, n) = (own(), chosen());
    if n < OWN {
        return;
    }
    all.remove(n - OWN);
    keep(&all, if all.is_empty() { 0 } else { n.min(OWN + all.len() - 1) });
    s.page_color.changing = false;
    chose(s, tx);
}

/// The chosen one's two colours changed to those picked. The pages follow when the pointer lets
/// go: each colour draws them anew.
fn change(s: &mut App) {
    let (mut all, n) = (own(), chosen());
    if n >= OWN {
        all[n - OWN] = s.page_color.theme();
        keep(&all, n);
        s.apply_page_theme_default();
    }
}

/// The settings hold another choice: the pages and the pickers take it up.
fn chose(s: &mut App, tx: &mut Tx) {
    let i = s.active;
    if let Some(tab) = s.tabs.get_mut(i) {
        tab.page_theme_override = None;
    }
    reread(s);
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
        Some(own) => PageTheme::NAMED.iter().position(|n| n.1 == own).unwrap_or(0),
        None => chosen(),
    }
}

/// The colours as small pages, three to a row, the one on ringed (a roving group, as the theme
/// colours' swatches), and after them one that adds another.
fn cards(s: &App, k: &Kit, now: usize) -> El {
    let own = own();
    let of = |n: usize| match PageTheme::NAMED.get(n) {
        Some(c) => c.1,
        // Follows the pickers as they are dragged.
        None if n == now => s.page_color.theme(),
        None => own[n - OWN],
    };
    let shape = |on: bool, fill: Color, inside: El, label: El| {
        let paper = row().w_full().h(40.0).center_y().justify_center().radius(6.0).fill(fill).border(1.0, k.c.border_base).child(inside);
        col()
            .w(CARD)
            .gap(4.0)
            .focusable(true)
            .press_on_return()
            .cursor(rune::Cursor::Pointer)
            .child(rune::el().w_full().padding(2.0).radius(10.0).border(2.0, if on { k.c.text_base } else { Color::TRANSPARENT }).child(paper))
            .child(row().w_full().justify_center().child(label))
    };
    let mut all: Vec<El> = (0..OWN + own.len())
        .map(|n| {
            let (on, theme) = (n == now, of(n));
            let sample = text(SAMPLE).font(k.ty.ui_medium).color(solid_color(Some(theme.type_color())));
            let label = text(name(n)).font(k.ty.small).color(if on { k.c.text_base } else { k.c.text_muted }).truncate();
            shape(on, solid_color(Some(theme.paper())), sample, label)
                .key(format!("page-colour-{}", id(n)))
                .role("radio")
                .checked(on)
                .label(name(n))
                .focus_selected(on)
                .on_press(move |s: &mut App, tx: &mut Tx| set(s, n, tx))
        })
        .collect();
    if own.len() < MOST {
        let plus = rune::icon(&rune_theme_opencode::icons::PLUS, 16.0).color(k.c.text_muted);
        let label = text(t::page_colour_add()).font(k.ty.small).color(k.c.text_muted).truncate();
        all.push(shape(false, Color::TRANSPARENT, plus, label).key("page-colour-add").role("button").label(t::page_colour_add()).on_press(add));
    }
    let mut rows = col().key("page-colours").role("radiogroup").label(t::page_colour()).w(W).gap(GAP).focus_group();
    let mut all = all.into_iter().peekable();
    while all.peek().is_some() {
        rows = rows.child(row().gap(GAP).children(all.by_ref().take(3).collect::<Vec<_>>()));
    }
    rows
}

/// The two colours of the chosen one of one's own, each picker `w` wide.
fn pickers(s: &App, k: &Kit, w: f32, gap: f32) -> El {
    let of = |st: &State, label: &str, which: fn(&mut State) -> &mut Picked, ink: bool| {
        let p = if ink { &st.ink } else { &st.paper };
        ColorPicker::new(p.hsv)
            .label(label)
            .size(w, (w * 0.5).max(80.0))
            .labels(|l| match l {
                ColorPickerLabel::Square => Some(t::page_colour_shade().into()),
                ColorPickerLabel::SquareValue { saturation, brightness } => Some(format!("{saturation}%, {brightness}%")),
                ColorPickerLabel::Hue => Some(t::page_colour_hue().into()),
                ColorPickerLabel::Hex => Some(t::page_colour_code().into()),
                _ => None,
            })
            .on_change(move |s: &mut App, hsv, _: &mut Tx| which(&mut s.page_color).hsv = hsv)
            .on_commit(|s: &mut App, _, _: &mut Tx| change(s))
            .hex_field(&p.hex, move |s: &mut App| &mut which(&mut s.page_color).hex)
            .build(k)
    };
    let paper = of(&s.page_color, t::page_colour_paper(), |st| &mut st.paper, false);
    let ink = of(&s.page_color, t::page_colour_text(), |st| &mut st.ink, true);
    row().key("page-colour-own").gap(gap).child(paper.key("own-paper")).child(ink.key("own-text"))
}

fn delete_button(k: &Kit) -> El {
    Button::new(t::page_colour_delete()).variant(ButtonVariant::Ghost).control_size(ControlSize::Small).on_press(delete).build(k).key("page-colour-delete")
}

/// The View popover's part. One of one's own is changed here too, where the page shows it.
pub fn section(s: &App, k: &Kit) -> El {
    let now = shown(s);
    let own = (now >= OWN).then(|| {
        let changing = s.page_color.changing;
        let change = Button::new(t::page_colour_change())
            .variant(ButtonVariant::Ghost)
            .control_size(ControlSize::Small)
            .expanded(changing)
            .on_press(|s: &mut App| s.page_color.changing = !s.page_color.changing)
            .build(k)
            .key("page-colour-change");
        let buttons = row().w(W).justify_between().child(change).child(delete_button(k));
        col().gap(8.0).child(buttons).children(changing.then(|| pickers(s, k, (W - 16.0) / 2.0, 16.0)))
    });
    col().gap(8.0).child(text(t::page_colour()).font(k.ty.small).color(k.c.text_muted)).child(cards(s, k, now)).children(own)
}

/// Settings ▸ Reader's rows: the colours, and under them the two of one's own while it is on.
pub fn settings(s: &App, k: &Kit) -> Vec<El> {
    let now = chosen();
    let mut rows = vec![crate::settings::setting(k, "page-colour", t::page_colour(), Some(t::page_colour_about()), Some(cards(s, k, now)))];
    if now >= OWN {
        rows.push(col().key("page-colour-change").w_full().py(12.0).gap(12.0).items_start().child(pickers(s, k, 220.0, 24.0)).child(delete_button(k)));
    }
    rows
}
