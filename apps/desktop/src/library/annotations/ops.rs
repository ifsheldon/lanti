//! What is done to the annotations of a tab's attachment, on the page and in the list: written to
//! the item's file, drawn, and undone.

use crate::library::errors;
use crate::library::first_run::tour;
use super::{Known, Step, book, draw, drawn_as, drawn_on, mode, mode_mut, read, refused, reload};
use crate::app::App;
use lanti_library::look::Passage;
use lanti_library::{Annotation, Json, Run, annotate};
use lanti_library_pdf::book_marks::Place;
use lanti_library_pdf::markup::{self as records, PageMap, Placing};
use lanti_library_pdf::quote::passage;
use lanti_library_pdf::space::PageSpace;
use reader_core::measure::Scale;
use reader_i18n::t;
use reader_ops::edit::annots::{Markup, Shape};
use reader_ops::edit::{EditDoc, Op, OpResult};
use reader_ops::pdf::Ref;
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;

/// What `intercept` did with an operation.
#[expect(clippy::large_enum_variant, reason = "one for each edit, taken apart at once")]
pub enum Routed {
    /// It was an annotation's: written to the file (or refused), and this is its result.
    Done(Option<OpResult>),
    /// Not one: it goes into the history as on any document.
    Pass(Op),
}

/// An operation the tools made on tab `i`: in library mode, a mark, note or ink stroke added,
/// changed or deleted goes to the file; a change to the PDF's own annotations is refused.
pub fn intercept(s: &mut App, i: usize, op: Op) -> Routed {
    if mode(s, i).is_none() {
        return Routed::Pass(op);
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
        Op::SetAnnotMeta { page, annot, status, subject, contents, date } if EditDoc::in_layer(annot) => {
            let Some(mut markup) = shown_as(s, i, page, annot) else { return Routed::Done(None) };
            if let Some(status) = status {
                markup.status = status;
            }
            if let Some(subject) = subject {
                markup.subject = Some(subject);
            }
            if let Some(words) = contents {
                markup.contents = Some(words);
            }
            Routed::Done(edit(s, i, page, annot, markup, date))
        }
        // A scale is the page's, in the PDF, which an attachment's never goes into: its measurements
        // keep the one they were made by, and those on these pages follow this one.
        Op::SetPageScale { pages, scale, date } => {
            let (ours, rest): (Vec<_>, Vec<_>) = pages.into_iter().map(|p| (p, original_page(s, i, p))).partition(|(_, at)| at.is_some());
            let Some(changed) = rescale(s, i, &ours.iter().map(|(p, _)| *p).collect::<Vec<_>>(), scale.as_ref()) else { return Routed::Done(None) };
            if let Some(m) = mode_mut(s, i) {
                m.scales.extend(ours.into_iter().filter_map(|(_, at)| Some((at?, scale.clone()))));
            }
            if rest.is_empty() { Routed::Done(Some(OpResult::Count(changed))) } else { pass(s, i, Op::SetPageScale { pages: rest.into_iter().map(|(p, _)| p).collect(), scale, date }) }
        }
        Op::EditMarkup { annot, .. } | Op::SetAnnotMeta { annot, .. } | Op::SetAnnotRect { annot, .. } | Op::TurnStamp { annot, .. } | Op::StampOpacity { annot, .. } if !annot.is_new() || EditDoc::in_layer(annot) => {
            s.edit.error = Some(t::library_attachment_read_only().to_string());
            Routed::Done(None)
        }
        op => pass(s, i, op),
    }
}

/// The drawing scale of page `page` in the tab in view, when it is an attachment's: the one set on it
/// while it is open, else that of the newest measurement there. `None` leaves it to the PDF.
pub fn page_scale(s: &App, page: usize) -> Option<Option<Scale>> {
    let m = mode(s, s.active)?;
    let at = original_page(s, s.active, page)?;
    m.scales.get(&at).cloned().or_else(|| {
        let made = |a: &&Annotation| a.get("modified").or_else(|| a.get("created")).and_then(Json::as_str).map(str::to_string);
        let here = m.shown.list.iter().filter(|a| a.page() == Some(at as u64 + 1) && records::scale_of(a).is_some());
        here.max_by_key(made).map(records::scale_of)
    })
}

