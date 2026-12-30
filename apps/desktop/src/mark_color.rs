//! Colours of one's own for marks and drawings, after the six the theme has (`edit::markup::COLORS`):
//! numbered on from them, so that a menu of colours is one list. `mark-colors` in settings.toml
//! holds them as `#rrggbb`; until one is added or deleted they are an orange and a pink. "Other
//! colour…" at a menu's foot opens the picker that adds one, and uses it where it was opened.
//!
//! A mark the list has no colour for (another app's, the command line's) shows its own as one more
//! at the end, for as long as it is the one picked.

use crate::app::App;
use crate::edit::markup::COLORS;
use lanti_library::color::{ORANGE, PINK, Shade, hex, parse};
use reader_i18n::t;
use rune::{Color, El, TextEdit, Tx, row};
use rune_kit::{Button, ButtonVariant, ColorPicker, Dialog, Hsv, Kit};
use std::cell::Cell;
use std::rc::Rc;

pub const KEY: &str = "mark-colors";
/// How many of one's own there can be: with the six, what a menu shows without scrolling.
const MOST: usize = 12;
const NAMED: usize = COLORS.len();

type Rgb = [u8; 3];

thread_local! {
    /// The picked mark's colour, when the list hasn't it.
    static ODD: Cell<Option<Rgb>> = const { Cell::new(None) };
}

fn own() -> Vec<Rgb> {
    crate::config::list(KEY).map_or_else(|| vec![ORANGE, PINK], |l| l.iter().filter_map(|c| parse(c, Shade::Dark)).collect())
}

fn keep(all: &[Rgb]) {
    let codes: Vec<String> = all.iter().map(|c| hex(*c)).collect();
    crate::config::set(KEY, Some(crate::config::array(codes.iter().map(String::as_str))));
}

fn at(i: usize) -> Option<Rgb> {
    let own = own();
    let n = i.checked_sub(NAMED)?;
    own.get(n).copied().or_else(|| ODD.get().filter(|_| n == own.len()))
}

/// How many colours a menu lists.
pub fn count() -> usize {
    NAMED + own().len() + usize::from(ODD.get().is_some())
}

/// Colour `i` as `markup::color` gives the six: its components are the file's as they are. None
/// for one of the six.
pub fn paint(i: usize) -> Option<Color> {
    let [r, g, b] = at(i)?.map(|v| f32::from(v) / 255.0);
    Some(Color { r, g, b, a: 1.0 })
}

/// Colour `i` as its swatch shows it.
pub fn shown(i: usize, light: bool) -> Color {
    at(i).map_or_else(|| crate::edit::markup::color(i, light), |[r, g, b]| Color::srgb_u8(r, g, b))
}

/// A mark's colour (0..1, as the file has it) as a dot shows it.
pub fn dot(rgb: [f64; 3], light: bool) -> Color {
    listed(rgb, light).map_or_else(|| to_color(bytes(rgb)), |i| shown(i, light))
}

fn to_color([r, g, b]: Rgb) -> Color {
    Color::srgb_u8(r, g, b)
}

fn bytes(rgb: [f64; 3]) -> Rgb {
    rgb.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)
}

fn listed(rgb: [f64; 3], light: bool) -> Option<usize> {
    let near = |c: [f64; 3]| c.iter().zip(rgb).all(|(a, b)| (a - b).abs() < 1.5 / 255.0);
    let named = |i: usize| crate::edit::markup::color(i, light);
    let mine = || own().iter().position(|c| near(c.map(|v| f64::from(v) / 255.0)));
    (0..NAMED).find(|i| near([named(*i).r, named(*i).g, named(*i).b].map(f64::from))).or_else(|| mine().map(|n| NAMED + n))
}

/// The number of the picked mark's colour, the list lengthened by it if it isn't there.
pub fn find(rgb: [f64; 3], light: bool) -> usize {
    let at = listed(rgb, light);
    ODD.set(if at.is_none() { Some(bytes(rgb)) } else { None });
    at.unwrap_or_else(|| NAMED + own().len())
}

/// Colour `i`'s name: a word for the ones that have one, else its code.
pub fn label(i: usize) -> &'static str {
    match at(i) {
        None => COLORS[i % NAMED].0.text(),
        Some(ORANGE) => t::colour_orange(),
        Some(PINK) => t::colour_pink(),
        Some(c) => crate::own_colors::lasting(hex(c).to_uppercase()),
    }
}

/// The colours as a menu's rows, `now` checked, and under them the picker's.
pub fn rows(now: usize, light: bool) -> Vec<crate::own_menu::Row> {
    use crate::own_menu::{Item, Row};
    let row = |i: usize| Row::Item(Item::new(format!("colour-{i}"), label(i)).swatch(shown(i, light)).checked(i == now));
    (0..count()).map(row).chain([Row::Separator, Row::Item(Item::new(MORE, t::colour_more()))]).collect()
}

/// The picker's row: its id isn't a colour's number.
pub const MORE: &str = "other-colour";

/// What the colour picked is used for, where the picker was opened.
type Use = Rc<dyn Fn(&mut App, usize)>;

