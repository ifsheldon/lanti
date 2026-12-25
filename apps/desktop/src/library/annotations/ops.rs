//! What is done to the annotations of a tab's attachment, on the page and in the list: written to
//! the item's file, drawn, and undone.

use crate::library::errors;
use crate::library::first_run::tour;
use super::{Known, Step, draw, drawn_as, mode, mode_mut, read, refused, reload};
use crate::app::App;
use lanti_library::look::Passage;
use lanti_library::{Json, annotate};
use lanti_library_pdf::markup::{self as records, PageMap};
use lanti_library_pdf::quote::passage;
use lanti_library_pdf::space::PageSpace;
use reader_i18n::t;
use reader_ops::edit::annots::{Markup, Shape};
use reader_ops::edit::{EditDoc, Op, OpResult};
use reader_ops::pdf::Ref;
use std::path::Path;
use std::rc::Rc;

/// What `intercept` did with an operation.
pub enum Routed {
    /// It was an annotation's: written to the file (or refused), and this is its result.
    Done(Option<OpResult>),
    /// Not one: it goes into the history as on any document.
    Pass(Box<Op>),
}

/// An operation the tools made on tab `i`: in library mode, a mark, note or ink stroke added,
/// changed or deleted goes to the file; a change to the PDF's own annotations is refused.
pub fn intercept(s: &mut App, i: usize, op: Op) -> Routed {
    if mode(s, i).is_none() {
        return Routed::Pass(Box::new(op));
    }
    match op {
        // A mark on a page the attachment doesn't have (inserted from another file, or blank)
        // has no place in its file: it is the edited copy's, like any page edit.
        Op::AddMarkup { page, markup, .. } if original_page(s, i, page).is_some() => Routed::Done(add(s, i, page, markup)),
        Op::EditMarkup { page, annot, markup, date } if EditDoc::in_layer(annot) => Routed::Done(edit(s, i, page, annot, markup, date)),
        Op::DeleteAnnots { items } => {
            let (ours, rest): (Vec<_>, Vec<_>) = items.into_iter().partition(|(_, r)| EditDoc::in_layer(*r));
            let (theirs, rest): (Vec<_>, Vec<_>) = rest.into_iter().partition(|(_, r)| !r.is_new());
            if !theirs.is_empty() {
                s.edit.error = Some(t::library_attachment_read_only().to_string());
            }
            // By their ids: deleting one may draw the rest again, as other objects.
            let ids: Vec<Rc<str>> = ours.into_iter().filter_map(|(_, r)| id_of(s, i, r)).collect();
            for id in ids {
                remove(s, i, &id);
            }
            if rest.is_empty() { Routed::Done(None) } else { pass(s, i, Op::DeleteAnnots { items: rest }) }
        }
        Op::EditMarkup { annot, .. } | Op::SetAnnotRect { annot, .. } | Op::TurnStamp { annot, .. } | Op::StampOpacity { annot, .. } if !annot.is_new() || EditDoc::in_layer(annot) => {
            s.edit.error = Some(t::library_attachment_read_only().to_string());
            Routed::Done(None)
        }
        op => pass(s, i, op),
    }
}

/// An edit of the document's own: what this module could redo goes with what the history could.
fn pass(s: &mut App, i: usize, op: Op) -> Routed {
    if let Some(m) = mode_mut(s, i) {
        m.redo.clear();
    }
    Routed::Pass(Box::new(op))
}

/// Writes a change to annotation `id` to tab `i`'s file and takes in the file as that left it: every
/// change this tab makes to it comes through here. It can be undone from here, and ends what could
/// be redone (here and in the history). `None` when it wasn't written, with why said.
fn change<T>(s: &mut App, i: usize, write: impl FnOnce(&Path) -> lanti_library::Result<T>, step: impl FnOnce(T) -> Step) -> Option<Redraw> {
    if refused(s, i) {
        return None;
    }
    let done = match write(&mode(s, i)?.dir) {
        Ok(d) => d,
        Err(e) => {
            s.edit.error = Some(t::library_couldnt_save_annotation(errors::why(&e)));
            return None;
        }
    };
    s.edit.error = None;
    let at = s.tabs[i].edit.editor.as_mut().map_or(0, |e| {
        e.doc.forget_redo();
        e.doc.history().len()
    });
    let step = Step { at, ..step(done) };
    let others = read(s, i, Some(&step.id));
    let m = mode_mut(s, i)?;
    m.redo.clear();
    m.undo.push(step);
    Some(if others || rearranged(s, i) { Redraw::All } else { Redraw::One })
}

/// What of the layer a change leaves to be drawn.
#[derive(PartialEq, Eq)]
enum Redraw {
    /// The annotation that was changed, on the page it's on.
    One,
    /// Everything: something else in the file changed too, or the annotation may show on more than
    /// one page (they aren't the attachment's in its order).
    All,
}

