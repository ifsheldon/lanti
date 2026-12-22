//! The reference files' questions: what a format has no place for, before it is written; the keys
//! an entry each would get, before they are renamed; entries another names, before they go;
//! duplicates, side by side; and unsaved changes, when the tab, the window or the app closes or
//! another app wrote the file.

use super::detail::{KEY, code, field_label};
use super::{Doc, change, delete, doc, doc_mut, failed, find, go_on, save, show, written};
use crate::app::App;
use crate::edit::Closing;
use lanti_library::edit::field_source;
use lanti_library::reffile::{Converted, by_kind};
use lanti_library::convert::Target;
use reader_i18n::t;
use rune::{El, GrowthSpec, ScrollSpec, TextEdit, Tx, col, el, icon, row, text, text_input};
use rune_kit::{Button, ButtonVariant, Checkbox, ControlSize, Dialog, Kit, ScrollBar};
use rune_theme_opencode::icons as ic;
use std::path::PathBuf;

pub enum Ask {
    /// Tab's changes, on closing.
    Closing(u64, Closing),
    /// Another app wrote the file under unsaved changes, found on its own or on the save this
    /// closing asked for.
    Changed(u64, Option<Closing>),
    /// What the format doesn't keep, and which kinds show their values.
    Lossy(Box<Writing>, Vec<String>),
    Rekey(Box<Rekey>),
    /// Entries to delete, and the keys of those that name one.
    Named(Vec<usize>, Vec<String>),
    /// The same paper more than once.
    Twins(Twins),
}

