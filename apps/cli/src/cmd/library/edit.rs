//! `annotate add | edit | move | delete | sign` on a library item's attachment (spec 5, 6,
//! 11.1): what upstream's commands would write into the PDF goes into the item's
//! `annotation.jsonc` instead, and the PDF is never changed. The command takes the attachment as
//! `@KEY`, `@KEY/FILE` or its path, with `--in-place` or no output option; with `-o PATH` it is
//! upstream's command, writing an edited copy.
//!
//! The file keeps five kinds (highlight, underline, strikeout, note, ink) in six named colours;
//! the rest of upstream's kinds and options have no place in it and are refused with the `-o`
//! hint rather than dropped. Places are converted from upstream's page space (the displayed page,
//! from its top-left) to the file's PDF user space by `lanti_library_pdf::markup`, as the app's
//! tools are.
//!
//! Ids: the file's are four lower-case letters or digits, never all digits
//! (`annotate::new_id`); the PDF's own are object numbers, `"12 0"` or `12`. An id the file has is
//! the file's; any other that reads as an object number is one of the PDF's own annotations,
//! which are read-only on an item.

use crate::cmd::annotate::{AnnotateAddArgs, AnnotateDeleteArgs, AnnotateEditArgs, AnnotateMoveArgs, box_of, parse_xy, shape_of};
use crate::cmd::edit::EditFiles;
use crate::cmd::library::fail;
use crate::cmd::library_annotate::{LibAnnotateDoc, annotation_value, rel_file};
use crate::Global;
use crate::input::Input;
use crate::library_ref::{self, ItemRef};
use super::schema;
use crate::out::{BIN, Fail, line, print_json};
use reader_core::Document;
use lanti_library::annotate::{self, COLORS, Done};
use lanti_library::item::ANNOTATION_FILE;
use lanti_library::{Annotation, Json, time};
use lanti_library_pdf::markup::{self as records, kind_of};
use lanti_library_pdf::quote::PageSpace;
use reader_ops::edit::annots::Shape;

/// The item attachment an editing command names, when it writes to its annotation file: one
/// file, and no `-o` (an explicit edited copy is upstream's).
fn on_item(e: &EditFiles) -> Option<Result<ItemRef, Fail>> {
    let [f] = e.files.as_slice() else { return None };
    if e.write.output.is_some() {
        return None;
    }
    library_ref::item_ref(f)
}

/// `on_item` for `annotate add|edit|move|delete`, refusing the whole command first when its
/// inputs mix a library attachment with other files (or name two items): one written and the
/// next refused would leave half of it done. An item's annotations go to its annotation file,
/// the others' into each PDF, so an item is annotated in a command of its own. `-o` writes
/// edited copies only, which an attachment may take (upstream's).
fn on_item_alone(e: &EditFiles, action: &str) -> Option<Result<ItemRef, Fail>> {
    if e.files.len() > 1 && e.write.output.is_none() {
        let item = e.files.iter().find_map(|f| library_ref::item_ref(f).map(|r| (f, r)));
        if let Some((arg, r)) = item {
            let at = if arg.starts_with('@') { arg.clone() } else { r.map_or_else(|_| "@KEY".to_string(), |r| format!("@{}/{}", r.item.key, r.file)) };
            let rest = match action {
                "add" => "--page P --type highlight --box X,Y,W,H",
                "edit" => "--id ID --text TEXT",
                "move" => "--id ID --by DX,DY",
                _ => "--id ID",
            };
            return Some(Err(Fail::usage(format!("{arg} is a library item's attachment, given with other files: an item is annotated in a command of its own (its annotations go in its annotation.jsonc); nothing was written")).hint(format!("`{BIN} annotate {action} {at} {rest}`, and the other files in another command"))));
        }
    }
    on_item(e)
}

fn copy_hint(r: &ItemRef) -> String {
    format!("write an edited copy that has it with -o PATH (the item's assets/ keeps it with the item: -o {}/assets/{}-edited.pdf)", r.item.dir.display(), r.item.key)
}

/// An option the annotation file has no place for, refused rather than dropped.
fn no_place(r: &ItemRef, flags: &[(&str, bool)]) -> Result<(), Fail> {
    let given: Vec<&str> = flags.iter().filter(|(_, g)| *g).map(|(f, _)| *f).collect();
    given.is_empty().ok_or_else(|| Fail::new("not_in_annotation_file", 2, format!("{} {} no place in {}'s annotation file (it keeps kind, colour name, place, comment and by)", given.join(", "), if given.len() == 1 { "has" } else { "have" }, r.item.key)).hint(copy_hint(r)))
}

