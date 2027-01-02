//! The library's file formats for `schema` (spec 11.1: agents learn from it to read and write the
//! project's files directly): the four item files, a link, the project marker and the registry, each as
//! a JSON Schema of what the file holds (TOML and BibTeX described as the values they parse to).
//! The lists that the code keeps (field orders, kinds, colours, the marker's name) are filled in
//! from it when the schema is printed, so the two can't disagree.

use crate::brand;
use lanti_library::{annotate, annotation, bibtex, item};
use schemars::{JsonSchema, Schema, schema_for};
use std::collections::BTreeMap;

/// `annotation.jsonc`: an item's annotations, the only place they are kept (the PDF is never
/// changed). JSON with comments (`//`, `/* */`). Written one way: `{`, `"version": 1,`, then keys
/// this version doesn't know (sorted, kept), then `"annotations": [`, one annotation per line
/// (two levels of two-space indent, `, ` between fields), sorted by page, then top to bottom,
/// then left to right, then id (in a book by `chapter`, `at`, then id). A comment on its own line belongs to the annotation below it and
/// moves with it; a comment at the end of an annotation's line moves above it; a comment inside
/// an annotation's braces is lost. Unknown fields are kept, numbers as written. A file whose
/// version is newer than this program's is neither read nor written. Hand-written files needn't
/// be in this form; the program rewrites them in it when it changes them.
#[derive(JsonSchema)]
#[expect(dead_code, reason = "a description of a file format for the JSON schema: never built")]
struct AnnotationFileFormat {
    /// The format's version.
    version: u64,
    /// For each attachment, by file name, those of the PDF's own annotations that aren't shown,
    /// by name (`/NM`) or object number (`12 0`): they were brought into this file
    /// (`annotate import`), or were and have been deleted here.
    #[serde(default)]
    hidden: Option<std::collections::BTreeMap<String, Vec<String>>>,
    annotations: Vec<AnnotationFormat>,
}