/// A file about to be written.
pub struct Writing {
    pub id: u64,
    pub target: Target,
    pub made: Converted,
    /// Where, when that was asked first (Save As).
    pub to: Option<PathBuf>,
    /// The tab goes on as this file.
    pub becomes: bool,
    pub closing: Option<Closing>,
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

const ROW: f32 = 32.0;
/// How many rows of a list show before it scrolls.
const LIST_H: f32 = 10.0 * ROW;
/// How many of one kind's lost values are shown: the rest are counted.
const VALUES: usize = 50;

// ---- Asking ----

/// A conversion is done: what it loses is said, then where it goes is asked.
pub fn converted(s: &mut App, id: u64, target: Target, made: Converted) {
    let w = Writing { id, target, made, to: None, becomes: false, closing: None };
    s.library.files.ask = Some(Ask::Lossy(Box::new(w), Vec::new()));
}

/// Write `w`, once what it loses was agreed to.
pub fn before_writing(s: &mut App, w: Writing, tx: &mut Tx) {
    if w.made.lost.is_empty() {
        write(s, w, tx);
    } else {
        s.library.files.ask = Some(Ask::Lossy(Box::new(w), Vec::new()));
    }
}

/// A conversion that loses nothing has nothing to ask: true when one was waiting to go on.
pub fn go_ahead(s: &mut App, tx: &mut Tx) -> bool {
    let Some(Ask::Lossy(w, _)) = s.library.files.ask.take_if(|a| matches!(a, Ask::Lossy(w, _) if w.made.lost.is_empty())) else { return false };
    write(s, *w, tx);
    true
}

fn write(s: &mut App, w: Writing, tx: &mut Tx) {
    if let Some(to) = w.to.clone() {
        return written(s, w, &to, tx);
    }
    let Some(d) = find(s, w.id) else { return };
    super::ask_where(d, Some(w.target), tx, move |s, _, to, tx| written(s, w, &to, tx));
}

/// Whether closing waits for a question about an unsaved file: the first of them, shown with it.
/// Those let go of in this closing aren't asked about again (`let_go`).
pub fn holds(s: &mut App, how: Closing) -> bool {
    // What was being typed can't be written: it shows, with why under it.
    if !super::commit(s) {
        crate::settings::close(s);
        if matches!(how, Closing::Quit) {
            crate::edit::call_off_quit(s);
        }
        return true;
    }
    let next = s.library.files.open.iter().find(|d| d.dirty() && !super::let_go(s, d.id)).map(|d| d.id);
    if let Some(id) = next {
        show(s, id);
        crate::settings::close(s);
        s.library.files.ask = Some(Ask::Closing(id, how));
    }
    next.is_some()
}

/// The next papers that are more than once, `passed` groups on: false when there are none.
pub fn next_twins(s: &mut App, passed: usize) -> bool {
    let Some(f) = doc(s).and_then(Doc::file) else { return false };
    let all = f.repeated();
    let left = all.len().saturating_sub(passed);
    let next = all.into_iter().nth(passed);
    let found = next.is_some();
    s.library.files.ask = next.map(|g| Ask::Twins(Twins { sure: g.rule.is_some(), entries: g.entries, passed, left }));
    found
}

fn close(s: &mut App) {
    let how = match s.library.files.ask.take() {
        Some(Ask::Closing(_, how) | Ask::Changed(_, Some(how))) => Some(how),
        Some(Ask::Lossy(w, _)) => w.closing,
        _ => None,
    };
    // A closing that was called off starts over next time, as `edit::settle`'s.
    if let Some(how) = how {
        s.edit.discarding.clear();
        if matches!(how, Closing::Quit) {
            crate::edit::call_off_quit(s);
        }
    }
}

// ---- The dialogs ----

pub fn dialogs(s: &App, k: &Kit, layer: &mut Vec<El>) -> bool {
    let name = |id: u64| s.library.files.open.iter().find(|d| d.id == id).map(Doc::name).unwrap_or_default();
    match &s.library.files.ask {
        None => return false,
        Some(Ask::Closing(id, _)) => closing(&name(*id), k, layer),
        Some(Ask::Changed(id, _)) => changed(&name(*id), k, layer),
        // One that loses nothing is about to go on by itself.
        Some(Ask::Lossy(w, _)) if w.made.lost.is_empty() => {}
        Some(Ask::Lossy(w, open)) => lossy(s, w, open, k, layer),
        Some(Ask::Rekey(r)) => rekey(r, k, layer),
        Some(Ask::Named(_, by)) => named(by, k, layer),
        Some(Ask::Twins(t)) => twins(s, t, k, layer),
    }
    true
}

fn dialog(key: &'static str, title: String, about: String, width: f32, body: El, k: &Kit, layer: &mut Vec<El>) {
    Dialog::new(key, title).close_button(false).description(about).width(width).fit().open(true).on_close(close).child(body).build(k, layer);
}

fn buttons() -> El {
    row().w_full().padding(16.0).gap(8.0).center_y()
}

fn cancel(k: &Kit) -> El {
    Button::new(t::cancel()).variant(ButtonVariant::Ghost).on_press(close).build(k).key("file-ask-cancel")
}

fn submit(words: String, f: fn(&mut App, &mut Tx), k: &Kit) -> El {
    Button::new(words).variant(ButtonVariant::Submit).shortcut("↩").on_press(f).build(k).key("file-ask-go").default_button()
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
    let body = buttons()
        .child(Button::new(t::dont_save()).variant(ButtonVariant::Danger).on_press(answer(false)).build(k).key("file-ask-drop"))
        .child(el().grow(1.0))
        .child(cancel(k))
        .child(Button::new(t::save()).variant(ButtonVariant::Submit).shortcut("↩").on_press(answer(true)).build(k).key("file-ask-go").default_button().autofocus());
    dialog("file-closing", t::save_changes(name), t::save_changes_about().to_string(), 480.0, body, k, layer);
}

fn changed(name: &str, k: &Kit, layer: &mut Vec<El>) {
    let answer = |copy: bool| {
        move |s: &mut App, tx: &mut Tx| {
            let Some(Ask::Changed(id, how)) = s.library.files.ask.take() else { return };
            if copy { super::save_as(s, id, how, tx) } else { save(s, id, how, true, tx) }
        }
    };
    let drop = |s: &mut App, tx: &mut Tx| {
        let Some(Ask::Changed(id, how)) = s.library.files.ask.take() else { return };
        let Some(path) = find(s, id).map(|d| d.path.clone()) else { return };
        match super::read(&path) {
            Ok(c) => {
                if let Some(d) = find(s, id) {
                    d.take(c);
                }
                go_on(s, id, how, tx);
            }
            Err(why) => failed(s, t::library_file_couldnt_open(super::name_of(&path)), why),
        }
    };
    let body = buttons()
        .child(Button::new(t::discard_changes()).variant(ButtonVariant::Danger).on_press(drop).build(k).key("file-ask-drop"))
        .child(el().grow(1.0))
        .child(Button::new(t::save_anyway()).variant(ButtonVariant::Neutral).on_press(answer(false)).build(k).key("file-ask-over"))
        .child(Button::new(t::save_copy()).variant(ButtonVariant::Submit).shortcut("↩").on_press(answer(true)).build(k).key("file-ask-go").default_button().autofocus());
    dialog("file-changed", t::file_changed(name), t::file_changed_about().to_string(), 560.0, body, k, layer);
}

/// A field a conversion loses, in words where it isn't one of the file's own.
fn lost_name(field: &str) -> String {
    match field {
        "comment" => t::library_file_lost_comments().to_string(),
        "type" => t::library_col_item_type().to_string(),
        "creator" => t::library_file_lost_people().to_string(),
        // Its own name, as the file spells it: `AD`, `callNumber`.
        f if f.chars().any(char::is_uppercase) => f.to_string(),
        f => field_label(f),
    }
}

fn lossy(s: &App, w: &Writing, open: &[String], k: &Kit, layer: &mut Vec<El>) {
    let c = &k.c;
    let keys = |record: Option<usize>| record.and_then(|i| s.library.files.open.iter().find(|d| d.id == w.id)?.file()?.entries.get(i)).map(|e| e.key.clone()).unwrap_or_default();
    let kinds = by_kind(&w.made.lost).into_iter().enumerate().map(|(i, (field, count))| {
        let shown = open.iter().any(|o| o == field);
        let sign = if shown { &ic::CHEVRON_DOWN } else { &ic::CHEVRON_RIGHT };
        let own = field.to_string();
        let words = t::library_items(count as u64);
        let head = row()
            .key(format!("file-lost-{i}"))
            .role("button")
            .label(lost_name(field))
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
            .child(text(lost_name(field)).font(k.ty.ui).color(c.text_base).truncate().shrink().min_w(0.0))
            .child(el().grow(1.0))
            .child(text(words).font(k.ty.small.features(crate::chrome::TNUM)).color(c.text_muted));
        let values = shown.then(|| {
            let of = w.made.lost.iter().filter(|l| l.loss.field == field);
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
            write(s, *w, tx);
        }
    };
    let body = col().w_full().child(list).child(buttons().child(el().grow(1.0)).child(cancel(k)).child(submit(t::save_anyway().to_string(), go, k).autofocus()));
    dialog("file-lossy", t::library_file_lost_title(w.target.name()), t::library_file_lost_about().to_string(), 560.0, body, k, layer);
}

fn renames(s: &mut App) -> Option<&mut Rekey> {
    match &mut s.library.files.ask {
        Some(Ask::Rekey(r)) => Some(r),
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
            let Some(Ask::Rekey(r)) = &s.library.files.ask else { return el() };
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
                    .on_edit(|s: &mut App| match &mut s.library.files.ask {
                        Some(Ask::Rekey(r)) => &mut r.edit,
                        _ => &mut s.library.search,
                    })
                    .on_submit(|s: &mut App, _: &mut Tx| {
                        if let Some(r) = renames(s) {
                            r.take();
                        }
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
        let Some(r) = renames(s) else { return };
        r.take();
        let keys: Vec<(usize, String)> = r.rows.iter().filter(|r| r.on).map(|r| (r.entry, r.new.clone())).collect();
        match change(s, |f| f.rekeyed(&keys)) {
            Ok(()) => close(s),
            Err(why) => {
                if let Some(r) = renames(s) {
                    r.error = Some(why);
                }
            }
        }
    };
    let go = Button::new(t::library_file_rekey_go()).variant(ButtonVariant::Submit).shortcut("↩").disabled(on == 0).on_press(go).build(k).key("file-ask-go").default_button();
    let foot = col().w_full().px(16.0).pt(12.0).gap(8.0).child(note).children(wrong);
    let body = col().w_full().child(list).child(foot).child(buttons().child(el().grow(1.0)).child(cancel(k)).child(go));
    dialog("file-rekey", t::library_file_rekey_title().to_string(), t::library_file_rekey_about().to_string(), 600.0, body, k, layer);
}

fn named(by: &[String], k: &Kit, layer: &mut Vec<El>) {
    const SHOWN: usize = 5;
    let mut names = by.iter().take(SHOWN).cloned().collect::<Vec<_>>().join(", ");
    if by.len() > SHOWN {
        names.push('…');
    }
    let go = |s: &mut App, _: &mut Tx| {
        if let Some(Ask::Named(gone, _)) = s.library.files.ask.take() {
            delete(s, &gone);
        }
    };
    let body = buttons().child(el().grow(1.0)).child(cancel(k)).child(Button::new(t::library_file_delete_anyway()).variant(ButtonVariant::Danger).on_press(go).build(k).key("file-ask-go"));
    dialog("file-named", t::library_file_named_title().to_string(), t::library_file_named_about(names), 480.0, body, k, layer);
}

/// The entries of one paper side by side, a line for each field, those that differ in full ink.
fn twins(s: &App, tw: &Twins, k: &Kit, layer: &mut Vec<El>) {
    const NAME_W: f32 = 88.0;
    const COL_W: f32 = 220.0;
    let c = &k.c;
    let Some(f) = doc(s).and_then(Doc::file) else { return };
    let entries: Vec<(usize, &lanti_library::Entry)> = tw.entries.iter().filter_map(|&i| Some((i, f.entries.get(i)?))).collect();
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
    let kinds = line("", t::library_col_item_type().to_string(), entries.iter().map(|(_, e)| super::super::blank::name(&e.kind).into_owned()).collect(), k.ty.small);
    let rest = names.into_iter().map(|n| line(n, field_label(n), entries.iter().map(|(_, e)| field_source(e, n)).collect(), k.ty.small));
    let keep = entries.iter().map(|&(i, _)| {
        let go = move |s: &mut App, _: &mut Tx| keep(s, i);
        row().w(COL_W).child(Button::new(t::library_file_keep()).variant(ButtonVariant::Neutral).control_size(ControlSize::Small).on_press(go).build(k).key(format!("file-keep-{i}")))
    });
    let keep = row().gap(12.0).py(6.0).child(el().w(NAME_W)).children(keep);
    let table = col().key("file-twins-list").w_full().max_h(420.0).scroll(ScrollSpec::default()).child(col().w_full().scroll_x().child(col().px(16.0).child(keep).child(keys).child(kinds).children(rest))).scroll_bar(k);
    let skip = |s: &mut App, _: &mut Tx| {
        let Some(Ask::Twins(t)) = &s.library.files.ask else { return };
        let passed = t.passed + 1;
        next_twins(s, passed);
    };
    let count = (tw.left > 1).then(|| text(t::library_file_twins_left(tw.left as u64 - 1)).font(k.ty.small.features(crate::chrome::TNUM)).color(c.text_muted));
    let foot = buttons().children(count).child(el().grow(1.0)).child(cancel(k)).child(Button::new(t::library_file_keep_all()).variant(ButtonVariant::Neutral).on_press(skip).build(k).key("file-keep-all"));
    #[expect(clippy::cast_precision_loss, reason = "a width that is cut at three entries")]
    let width = (NAME_W + 32.0 + (COL_W + 12.0) * entries.len() as f32).clamp(480.0, 840.0);
    let about = if tw.sure { t::library_file_twins_about() } else { t::library_file_twins_maybe() };
    dialog("file-twins", t::library_file_twins_title().to_string(), about.to_string(), width, col().w_full().child(table).child(foot), k, layer);
}

/// Keep this one of the paper's entries: the others go, and what named them names it.
fn keep(s: &mut App, kept: usize) {
    let Some(Ask::Twins(t)) = s.library.files.ask.take() else { return };
    let gone: Vec<usize> = t.entries.iter().copied().filter(|i| *i != kept).collect();
    if let Err(why) = change(s, |f| f.merged(kept, &gone)) {
        return failed(s, t::library_couldnt_save().to_string(), why);
    }
    if let Some(d) = doc_mut(s) {
        d.table.reset_selection();
    }
    next_twins(s, t.passed);
}