/// A colour for the file: one of its six names. Anything else (`#ff8800`, `white`) is refused:
/// the file keeps a name, the app draws each name in its theme, and turning a value into the
/// nearest name would change what the caller asked for without saying so.
fn color_name(r: &ItemRef, c: &str) -> Result<String, Fail> {
    let l = c.to_ascii_lowercase();
    if COLORS.contains(&l.as_str()) {
        return Ok(l);
    }
    Err(Fail::new("invalid_argument", 2, format!("--color {c}: an item's annotation colour is one of {}", COLORS.join(", "))).hint(copy_hint(r)))
}

fn page_index(doc: &Document, page: usize) -> Result<usize, Fail> {
    page.checked_sub(1).filter(|p| *p < doc.page_count()).ok_or_else(|| Fail::usage(format!("page {page} is not in the document ({} pages)", doc.page_count())))
}

fn report(r: &ItemRef, action: &'static str, done: &Done, dry_run: bool, g: &Global) -> Result<(), Fail> {
    if g.json {
        return print_json(&LibAnnotateDoc {
            schema: schema("lib-annotate"),
            action,
            key: r.item.key.clone(),
            file: r.file.clone(),
            annotation_file: r.item.dir.join(ANNOTATION_FILE).to_string_lossy().into_owned(),
            dry_run,
            written: !dry_run,
            annotation: Some(annotation_value(&done.annotation)),
            line: Some(done.line.clone()),
            deleted: if action == "delete" { done.annotation.id().map(str::to_string).into_iter().collect() } else { Vec::new() },
            matches: Vec::new(),
        });
    }
    let a = &done.annotation;
    let verb = match (action, dry_run) {
        ("add", false) => "added",
        ("add", true) => "would add",
        ("edit", false) => "changed",
        ("edit", true) => "would change",
        ("move", false) => "moved",
        ("move", true) => "would move",
        (_, false) => "deleted",
        (_, true) => "would delete",
    };
    let s = |k: &str| a.get(k).and_then(Json::as_str).unwrap_or("");
    let quote = if s("quote").is_empty() { String::new() } else { format!(" \"{}\"", s("quote")) };
    let to = if action == "add" { "to" } else { "in" };
    line(format!("{verb} {} {to} {}: page {} {}{quote}", a.id().unwrap_or(""), rel_file(r).display(), a.page().unwrap_or(0), s("kind")))
}

// ---- add ----

pub fn add(a: &AnnotateAddArgs, g: &Global) -> Option<Result<(), Fail>> {
    on_item_alone(&a.files, "add").map(|r| r.and_then(|r| add_to(&r, a, g)))
}

fn add_to(r: &ItemRef, a: &AnnotateAddArgs, g: &Global) -> Result<(), Fail> {
    let shape = shape_of(a)?;
    let Some(kind) = kind_of(&shape) else {
        return Err(Fail::new("not_in_annotation_file", 2, format!("a {} has no place in {}'s annotation file: it keeps highlight, underline, strike, note and ink", a.kind, r.item.key)).hint(copy_hint(r)));
    };
    no_place(
        r,
        &[
            ("--fill", a.fill.is_some()),
            ("--opacity", a.opacity.is_some()),
            ("--width", a.width.is_some()),
            ("--dash", a.dash.is_some()),
            ("--subject", a.subject.is_some()),
            ("--reply-to", a.reply_to.is_some()),
            ("--open", a.open.is_some()),
            ("--flags", a.flags.is_some()),
            ("--date", a.date.is_some()),
            ("--layer", a.layer.is_some()),
        ],
    )?;
    if a.author.as_deref().is_some_and(|b| b.trim().is_empty()) {
        return Err(Fail::usage("--author (--by) takes a name; leave it out for none"));
    }
    // The app's defaults: text marks and notes yellow, ink black.
    let color = match &a.color {
        Some(c) => color_name(r, c)?,
        None => if kind == "ink" { "black" } else { "yellow" }.to_string(),
    };
    let input = Input::open(&r.path.to_string_lossy(), a.files.password.get()?)?;
    let doc = input.doc()?;
    let page = page_index(doc, a.page)?;
    let space = PageSpace::of(doc, page);
    let quote = match &shape {
        Shape::Highlight(rs) | Shape::Underline(rs) | Shape::StrikeOut(rs) => doc.text_page(page).ok().and_then(|tp| records::text_under(&tp, rs)),
        _ => None,
    };
    let rec = records::record(&r.file, page, &shape, &space, &color, quote, a.text.as_deref(), a.author.as_deref(), &time::now_utc()).ok_or_else(|| Fail::usage("nothing to place"))?;
    let done = annotate::insert_record(&r.item.dir, rec, a.files.write.dry_run).map_err(fail)?;
    report(r, "add", &done, a.files.write.dry_run, g)
}