/// One annotation, its fields in this order: FIELD_ORDER, then unknown fields by name. Its place
/// is one of `quads` (marks on text), `ink` (handwriting), `line`, `points` (a polygon) or `rect`
/// (the rest). In a book (EPUB) it is `chapter` and `at` instead, without `page` and any of those: only
/// marks on text and notes can be there.
#[derive(JsonSchema)]
#[expect(dead_code, reason = "a description of a file format for the JSON schema: never built")]
struct AnnotationFormat {
    /// Short, unique in the file (the program makes four lowercase letters and digits).
    id: String,
    /// What the program it was imported from calls it: how it is known again.
    #[serde(default)]
    name: Option<String>,
    /// The attachment it is on: a file name in the item folder (`vaswani2017attention.pdf`).
    file: String,
    /// 1-based. Always there on a PDF, never in a book.
    #[serde(default)]
    page: Option<u64>,
    /// In a book, always: which file of its reading order it is in, from 1.
    #[serde(default)]
    chapter: Option<u64>,
    /// In a book, always: `[from, to]`, where its text starts and ends in the chapter (`to` is the first
    /// character after it), from 0, in characters without white space and hyphens, as `text` gives the
    /// chapter. A note has both the same: it stands before that character. When the `quote` isn't there
    /// but elsewhere in the chapter, it is shown there.
    #[serde(default)]
    at: Option<[u64; 2]>,
    /// On text: KINDS. Drawn on the page: DRAWN. Any other is kept, and not drawn.
    kind: String,
    /// `#rrggbb` as the program writes it: the line's, the mark's or a text box's words'. A file
    /// written by hand may have a name, which each kind of mark has its shade of: COLORS.
    #[serde(default)]
    color: Option<String>,
    /// 0 to 1; left out, 0.4 for a highlight and 1 for the rest.
    #[serde(default)]
    opacity: Option<f64>,
    /// A line's width in points (handwriting, a box, a line...); left out, 2.
    #[serde(default)]
    width: Option<f64>,
    /// A line's dashes and gaps in points.
    #[serde(default)]
    dash: Option<Vec<f64>>,
    /// The colour inside a box, an ellipse, a polygon or a text box, as `color`.
    #[serde(default)]
    fill: Option<String>,
    /// A text box's frame, as `color`.
    #[serde(default)]
    border: Option<String>,
    /// A text box's type size in points (its words are its `comment`); left out, 12.
    #[serde(default)]
    size: Option<f64>,
    /// A text box's font: a standard one (`Times-Roman`) or a family; left out, Helvetica.
    #[serde(default)]
    font: Option<String>,
    /// `left`, `center` or `right`.
    #[serde(default)]
    align: Option<String>,
    /// A text box's words are set smaller than `size` where its `rect` needs it.
    #[serde(default)]
    fit: Option<bool>,
    /// The box of a `note`, `square`, `circle`, `caret` or `freetext`, `[x0, y0, x1, y1]`, PDF user space (points, origin at the page's
    /// bottom-left, as the PDF's own coordinates: not the displayed page's).
    #[serde(default)]
    rect: Option<[f64; 4]>,
    /// One quadrilateral per line of marked text, PDF user space, eight numbers each:
    /// `[x0, y0, x1, y0, x0, y1, x1, y1]` (bottom-left, bottom-right, top-left, top-right).
    #[serde(default)]
    quads: Option<Vec<[f64; 8]>>,
    /// Which way the text of a mark's lines, or of a text box, runs, when it isn't upright as the
    /// PDF shows the page: `90`, `180` or `270` degrees clockwise; a list, one for each of `quads`,
    /// when they differ.
    #[serde(default)]
    turn: Option<TurnFormat>,
    /// Handwriting: strokes, each `[x, y, x, y, ...]` in PDF user space.
    #[serde(default)]
    ink: Option<Vec<Vec<f64>>>,
    /// How hard a pen pressed at each point of `ink`, 0 to 1: the line's width there is `width`
    /// times it.
    #[serde(default)]
    pressure: Option<Vec<Vec<f64>>>,
    /// A `line`'s two ends, `[x0, y0, x1, y1]`, as `rect`.
    #[serde(default)]
    line: Option<[f64; 4]>,
    /// What a `line` has at each end: `none`, `open_arrow`, `closed_arrow`, `square`, `circle`,
    /// `diamond`, `butt` or `slash`.
    #[serde(default)]
    ends: Option<[String; 2]>,
    /// The corners of a `polygon` or a `polyline`, `[x, y, x, y, ...]`, as `rect`.
    #[serde(default)]
    points: Option<Vec<f64>>,
    /// What a `line`, `polyline`, `polygon` or `circle` measures; the value shown is its `comment`.
    #[serde(default)]
    measure: Option<MeasureFormat>,
    /// The marked text as the PDF has it (lines joined by a space, hyphenated words whole).
    #[serde(default)]
    quote: Option<String>,
    /// Up to CONTEXT characters of the page's text before and after the quote: how it is found
    /// again in another version of the file.
    #[serde(default)]
    before: Option<String>,
    #[serde(default)]
    after: Option<String>,
    #[serde(default)]
    comment: Option<String>,
    /// What it is about, by which measurements are counted together.
    #[serde(default)]
    subject: Option<String>,
    /// Its state in a review: `accepted`, `rejected`, `completed` or `cancelled`.
    #[serde(default)]
    status: Option<String>,
    /// Who added it: a person's or an agent's name. Left out when not given.
    #[serde(default)]
    by: Option<String>,
    /// UTC, `2026-12-20T10:00:00Z`.
    #[serde(default)]
    created: Option<String>,
    #[serde(default)]
    modified: Option<String>,
    /// Its text wasn't found again (or was found in several places) in a new version of its
    /// file: its place is the old one, for a person to confirm. `lib relocate KEY` retries.
    #[serde(default)]
    unlocated: Option<bool>,
    /// In a book, with `unlocated`: where the program it was imported from has it (an EPUB CFI), until
    /// the book is there to find it in.
    #[serde(default)]
    cfi: Option<String>,
    /// What the program it was imported from has as its text, when the file says something else.
    #[serde(default)]
    original_text: Option<String>,
}

/// Degrees for every line, or for each of them.
#[derive(JsonSchema)]
#[serde(untagged)]
#[expect(dead_code, reason = "a description of a file format for the JSON schema: never built")]
enum TurnFormat {
    All(u16),
    Each(Vec<u16>),
}

/// A measurement on a drawing.
#[derive(JsonSchema)]
#[expect(dead_code, reason = "a description of a file format for the JSON schema: never built")]
struct MeasureFormat {
    /// `length`, `perimeter`, `area` or `count`.
    kind: String,
    /// `pt`, `in`, `ft`, `ft-in`, `mm`, `cm`, `m` or `yd`.
    unit: String,
    /// The drawing's scale; left out, what is measured is the paper.
    #[serde(default)]
    scale: Option<ScaleFormat>,
    /// An area's depth in `unit`, for its volume.
    #[serde(default)]
    depth: Option<f64>,
    #[serde(default)]
    label: Option<String>,
    /// A count's number among those of its `subject`.
    #[serde(default)]
    number: Option<u32>,
}

