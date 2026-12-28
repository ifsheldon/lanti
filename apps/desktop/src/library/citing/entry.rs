//! The entry of the item selected, on top of its details: what goes into a paper, there without
//! asking, with its style over it and a button that copies it.

use super::picker::{self, Why};
use super::sheet::{self, In, One, Source, Whole};
use super::slot::Slot;
use super::Asker;
use crate::app::App;
use crate::library::details::field_menu;
use crate::library::details::shown_fields::REFERENCE;
use crate::library::export::Scope;
use crate::tokens;
use lanti_library::Item;
use lanti_library::bibliography::Which;
use reader_i18n::t;
use rune::{El, TextStyle, Tx, col, el, icon, row, text};
use rune_kit::{ControlSize, IconButton, IconButtonVariant, Kit};
use rune_theme_opencode::icons as ic;
use rune::time::Instant;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// The copy button's key, and what `State::copied` calls it.
pub const COPY: &str = "library-copy-reference";
const STYLE_BUTTON: &str = "library-entry-style";

/// By the style, the item's folder and the items' revision.
pub type Laying = Slot<(In, PathBuf, u64), One>;

/// How long the selection rests on a row before its entry is made, when it came there from one it
/// hadn't rested on: a key held down passes a row every 30 ms, and an entry takes 5 of the processor's.
const REST: Duration = Duration::from_millis(150);

/// Where the selection came last, and when.
#[derive(Default)]
pub struct Rest {
    at: Option<(PathBuf, Instant)>,
    /// Its entry waits for the selection to rest there.
    waits: bool,
}

impl Rest {
    pub fn waits(&self) -> bool {
        self.waits
    }

    /// How long the entry of the item in `dir` is still to wait: not at all, for one chosen by itself.
    fn left(&mut self, dir: &Path) -> Option<Duration> {
        let now = Instant::now();
        let since = self.at.as_ref().map(|(_, at)| now.saturating_duration_since(*at));
        if self.at.as_ref().is_none_or(|(d, _)| d != dir) {
            self.waits = since.is_some_and(|t| t < REST);
            self.at = Some((dir.to_path_buf(), now));
            return self.waits.then_some(REST);
        }
        self.waits = self.waits && since.is_some_and(|t| t < REST);
        self.waits.then(|| REST.saturating_sub(since.unwrap_or_default()))
    }
}

/// The one item selected, while its details show.
pub fn poll(s: &mut App, tx: &mut Tx) -> bool {
    let changed = s.library.citing.entry.poll();
    if !super::super::shown(s) || !s.library.panes.detail_open || !s.library.fields.shows(REFERENCE, true) || s.library.table.selected_len() > 1 {
        s.library.citing.rest.waits = false;
        return changed;
    }
    let of = super::now(s);
    let st = &s.library;
    // Its place in the project, for one that has an entry.
    let key = st.selected_item().filter(|i| i.bib.is_some()).map(|i| (of.clone(), i.dir.clone(), st.data_rev));
    let citing = &mut s.library.citing;
    let Some(key) = key.filter(|k| !citing.entry.wants(k)) else {
        citing.rest.waits = false;
        return changed;
    };
    if let Some(left) = citing.rest.left(&key.1).filter(|_| !citing.entry.has(&key)) {
        citing.entry.pass();
        tx.wake_after(left);
        return changed;
    }
    let st = &s.library;
    let Some((item, d)) = st.selected_item().zip(st.data.as_ref()) else { return changed };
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
    let line = |one: &One, ink| one.line.as_ref().map(|l| l.el(super::rich::numbers(std::slice::from_ref(l), font), one.hanging, font, ink, k));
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
    let head = field_menu(row().w_full().gap(8.0).center_y().child(style).child(el().grow(1.0)).child(copy), REFERENCE);
    Some(col().key("library-entry").w_full().gap(2.0).child(head).child(words))
}