// ---- edit, move, delete ----

/// `annotate edit|move|delete` on a PDF outside the library needs `--page` (upstream's rule;
/// 0 is its unset value): there an id like `12 0` is looked for on that page. An item's ids are
/// unique in its annotation file, so there it may be left out.
pub fn page_given(page: usize, action: &str) -> Result<(), Fail> {
    (page != 0).ok_or_else(|| Fail::usage(format!("annotate {action} on a PDF outside the library takes --page P (1-based)")))
}

/// The file's annotation `id` on this attachment, or why not: a PDF's own annotation is
/// read-only on an item. `page` (1-based), when given (not 0), is checked against the record's.
fn record(r: &ItemRef, id: &str, page: usize) -> Result<Annotation, Fail> {
    let file = annotate::read(&r.item.dir).map_err(fail)?;
    if let Some(a) = file.get(id.trim()) {
        if a.file() != Some(r.file.as_str()) {
            return Err(Fail::usage(format!("annotation {id} is on {}, not {}", a.file().unwrap_or("?"), r.file)).hint(format!("name that attachment: @{}/{}", r.item.key, a.file().unwrap_or("?"))));
        }
        let on = usize::try_from(a.page().unwrap_or(0)).unwrap_or(usize::MAX);
        if page != 0 && on != page {
            return Err(Fail::usage(format!("annotation {id} is on page {on}, not page {page}")));
        }
        return Ok(a.clone());
    }
    let mut it = id.split_whitespace();
    let pdf_ref = it.next().is_some_and(|n| n.parse::<u32>().is_ok()) && it.next().is_none_or(|g| g.parse::<u16>().is_ok()) && it.next().is_none();
    if pdf_ref {
        return Err(Fail::new("read_only", 2, format!("annotation {id} is the PDF's own, and a library attachment's own annotations are read-only")).hint(copy_hint(r)));
    }
    Err(Fail::new("no_such_annotation", 2, format!("no annotation {id} in {}", rel_file(r).display())).hint(format!("`{BIN} annotations @{}` lists them with their ids", r.item.key)))
}

/// A record's page space and its place there as a shape (page space), with the rectangle around
/// it.
fn placed(r: &ItemRef, a: &Annotation, password: Option<&str>) -> Result<(PageSpace, Shape, [f64; 4]), Fail> {
    let input = Input::open(&r.path.to_string_lossy(), password)?;
    let doc = input.doc()?;
    let page = page_index(doc, usize::try_from(a.page().unwrap_or(0)).unwrap_or(usize::MAX))?;
    let space = PageSpace::of(doc, page);
    let (shape, _) = records::shape_of(a, &space).ok_or_else(|| Fail::usage(format!("annotation {} has no place this command can change (unlocated, or a kind it doesn't know)", a.id().unwrap_or(""))))?;
    let m = reader_ops::edit::annots::Markup { shape: shape.clone(), ..Default::default() };
    let mut b = reader_ops::edit::annots::bounds(&m);
    if let Shape::Note(_) = shape
        && let Some(r) = a.get("rect").and_then(Json::as_array).map(|v| v.iter().filter_map(Json::as_f64).collect::<Vec<_>>()).filter(|v| v.len() == 4)
    {
        // A note's own rectangle (the command line's span their quote), not its icon's.
        b = space.rect(&r);
    }
    Ok((space, shape, b))
}

/// The record placed at `to` (page space), from where it is (`from`): a note keeps its size and
/// goes to `to`'s corner, ink is moved or stretched; a mark on text stays on its text.
fn moved(a: &mut Annotation, space: &PageSpace, shape: &Shape, from: [f64; 4], to: [f64; 4]) -> Result<(), Fail> {
    let d = [to[0] - from[0], to[1] - from[1]];
    match shape {
        Shape::Note(_) => {
            let q = space.quad([from[0] + d[0], from[1] + d[1], from[2] + d[0], from[3] + d[1]]);
            a.set("rect", annotate::rect_json([q[0], q[1], q[2], q[5]]));
        }
        _ => {
            let same = ((to[2] - to[0]) - (from[2] - from[0])).abs() < 0.01 && ((to[3] - to[1]) - (from[3] - from[1])).abs() < 0.01;
            let s = if same { shape.shifted(d) } else { shape.fitted(from, to).or_else(|| shape.shifted(d)) }.ok_or_else(|| Fail::usage("a text mark belongs to its text: delete it and mark the text where you want it"))?;
            let (key, place) = records::place_of(&s, space).ok_or_else(|| Fail::usage("nothing to place"))?;
            a.set(key, place);
        }
    }
    Ok(())
}