/// A drawing's scale.
#[derive(JsonSchema)]
#[expect(dead_code, reason = "a description of a file format for the JSON schema: never built")]
struct ScaleFormat {
    /// How many of `unit` a point on the paper is.
    per_point: f64,
    unit: String,
    /// As people write it: `1:100`.
    #[serde(default)]
    ratio: Option<String>,
}

/// `ref.bib`: the item's one BibTeX entry, the truth of its bibliographic data; its key is the
/// item folder's name (the citation key). BibTeX text, described here as what it parses to. One
/// entry only; `@string`, `@preamble` or a field given twice make it unreadable. Written one way:
/// `@type{key,`, then a field a line as `  name = {value},` (a comma after the last too), then `}`;
/// type and field names lowercase; UTF-8, not LaTeX escapes (except in url, doi, eprint, file);
/// traditional field names (`year`, `journal`, not `date`, `journaltitle`); quotes and bare
/// numbers become braces, white space runs one space; case-protecting braces, math, `\&`, month
/// macros (`month = may`) and `#` concatenation kept. Hand-written entries needn't be in this
/// form.
#[derive(JsonSchema)]
#[expect(dead_code, reason = "a description of a file format for the JSON schema: never built")]
struct RefBibFormat {
    /// The entry type, lowercase: `article`, `inproceedings`, `book`, `misc`...
    #[serde(rename = "type")]
    kind: String,
    /// The citation key: the folder's name. ASCII letters, digits, `_`, `-`, `.`; starts with a
    /// letter or digit, doesn't end with `.`, at most 128 characters; unique in the project
    /// regardless of case.
    key: String,
    /// The fields by name, in this order: FIELD_ORDER, then the rest alphabetically. The
    /// abstract goes in `abstract`, the publisher's keywords in `keywords` (tags are
    /// metadata.toml's).
    fields: BTreeMap<String, String>,
}

/// `metadata.toml`: what BibTeX has no place for. Every key is optional; unknown keys and
/// comments are kept when the program changes the file.
#[derive(JsonSchema)]
#[expect(dead_code, reason = "a description of a file format for the JSON schema: never built")]
struct MetadataFormat {
    /// The item's tags; written sorted and without repeats.
    #[serde(default)]
    tags: Option<Vec<String>>,
    /// Assets whose bytes go into lock.toml: each a path inside `assets/` (`/`-separated), or a
    /// regular expression matched against the whole path (`figures/.*\\.png`).
    #[serde(default)]
    track: Option<Vec<String>>,
    /// When the item was added: a TOML date-time in UTC (`2026-12-20T10:00:00Z`), written once.
    #[serde(default)]
    added: Option<String>,
    /// `true`: adding it couldn't tell what it is or fetch its bibliographic data; ref.bib holds
    /// only what was known.
    #[serde(default)]
    incomplete: Option<bool>,
    /// `true`: the citation key was made before the item's data was known (from the file name)
    /// and `lib complete` found data that names it otherwise. The app offers that key until the
    /// item is renamed (which takes this away) or the offer is dismissed; delete the line to stop
    /// it.
    #[serde(default, rename = "provisional-key")]
    provisional_key: Option<bool>,
}

/// `lock.toml`: written by the program, not by hand. Which bytes each attachment and each tracked
/// asset is, and where a missing one can be fetched (`lib fetch`). Attachments first, then
/// assets, each by name. Unknown keys are kept.
#[derive(JsonSchema)]
#[expect(dead_code, reason = "a description of a file format for the JSON schema: never built")]
struct LockFormat {
    /// `[[file]]` tables.
    file: Vec<LockEntryFormat>,
}

#[derive(JsonSchema)]
#[expect(dead_code, reason = "a description of a file format for the JSON schema: never built")]
struct LockEntryFormat {
    /// The path inside the item folder: a file at its top is an attachment, one under `assets/`
    /// a tracked asset.
    name: String,
    /// `blake3:` and 64 lowercase hex digits. Missing while a download is pending.
    #[serde(default)]
    hash: Option<String>,
    /// Where it can be fetched (`https://` only, for `lib fetch`).
    #[serde(default)]
    url: Option<String>,
}

/// `link.toml`, alone in a folder of a collection: the item it names, kept elsewhere, is in this
/// collection too (`lib link` makes one). Only `path` is followed. A folder with `ref.bib` is an
/// item, whatever else is in it. Unknown keys are kept.
#[derive(JsonSchema)]
#[expect(dead_code, reason = "a description of a file format for the JSON schema: never built")]
struct LinkFormat {
    /// The item's citation key, for a person to tell what a broken link was to.
    #[serde(default)]
    item: Option<String>,
    /// The item's folder, relative to the folder `link.toml` is in, `/`-separated on every system.
    path: String,
}

