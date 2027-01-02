//! `lib list`, `lib shelf` and `lib search`: the items of a project, or of every one.

use super::common::{ItemSummary, ProjectDoc, fail, item_line, path_str, project, project_doc, read_all, registry, summary, warn};
use super::{ProjectArgs, schema};
use crate::out::{Fail, emit, print_json};
use crate::{Global, brand};
use clap::Args;
use lanti_library::columns::{Column, DateRange};
use lanti_library::facet::{Facet, Picked, Value};
use lanti_library::listing::{Attached, listing};
use lanti_library::reading::ReadingStatus;
use lanti_library::registry::KnownProject;
use lanti_library::search::{Filter, Query, Without};
use lanti_library::{Item, ItemType, Library, Project, search};
use schemars::JsonSchema;
use serde::Serialize;
use std::cell::OnceCell;

#[derive(Args, Debug)]
pub struct ListArgs {
    /// Only this collection and those under it (`transformers/vision`).
    #[arg(long, value_name = "PATH")]
    pub collection: Option<String>,
    /// Only items with this tag (repeat: all of them).
    #[arg(long = "tag", value_name = "TAG")]
    pub tags: Vec<String>,
    /// Only items with this tag, case ignored (repeat: any of them).
    #[arg(long, value_name = "TAG")]
    pub any_tag: Vec<String>,
    /// Only items with an author or editor whose name contains this (case and accents ignored, Chinese by pinyin too; repeat: any of them).
    #[arg(long, value_name = "TEXT")]
    pub author: Vec<String>,
    /// Only items whose venue (journal, proceedings...) contains this (compared as --author; repeat: any of them).
    #[arg(long, value_name = "TEXT")]
    pub venue: Vec<String>,
    /// Only items whose publisher (or school, or institution) contains this (compared as --author; repeat: any of them).
    #[arg(long, value_name = "TEXT")]
    pub publisher: Vec<String>,
    /// Only items of this type, by BibTeX's name (`article`) or Zotero's (`preprint`, `webpage`), case ignored (repeat: any of them).
    #[arg(long = "type", value_name = "TYPE")]
    pub kind: Vec<String>,
    /// Only items in this language, as ref.bib writes it, case ignored (repeat: any of them).
    #[arg(long, value_name = "LANGUAGE")]
    pub language: Vec<String>,
    /// Only items with a PDF, without one, or whose PDF is listed in lock.toml but isn't there (repeat: any of them).
    #[arg(long, value_name = "WHICH", value_parser = ["yes", "no", "missing"])]
    pub pdf: Vec<String>,
    /// Only items with annotations, or without.
    #[arg(long, value_name = "WHICH", value_parser = ["yes", "no"])]
    pub annotations: Vec<String>,
    /// Only items the app shows with this reading status (repeat: any of them; by the app's state store, an error without one).
    #[arg(long, value_name = "STATUS", value_parser = ReadingStatus::ALL.map(ReadingStatus::as_str))]
    pub status: Vec<String>,
    /// Only items without this: `author` (nor editor), `venue`, `tags`, or any BibTeX field (`doi`; repeat: any of them).
    #[arg(long, value_name = "FIELD", value_parser = field)]
    pub without: Vec<Without>,
    /// Only items from this year or range: 2017, 2015-2018, 2015-, -2018.
    #[arg(long, value_name = "YEARS", allow_hyphen_values = true)]
    pub year: Option<String>,
    /// Only items published in this time: 2017, 2017-06..2018-03, 2017-06-12.., ..2018 (compared as closely as the item's date is known).
    #[arg(long, value_name = "DATES")]
    pub date: Option<String>,
    /// Only items added to the project in this time (by this computer's time zone, written as --date).
    #[arg(long, value_name = "DATES")]
    pub added: Option<String>,
    /// Only items whose ref.bib or metadata.toml last changed in this time (the files' own times, by this computer's time zone).
    #[arg(long, value_name = "DATES")]
    pub modified: Option<String>,
    /// Only items whose `urldate` (when the web address was looked at) is in this time.
    #[arg(long, value_name = "DATES")]
    pub accessed: Option<String>,
    /// Only items whose paper was last opened in the app in this time (by this computer's time zone and the app's state store; an error without one).
    #[arg(long, value_name = "DATES")]
    pub last_read: Option<String>,
    /// The same as --status unread.
    #[arg(long)]
    pub unread: bool,
}

