//! A library attachment open in a tab (spec 5, 6): its annotations live in the item's
//! `annotation.jsonc`, written the moment one is added, changed or deleted, and the PDF is never
//! written. Everything else about the tab is the reader's.
//!
//! The file's annotations are drawn as the editor's own marks, so they look, pick, hover and
//! open as upstream's do: each becomes the markup operation the tools would make, laid over the
//! document as the editor's layer (`EditDoc::set_layer`), which undo replays around and saving
//! and the recovery journal leave out, since it isn't in the history. A markup operation the tools
//! make on such a tab comes here instead of into the history (`intercept`, from `edit::apply`):
//! it is written to the file, then drawn by pushing the same operation onto the layer. Undo and
//! redo of these are steps of this module's (`undo`, `redo`), taken in turn with the history's
//! by where in it they happened, and write the file back.
//!
//! What isn't an annotation (edit text, redact, sign, crop, fill a form…) is the reader's own
//! edit on the open document: it makes the tab edited, and since the attachment has no place to
//! be saved back to (`has_place`), Save asks where, starting in the item's `assets/`
//! (`copy_dialog`), and the tab goes on as that copy (`leaving`). Every write the app makes goes
//! through `files`, which refuses an attachment (`guard`).

use crate::app::App;
use crate::edit::markup;
use reader_core::Document;
use reader_i18n::t;
use reader_library::annotate;
use reader_library::item::{ANNOTATION_FILE, ASSETS_DIR};
use reader_library::{Annotation, AnnotationFile, Json};
use reader_library_pdf::quote::{PageSpace, context};
use reader_ops::edit::annots::{self, Markup, Shape};
use reader_ops::edit::{EditDoc, Op, OpResult};
use reader_ops::pdf::Ref;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

/// A tab showing a library attachment.
pub struct Mode {
    /// The attachment, as the tab opened it: the tab is in library mode while its path is this.
    pub path: PathBuf,
    /// The item's folder, its key and the attachment's name in it.
    pub dir: PathBuf,
    pub key: String,
    pub file: String,
    /// This attachment's annotations as the file has them now (the file's order: by page, then
    /// top to bottom), and the file's text they were read from.
    pub list: Vec<Annotation>,
    text: Option<String>,
    /// Why the file can't be read (it doesn't parse, or is a newer version): nothing is written
    /// to it then, and the list says so.
    pub error: Option<String>,
    /// The layer's annotations: the object each was drawn as, by id.
    refs: Vec<(Ref, String)>,
    /// How many of `list` are drawn (an editor whose layer is empty is drawn again).
    drawn: usize,
    undo: Vec<Step>,
    redo: Vec<Step>,
    /// The PDF's own annotations, read once (the attachment never changes).
    own: Option<Arc<Vec<Own>>>,
    /// The list's comment being edited, and the name it's filtered by.
    pub editing: Option<String>,
    pub filter: Option<String>,
}

/// One change this tab made to the file: the annotation as it was and as it became, and the
/// history's length then (undo takes the later of this and the history's last step first).
struct Step {
    id: String,
    before: Option<Annotation>,
    after: Option<Annotation>,
    at: usize,
}

/// One of the PDF's own annotations, as the list shows it (read-only).
#[derive(Clone, Debug)]
pub struct Own {
    pub page: usize,
    pub annot: reader_core::outline::PageAnnot,
    pub quote: Option<String>,
}

/// The item and attachment name of `path`, when it is a library attachment.
pub fn attachment_of(path: &Path) -> Option<(PathBuf, String)> {
    reader_library::item::attachment_of(path, crate::brand::PROJECT_FILE)
}

/// Refuse to write `path` when it is a library attachment (spec 4.6: never changed once added):
/// every save and replace the app makes passes here (`files`).
pub fn guard(path: &Path) -> std::io::Result<()> {
    if attachment_of(path).is_some() {
        return Err(std::io::Error::new(std::io::ErrorKind::PermissionDenied, t::library_attachment_read_only()));
    }
    Ok(())
}