/// Tab `i`'s pages aren't the attachment's in its order.
fn rearranged(s: &App, i: usize) -> bool {
    s.tabs.get(i).and_then(|t| t.edit.editor.as_ref()).is_some_and(|e| !PageMap::of(&e.doc).identity())
}

/// The layer gets `op` too, and shows it: what the file now has, drawn without drawing the rest
/// again. `known` puts right which object is which annotation, before the other views of the
/// document are handed it (`edit::show`).
fn push(s: &mut App, i: usize, op: Op, known: impl FnOnce(&mut Vec<Known>, &OpResult)) -> Option<OpResult> {
    let r = crate::edit::editor_at(s, i)?.doc.push_layer(op);
    if let (Ok(r), Some(m)) = (&r, mode_mut(s, i)) {
        let mut refs = m.shown.refs.to_vec();
        known(&mut refs, r);
        (m.shown.refs, m.shown.layer) = (refs.into(), true);
    }
    crate::edit::show(s, i);
    r.inspect_err(|e| s.edit.error = Some(t::cant_show_edit(e))).ok()
}

/// The attachment's page shown as page `page` of tab `i`'s edited document.
fn original_page(s: &App, i: usize, page: usize) -> Option<usize> {
    match s.tabs.get(i)?.edit.editor.as_ref() {
        Some(ed) => PageMap::of(&ed.doc).original(page),
        None => Some(page),
    }
}

/// Add a mark made on page `page` of the edited document: the file gets it on the attachment's
/// page that is, placed by that page as it is shown now (its crop and rotation).
fn add(s: &mut App, i: usize, page: usize, mut markup: Markup) -> Option<OpResult> {
    let t0 = rune::time::now();
    let file = mode(s, i)?.file.clone();
    let ed = crate::edit::editor_at(s, i)?;
    let map = PageMap::of(&ed.doc);
    let (original, space) = (map.original(page)?, PageSpace::edited(&ed.doc, page)?);
    // A mark on text records the text (spec 5): the selection's, which it was made from.
    let quote = if records::on_text(&markup.shape) { selected_text(s, i, page) } else { None };
    // Spec 5.1: the name in Settings, if the person gave one; none, no `by`.
    let name = super::super::user_name();
    let created = lanti_library::time::now_utc();
    markup.author = name;
    let a = records::record(&file, original, &markup, &space, quote, &created);
    let mut id = String::new();
    let redraw = change(s, i, |dir| annotate::insert(dir, a, false), |a| {
        id = a.id().unwrap_or_default().to_string();
        Step::of(&id, None, Some(a))
    })?;
    if s.trace {
        super::super::trace(format_args!("{:>7.1} ms library annotation {id} written in {:.1} ms", crate::app::process_ms(), t0.elapsed().as_secs_f32() * 1000.0));
    }
    tour::marked();
    if redraw == Redraw::All {
        draw(s, i);
        return drawn_as(s, i, &id).map(|(_, r)| OpResult::Annot(r));
    }
    let op = records::add_op(page, markup, &id, created);
    push(s, i, op, |refs, r| {
        if let OpResult::Annot(r) = r {
            refs.push((*r, id.into(), page));
        }
    })
}

/// The selected text on `page` of tab `i`, with its context: what a mark made from it quotes.
fn selected_text(s: &App, i: usize, page: usize) -> Option<Passage> {
    let tab = s.tabs.get(i)?;
    let sel = tab.view.selection?;
    let tp = tab.doc.as_ref()?.text_page(page).ok()?;
    let mut range = sel.page_range(page, tp.chars.len())?;
    // A selection dragged past a word takes the space after it; the quote is the words.
    let blank = |i: usize| tp.chars.get(i).is_none_or(|c| c.c.is_whitespace());
    while range.start < range.end && blank(range.start) {
        range.start += 1;
    }
    while range.end > range.start && blank(range.end - 1) {
        range.end -= 1;
    }
    Some(passage(&tp, range))
}

fn id_of(s: &App, i: usize, r: Ref) -> Option<Rc<str>> {
    mode(s, i)?.shown.refs.iter().find(|(x, _, _)| *x == r).map(|(_, id, _)| Rc::clone(id))
}

/// Words that couldn't be written and have no field to stay in, under the error that says why.
pub(in crate::library) fn give_back(s: &mut App, words: &str) {
    if let Some(e) = &mut s.edit.error {
        e.push('\n');
        e.push_str(words);
    }
}