#[derive(Args, Debug)]
pub struct ShelfArgs {
    /// Every project in the registry, the one read in last first, as the app shows them.
    #[arg(long)]
    pub all_projects: bool,
}

#[derive(Args, Debug)]
pub struct SearchArgs {
    /// Words that must all appear.
    #[arg(required = true, num_args = 1..)]
    pub words: Vec<String>,
    /// Search every project in the registry, not just this one.
    #[arg(long)]
    pub all_projects: bool,
}

/// `--without`'s value.
fn field(s: &str) -> Result<Without, String> {
    match s {
        // As --tag has it: no entry has a field of this name.
        "tag" => Ok(Without::Tags),
        s if lanti_library::bibtex::is_field_name(s) => Ok(Without::named(s)),
        _ => Err("give `author`, `venue`, `tags` or the name of a BibTeX field".into()),
    }
}

impl ListArgs {
    /// The values asked for whole.
    fn picked(&self) -> Vec<Picked> {
        let texts = |facet, given: &[String]| Picked::any(facet, given.iter().cloned().map(Value::Text).collect());
        let pdf = self.pdf.iter().map(|w| match w.as_str() {
            "yes" => Attached::OnDisk,
            "no" => Attached::None,
            _ => Attached::Missing,
        });
        let unread = self.unread.then_some(ReadingStatus::Unread);
        vec![
            texts(Facet::Tags, &self.any_tag),
            Picked::any(Facet::ItemType, self.kind.iter().flat_map(|w| ItemType::named(w).map(Value::Type).chain([Value::Text(w.clone())])).collect()),
            texts(Facet::Language, &self.language),
            Picked::any(Facet::Pdf, pdf.map(Value::Pdf).collect()),
            Picked::any(Facet::Annotations, self.annotations.iter().map(|w| Value::Annotated(w == "yes")).collect()),
            Picked::any(Facet::Status, self.status.iter().filter_map(|s| ReadingStatus::parse(s)).chain(unread).map(Value::Status).collect()),
        ]
    }
}

/// `lanti.lib-list/1`
#[derive(Serialize, JsonSchema)]
pub struct LibListDoc {
    schema: String,
    project: ProjectDoc,
    count: usize,
    /// By key.
    items: Vec<ItemSummary>,
}

pub(super) fn list(a: &ListArgs, at: &ProjectArgs, g: &Global) -> Result<(), Fail> {
    let mut dates = Vec::new();
    if let Some(y) = &a.year {
        dates.push((Column::Year, DateRange::parse_years(y).ok_or_else(|| Fail::usage(format!("--year {y}: give a year or a range (2017, 2015-2018, 2015-, -2018)")))?));
    }
    for (name, column, given) in [("date", Column::Date, &a.date), ("added", Column::Added, &a.added), ("modified", Column::Modified, &a.modified), ("accessed", Column::Accessed, &a.accessed), ("last-read", Column::LastRead, &a.last_read)] {
        if let Some(d) = given {
            dates.push((column, DateRange::parse(d).ok_or_else(|| Fail::usage(format!("--{name} {d}: give a date or a range (2017, 2017-06, 2017-06-12, 2017-06..2018, 2017-06.., ..2018)")))?));
        }
    }
    let p = project(at)?;
    let lib = read_all(&p);
    let collection = a.collection.as_deref().map(|c| lib.collection(c)).transpose().map_err(fail)?;
    if let Some(parts) = collection.as_ref().filter(|c| !c.is_empty() && !lib.collections.contains(c)) {
        return Err(fail(lanti_library::collection::missing(&p, parts)));
    }
    let asked = |given: &[String]| given.iter().map(|t| Query::new(t)).collect();
    let filter = Filter { collection, tags: a.tags.clone(), author: asked(&a.author), venue: asked(&a.venue), publisher: asked(&a.publisher), without: a.without.clone(), dates, picked: a.picked() };
    // The reading status, when the app's state store is there: wanted by --status, else only
    // reported (without it the items list all the same).
    let statuses = match super::store::Statuses::read(&[&p.root]) {
        Ok(s) => Some(s),
        Err(e) if a.unread || !a.status.is_empty() || a.last_read.is_some() => return Err(e.hint("--status, --unread and --last-read need what the app keeps of reading; without them the items list without it")),
        Err(_) => None,
    };
    let status = |i: &Item| statuses.as_ref().and_then(|s| s.of(i));
    let last_read = |i: &Item| statuses.as_ref().and_then(|s| s.last_read(i));
    // A row is several µs, so only for the items a condition needs one of.
    let kept = |i: &Item| {
        let row = OnceCell::new();
        filter.matches(i, || row.get_or_init(|| listing(i)), last_read, status)
    };
    let items: Vec<&Item> = lib.items.iter().filter(|i| kept(i)).collect();
    if g.json {
        let summaries = items.iter().map(|i| ItemSummary { status: status(i).map(ReadingStatus::as_str), last_read: last_read(i).map(lanti_library::time::format_utc), ..summary(i) }).collect();
        return print_json(&LibListDoc { schema: schema("lib-list"), project: project_doc(&p), count: items.len(), items: summaries });
    }
    let width = items.iter().map(|i| i.key.len()).max().unwrap_or(0);
    let mut out = String::new();
    for i in &items {
        out.push_str(&item_line(i, width));
        out.push('\n');
    }
    emit(out.as_bytes())
}

