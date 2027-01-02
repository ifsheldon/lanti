//! Marks from outside (an XFDF file, a PDF's pages) put among an item's own: which of them are there
//! already, and whether those are still the same.

use crate::annotate;
use crate::annotation::{Annotation, Json};
use crate::look::nums;
use crate::color::{self, Shade};
use crate::mark_kind::MarkKind;
use crate::{Result, Run, xfdf};
use std::collections::{HashMap, HashSet};
use std::path::Path;

/// What [`bring_in`] did.
#[derive(Debug, Default)]
pub struct BroughtIn {
    /// The records added, as the file has them.
    pub added: Vec<Annotation>,
    /// How many were there already, the same.
    pub same: usize,
    /// The ids of those there already that aren't the same: left as they are.
    pub conflicts: Vec<String>,
}

/// Put `marks` (as [`xfdf::read_bytes`] gives them, their quotes filled in) among the item's, on its
/// attachment `file`, and keep `hidden` (`AnnotationFile::hide`), in one write. A mark the file has already ([`Index`]) isn't added again, nor the one there changed.
pub fn bring_in(item_dir: &Path, file: &str, marks: Vec<Annotation>, hidden: &[String], run: Run) -> Result<BroughtIn> {
    annotate::with_file(item_dir, run, |f| {
        let mut out = BroughtIn::default();
        let seed = annotate::id_seed();
        let mut index = Index::default();
        for (at, x) in f.annotations.iter().enumerate().filter(|(_, x)| x.file() == Some(file)) {
            index.add(at, x);
        }
        let mut ids: HashSet<String> = f.annotations.iter().filter_map(|x| x.id().map(str::to_string)).collect();
        for (n, mut a) in marks.into_iter().enumerate() {
            a.set("file", Json::Str(file.to_string()));
            if let Some(there) = index.find(&a).first().and_then(|at| f.annotations.get(*at)) {
                if same(there, &a) {
                    out.same += 1;
                } else {
                    out.conflicts.push(there.id().unwrap_or_default().to_string());
                }
                continue;
            }
            if let Some(id) = a.id().map(str::to_string)
                && ids.contains(&id)
            {
                // The id is another attachment's mark's here: this one keeps it as its name.
                if a.get("name").is_none() {
                    a.set("name", Json::Str(id));
                }
                a.unset("id");
            }
            if a.id().is_none() {
                a.set("id", Json::Str(annotate::free_id(seed.wrapping_add(n as u64), |id| ids.contains(id))));
            }
            ids.extend(a.id().map(str::to_string));
            index.add(f.annotations.len(), &a);
            f.insert(a.clone());
            out.added.push(a);
        }
        f.hide(file, hidden);
        Ok(out)
    })
}

/// Finds, among marks, those that a mark from outside is: with its id or its name, or, for one with
/// neither, of the same kind in the same place. Looking through them all for each took 1.6 s for
/// 8,000 marks.
#[derive(Default)]
pub struct Index {
    /// By id and by name.
    named: HashMap<String, Vec<usize>>,
    /// By kind and page, or chapter of a book.
    placed: HashMap<(String, Option<u64>), Vec<Placed>>,
}

struct Placed {
    at: usize,
    place: Vec<f64>,
}

fn names(a: &Annotation) -> impl Iterator<Item = &str> {
    [a.id(), a.get("name").and_then(Json::as_str)].into_iter().flatten()
}

/// Where a mark is, as numbers to compare: each array's, after how many it has.
fn place_of(a: &Annotation) -> Vec<f64> {
    fn flat(v: &Json, out: &mut Vec<f64>) {
        match v {
            #[expect(clippy::cast_precision_loss, reason = "a file has no 2^53 numbers")]
            Json::Arr(a) => {
                out.push(a.len() as f64);
                a.iter().for_each(|v| flat(v, out));
            }
            v => out.push(v.as_f64().unwrap_or_default()),
        }
    }
    let mut out = Vec::new();
    if let Some(v) = ["quads", "rect", "ink", "line", "points", "at"].iter().find_map(|k| a.get(k)) {
        flat(v, &mut out);
    }
    out
}