#[derive(Default)]
pub struct State {
    /// The colours of one's own the tools' numbers were given for (`reread`).
    own: Vec<Rgb>,
    then: Option<Use>,
    light: bool,
    hsv: Hsv,
    hex: TextEdit,
}

impl State {
    pub fn read() -> State {
        State { own: own(), ..State::default() }
    }
}

/// The settings changed, here or in another window: the tools go on in the colours they had, under
/// the numbers those have now, and in the first when theirs is gone.
pub fn reread(s: &mut App) {
    let now = own();
    let was = std::mem::replace(&mut s.mark_color.own, now.clone());
    if was == now {
        return;
    }
    let moved = |i: usize| match i.checked_sub(NAMED) {
        None => i,
        Some(n) => was.get(n).and_then(|c| now.iter().position(|o| o == c)).map_or(0, |n| NAMED + n),
    };
    let mk = &mut s.edit.mk;
    for i in mk.colors() {
        *i = moved(*i);
    }
    // White comes before the colours.
    mk.fill = mk.fill.map(|f| f.checked_sub(1).map_or(0, |i| moved(i) + 1));
}

/// The picker, starting from colour `now`; `then` uses the one picked.
pub fn open(s: &mut App, now: usize, light: bool, then: impl Fn(&mut App, usize) + 'static) {
    let c = at(now).unwrap_or_else(|| {
        let c = crate::edit::markup::color(now, light);
        bytes([c.r, c.g, c.b].map(f64::from))
    });
    s.mark_color.then = Some(Rc::new(then));
    s.mark_color.light = light;
    put(s, c);
}

fn put(s: &mut App, c: Rgb) {
    s.mark_color.hsv = Hsv::from_srgb8(c);
    ColorPicker::sync_hex(&mut s.mark_color.hex, s.mark_color.hsv);
    s.mark_dirty();
}

fn close(s: &mut App) {
    s.mark_color.then = None;
}

/// The colour in the picker added to one's own, unless the list has it, and used. The oldest that
/// no tool draws with makes room when there are as many as there can be.
fn take(s: &mut App) {
    let Some(then) = s.mark_color.then.take() else { return };
    let c = s.mark_color.hsv.to_srgb8();
    if let Some(i) = listed(c.map(|v| f64::from(v) / 255.0), s.mark_color.light) {
        then(s, i);
        return;
    }
    let mut all = own();
    if all.len() >= MOST {
        let mk = &mut s.edit.mk;
        let fill = mk.fill.and_then(|f| f.checked_sub(1));
        let used = mk.colors().map(|i| *i);
        all.remove((0..all.len()).find(|n| !used.contains(&(NAMED + n)) && fill != Some(NAMED + n)).unwrap_or(0));
    }
    all.push(c);
    keep(&all);
    reread(s);
    then(s, NAMED + all.len() - 1);
}

fn delete(s: &mut App) {
    let c = s.mark_color.hsv.to_srgb8();
    let mut all = own();
    let Some(n) = all.iter().position(|o| *o == c) else { return };
    all.remove(n);
    keep(&all);
    reread(s);
    if let Some(next) = all.get(n).or(all.last()) {
        put(s, *next);
    }
}

pub fn dialog(s: &App, k: &Kit, layer: &mut Vec<El>) {
    let st = &s.mark_color;
    if st.then.is_none() {
        return;
    }
    let now = st.hsv.to_srgb8();
    let picker = ColorPicker::new(st.hsv)
        .size(300.0, 160.0)
        .labels(crate::own_colors::picker_label)
        .on_change(|s: &mut App, hsv, _: &mut Tx| s.mark_color.hsv = hsv)
        .hex_field(&st.hex, |s: &mut App| &mut s.mark_color.hex)
        .build(k);
    let all = own();
    let mine = all.contains(&now);
    let swatches = row().gap(6.0).flex_wrap().focus_group().children(all.iter().enumerate().map(|(i, c)| {
        let (c, on, name) = (*c, *c == now, label(NAMED + i));
        let ring = if on { k.c.border_focus } else { Color::TRANSPARENT };
        rune::el().key(format!("own-colour-{i}")).role("button").label(name).help(name).focusable(true).press_on_return().focus_selected(on).padding(2.0).radius(12.0).border(2.0, ring).child(crate::edit::markup::swatch(to_color(c), 18.0, k)).on_press(move |s: &mut App| put(s, c))
    }));
    let actions = row()
        .w_full()
        .px(16.0)
        .py(12.0)
        .gap(8.0)
        .center_y()
        .children(mine.then(|| Button::new(t::page_colour_delete()).variant(ButtonVariant::Ghost).on_press(delete).build(k).key("own-colour-delete")))
        .child(rune::el().grow(1.0))
        .child(Button::new(t::cancel()).variant(ButtonVariant::Ghost).on_press(close).build(k).key("own-colour-cancel"))
        .child(Button::new(t::colour_use()).variant(ButtonVariant::Submit).shortcut("↩").on_press(take).build(k).key("own-colour-use").default_button());
    Dialog::new("own-colour", t::colour())
        .close_button(false)
        .width(332.0)
        .fit()
        .open(true)
        .on_close(close)
        .child(rune::col().w_full().px(16.0).gap(12.0).child(picker).children((!all.is_empty()).then_some(swatches)))
        .child(actions)
        .build(k, layer);
}
