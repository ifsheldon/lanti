//! The reference files' questions: what a format has no place for, before it is written; the keys
//! an entry each would get, before they are renamed; entries another names, before they go;
//! duplicates, side by side; and unsaved changes, when the tab, the window or the app closes or
//! another app wrote the file.

use crate::library::details::shown_fields::{self, KEY};
use crate::library::field_editor::code;
use crate::library::{ask, errors, item_type};
use super::{Doc, change, delete, failed, find, go_on, load, load_over, save, show, write_made};
use crate::app::App;
use crate::edit::Closing;
use lanti_library::ItemType;
use lanti_library::audit::LossKind;
use lanti_library::bibtex_text;
use lanti_library::export::Target;
use lanti_library::reffile::{Converted, RefFile, by_kind};
use reader_i18n::t;
use rune::{El, GrowthSpec, ScrollSpec, TextEdit, Tx, col, el, icon, row, text, text_input};
use rune_kit::{Button, ButtonVariant, Checkbox, ControlSize, Kit, ScrollBar};
use rune_theme_opencode::icons as ic;
use std::path::PathBuf;
use std::sync::Arc;

pub enum Ask {
    /// Tab's changes, on closing.
    Closing(u64, Closing),
    /// Another app wrote the file under unsaved changes, found on its own or on the save this
    /// closing asked for.
    Changed(u64, Option<Closing>),
    /// What the format doesn't keep, and which kinds show their values.
    Lossy(Box<Writing>, Vec<String>),
    /// Of tab's entries, which these three know by their places in the file.
    Rekey(u64, Box<Rekey>),
    /// Entries to delete, and the keys of those that name one.
    Named(u64, Vec<usize>, Vec<String>),
    /// The same paper more than once.
    Twins(u64, Twins),
}

impl Ask {
    /// The tab it is about: another may show by the time it's answered.
    fn doc(&self) -> u64 {
        match self {
            Ask::Closing(id, _) | Ask::Changed(id, _) | Ask::Rekey(id, _) | Ask::Named(id, ..) | Ask::Twins(id, _) => *id,
            Ask::Lossy(w, _) => w.id,
        }
    }
}

/// A file about to be written.
pub struct Writing {
    pub id: u64,
    pub target: Target,
    /// What it was made of.
    pub file: Arc<RefFile>,
    pub made: Converted,
    /// Where, when that was asked first: Save As, and the tab goes on as this file.
    pub to: Option<PathBuf>,
    pub closing: Option<Closing>,
}

impl Writing {
    /// The text it was made of is the text written.
    pub fn stays_itself(&self) -> bool {
        self.target == Target::Bibtex && self.file.is_bib()
    }
}

pub struct Rename {
    pub entry: usize,
    pub old: String,
    pub new: String,
    pub on: bool,
}

pub struct Rekey {
    rows: Vec<Rename>,
    /// The row whose new key is being typed.
    at: Option<usize>,
    edit: TextEdit,
    error: Option<String>,
}

impl Rekey {
    pub(super) fn composing(&self) -> bool {
        self.edit.is_composing()
    }

    pub fn new(rows: Vec<Rename>) -> Rekey {
        Rekey { rows, at: None, edit: TextEdit::new(""), error: None }
    }

    /// What is being typed is that row's new key.
    fn take(&mut self) {
        if let Some(r) = self.at.take().and_then(|i| self.rows.get_mut(i)) {
            r.new = self.edit.text.trim().to_string();
            self.error = None;
        }
    }
}

pub struct Twins {
    entries: Vec<usize>,
    /// Told by a DOI or another id, not by the title alone.
    sure: bool,
    /// How many groups were passed over, and how many there are with this one and after it.
    passed: usize,
    left: usize,
}

/// The button that does what was asked for.
const GO: &str = "file-ask-go";
const ROW: f32 = 32.0;
/// How many rows of a list show before it scrolls.
const LIST_H: f32 = 10.0 * ROW;
/// How many of one kind's lost values are shown: the rest are counted.
const VALUES: usize = 50;

// ---- Asking ----

/// The tab whose entries what is asked now is about: they are known by their places in the file.
pub fn of_entries(s: &App) -> Option<u64> {
    s.library.files.ask.as_ref().filter(|a| matches!(a, Ask::Rekey(..) | Ask::Named(..) | Ask::Twins(..))).map(Ask::doc)
}

