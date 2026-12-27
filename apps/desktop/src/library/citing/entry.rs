//! The entry of the item selected, on top of its details: what goes into a paper, there without
//! asking, with its style over it and a button that copies it.

use super::picker::{self, Why};
use super::sheet::{self, In, One, Source, Whole};
use super::slot::Slot;
use super::Asker;
use crate::app::App;
use crate::library::export::Scope;
use crate::tokens;
use lanti_library::Item;
use lanti_library::bibliography::Which;
use reader_i18n::t;
use rune::{El, TextStyle, Tx, col, el, icon, row, text};
use rune_kit::{ControlSize, IconButton, IconButtonVariant, Kit};
use rune_theme_opencode::icons as ic;
use std::path::PathBuf;

/// The copy button's key, and what `State::copied` calls it.
pub const COPY: &str = "library-copy-reference";
const STYLE_BUTTON: &str = "library-entry-style";

/// By the style, the item's folder and the items' revision.
pub type Laying = Slot<(In, PathBuf, u64), One>;

/// The one item selected, while its details show.
pub fn poll(s: &mut App) -> bool {
    let changed = s.library.citing.entry.poll();
    if !super::super::shown(s) || !s.library.panes.detail_open || s.library.table.selected_len() > 1 {
        return changed;
    }
    let of = super::now(s);
    let st = &s.library;
    let Some((item, d)) = st.selected_item().zip(st.data.as_ref()) else { return changed };
    let key = (of.clone(), item.dir.clone(), st.data_rev);
    if item.bib.is_none() || st.citing.entry.wants(&key) {
        return changed;
    }
    // As the library has it, with what it takes over from the entries it refers to.
    let entry = d.lib.entries(Which::Folders(std::slice::from_ref(&item.dir))).ok().and_then(|(mut e, _)| e.pop()).or_else(|| item.bib.clone());
    s.library.citing.entry.want(key, || {
        move || match entry {
            Some(e) => sheet::one(&of, e),
            None => Err(t::library_cite_nothing().to_owned()),
        }
    });
    changed
}

fn copy(s: &mut App, _tx: &mut Tx) {
    let Some(dir) = s.library.selected_item().map(|i| i.dir.clone()) else { return };
    if let Some(from) = super::source(s, Scope::Items(vec![dir])) {
        if let Source::Here(e) = &from
            && e.is_empty()
        {
            return;
        }
        super::copy(s, from, Whole::List, Asker::Details);
    }
}

pub fn view(s: &App, item: &Item, k: &Kit, dark: bool) -> Option<El> {
    let bib = item.bib.as_ref()?;
    let tk = tokens::tokens(dark);
    let laying = &s.library.citing.entry;
    let font = TextStyle::new(13.0, 400.0).lh(20.0);
    // The one before keeps its place, unseen, until this one is in: the fields below don't jump.
    let (now, last) = (laying.now(), laying.last());
    let title = match now.or(last) {
        Some(Ok(one)) => one.title.clone(),
        Some(Err(_)) => super::now(s).style,
        None => String::new(),
    };
    let line = |one: &One, ink| one.line.as_ref().map(|l| l.el(super::rich::numbers(std::slice::from_ref(l), font), one.hanging, font, ink));
    let instead = |words: String| text(words).font(k.ty.ui).color(tk.text_muted).wrap().w_full();
    let words = match (now, last) {
        (Some(Ok(one)), _) => line(one, tk.text_strong).unwrap_or_else(|| instead(sheet::skipped(&[bib.title().unwrap_or_else(|| item.key.clone())]))),
        (Some(Err(why)), _) => instead(super::unusable(why)),
        (None, Some(Ok(one))) => line(one, rune::Color::TRANSPARENT).map_or_else(|| el().h(20.0), El::a11y_hidden),
        (None, _) => el().h(20.0),
    };
    let ink = tk.text_muted;
    let style = row()
        .key(STYLE_BUTTON)
        .role("button")
        .label(format!("{}: {title}", t::library_style_choose()))
        .focusable(true)
        .h(24.0)
        .px(6.0)
        .ml(-6.0)
        .gap(2.0)
        .center_y()
        .radius(k.radius.md)
        .shrink()
        .min_w(0.0)
        .hover(k.c.hover)
        .on_press(|s: &mut App, tx: &mut Tx| picker::open(s, Why::Here, tx))
        .child(text(title).font(TextStyle::new(12.0, 600.0).lh(16.0)).color(ink).truncate().shrink().min_w(0.0))
        .child(icon(&ic::CHEVRON_DOWN, 12.0).color(ink));
    let copied = s.library.copied == Some(COPY);
    let copy = IconButton::new(if copied { &ic::CHECK } else { &ic::COPY }).variant(IconButtonVariant::GhostMuted).control_size(ControlSize::Small).help(t::library_copy_reference()).on_press(copy).build(k).key(COPY);
    Some(col().key("library-entry").w_full().gap(2.0).child(row().w_full().gap(8.0).center_y().child(style).child(el().grow(1.0)).child(copy)).child(words))
}