/// `lanti.lib-shelf/1`
#[derive(Serialize, JsonSchema)]
pub struct LibShelfDoc {
    schema: String,
    /// The rows of the shelf: the project read in last first. One project's own, or with
    /// `--all-projects` every one that has a paper to show.
    projects: Vec<ShelfRow>,
}

#[derive(Serialize, JsonSchema)]
pub struct ShelfRow {
    project: ProjectDoc,
    /// When any of its papers was last opened (UTC).
    #[serde(skip_serializing_if = "Option::is_none")]
    last_read: Option<String>,
    /// Being read, the last opened first.
    reading: Vec<ShelfItem>,
    /// Not opened yet, the last added first.
    next: Vec<ShelfItem>,
}

#[derive(Serialize, JsonSchema)]
pub struct ShelfItem {
    #[serde(flatten)]
    item: ItemSummary,
    /// The page (from 1) the paper was left at.
    #[serde(skip_serializing_if = "Option::is_none")]
    page: Option<u32>,
    /// How far of it was read, 0 to 100, when it is a book (EPUB): the size of its text decides its pages.
    #[serde(skip_serializing_if = "Option::is_none")]
    percent: Option<u32>,
}

/// A registered project; one that can't be read is said, and the others go on.
fn open_known(kp: &KnownProject) -> lanti_library::Result<Project> {
    Project::open(&kp.path, brand::PROJECT_FILE).inspect_err(|e| warn(format!("{}: {}", kp.path.display(), e.message)))
}