/// The page it is on, or the chapter of a book.
fn part_of(a: &Annotation) -> Option<u64> {
    a.page().or_else(|| a.get("chapter").and_then(Json::as_u64))
}

impl Index {
    pub fn of<'a>(marks: impl IntoIterator<Item = &'a Annotation>) -> Index {
        let mut out = Index::default();
        for (at, a) in marks.into_iter().enumerate() {
            out.add(at, a);
        }
        out
    }

    /// The mark `a`, to be known as `at`: larger than any before it.
    fn add(&mut self, at: usize, a: &Annotation) {
        for n in names(a) {
            self.named.entry(n.to_string()).or_default().push(at);
        }
        self.placed.entry((a.kind_word().to_string(), part_of(a))).or_default().push(Placed { at, place: place_of(a) });
    }

    /// Those that `a` is, in order.
    pub fn find(&self, a: &Annotation) -> Vec<usize> {
        let mut out: Vec<usize> = names(a).filter_map(|n| self.named.get(n)).flatten().copied().collect();
        if names(a).next().is_none() {
            let place = place_of(a);
            let near = self.placed.get(&(a.kind_word().to_string(), part_of(a))).into_iter().flatten();
            out.extend(near.filter(|p| p.place.len() == place.len() && p.place.iter().zip(&place).all(|(x, y)| (x - y).abs() < NEAR)).map(|p| p.at));
        }
        out.sort_unstable();
        out.dedup();
        out
    }
}

/// How far being written by one program and another moves a number.
const NEAR: f64 = 0.05;

/// Whether two records are the same mark drawn the same with the same words, as far as XFDF has a
/// place for it (it has none in a book, whose marks are compared as they are): when it was made or changed, and the text under it (which another program
/// doesn't give), aren't compared.
pub(crate) fn same(a: &Annotation, b: &Annotation) -> bool {
    let plain = |a: &Annotation| -> Option<Vec<(String, Json)>> {
        let mut m = if a.get("chapter").is_some() { a.clone() } else { xfdf::there_and_back(a)? };
        m.fields.retain(|(k, _)| !matches!(k.as_str(), "id" | "name" | "created" | "modified" | "quote" | "before" | "after"));
        m.fields.sort_by(|a, b| a.0.cmp(&b.0));
        Some(m.fields)
    };
    let kind = a.kind();
    let (Some(a), Some(b)) = (plain(a), plain(b)) else { return false };
    a.len() == b.len() && a.iter().zip(&b).all(|(a, b)| a.0 == b.0 && close_in(kind, &a.0, &a.1, &b.1))
}

/// [`close`], of what two marks of `kind` have under `key`. A note is drawn as an icon at a corner of
/// its rectangle, whatever the size (one made from a quote spans the text): the same corner is the
/// same place.
pub fn close_in(kind: Option<MarkKind>, key: &str, a: &Json, b: &Json) -> bool {
    if kind == Some(MarkKind::Note) && key == "rect"
        && let (&[ax, ay, ar, at], &[bx, by, br, bt]) = (&nums(a)[..], &nums(b)[..])
    {
        let near = |a: f64, b: f64| (a - b).abs() < NEAR;
        return (near(ax, bx) || near(ar, br)) && (near(ay, by) || near(at, bt));
    }
    close(a, b)
}

/// Equal, numbers to within [`NEAR`].
fn close(a: &Json, b: &Json) -> bool {
    match (a, b) {
        (Json::Arr(a), Json::Arr(b)) => a.len() == b.len() && a.iter().zip(b).all(|(a, b)| close(a, b)),
        (Json::Num(_), Json::Num(_)) => a.as_f64().zip(b.as_f64()).is_some_and(|(a, b)| (a - b).abs() < NEAR),
        (Json::Str(x), Json::Str(y)) => x == y || color::parse(x, Shade::Dark).zip(color::parse(y, Shade::Dark)).is_some_and(|(x, y)| x.iter().zip(y).all(|(x, y)| x.abs_diff(y) <= 1)),
        _ => a == b,
    }
}