/// Tab `id` goes, and what was asked of it.
pub fn gone(s: &mut App, id: u64) {
    let st = &mut s.library.files;
    st.waiting.retain(|a| a.doc() != id);
    if st.ask.as_ref().is_some_and(|a| a.doc() == id) {
        close(s);
    }
}

/// Something a thread found that is to be asked: once what is asked now is answered.
pub fn later(s: &mut App, a: Ask) {
    let st = &mut s.library.files;
    // The same file changing again is the same question.
    let again = |b: &Ask| matches!((&a, b), (Ask::Changed(id, None), Ask::Changed(b, _)) if id == b);
    if !st.ask.iter().chain(&st.waiting).any(again) {
        st.waiting.push(a);
    }
}

/// Once a frame: the next of what waits to be asked, when nothing is. What no longer needs an
/// answer goes on without one.
pub fn next(s: &mut App, tx: &mut Tx) -> bool {
    let mut any = false;
    while s.library.files.ask.is_none()
        && let Some(next) = s.library.files.waiting.try_remove(0)
    {
        any = true;
        match next {
            Ask::Lossy(w, _) if w.made.lost.is_empty() => write_made(s, w, tx),
            Ask::Changed(id, how) if !find(s, id).is_some_and(|d| d.dirty()) => {
                // Taken back meanwhile.
                load(s, id);
                go_on(s, id, how, tx);
            }
            a => s.library.files.ask = Some(a),
        }
    }
    any
}

/// Whether closing waits for a question about an unsaved file: the first of them, shown with it.
/// Those let go of in this closing aren't asked about again (`may_go`).
pub fn holds(s: &mut App, how: Closing) -> bool {
    // A question is open: it is answered first, or what it is about would go without a word.
    if let Some(a) = &s.library.files.ask {
        if !matches!(a, Ask::Closing(_, h) if *h == how) {
            crate::edit::call_off(s, Some(how));
        }
        return true;
    }
    // What was being typed in one of them can't be written: it shows once, with why under it
    // (`settled`).
    let ids: Vec<u64> = s.library.files.open.iter().map(|d| d.id).collect();
    for id in ids {
        if !super::settled(s, id) {
            show(s, id);
            crate::settings::close(s);
            crate::edit::call_off(s, Some(how));
            return true;
        }
    }
    // Being converted or written: it goes on after that.
    if s.library.files.open.iter_mut().any(|d| d.wait(how)) {
        return true;
    }
    let next = s.library.files.open.iter().find(|d| d.dirty() && !super::may_go(s, d.id)).map(|d| d.id);
    if let Some(id) = next {
        show(s, id);
        crate::settings::close(s);
        s.library.files.ask = Some(Ask::Closing(id, how));
    }
    next.is_some()
}

/// The next papers of tab `id` that are more than once, `passed` groups on: false when there are
/// none.
pub fn next_twins(s: &mut App, id: u64, passed: usize) -> bool {
    let Some(f) = find(s, id).and_then(|d| d.file()) else { return false };
    let all = f.repeated();
    let left = all.len().saturating_sub(passed);
    let next = all.into_iter().nth(passed);
    let found = next.is_some();
    s.library.files.ask = next.map(|g| Ask::Twins(id, Twins { sure: g.rule.is_some(), entries: g.entries, passed, left }));
    found
}

fn close(s: &mut App) {
    let how = match s.library.files.ask.take() {
        Some(Ask::Closing(_, how) | Ask::Changed(_, Some(how))) => Some(how),
        Some(Ask::Lossy(w, _)) => w.closing,
        _ => None,
    };
    crate::edit::call_off(s, how);
}

// ---- The dialogs ----

pub fn dialogs(s: &App, k: &Kit, layer: &mut Vec<El>) -> bool {
    let name = |id: u64| s.library.files.open.iter().find(|d| d.id == id).map(Doc::name).unwrap_or_default();
    match &s.library.files.ask {
        None => return false,
        Some(Ask::Closing(id, _)) => closing(&name(*id), k, layer),
        Some(Ask::Changed(id, _)) => changed(&name(*id), k, layer),
        Some(Ask::Lossy(w, open)) => lossy(w, open, k, layer),
        Some(Ask::Rekey(_, r)) => rekey(r, k, layer),
        Some(Ask::Named(_, _, by)) => named(by, k, layer),
        Some(Ask::Twins(id, t)) => twins(s, *id, t, k, layer),
    }
    true
}