/// Tab `i`'s library mode, while it shows the attachment it opened.
pub fn mode(s: &App, i: usize) -> Option<&Mode> {
    let tab = s.tabs.get(i)?;
    tab.edit.library.as_ref().filter(|m| m.path == tab.path)
}

fn mode_mut(s: &mut App, i: usize) -> Option<&mut Mode> {
    let tab = s.tabs.get_mut(i)?;
    tab.edit.library.as_mut().filter(|m| m.path == tab.path)
}

/// The tab in view is a library attachment.
pub fn active(s: &App) -> bool {
    s.tab().is_some() && mode(s, s.active).is_some()
}

/// The user's name for new annotations (spec 5.1: settings' `annotation-name`; none, no `by`).
fn by() -> Option<String> {
    crate::config::string("annotation-name").map(|n| n.trim().to_string()).filter(|n| !n.is_empty())
}

// ---- Opening, drawing, reloading ----

/// Tab `id`'s document opened: a library attachment's annotations are read and drawn before its
/// first frame.
pub fn opened(s: &mut App, id: u64) {
    let Some(i) = s.tabs.iter().position(|t| t.id == id) else { return };
    let tab = &mut s.tabs[i];
    let Some((dir, file)) = tab.doc.as_ref().and_then(|_| attachment_of(&tab.path)) else {
        tab.edit.library = None;
        return;
    };
    if tab.edit.library.as_ref().is_some_and(|m| m.path == tab.path) {
        return;
    }
    let key = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    tab.edit.library = Some(Mode {
        path: tab.path.clone(),
        dir: dir.clone(),
        key,
        file,
        list: Vec::new(),
        text: None,
        error: None,
        refs: Vec::new(),
        drawn: 0,
        undo: Vec::new(),
        redo: Vec::new(),
        own: None,
        editing: None,
        filter: None,
    });
    watch(s, &dir);
    reload(s, i, true);
}

/// Read the file again; when it changed (or `force`), draw it again. A write of this tab's own
/// reads back the text it left, so it draws nothing.
fn reload(s: &mut App, i: usize, force: bool) {
    let Some(m) = mode_mut(s, i) else { return };
    let path = m.dir.join(ANNOTATION_FILE);
    let text = match std::fs::read_to_string(&path) {
        Ok(t) => Some(t),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => {
            m.error = Some(e.to_string());
            return;
        }
    };
    if !force && text == m.text && m.error.is_none() {
        return;
    }
    let parsed = match &text {
        Some(t) => AnnotationFile::parse(t),
        None => Ok(AnnotationFile::new()),
    };
    m.text = text;
    match parsed {
        Ok(f) => {
            m.error = None;
            m.list = f.annotations.into_iter().filter(|a| a.file() == Some(m.file.as_str())).collect();
        }
        // The last annotations read stay drawn; nothing is written until it reads again.
        Err(e) => m.error = Some(e),
    }
    draw(s, i);
}