pub fn edit(a: &AnnotateEditArgs, g: &Global) -> Option<Result<(), Fail>> {
    on_item_alone(&a.files, "edit").map(|r| r.and_then(|r| edit_in(&r, a, g)))
}

fn edit_in(r: &ItemRef, a: &AnnotateEditArgs, g: &Global) -> Result<(), Fail> {
    record(r, &a.id, a.page)?;
    no_place(
        r,
        &[
            ("--fill", a.fill.is_some()),
            ("--opacity", a.opacity.is_some()),
            ("--width", a.width.is_some()),
            ("--subject", a.subject.is_some()),
            ("--open", a.open.is_some()),
            ("--flags", a.flags.is_some()),
            ("--layer", a.layer.is_some()),
            ("--date", a.date.is_some()),
            ("--font", a.font.is_some()),
            ("--font-file", a.font_file.is_some()),
        ],
    )?;
    let color = a.color.as_deref().map(|c| color_name(r, c)).transpose()?;
    let to = a.rect.as_deref().map(|b| box_of(b, "--box")).transpose()?;
    let password = if to.is_some() { a.files.password.get()? } else { None };
    // Worked out from the record as the file has it under the lock, changing only what was asked:
    // a change another process made to it since `record` read it stays.
    let done = annotate::change(&r.item.dir, a.id.trim(), &time::now_utc(), a.files.write.dry_run, |x| {
        if let Some(c) = color {
            x.set("color", Json::Str(c));
        }
        match a.text.as_deref().map(str::trim) {
            Some("") => x.fields.retain(|(k, _)| k != "comment"),
            Some(t) => x.set("comment", Json::Str(t.to_string())),
            None => {}
        }
        match a.author.as_deref().map(str::trim) {
            Some("") => x.fields.retain(|(k, _)| k != "by"),
            Some(b) => x.set("by", Json::Str(b.to_string())),
            None => {}
        }
        if let Some(to) = to {
            let (space, shape, from) = placed(r, x, password)?;
            moved(x, &space, &shape, from, to)?;
        }
        Ok::<(), Fail>(())
    });
    let done = done.map_err(fail)??;
    report(r, "edit", &done, a.files.write.dry_run, g)
}

pub fn move_(a: &AnnotateMoveArgs, g: &Global) -> Option<Result<(), Fail>> {
    on_item_alone(&a.files, "move").map(|r| r.and_then(|r| move_in(&r, a, g)))
}

fn move_in(r: &ItemRef, a: &AnnotateMoveArgs, g: &Global) -> Result<(), Fail> {
    let by = a.by.as_deref().map(|s| parse_xy(s, "--by")).transpose()?;
    let to = a.to.as_deref().map(|s| box_of(s, "--to")).transpose()?;
    if by.is_none() == to.is_none() {
        return Err(Fail::usage("annotate move takes --by dx,dy or --to x,y,w,h"));
    }
    record(r, &a.id, a.page)?;
    let password = a.files.password.get()?;
    // From where the record is under the lock, so a move another process made since stays the
    // start of this one.
    let done = annotate::change(&r.item.dir, a.id.trim(), &time::now_utc(), a.files.write.dry_run, |x| {
        let (space, shape, from) = placed(r, x, password)?;
        let target = match (to, by) {
            (Some(t), _) => t,
            (None, Some([dx, dy])) => [from[0] + dx, from[1] + dy, from[2] + dx, from[3] + dy],
            (None, None) => return Err(Fail::usage("annotate move takes --by dx,dy or --to x,y,w,h")),
        };
        moved(x, &space, &shape, from, target)
    });
    let done = done.map_err(fail)??;
    report(r, "move", &done, a.files.write.dry_run, g)
}

pub fn delete(a: &AnnotateDeleteArgs, g: &Global) -> Option<Result<(), Fail>> {
    on_item_alone(&a.files, "delete").map(|r| r.and_then(|r| delete_in(&r, a, g)))
}