fn dialog(key: &'static str, title: String, about: String, width: f32, body: El, k: &Kit, layer: &mut Vec<El>) {
    ask::dialog(key, title, Some(about), close, k).width(width).child(body).build(k, layer);
}

fn cancel(k: &Kit) -> El {
    ask::cancel("file-ask-cancel", close, k)
}

fn closing(name: &str, k: &Kit, layer: &mut Vec<El>) {
    let answer = |saving: bool| {
        move |s: &mut App, tx: &mut Tx| {
            let Some(Ask::Closing(id, how)) = s.library.files.ask.take() else { return };
            if saving {
                return save(s, id, Some(how), false, tx);
            }
            s.edit.discarding.push(id);
            go_on(s, id, Some(how), tx);
        }
    };
    let body = ask::buttons()
        .child(Button::new(t::dont_save()).variant(ButtonVariant::Danger).on_press(answer(false)).build(k).key("file-ask-drop"))
        .child(el().grow(1.0))
        .child(cancel(k))
        .child(ask::submit(GO, t::save(), answer(true), k));
    dialog("file-closing", t::save_changes(name), t::save_changes_about().to_string(), 480.0, body, k, layer);
}

fn changed(name: &str, k: &Kit, layer: &mut Vec<El>) {
    let answer = |copy: bool| {
        move |s: &mut App, tx: &mut Tx| {
            let Some(Ask::Changed(id, how)) = s.library.files.ask.take() else { return };
            if copy { super::save_as(s, id, how, tx) } else { save(s, id, how, true, tx) }
        }
    };
    let drop = |s: &mut App, _: &mut Tx| {
        let Some(Ask::Changed(id, how)) = s.library.files.ask.take() else { return };
        load_over(s, id, how);
    };
    let body = ask::buttons()
        .child(Button::new(t::discard_changes()).variant(ButtonVariant::Danger).on_press(drop).build(k).key("file-ask-drop"))
        .child(el().grow(1.0))
        .child(Button::new(t::save_anyway()).variant(ButtonVariant::Neutral).on_press(answer(false)).build(k).key("file-ask-over"))
        .child(ask::submit(GO, t::save_copy(), answer(true), k));
    dialog("file-changed", t::file_changed(name), t::file_changed_about().to_string(), 560.0, body, k, layer);
}

/// A field a conversion loses, in words where it isn't one of the file's own.
pub(in crate::library) fn lost_name(kind: &LossKind) -> String {
    match kind {
        LossKind::Comment => t::library_file_lost_comments().to_string(),
        LossKind::Type => t::library_col_item_type().to_string(),
        LossKind::Creator => t::library_file_lost_people().to_string(),
        // Its own name, as the file spells it: `AD`, `callNumber`.
        k if k.as_str().chars().any(char::is_uppercase) => k.to_string(),
        k => shown_fields::name(k.as_str()).into_owned(),
    }
}