/// The project marker, MARKER at the project's root: the folder is a project. Commands find it
/// as git finds a repository, from the current folder up. Unknown keys are kept.
#[derive(JsonSchema)]
#[expect(dead_code, reason = "a description of a file format for the JSON schema: never built")]
struct ProjectFormat {
    /// How the app shows the project; the folder's name without it.
    #[serde(default)]
    name: Option<String>,
    /// The reference directories, relative to the root; `["refs"]` without it. A folder in one
    /// holding `ref.bib` is an item (and nothing under it is searched), one holding `link.toml` a
    /// link to one; other folders are collections. Folders starting with `.` and symbolic links to folders are skipped.
    #[serde(default)]
    refs: Option<Vec<String>>,
    /// The citation style of `lib cite` and the app, for everyone who has the project: its id
    /// (`ieee`; `lib style search` finds one), its name, or the path of a `.csl` file in the
    /// project, relative to the root. Without it everyone uses their own. `lib style set` writes it.
    #[serde(default)]
    style: Option<String>,
    /// The language (`en-GB`), for a style that doesn't have its own.
    #[serde(default)]
    locale: Option<String>,
    /// Groups of the project's own items, by their citation keys: every two in a group are
    /// related. Last in the file. `lib relate` and `lib unrelate` write it.
    #[serde(default)]
    related: Option<Vec<Vec<String>>>,
}

/// `projects.toml` in the app's config folder: the projects the app knows, in the order it shows
/// them. Unknown keys and comments are kept.
#[derive(JsonSchema)]
#[expect(dead_code, reason = "a description of a file format for the JSON schema: never built")]
struct RegistryFormat {
    /// The global project's root (absolute).
    #[serde(default)]
    global: Option<String>,
    /// `[[project]]` tables.
    #[serde(default)]
    project: Option<Vec<KnownProjectFormat>>,
}

#[derive(JsonSchema)]
#[expect(dead_code, reason = "a description of a file format for the JSON schema: never built")]
struct KnownProjectFormat {
    /// Absolute.
    path: String,
    #[serde(default)]
    name: Option<String>,
}

/// A file's schema by its schema name or by the file's own name (`annotation.jsonc`).
pub fn schema(name: &str) -> Option<Schema> {
    let name = match name {
        item::ANNOTATION_FILE => "lib-file-annotation",
        item::BIB_FILE => "lib-file-ref",
        item::METADATA_FILE => "lib-file-metadata",
        item::LOCK_FILE => "lib-file-lock",
        lanti_library::link::LINK_FILE => "lib-file-link",
        "projects.toml" => "lib-file-registry",
        n if n == brand::PROJECT_FILE => "lib-file-project",
        n => n,
    };
    let mut s = match name {
        "lib-file-annotation" => schema_for!(AnnotationFileFormat),
        "lib-file-ref" => schema_for!(RefBibFormat),
        "lib-file-metadata" => schema_for!(MetadataFormat),
        "lib-file-lock" => schema_for!(LockFormat),
        "lib-file-link" => schema_for!(LinkFormat),
        "lib-file-project" => schema_for!(ProjectFormat),
        "lib-file-registry" => schema_for!(RegistryFormat),
        _ => return None,
    };
    let fill = [
        ("FIELD_ORDER", if name == "lib-file-ref" { bibtex::ORDER.join(", ") } else { annotation::KNOWN.join(", ") }),
        ("KINDS", annotate::accepted_kinds()),
        ("DRAWN", annotate::drawn_kinds()),
        ("COLORS", lanti_library::color::NAMED.map(|n| n.0).join(", ")),
        ("CONTEXT", annotate::CONTEXT_CHARS.to_string()),
        ("MARKER", format!("`{}`", brand::PROJECT_FILE)),
    ];
    let mut v = serde_json::to_value(&s).unwrap_or_default();
    fill_text(&mut v, &fill);
    if let Ok(filled) = serde_json::from_value(v) {
        s = filled;
    }
    Some(s)
}

fn fill_text(v: &mut serde_json::Value, fill: &[(&str, String)]) {
    match v {
        serde_json::Value::String(s) => {
            for (k, with) in fill {
                if s.contains(k) {
                    *s = s.replace(k, with);
                }
            }
        }
        serde_json::Value::Array(a) => a.iter_mut().for_each(|x| fill_text(x, fill)),
        serde_json::Value::Object(o) => o.values_mut().for_each(|x| fill_text(x, fill)),
        _ => {}
    }
}