/// What tab `i` shows of its annotations, drawn again from `list`: the layer replaced, the
/// picked annotation kept if it's still there.
fn draw(s: &mut App, i: usize) {
    let t0 = rune::time::now();
    let Some(m) = mode(s, i) else { return };
    let Some(base) = s.tabs[i].edit.editor.as_ref().map(|e| e.base.clone()).or_else(|| s.tabs[i].doc.clone()) else { return };
    let ops = layer_ops(&base, &m.list);
    if ops.is_empty() && s.tabs[i].edit.editor.as_ref().is_none_or(|e| e.doc.layer().is_empty()) {
        if let Some(m) = mode_mut(s, i) {
            (m.refs, m.drawn) = (Vec::new(), 0);
        }
        return;
    }
    let old: HashMap<Ref, String> = m.refs.iter().cloned().collect();
    let (ids, ops): (Vec<String>, Vec<Op>) = ops.into_iter().unzip();
    let n = ops.len();
    let Some(ed) = crate::edit::editor_at(s, i) else { return };
    let results = match ed.doc.set_layer(ops) {
        Ok(r) => r,
        Err(e) => {
            s.edit.error = Some(t::library_couldnt_save_annotation(e));
            return;
        }
    };
    let refs: Vec<(Ref, String)> = results.into_iter().zip(ids).filter_map(|(r, id)| match r {
        Ok(OpResult::Annot(r)) => Some((r, id)),
        _ => None,
    }).collect();
    // The picked annotation by its id: objects are numbered by their place in the file.
    if i == s.active
        && let Some((page, r)) = s.edit.mk.picked
        && EditDoc::in_layer(r)
    {
        s.edit.mk.picked = old.get(&r).and_then(|id| refs.iter().find(|(_, x)| x == id)).map(|(r, _)| (page, *r));
    }
    if let Some(m) = mode_mut(s, i) {
        (m.refs, m.drawn) = (refs, n);
    }
    crate::edit::show(s, i);
    if s.trace {
        eprintln!("trace: {:>7.1} ms library annotations drawn: {n} in {:.1} ms", crate::app::process_ms(), t0.elapsed().as_secs_f32() * 1000.0);
    }
}

/// The markup operation each drawable annotation is drawn as, with its id: those on this
/// attachment's pages, located, of a kind the editor draws (spec 5.1's four, and `ink`).
fn layer_ops(base: &Document, list: &[Annotation]) -> Vec<(String, Op)> {
    let pages = base.page_count();
    let mut spaces: HashMap<usize, PageSpace> = HashMap::new();
    let mut out = Vec::new();
    for a in list {
        let (Some(id), Some(page)) = (a.id(), a.page()) else { continue };
        if a.unlocated() || page == 0 || page as usize > pages {
            continue;
        }
        let page = page as usize - 1;
        let space = *spaces.entry(page).or_insert_with(|| PageSpace::of(base, page));
        let Some(markup) = markup_of(a, &space) else { continue };
        let date = a.get("modified").or(a.get("created")).and_then(Json::as_str).unwrap_or("").to_string();
        out.push((id.to_string(), Op::AddMarkup { page, markup, id: id.to_string(), date }));
    }
    out
}

fn nums(v: &Json) -> Vec<f64> {
    v.as_array().map(|a| a.iter().filter_map(Json::as_f64).collect()).unwrap_or_default()
}

/// An annotation as the markup the tools would have made for it.
fn markup_of(a: &Annotation, space: &PageSpace) -> Option<Markup> {
    let kind = a.get("kind").and_then(Json::as_str)?;
    let lists = |key: &str| -> Vec<Vec<f64>> { a.get(key).and_then(Json::as_array).map(|l| l.iter().map(nums).collect()).unwrap_or_default() };
    let rects = || -> Vec<[f64; 4]> { lists("quads").iter().filter(|q| q.len() >= 4 && q.len() % 2 == 0).map(|q| space.rect(q)).collect() };
    let shape = match kind {
        "highlight" => Shape::Highlight(rects()),
        "underline" => Shape::Underline(rects()),
        "strikeout" => Shape::StrikeOut(rects()),
        "note" => {
            let r = a.get("rect").map(nums).filter(|r| r.len() == 4)?;
            let r = space.rect(&r);
            Shape::Note([r[0], r[1]])
        }
        "ink" => Shape::Ink(lists("ink").iter().filter(|s| s.len() >= 2).map(|s| s.as_chunks::<2>().0.iter().map(|p| space.point_to_page(p[0], p[1])).collect()).collect()),
        _ => return None,
    };
    if matches!(&shape, Shape::Highlight(v) | Shape::Underline(v) | Shape::StrikeOut(v) if v.is_empty()) || matches!(&shape, Shape::Ink(v) if v.is_empty()) {
        return None;
    }
    let i = a.get("color").and_then(Json::as_str).and_then(|c| annotate::COLORS.iter().position(|n| *n == c)).unwrap_or(if kind == "ink" { 5 } else { 0 });
    let mut m = markup::mark(shape, i);
    m.contents = a.get("comment").and_then(Json::as_str).map(str::to_string);
    m.author = a.get("by").and_then(Json::as_str).map(str::to_string);
    Some(m)
}