fn lossy(w: &Writing, open: &[String], k: &Kit, layer: &mut Vec<El>) {
    let c = &k.c;
    let keys = |record: Option<usize>| record.and_then(|i| w.file.entries().get(i)).map(|e| e.key.clone()).unwrap_or_default();
    let kinds = by_kind(&w.made.lost).into_iter().enumerate().map(|(i, (kind, count))| {
        let shown = open.iter().any(|o| o == kind.as_str());
        let sign = if shown { &ic::CHEVRON_DOWN } else { &ic::CHEVRON_RIGHT };
        let own = kind.to_string();
        let words = t::library_items(count as u64);
        let head = row()
            .key(format!("file-lost-{i}"))
            .role("button")
            .label(lost_name(kind))
            .description(words.clone())
            .expanded(shown)
            .focusable(true)
            .w_full()
            .h(28.0)
            .px(6.0)
            .gap(6.0)
            .center_y()
            .radius(k.radius.md)
            .hover(c.hover)
            .on_press(move |s: &mut App| {
                if let Some(Ask::Lossy(_, open)) = &mut s.library.files.ask {
                    match open.iter().position(|o| *o == own) {
                        Some(at) => drop(open.remove(at)),
                        None => open.push(own.clone()),
                    }
                }
            })
            .child(icon(sign, 12.0).color(c.icon_muted))
            .child(text(lost_name(kind)).font(k.ty.ui).color(c.text_base).truncate().shrink().min_w(0.0))
            .child(el().grow(1.0))
            .child(text(words).font(k.ty.small.features(crate::chrome::TNUM)).color(c.text_muted));
        let values = shown.then(|| {
            let of = w.made.lost.iter().filter(|l| l.loss.kind.as_str() == kind.as_str());
            let rest = of.clone().count().saturating_sub(VALUES);
            let rows = of.take(VALUES).map(|l| {
                let became = l.loss.became.as_ref().map(|b| text(t::library_file_lost_became(b)).font(k.ty.small).color(c.text_muted).wrap_anywhere());
                let what = col().grow(1.0).shrink().min_w(0.0).child(text(l.loss.value.clone()).font(k.ty.small).color(c.text_base).wrap_anywhere().max_lines(4)).children(became);
                row().w_full().gap(8.0).items_start().child(text(keys(l.record)).font(k.ty.mono).color(c.text_faint).truncate().w(140.0)).child(what)
            });
            let more = (rest > 0).then(|| text(t::library_more_tags(rest as u64)).font(k.ty.small).color(c.text_faint));
            col().w_full().pl(24.0).pr(6.0).py(4.0).gap(4.0).children(rows).children(more)
        });
        col().w_full().child(head).children(values)
    });
    let list = col().key("file-lost").w_full().max_h(LIST_H).scroll(ScrollSpec::default()).child(col().w_full().px(10.0).children(kinds)).scroll_bar(k);
    let go = |s: &mut App, tx: &mut Tx| {
        if let Some(Ask::Lossy(w, _)) = s.library.files.ask.take() {
            write_made(s, w, tx);
        }
    };
    let body = col().w_full().child(list).child(ask::buttons().child(el().grow(1.0)).child(cancel(k)).child(ask::submit(GO, t::save_anyway(), go, k)));
    dialog("file-lossy", t::library_file_lost_title(w.target.name()), t::library_file_lost_about().to_string(), 560.0, body, k, layer);
}

fn renames(s: &mut App) -> Option<&mut Rekey> {
    match &mut s.library.files.ask {
        Some(Ask::Rekey(_, r)) => Some(r),
        _ => None,
    }
}