fn delete_in(r: &ItemRef, a: &AnnotateDeleteArgs, g: &Global) -> Result<(), Fail> {
    // Every id checked first: one that isn't the file's leaves the file as it was.
    for id in &a.ids {
        record(r, id, a.page)?;
    }
    let dry = a.files.write.dry_run;
    // One read and one write under the item's lock: all of them or (an id gone meanwhile) none.
    let ids: Vec<&str> = a.ids.iter().map(|i| i.trim()).collect();
    let done = annotate::remove_many(&r.item.dir, &ids, dry).map_err(fail)?;
    if g.json {
        return print_json(&LibAnnotateDoc {
            schema: schema("lib-annotate"),
            action: "delete",
            key: r.item.key.clone(),
            file: r.file.clone(),
            annotation_file: r.item.dir.join(ANNOTATION_FILE).to_string_lossy().into_owned(),
            dry_run: dry,
            written: !dry,
            annotation: (done.len() == 1).then(|| annotation_value(&done[0].annotation)),
            line: (done.len() == 1).then(|| done[0].line.clone()),
            deleted: done.iter().filter_map(|d| d.annotation.id().map(str::to_string)).collect(),
            matches: Vec::new(),
        });
    }
    for d in &done {
        report(r, "delete", d, dry, g)?;
    }
    Ok(())
}

/// `annotate sign` on an item: a signature is a page edit, which an attachment only takes in an
/// edited copy.
pub fn sign(files: &EditFiles) -> Option<Result<(), Fail>> {
    let r = match on_item(files)? {
        Ok(r) => r,
        Err(e) => return Some(Err(e)),
    };
    Some(Err(Fail::new("library_attachment", 2, format!("{}'s attachment {} is in the library: a signature changes the page, and a library attachment is never changed", r.item.key, r.file)).hint(copy_hint(&r))))
}

// ---- render ----

/// What `render` draws of a library attachment's annotation file.
pub struct Drawn {
    /// The document with them drawn; `None` when the file doesn't read (the PDF renders as it is).
    pub doc: Option<Document>,
    /// How many were drawn on each page.
    per_page: Vec<usize>,
    /// Why none were: the file doesn't read, or is a newer version's (spec 6: said, nothing drawn).
    pub error: Option<String>,
}

impl Drawn {
    /// How many were drawn on page `p` (0-based).
    pub fn on(&self, p: usize) -> usize {
        self.per_page.get(p).copied().unwrap_or(0)
    }
}

/// Why an item's annotation file can't be used, as a note: what reads it says so and draws or
/// lists nothing from it, and never writes it (spec 6).
pub(crate) fn unreadable_note(e: lanti_library::Error) -> String {
    let file = e.path.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| ANNOTATION_FILE.to_string());
    format!("{file} can't be used, so its annotations are left out: {} (`{BIN} lib check` lists the problems)", e.message)
}

/// A library attachment's document with its annotation file's annotations drawn on it, as the
/// app shows them (the same layer of markup operations, `lanti_library_pdf::markup::layer_ops`;
/// unlocated ones left out), and how many each page got. `None` for any other input, and when
/// the file has none to draw: the PDF renders as it is. A file that doesn't read is a note on
/// stderr and `error`, and the PDF renders as it is.
pub fn drawn(input: &Input, password: Option<&str>) -> Result<Option<Drawn>, Fail> {
    if input.name == "-" {
        return Ok(None);
    }
    let Some((dir, file)) = library_ref::attachment_of(std::path::Path::new(&input.name)) else { return Ok(None) };
    let list = match annotate::read(&dir) {
        Ok(f) => f.annotations,
        Err(e) => {
            let msg = unreadable_note(e);
            crate::out::note(&msg);
            return Ok(Some(Drawn { doc: None, per_page: Vec::new(), error: Some(msg) }));
        }
    };
    if !list.iter().any(|a| a.file() == Some(file.as_str())) {
        return Ok(None);
    }
    let mut ed = crate::cmd::edit::open(input, password)?;
    let ops = records::layer_ops(&ed, &list, &file, &records::plain_mark);
    let pages: Vec<usize> = ops.iter().map(|(_, op)| if let reader_ops::edit::Op::AddMarkup { page, .. } = op { *page } else { 0 }).collect();
    let results = ed.set_layer(ops.into_iter().map(|(_, op)| op).collect()).map_err(Fail::from)?;
    let mut per_page = vec![0; ed.page_count()];
    for (r, p) in results.iter().zip(pages) {
        if r.is_ok()
            && let Some(n) = per_page.get_mut(p)
        {
            *n += 1;
        }
    }
    let o = ed.overlay().map_err(Fail::from)?;
    let doc = input.doc()?.with_overlay(o).map_err(Fail::from)?;
    Ok(Some(Drawn { doc: Some(doc), per_page, error: None }))
}