/// The file's colour name nearest a markup's colour (the six as `markup::color` draws them).
fn color_name(m: &Markup) -> &'static str {
    let light = matches!(m.shape, Shape::Highlight(_) | Shape::Note(_));
    let near = |i: usize| {
        let c = markup::color(i, light);
        (c.r as f64 - m.color[0]).abs() + (c.g as f64 - m.color[1]).abs() + (c.b as f64 - m.color[2]).abs()
    };
    let i = (0..annotate::COLORS.len()).min_by(|a, b| near(*a).total_cmp(&near(*b))).unwrap_or(0);
    annotate::COLORS[i]
}

fn kind_of(shape: &Shape) -> Option<&'static str> {
    Some(match shape {
        Shape::Highlight(_) => "highlight",
        Shape::Underline(_) => "underline",
        Shape::StrikeOut(_) => "strikeout",
        Shape::Note(_) => "note",
        Shape::Ink(_) | Shape::PressureInk(_) => "ink",
        _ => return None,
    })
}

/// A shape's place in the file's terms: `quads`, a note's `rect` (its icon), or `ink` strokes.
fn place_of(shape: &Shape, space: &PageSpace) -> Option<(&'static str, Json)> {
    let pt = |p: [f64; 2]| space.point_to_user(p[0], p[1]);
    Some(match shape {
        Shape::Highlight(v) | Shape::Underline(v) | Shape::StrikeOut(v) => ("quads", annotate::quads_json(&v.iter().map(|r| space.quad(*r)).collect::<Vec<_>>())),
        Shape::Note(at) => {
            let q = space.quad([at[0], at[1], at[0] + annots::NOTE, at[1] + annots::NOTE]);
            ("rect", annotate::rect_json([q[0], q[1], q[2], q[5]]))
        }
        Shape::Ink(st) => ("ink", Json::Arr(st.iter().map(|s| Json::Arr(s.iter().flat_map(|p| pt(*p)).map(annotate::num).collect())).collect())),
        Shape::PressureInk(st) => ("ink", Json::Arr(st.iter().map(|s| Json::Arr(s.iter().flat_map(|p| pt([p[0], p[1]])).map(annotate::num).collect())).collect())),
        _ => return None,
    })
}