/// An edit of the document's own: what this module could redo goes with what the history could. A
/// book has none: what its editor has open is only the sheet its marks are on.
fn pass(s: &mut App, i: usize, op: Op) -> Routed {
    if book::is(s, i) {
        return Routed::Done(None);
    }
    if let Some(m) = mode_mut(s, i) {
        m.redo.clear();
    }
    Routed::Pass(op)
}

/// Writes a change to tab `i`'s file and takes in the file as that left it: every change this tab
/// makes to it comes through here. `steps` are the annotations it changed, undone together. It can
/// be undone from here, and ends what could be redone (here and in the history). `None` when it
/// wasn't written, with why said.
fn change<T>(s: &mut App, i: usize, write: impl FnOnce(&Path) -> lanti_library::Result<T>, steps: impl FnOnce(T) -> Vec<Step>) -> Option<Redraw> {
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
    let steps = steps(done);
    let own = if let [one] = steps.as_slice() { Some(one.id.as_str()) } else { None };
    let others = read(s, i, own);
    let m = mode_mut(s, i)?;
    m.redo.clear();
    m.undo.extend(steps.into_iter().enumerate().map(|(n, step)| Step { at, joined: n > 0, ..step }));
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

/// Tab `i`'s pages aren't the attachment's in its order, or are a book's, where a mark goes on over
/// the end of a page.
fn rearranged(s: &App, i: usize) -> bool {
    book::is(s, i) || s.tabs.get(i).and_then(|t| t.edit.editor.as_ref()).is_some_and(|e| !PageMap::of(&e.doc).identity())
}

/// The layer gets `op` too, and shows it: what the file now has, drawn without drawing the rest
/// again. `known` puts right which object is which annotation, before the other views of the
/// document are handed it (`edit::show`).
fn push(s: &mut App, i: usize, op: Op, known: impl FnOnce(&mut Vec<Known>, &OpResult)) -> Option<OpResult> {
    let first = mode(s, i).is_some_and(|m| m.shown.pages.is_none());
    let ed = crate::edit::editor_at(s, i)?;
    let r = ed.doc.push_layer(op);
    // The first mark of a file that had none, so `draw` never said how the pages stood.
    let placed = first.then(|| (ed.doc.revision(), Placing::of(&ed.doc)));
    if let (Ok(r), Some(m)) = (&r, mode_mut(s, i)) {
        let mut refs = m.shown.refs.to_vec();
        known(&mut refs, r);
        (m.shown.refs, m.shown.layer) = (refs.into(), true);
        m.shown.pages = placed.or_else(|| m.shown.pages.take());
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
    if book::is(s, i) {
        return add_in_book(s, i, page, markup);
    }
    let t0 = rune::time::now();
    let file = mode(s, i)?.file.clone();
    let ed = crate::edit::editor_at(s, i)?;
    let map = PageMap::of(&ed.doc);
    let (original, space) = (map.original(page)?, PageSpace::edited(&ed.doc, page)?);
    // A mark on text records the text (spec 5): the selection's, which it was made from.
    let quote = if records::kind_of(&markup.shape).on_text() { selected_text(s, i, page) } else { None };
    // Spec 5.1: the name in Settings, if the person gave one; none, no `by`.
    let name = super::super::user_name();
    let created = lanti_library::time::now_utc();
    markup.author = name;
    let a = records::record(&file, original, &markup, &space, quote, &created);
    let mut id = String::new();
    let redraw = change(s, i, |dir| annotate::insert(dir, a, Run::Real), |a| {
        id = a.id().unwrap_or_default().to_string();
        vec![Step::of(&id, None, Some(a))]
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

/// The same in a book, where one is made of all that is selected (two when that is in two chapters).
/// The tools make one for each page: what the first made is the answer to the others.
fn add_in_book(s: &mut App, i: usize, page: usize, mut markup: Markup) -> Option<OpResult> {
    let t0 = rune::time::now();
    let text = book::text(s, i)?;
    let kind = records::kind_of(&markup.shape);
    let places = book::places(s, i, page, &markup.shape, kind.on_text());
    let m = mode(s, i)?;
    let group = m.undo.iter().rposition(|st| !st.joined).and_then(|n| m.undo.get(n..)).unwrap_or_default();
    // Still there: one deleted since, in another window or by another program, is made again.
    let there = |st: &Step| m.shown.list.iter().any(|a| a.id() == Some(&*st.id));
    let made = |place: &Place| group.iter().find(|st| st.before.is_none() && there(st) && st.after.as_ref().is_some_and(|a| a.kind() == Some(kind) && Place::of(a).as_ref() == Some(place)));
    let known: Vec<&Step> = places.iter().filter_map(made).collect();
    if kind.on_text() && !places.is_empty() && known.len() == places.len() {
        let on = |st: &&Step| drawn_on(s, i, &st.id, page);
        let here = known.iter().filter_map(on).find(|(p, _)| *p == page).or_else(|| known.first().and_then(on));
        return here.map(|(_, r)| OpResult::Annot(r));
    }
    let (file, created) = (m.file.clone(), lanti_library::time::now_utc());
    markup.author = super::super::user_name();
    let mut records = Vec::new();
    for place in places {
        records.push(text.record(&file, place, &markup, &created));
        markup.contents = None;
    }
    if records.is_empty() {
        return None;
    }
    change(s, i, |dir| records.into_iter().map(|a| annotate::insert(dir, a, Run::Real)).collect::<lanti_library::Result<Vec<_>>>(), |made| {
        made.into_iter().map(|a| Step::of(a.id().unwrap_or_default(), None, Some(a.clone()))).collect()
    })?;
    tour::marked();
    draw(s, i);
    let m = mode(s, i)?;
    let id = m.undo.iter().rfind(|st| !st.joined)?.id.clone();
    if s.trace {
        super::super::trace(format_args!("{:>7.1} ms library annotation {id} written and drawn in {:.1} ms", crate::app::process_ms(), t0.elapsed().as_secs_f32() * 1000.0));
    }
    drawn_on(s, i, &id, page).map(|(_, r)| OpResult::Annot(r))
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

/// The attachment's mark drawn as `annot` on page `page`, as its file has it.
fn shown_as(s: &mut App, i: usize, page: usize, annot: Ref) -> Option<Markup> {
    let id = id_of(s, i, annot)?;
    let record = book::on_page(s, i, &id, page).or_else(|| mode(s, i)?.shown.list.iter().find(|a| a.id() == Some(&*id)).cloned())?;
    records::markup_of(&record, &PageSpace::edited(&crate::edit::editor_at(s, i)?.doc, page)?)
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
    // A book's pages are being made anew, so there is none to take a change to, and the words typed in the
    // note's bubble need none: they were lost when it was closed meanwhile.
    if book::is(s, i) && !book::takes_marks(s, i) {
        let words = markup.contents.unwrap_or_default();
        if before.get("comment").and_then(Json::as_str).unwrap_or_default() == words {
            return None;
        }
        if !set_comment(s, i, &id, &words) {
            give_back(s, &words);
            return None;
        }
        return Some(OpResult::None);
    }
    // Another view may have changed something since: it can be another object now, on another page.
    crate::documents::adopt(s, i);
    let (page, annot) = drawn_on(s, i, &id, page).unwrap_or((page, annot));
    let space = PageSpace::edited(&crate::edit::editor_at(s, i)?.doc, page)?;
    let mut after = before.clone();
    if book::is(s, i) {
        after = book::drawn_text(s, i)?.changed(&before, &book::on_page(s, i, &id, page)?, &markup);
    } else {
        records::update(&mut after, &markup, &space);
    }
    if after == before {
        return Some(OpResult::None);
    }
    // Its ends were dragged: it quotes the words it is on now.
    if after.get("quads") != before.get("quads") {
        let under = s.tabs.get(i).and_then(|t| t.doc.as_ref()?.text_page(page).ok());
        records::requote(&mut after, under.as_deref(), &space);
    }
    // The list may be up to a watcher's poll (250 ms) behind another key's change, which stays.
    let write = |dir: &Path| annotate::carry_over(dir, &id, &before, &after, &lanti_library::time::now_utc());
    let Some(redraw) = change(s, i, write, |_| vec![Step::of(&id, Some(before.clone()), Some(after.clone()))]) else {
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
    Some(drawn_on(s, i, &id, page).map_or(OpResult::None, |(_, r)| OpResult::Annot(r)))
}

/// The measurements on `pages` of tab `i` follow `scale`: one write, and one step to undo. How many
/// changed; `None` when they couldn't be written, with why said.
fn rescale(s: &mut App, i: usize, pages: &[usize], scale: Option<&Scale>) -> Option<usize> {
    if refused(s, i) {
        return None;
    }
    crate::documents::adopt(s, i);
    let refs = Rc::clone(&mode(s, i)?.shown.refs);
    let doc = &crate::edit::editor_at(s, i)?.doc;
    let spaces: HashMap<usize, PageSpace> = pages.iter().filter_map(|&p| Some((p, PageSpace::edited(doc, p)?))).collect();
    // By id: a page of the attachment may show more than once.
    let on: HashMap<&str, &PageSpace> = refs.iter().filter_map(|(_, id, page)| Some((&**id, spaces.get(page)?))).collect();
    let changes: Vec<(Annotation, Annotation)> = mode(s, i)?
        .shown
        .list
        .iter()
        .filter_map(|before| {
            let space = on.get(before.id()?)?;
            let mut markup = records::markup_of(before, space)?;
            if !reader_ops::edit::measure::rescale(&mut markup, scale) {
                return None;
            }
            let mut after = before.clone();
            records::update(&mut after, &markup, space);
            (after != *before).then(|| (before.clone(), after))
        })
        .collect();
    let n = changes.len();
    if n > 0 {
        change(s, i, |dir| annotate::carry_over_many(dir, &changes, &lanti_library::time::now_utc()), |()| {
            changes.iter().map(|(b, a)| Step::of(a.id().unwrap_or_default(), Some(b.clone()), Some(a.clone()))).collect()
        })?;
        draw(s, i);
    }
    Some(n)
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
    let done = change(s, i, write, |(before, after)| vec![Step::of(id, before, Some(after))]);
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
    let Some(redraw) = change(s, i, |dir| annotate::remove(dir, id, Run::Real), |a| vec![Step::of(id, Some(a), None)]) else { return };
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
    // Those made together, in one write.
    let mut together = Vec::new();
    while let Some(st) = if back { m.undo.pop() } else { m.redo.pop() } {
        let more = if back { st.joined } else { m.redo.last().is_some_and(|next| next.joined) };
        together.push(st);
        if !more {
            break;
        }
    }
    let ways: Vec<annotate::Put> = together
        .iter()
        .map(|st| if back { (st.id.as_str(), st.after.as_ref(), st.before.as_ref()) } else { (st.id.as_str(), st.before.as_ref(), st.after.as_ref()) })
        .collect();
    let written = annotate::put(&m.dir, &ways);
    if let Err(e) = written {
        let from = if back { &mut m.undo } else { &mut m.redo };
        from.extend(together.into_iter().rev());
        s.edit.error = Some(t::library_couldnt_save_annotation(errors::why(&e)));
        return true;
    }
    for (_, from, to) in ways {
        // A step that changed a page's scale takes the page's with it; one that only made, moved or
        // removed a measurement leaves it.
        if let (Some(from), Some(to)) = (from, to)
            && let (was, now) = (records::scale_of(from), records::scale_of(to))
            && was != now
            && let Some(page) = to.page().and_then(|p| usize::try_from(p.checked_sub(1)?).ok())
        {
            // Without one before it was set, the page goes by the PDF again.
            if back && now.is_none() { m.scales.remove(&page) } else { m.scales.insert(page, now) };
        }
    }
    let to = if back { &mut m.redo } else { &mut m.undo };
    to.extend(together);
    s.edit.mk.picked = None;
    reload(s, i, true);
    true
}