/// The app's reading shelf, by the library's own rule (`lanti_library::shelf`).
pub(super) fn shelf(a: &ShelfArgs, at: &ProjectArgs, g: &Global) -> Result<(), Fail> {
    use lanti_library::shelf::Paper;
    let projects = if a.all_projects {
        // One that can't be read has no row, as in the app.
        registry()?.projects().iter().filter_map(|kp| open_known(kp).ok()).collect()
    } else {
        vec![project(at)?]
    };
    let mut kept = super::store::Statuses::read(&projects.iter().map(|p| p.root.as_path()).collect::<Vec<_>>())?;
    let mut shelves = Vec::new();
    for p in &projects {
        let lib = read_all(p);
        kept.look_at(&p.root);
        let papers = lanti_library::shelf::on_disk(&lib.items).map(|(index, i)| Paper {
            index,
            status: kept.of(i),
            last_read: kept.last_read(i),
            added: i.added.as_deref(),
        });
        let made = lanti_library::shelf::shelf(papers);
        shelves.push((lib, made));
    }
    let shelves = if a.all_projects { lanti_library::shelf::stand(shelves) } else { shelves };
    if g.json {
        let mut rows = Vec::new();
        for (lib, made) in &shelves {
            kept.look_at(&lib.project.root);
            let item = |&n: &usize| {
                let i = &lib.items[n];
                ShelfItem { item: ItemSummary { status: kept.of(i).map(ReadingStatus::as_str), last_read: kept.last_read(i).map(lanti_library::time::format_utc), ..summary(i) }, page: kept.page(i), percent: kept.percent(i) }
            };
            rows.push(ShelfRow { project: project_doc(&lib.project), last_read: made.last_read.map(lanti_library::time::format_utc), reading: made.reading.iter().map(item).collect(), next: made.next.iter().map(item).collect() });
        }
        return print_json(&LibShelfDoc { schema: schema("lib-shelf"), projects: rows });
    }
    let mut out = String::new();
    for (lib, made) in &shelves {
        let width = made.reading.iter().chain(&made.next).map(|&n| lib.items[n].key.len()).max().unwrap_or(0);
        for (title, list) in [("Reading", &made.reading), ("Up next", &made.next)] {
            if list.is_empty() {
                continue;
            }
            if !out.is_empty() {
                out.push('\n');
            }
            if a.all_projects {
                out.extend([&lib.project.display_name(), ": "]);
            }
            out.push_str(title);
            out.push('\n');
            for &n in list {
                let i = &lib.items[n];
                let page = match (kept.page(i), kept.percent(i)) {
                    (Some(p), _) => format!("  (page {p})"),
                    (None, Some(p)) => format!("  ({p}%)"),
                    (None, None) => String::new(),
                };
                out.extend(["  ", &item_line(i, width), &page, "\n"]);
            }
        }
    }
    emit(out.as_bytes())
}

#[derive(Serialize, JsonSchema)]
pub struct SearchProject {
    root: String,
    name: Option<String>,
    /// Why it couldn't be searched (moved, deleted).
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

#[derive(Serialize, JsonSchema)]
pub struct SearchHit {
    /// The project's root.
    project: String,
    #[serde(flatten)]
    item: ItemSummary,
}

/// `lanti.lib-search/1`
#[derive(Serialize, JsonSchema)]
pub struct LibSearchDoc {
    schema: String,
    words: Vec<String>,
    /// The projects searched, in the registry's order.
    projects: Vec<SearchProject>,
    count: usize,
    /// By project, then by key.
    items: Vec<SearchHit>,
}

pub(super) fn search_cmd(a: &SearchArgs, at: &ProjectArgs, g: &Global) -> Result<(), Fail> {
    let mut projects = Vec::new();
    let mut libs: Vec<Library> = Vec::new();
    if a.all_projects {
        for kp in registry()?.projects() {
            match open_known(&kp) {
                Ok(p) => {
                    projects.push(SearchProject { root: path_str(&p.root), name: Some(p.display_name()), error: None });
                    libs.push(read_all(&p));
                }
                Err(e) => {
                    projects.push(SearchProject { root: path_str(&kp.path), name: kp.name.clone(), error: Some(e.message) });
                }
            }
        }
    } else {
        let p = project(at)?;
        projects.push(SearchProject { root: path_str(&p.root), name: Some(p.display_name()), error: None });
        libs.push(read_all(&p));
    }
    let query = Query::of_words(&a.words);
    let hits: Vec<(&Library, &Item)> = libs.iter().flat_map(|l| l.items.iter().filter(|i| search::matches(i, &query)).map(move |i| (l, i))).collect();
    if g.json {
        let items = hits.iter().map(|(l, i)| SearchHit { project: path_str(&l.project.root), item: summary(i) }).collect();
        return print_json(&LibSearchDoc { schema: schema("lib-search"), words: a.words.clone(), projects, count: hits.len(), items });
    }
    let width = hits.iter().map(|(_, i)| i.key.len()).max().unwrap_or(0);
    let mut out = String::new();
    for (l, i) in &hits {
        if a.all_projects {
            out.push_str(&l.project.display_name());
            out.push_str(": ");
        }
        out.push_str(&item_line(i, width));
        out.push('\n');
    }
    emit(out.as_bytes())
}