fn rekey(r: &Rekey, k: &Kit, layer: &mut Vec<El>) {
    let c = &k.c;
    let on = r.rows.iter().filter(|r| r.on).count();
    let kit = k.clone();
    // Only the rows in view are built: a file can have thousands.
    let rows = col().w_full().px(16.0).growth(GrowthSpec::default()).virtual_rows(
        r.rows.len(),
        ROW,
        |_: &App, i| format!("rekey-{i}").into(),
        move |s: &App, i| {
            let k = &kit;
            let c = &k.c;
            let Some(Ask::Rekey(_, r)) = &s.library.files.ask else { return el() };
            let Some(one) = r.rows.get(i) else { return el() };
            let tick = Checkbox::new(one.on).label(one.old.clone()).hide_label().on_toggle(move |s: &mut App| {
                if let Some(r) = renames(s).and_then(|r| r.rows.get_mut(i)) {
                    r.on = !r.on;
                }
            });
            let new = if r.at == Some(i) {
                text_input(&r.edit, k.ty.mono)
                    .key("file-rekey-field")
                    .single_line()
                    .label(t::library_citation_key())
                    .grow(1.0)
                    .h(24.0)
                    .px(6.0)
                    .radius(k.radius.md)
                    .fill(c.bg_base)
                    .border(1.0, c.border_focus)
                    .color(c.text_base)
                    .caret(c.text_base, k.selection())
                    .on_edit_opt(rune::edit_access_opt(|s: &mut App| renames(s).map(|r| &mut r.edit)))
                    .on_submit(|s: &mut App, tx: &mut Tx| {
                        if let Some(r) = renames(s) {
                            r.take();
                        }
                        // Not to the first box, which the next Return would untick.
                        tx.focus(GO, false);
                    })
                    .on_focus_change(move |s: &mut App, on: bool, _: &mut Tx| {
                        if let Some(r) = renames(s).filter(|r| !on && r.at == Some(i)) {
                            r.take();
                        }
                    })
            } else {
                row()
                    .key(format!("file-rekey-{i}"))
                    .role("button")
                    .label(t::library_citation_key())
                    .description(one.new.clone())
                    .focusable(true)
                    .grow(1.0)
                    .min_w(0.0)
                    .h(24.0)
                    .px(6.0)
                    .center_y()
                    .radius(k.radius.md)
                    .border(1.0, rune::Color::TRANSPARENT)
                    .hover_border(c.border_base)
                    .child(text(one.new.clone()).font(k.ty.mono).color(if one.on { c.text_base } else { c.text_faint }).truncate().min_w(0.0))
                    .on_press(move |s: &mut App, tx: &mut Tx| {
                        let Some(r) = renames(s) else { return };
                        r.take();
                        let Some(one) = r.rows.get_mut(i) else { return };
                        one.on = true;
                        r.edit = TextEdit::new(&one.new);
                        r.edit.set_selection(0, one.new.len());
                        r.at = Some(i);
                        tx.focus_when_shown("file-rekey-field", false);
                    })
            };
            let old = text(one.old.clone()).font(k.ty.mono).color(c.text_muted).truncate().w(200.0).help_when_truncated(one.old.clone());
            row().w_full().h(ROW).gap(8.0).center_y().child(tick.build(k)).child(old).child(icon(&ic::ARROW_RIGHT, 12.0).color(c.icon_muted)).child(new)
        },
    );
    #[expect(clippy::cast_precision_loss, reason = "a height that is cut at LIST_H, far below where the count is inexact")]
    let h = (ROW * r.rows.len() as f32).min(LIST_H);
    let list = col().key("file-rekey-list").w_full().h(h).scroll(ScrollSpec::default()).child(rows).scroll_bar(k);
    let note = text(t::library_file_rekey_papers()).font(k.ty.small).color(c.text_muted).wrap().w_full();
    let wrong = r.error.as_ref().map(|e| crate::chrome::inline_error("file-rekey-error", e.clone(), k));
    let go = |s: &mut App, _: &mut Tx| {
        let Some(Ask::Rekey(id, r)) = &mut s.library.files.ask else { return };
        r.take();
        if let Some(wrong) = r.rows.iter().find(|r| r.on && !lanti_library::key::is_valid(&r.new)) {
            r.error = Some(format!("{}: {}", wrong.old, errors::not_a_key(&wrong.new)));
            return;
        }
        let id = *id;
        let keys: Vec<(usize, String)> = r.rows.iter().filter(|r| r.on).map(|r| (r.entry, r.new.clone())).collect();
        match change(s, id, |f| f.rekeyed(&keys)) {
            Ok(()) => close(s),
            Err(why) => {
                if let Some(r) = renames(s) {
                    r.error = Some(why);
                }
            }
        }
    };
    let go = Button::new(t::library_file_rekey_go()).variant(ButtonVariant::Submit).shortcut("↩").disabled(on == 0).on_press(go).build(k).key(GO).default_button();
    let foot = col().w_full().px(16.0).pt(12.0).gap(8.0).child(note).children(wrong);
    let body = col().w_full().child(list).child(foot).child(ask::buttons().child(el().grow(1.0)).child(cancel(k)).child(go));
    dialog("file-rekey", t::library_file_rekey_title().to_string(), t::library_file_rekey_about().to_string(), 600.0, body, k, layer);
}

fn named(by: &[String], k: &Kit, layer: &mut Vec<El>) {
    const SHOWN: usize = 5;
    let mut names = by.iter().take(SHOWN).cloned().collect::<Vec<_>>().join(", ");
    if by.len() > SHOWN {
        names.push('…');
    }
    let go = |s: &mut App, _: &mut Tx| {
        if let Some(Ask::Named(id, gone, _)) = s.library.files.ask.take() {
            delete(s, id, &gone);
        }
    };
    let body = ask::buttons().child(el().grow(1.0)).child(cancel(k)).child(Button::new(t::library_file_delete_anyway()).variant(ButtonVariant::Danger).on_press(go).build(k).key(GO));
    dialog("file-named", t::library_file_named_title().to_string(), t::library_file_named_about(names), 480.0, body, k, layer);
}