// ---- The tools' operations ----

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
        Op::AddMarkup { page, markup, .. } if kind_of(&markup.shape).is_some() => Routed::Done(add(s, i, page, markup)),
        Op::EditMarkup { page, annot, markup, date } if EditDoc::in_layer(annot) => Routed::Done(edit(s, i, page, annot, markup, date)),
        Op::DeleteAnnots { items } => {
            let (ours, rest): (Vec<_>, Vec<_>) = items.into_iter().partition(|(_, r)| EditDoc::in_layer(*r));
            let (theirs, rest): (Vec<_>, Vec<_>) = rest.into_iter().partition(|(_, r)| !r.is_new());
            if !theirs.is_empty() {
                s.edit.error = Some(t::library_attachment_read_only().to_string());
            }
            for (page, r) in ours {
                delete(s, i, page, r);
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

fn fail(s: &mut App, e: reader_library::Error) {
    s.edit.error = Some(t::library_couldnt_save_annotation(&e.message));
}

/// A change made: undoable from here, ending what could be redone (here and in the history).
fn record(s: &mut App, i: usize, id: String, before: Option<Annotation>, after: Option<Annotation>) {
    let at = s.tabs[i].edit.editor.as_mut().map_or(0, |e| {
        e.doc.forget_redo();
        e.doc.history().len()
    });
    if let Some(m) = mode_mut(s, i) {
        m.redo.clear();
        m.undo.push(Step { id, before, after, at });
    }
}

/// The layer gets `op` too, and shows it: what the file now has, drawn without drawing the rest
/// again.
fn push(s: &mut App, i: usize, op: Op) -> Option<OpResult> {
    let ed = crate::edit::editor_at(s, i)?;
    let r = ed.doc.push_layer(op);
    crate::edit::show(s, i);
    match r {
        Ok(r) => Some(r),
        Err(e) => {
            s.edit.error = Some(t::cant_show_edit(e));
            None
        }
    }
}

fn add(s: &mut App, i: usize, page: usize, mut markup: Markup) -> Option<OpResult> {
    let t0 = rune::time::now();
    let m = mode(s, i)?;
    let (dir, file) = (m.dir.clone(), m.file.clone());
    let base = crate::edit::editor_at(s, i)?.base.clone();
    let space = PageSpace::of(&base, page);
    let mut a = Annotation::default();
    a.set("file", Json::Str(file));
    a.set("page", Json::num(page + 1));
    a.set("kind", Json::Str(kind_of(&markup.shape)?.to_string()));
    a.set("color", Json::Str(color_name(&markup).to_string()));
    let (key, place) = place_of(&markup.shape, &space)?;
    a.set(key, place);
    // A mark on text records the text (spec 5): the selection's, which it was made from.
    if matches!(markup.shape, Shape::Highlight(_) | Shape::Underline(_) | Shape::StrikeOut(_))
        && let Some((quote, before, after)) = selected_text(s, i, page)
        && !quote.trim().is_empty()
    {
        a.set("quote", Json::Str(quote));
        a.set("before", Json::Str(before));
        a.set("after", Json::Str(after));
    }
    if let Some(c) = markup.contents.clone().filter(|c| !c.trim().is_empty()) {
        a.set("comment", Json::Str(c));
    }
    let name = by();
    if let Some(n) = &name {
        a.set("by", Json::Str(n.clone()));
    }
    a.set("created", Json::Str(reader_library::time::now_utc()));
    let done = match annotate::insert(&dir, a) {
        Ok(d) => d,
        Err(e) => {
            fail(s, e);
            return None;
        }
    };
    let id = done.annotation.id().unwrap_or_default().to_string();
    if s.trace {
        eprintln!("trace: {:>7.1} ms library annotation {id} written in {:.1} ms", crate::app::process_ms(), t0.elapsed().as_secs_f32() * 1000.0);
    }
    refresh(s, i);
    record(s, i, id.clone(), None, Some(done.annotation));
    markup.author = name;
    let date = reader_library::time::now_utc();
    let r = push(s, i, Op::AddMarkup { page, markup, id: id.clone(), date });
    if let (Some(OpResult::Annot(r)), Some(m)) = (&r, mode_mut(s, i)) {
        m.refs.push((*r, id));
        m.drawn += 1;
    }
    r
}

/// The selected text on `page` of tab `i`, with its context: what a mark made from it quotes.
fn selected_text(s: &App, i: usize, page: usize) -> Option<(String, String, String)> {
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
    Some(context(&tp, range))
}

fn id_of(s: &App, i: usize, r: Ref) -> Option<String> {
    mode(s, i)?.refs.iter().find(|(x, _)| *x == r).map(|(_, id)| id.clone())
}

fn edit(s: &mut App, i: usize, page: usize, annot: Ref, markup: Markup, date: String) -> Option<OpResult> {
    let id = id_of(s, i, annot)?;
    let m = mode(s, i)?;
    let dir = m.dir.clone();
    let before = m.list.iter().find(|a| a.id() == Some(id.as_str()))?.clone();
    let base = crate::edit::editor_at(s, i)?.base.clone();
    let space = PageSpace::of(&base, page);
    let mut a = before.clone();
    let color = color_name(&markup);
    if a.get("color").and_then(Json::as_str) != Some(color) {
        a.set("color", Json::Str(color.to_string()));
    }
    match markup.contents.clone().filter(|c| !c.trim().is_empty()) {
        Some(c) => a.set("comment", Json::Str(c)),
        None => a.fields.retain(|(k, _)| k != "comment"),
    }
    // Moved: a note keeps its rectangle's size (one the command line made spans its quote), the
    // rest take their new place.
    if let Some(old) = markup_of(&before, &space)
        && old.shape != markup.shape
    {
        match (&old.shape, &markup.shape, before.get("rect").map(nums)) {
            (Shape::Note(from), Shape::Note(to), Some(r)) if r.len() == 4 => {
                let pr = space.rect(&r);
                let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
                let q = space.quad([pr[0] + dx, pr[1] + dy, pr[2] + dx, pr[3] + dy]);
                a.set("rect", annotate::rect_json([q[0], q[1], q[2], q[5]]));
            }
            _ => {
                if let Some((key, place)) = place_of(&markup.shape, &space) {
                    a.set(key, place);
                }
            }
        }
    }
    if a == before {
        return Some(OpResult::None);
    }
    let fields = a.fields.clone();
    let done = match annotate::modify(&dir, &id, &reader_library::time::now_utc(), |x| x.fields = fields) {
        Ok(d) => d,
        Err(e) => {
            fail(s, e);
            return None;
        }
    };
    refresh(s, i);
    record(s, i, id, Some(before), Some(done.annotation));
    push(s, i, Op::EditMarkup { page, annot, markup, date })
}

fn delete(s: &mut App, i: usize, page: usize, r: Ref) {
    let Some(id) = id_of(s, i, r) else { return };
    let Some(dir) = mode(s, i).map(|m| m.dir.clone()) else { return };
    match annotate::remove(&dir, &id, false) {
        Ok(done) => {
            refresh(s, i);
            record(s, i, id, Some(done.annotation), None);
            push(s, i, Op::DeleteAnnots { items: vec![(page, r)] });
        }
        Err(e) => fail(s, e),
    }
}

/// The file read back after this tab wrote it: the list as written, and its text, so the watcher
/// sees nothing new.
fn refresh(s: &mut App, i: usize) {
    let Some(m) = mode_mut(s, i) else { return };
    let Ok(text) = std::fs::read_to_string(m.dir.join(ANNOTATION_FILE)) else { return };
    if let Ok(f) = AnnotationFile::parse(&text) {
        m.list = f.annotations.into_iter().filter(|a| a.file() == Some(m.file.as_str())).collect();
        m.error = None;
    }
    m.text = Some(text);
}

// ---- From the list ----

/// Set or clear an annotation's comment (the list's edit).
pub fn set_comment(s: &mut App, i: usize, id: &str, comment: &str) {
    let Some(m) = mode(s, i) else { return };
    let Some(before) = m.list.iter().find(|a| a.id() == Some(id)).cloned() else { return };
    let comment = comment.trim();
    if before.get("comment").and_then(Json::as_str).unwrap_or("") == comment {
        return;
    }
    let dir = m.dir.clone();
    let res = annotate::modify(&dir, id, &reader_library::time::now_utc(), |a| match comment {
        "" => a.fields.retain(|(k, _)| k != "comment"),
        c => a.set("comment", Json::Str(c.to_string())),
    });
    match res {
        Ok(done) => {
            record(s, i, id.to_string(), Some(before), Some(done.annotation));
            reload(s, i, true);
        }
        Err(e) => fail(s, e),
    }
}

/// Delete an annotation (the list's Delete): one not drawn (unlocated) too.
pub fn remove(s: &mut App, i: usize, id: &str) {
    let Some(dir) = mode(s, i).map(|m| m.dir.clone()) else { return };
    if s.edit.mk.picked.is_some_and(|(_, r)| id_of(s, i, r).as_deref() == Some(id)) {
        s.edit.mk.picked = None;
    }
    match annotate::remove(&dir, id, false) {
        Ok(done) => {
            record(s, i, id.to_string(), Some(done.annotation), None);
            reload(s, i, true);
        }
        Err(e) => fail(s, e),
    }
}

/// The page and object an annotation is drawn as, when it is.
pub fn drawn_as(s: &App, i: usize, id: &str) -> Option<(usize, Ref)> {
    let m = mode(s, i)?;
    let page = m.list.iter().find(|a| a.id() == Some(id))?.page()? as usize - 1;
    m.refs.iter().find(|(_, x)| x == id).map(|(r, _)| (page, *r))
}

/// The PDF's own annotations, by page, once read (`poll` reads them when the list first shows).
pub fn own(s: &App, i: usize) -> Option<Arc<Vec<Own>>> {
    mode(s, i)?.own.clone()
}

/// Read the PDF's own annotations for the list (once: the attachment never changes).
fn read_own(s: &mut App, i: usize) {
    let Some(base) = s.tabs.get(i).and_then(|t| t.edit.editor.as_ref().map(|e| e.base.clone()).or_else(|| t.doc.clone())) else { return };
    let mut out = Vec::new();
    for p in 0..base.page_count() {
        let list = base.annots(p);
        let shown: Vec<_> = list.iter().filter(|a| a.reply_to.is_none() && !a.is_media() && !matches!(a.subtype.as_str(), "Link" | "Widget" | "Popup")).cloned().collect();
        if shown.is_empty() {
            continue;
        }
        let tp = shown.iter().any(|a| a.text_mark()).then(|| base.text_page(p).ok()).flatten();
        out.extend(shown.into_iter().map(|a| Own { page: p, quote: tp.as_ref().and_then(|tp| reader_core::notes::quote(tp, &a)), annot: a }));
    }
    if let Some(m) = mode_mut(s, i) {
        m.own = Some(Arc::new(out));
    }
}

// ---- Undo and redo ----

fn history_len(s: &App, i: usize) -> usize {
    s.tabs.get(i).and_then(|t| t.edit.editor.as_ref()).map_or(0, |e| e.doc.history().len())
}

/// Undo takes this module's last step back next (rather than the history's).
pub fn can_undo(s: &App) -> bool {
    mode(s, s.active).and_then(|m| m.undo.last()).is_some_and(|st| st.at == history_len(s, s.active))
}

pub fn can_redo(s: &App) -> bool {
    mode(s, s.active).and_then(|m| m.redo.last()).is_some_and(|st| st.at == history_len(s, s.active))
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
    let Some(m) = mode_mut(s, i) else { return false };
    let Some(st) = (if back { m.undo.pop() } else { m.redo.pop() }) else { return false };
    let to = if back { st.before.as_ref() } else { st.after.as_ref() };
    match annotate::put(&m.dir, &st.id, to) {
        Ok(()) => {
            if back { m.redo.push(st) } else { m.undo.push(st) }
            s.edit.mk.picked = None;
            reload(s, i, true);
        }
        Err(e) => {
            if back { m.undo.push(st) } else { m.redo.push(st) }
            fail(s, e);
        }
    }
    true
}

// ---- Saving a page edit as a copy ----

/// Where Save As starts for tab `i`'s document: the item's `assets/` and `<key>-edited.pdf`
/// (spec 6), the folder made if it isn't there yet.
pub fn copy_place(s: &App, i: usize) -> Option<(String, PathBuf)> {
    let m = mode(s, i)?;
    let dir = m.dir.join(ASSETS_DIR);
    let _ = std::fs::create_dir_all(&dir);
    Some((format!("{}-edited.pdf", m.key), dir))
}

/// Save As's dialog for tab `i`, starting in the item's `assets/` when it's an attachment.
pub fn copy_dialog(s: &App, i: usize, o: rune::FileDialogOptions) -> rune::FileDialogOptions {
    match copy_place(s, i) {
        Some((name, dir)) => rune::FileDialogOptions { title: t::library_save_edited_copy().into(), file_name: Some(name), directory: Some(dir), ..o },
        None => o,
    }
}

/// Tab `i`, an attachment, was saved to `to`: it goes on as that copy, opened again, its edits
/// written into it (the file's annotations, drawn over its pages, with them) and its history
/// starting again. True when it was an attachment.
pub fn leaving(s: &App, i: usize, to: &Path) -> bool {
    mode(s, i).is_some_and(|m| m.path != to)
}

// ---- Watching the file ----

/// The annotation files open tabs show, as last seen (size and modified time), and the folders
/// whose file changed since the last poll.
#[derive(Default)]
struct Watched {
    files: HashMap<PathBuf, Option<(u64, SystemTime)>>,
    changed: Vec<PathBuf>,
    waker: Option<rune::Waker>,
    running: bool,
}

static WATCHED: Mutex<Option<Watched>> = Mutex::new(None);

/// How often the watcher looks: a change an agent makes shows within this. A `stat` a file, a
/// few microseconds, so polling costs nothing measurable and needs no platform watcher.
const EVERY: Duration = Duration::from_millis(250);

fn stamp(path: &Path) -> Option<(u64, SystemTime)> {
    std::fs::metadata(path).ok().map(|m| (m.len(), m.modified().unwrap_or(SystemTime::UNIX_EPOCH)))
}

fn watch(s: &App, dir: &Path) {
    let file = dir.join(ANNOTATION_FILE);
    let mut g = WATCHED.lock().unwrap_or_else(|e| e.into_inner());
    let w = g.get_or_insert_with(Watched::default);
    w.waker = w.waker.take().or_else(|| s.waker.clone());
    w.files.entry(file.clone()).or_insert_with(|| stamp(&file));
    if std::mem::replace(&mut w.running, true) {
        return;
    }
    drop(g);
    let _ = crate::background::spawn("annotation-watch", || {
        loop {
            std::thread::sleep(EVERY);
            let mut g = WATCHED.lock().unwrap_or_else(|e| e.into_inner());
            let Some(w) = g.as_mut() else { continue };
            let mut wake = false;
            let Watched { files, changed, .. } = w;
            for (file, seen) in files.iter_mut() {
                let now = stamp(file);
                if now != *seen {
                    *seen = now;
                    if let Some(dir) = file.parent() {
                        changed.push(dir.to_path_buf());
                    }
                    wake = true;
                }
            }
            if wake && let Some(waker) = &w.waker {
                waker();
            }
        }
    });
}

/// Once a frame: tabs that left library mode (saved as a copy) or lost their layer (the editor
/// opened again) are put right, and files that changed are read again.
pub fn poll(s: &mut App) -> bool {
    let mut changed = false;
    let mut dirs: Vec<PathBuf> = Vec::new();
    for i in 0..s.tabs.len() {
        let tab = &mut s.tabs[i];
        if tab.edit.library.as_ref().is_some_and(|m| m.path != tab.path) {
            tab.edit.library = None;
            changed = true;
        }
        let Some(m) = &tab.edit.library else { continue };
        dirs.push(m.dir.join(ANNOTATION_FILE));
        if m.drawn > 0 && tab.doc.is_some() && tab.edit.editor.as_ref().is_none_or(|e| e.doc.layer().is_empty()) {
            draw(s, i);
            changed = true;
        }
    }
    if s.edit.nt.open && !s.library.shown && mode(s, s.active).is_some_and(|m| m.own.is_none()) {
        read_own(s, s.active);
        changed = true;
    }
    let news = {
        let mut g = WATCHED.lock().unwrap_or_else(|e| e.into_inner());
        let Some(w) = g.as_mut() else { return changed };
        w.files.retain(|f, _| dirs.contains(f));
        std::mem::take(&mut w.changed)
    };
    for dir in news {
        for i in 0..s.tabs.len() {
            if mode(s, i).is_some_and(|m| m.dir == dir) {
                reload(s, i, false);
                changed = true;
            }
        }
    }
    if changed {
        s.mark_dirty();
    }
    changed
}

/// Whether the annotation `r` on tab `i` is the PDF's own (read-only in library mode, so it isn't
/// picked to be moved or changed).
pub fn read_only(s: &App, i: usize, r: Ref) -> bool {
    !r.is_new() && mode(s, i).is_some()
}