fn edit(s: &mut App, i: usize, page: usize, annot: Ref, markup: Markup, date: String) -> Option<OpResult> {
    if refused(s, i) {
        return None;
    }
    let id = id_of(s, i, annot)?;
    let before = mode(s, i)?.shown.list.iter().find(|a| a.id() == Some(&*id))?.clone();
    // Another view may have changed something since: it can be another object now, on another page.
    crate::documents::adopt(s, i);
    let (page, annot) = drawn_as(s, i, &id).unwrap_or((page, annot));
    let space = PageSpace::edited(&crate::edit::editor_at(s, i)?.doc, page)?;
    let mut after = before.clone();
    records::update(&mut after, &markup, &space);
    if after == before {
        return Some(OpResult::None);
    }
    // The list may be up to a watcher's poll (250 ms) behind another key's change, which stays.
    let write = |dir: &Path| annotate::merge(dir, &id, &before, &after, &lanti_library::time::now_utc());
    let Some(redraw) = change(s, i, write, |_| Step::of(&id, Some(before.clone()), Some(after.clone()))) else {
        // A note's bubble is closed by now: the words typed in it are given back with why. (A text
        // box stays open.)
        if let Some(words) = markup.contents.filter(|_| before.get("comment") != after.get("comment") && !matches!(markup.shape, Shape::FreeText { .. })) {
            give_back(s, &words);
        }
        return None;
    };
    if redraw == Redraw::All {
        draw(s, i);
    } else {
        push(s, i, Op::EditMarkup { page, annot, markup, date }, |_, _| {})?;
    }
    Some(drawn_as(s, i, &id).map_or(OpResult::None, |(_, r)| OpResult::Annot(r)))
}

// ---- From the list ----

/// Set or clear an annotation's comment (the list's edit). False when it wasn't written, with
/// why said.
pub fn set_comment(s: &mut App, i: usize, id: &str, comment: &str) -> bool {
    let comment = comment.trim();
    let write = |dir: &Path| {
        let mut before = None;
        let after = annotate::modify(dir, id, &lanti_library::time::now_utc(), |a| {
            before = Some(a.clone());
            match comment {
                "" => a.unset("comment"),
                c => a.set("comment", Json::Str(c.to_string())),
            }
        })?;
        Ok((before, after))
    };
    let done = change(s, i, write, |(before, after)| Step::of(id, before, Some(after)));
    if done.is_some() {
        // The words show on the page too (its marker, its card).
        draw(s, i);
    }
    done.is_some()
}

/// Delete an annotation: one not drawn (unlocated) too.
pub fn remove(s: &mut App, i: usize, id: &str) {
    crate::documents::adopt(s, i);
    let at = drawn_as(s, i, id);
    let Some(redraw) = change(s, i, |dir| annotate::remove(dir, id, false), |a| Step::of(id, Some(a), None)) else { return };
    if i == s.active && at.is_some() && s.edit.mk.picked == at {
        s.edit.mk.picked = None;
    }
    match at {
        _ if redraw == Redraw::All => draw(s, i),
        Some((page, r)) => {
            push(s, i, Op::DeleteAnnots { items: vec![(page, r)] }, |refs, _| refs.retain(|(x, ..)| *x != r));
        }
        None => s.mark_dirty(),
    }
}

// ---- Undo and redo ----

/// Undo takes this module's last step back next: it came after this view's last in the history.
pub fn can_undo(s: &App) -> bool {
    let last = s.tabs.get(s.active).and_then(|t| t.edit.editor.as_ref()).map_or(0, |e| e.doc.last_step());
    mode(s, s.active).and_then(|m| m.undo.last()).is_some_and(|st| st.at >= last)
}

pub fn can_redo(s: &App) -> bool {
    let next = s.tabs.get(s.active).and_then(|t| t.edit.editor.as_ref()).and_then(|e| e.doc.next_step());
    mode(s, s.active).and_then(|m| m.redo.last()).is_some_and(|st| next.is_none_or(|n| st.at <= n))
}

/// Undo, when it's an annotation's turn: the file gets the annotation back as it was. True when
/// it was this module's step.
pub fn undo(s: &mut App) -> bool {
    step(s, true)
}

pub fn redo(s: &mut App) -> bool {
    step(s, false)
}

fn step(s: &mut App, back: bool) -> bool {
    let i = s.active;
    if !(if back { can_undo(s) } else { can_redo(s) }) {
        return false;
    }
    if refused(s, i) {
        return true;
    }
    let Some(m) = mode_mut(s, i) else { return false };
    let Some(st) = (if back { m.undo.pop() } else { m.redo.pop() }) else { return false };
    let (from, to) = if back { (st.after.as_ref(), st.before.as_ref()) } else { (st.before.as_ref(), st.after.as_ref()) };
    match annotate::put(&m.dir, &st.id, from, to) {
        Ok(()) => {
            if back { m.redo.push(st) } else { m.undo.push(st) }
            s.edit.mk.picked = None;
            reload(s, i, true);
        }
        Err(e) => {
            if back { m.undo.push(st) } else { m.redo.push(st) }
            s.edit.error = Some(t::library_couldnt_save_annotation(errors::why(&e)));
        }
    }
    true
}