/// The entries of one paper side by side, a line for each field, those that differ in full ink.
fn twins(s: &App, id: u64, tw: &Twins, k: &Kit, layer: &mut Vec<El>) {
    const NAME_W: f32 = 88.0;
    const COL_W: f32 = 220.0;
    let c = &k.c;
    let Some(f) = s.library.files.open.iter().find(|d| d.id == id).and_then(Doc::file) else { return };
    let entries: Vec<(usize, &lanti_library::Entry)> = tw.entries.iter().filter_map(|&i| Some((i, f.entries().get(i)?))).collect();
    let mut names: Vec<&str> = Vec::new();
    for field in entries.iter().flat_map(|(_, e)| &e.fields) {
        if !names.contains(&field.name.as_str()) {
            names.push(&field.name);
        }
    }
    let line = |field: &str, name: String, values: Vec<String>, font: rune::TextStyle| {
        let same = values.windows(2).all(|w| matches!(w, [a, b] if a == b));
        let cells = values.into_iter().map(|v| code(field, text(v).font(font).color(if same { c.text_faint } else { c.text_base }).wrap_anywhere().max_lines(6)).w(COL_W)).collect::<Vec<_>>();
        row().gap(12.0).py(3.0).items_start().child(text(name).font(k.ty.small).color(c.text_muted).wrap_anywhere().w(NAME_W)).children(cells)
    };
    let keys = line(KEY, t::library_citation_key().to_string(), entries.iter().map(|(_, e)| e.key.clone()).collect(), k.ty.mono);
    let kinds = line("", t::library_col_item_type().to_string(), entries.iter().map(|(_, e)| item_type::name(ItemType::of(e)).to_string()).collect(), k.ty.small);
    let common = entries.first().map(|&(_, e)| e).filter(|e| entries.iter().all(|(_, other)| e.kind == other.kind));
    let label = |n: &str| common.map_or_else(|| shown_fields::name(n), |e| shown_fields::name_in(e, n)).into_owned();
    let rest = names.into_iter().map(|n| line(n, label(n), entries.iter().map(|(_, e)| e.get(n).map(|v| bibtex_text::value_shown(n, v)).unwrap_or_default()).collect(), k.ty.small));
    let keep = entries.iter().map(|&(i, _)| {
        let go = move |s: &mut App, _: &mut Tx| keep(s, i);
        row().w(COL_W).child(Button::new(t::library_file_keep()).variant(ButtonVariant::Neutral).control_size(ControlSize::Small).on_press(go).build(k).key(format!("file-keep-{i}")))
    });
    let keep = row().gap(12.0).py(6.0).child(el().w(NAME_W)).children(keep);
    let table = col().key("file-twins-list").w_full().max_h(420.0).scroll(ScrollSpec::default()).child(col().w_full().scroll_x().child(col().px(16.0).child(keep).child(keys).child(kinds).children(rest))).scroll_bar(k);
    let skip = |s: &mut App, _: &mut Tx| {
        let Some(Ask::Twins(id, t)) = &s.library.files.ask else { return };
        let (id, passed) = (*id, t.passed + 1);
        next_twins(s, id, passed);
    };
    let count = (tw.left > 1).then(|| text(t::library_file_twins_left(tw.left as u64 - 1)).font(k.ty.small.features(crate::chrome::TNUM)).color(c.text_muted));
    let foot = ask::buttons().children(count).child(el().grow(1.0)).child(cancel(k)).child(Button::new(t::library_file_keep_all()).variant(ButtonVariant::Neutral).on_press(skip).build(k).key("file-keep-all"));
    #[expect(clippy::cast_precision_loss, reason = "a width that is cut at three entries")]
    let width = (NAME_W + 32.0 + (COL_W + 12.0) * entries.len() as f32).clamp(480.0, 840.0);
    let about = if tw.sure { t::library_file_twins_about() } else { t::library_file_twins_maybe() };
    dialog("file-twins", t::library_file_twins_title().to_string(), about.to_string(), width, col().w_full().child(table).child(foot), k, layer);
}

/// Keep this one of the paper's entries: the others go, and what named them names it.
fn keep(s: &mut App, kept: usize) {
    let Some(Ask::Twins(id, t)) = s.library.files.ask.take() else { return };
    let gone: Vec<usize> = t.entries.iter().copied().filter(|i| *i != kept).collect();
    if let Err(why) = change(s, id, |f| f.merged(kept, &gone)) {
        return failed(s, t::library_couldnt_save().to_string(), why);
    }
    if let Some(d) = find(s, id) {
        d.table.reset_selection();
    }
    next_twins(s, id, t.passed);
}
