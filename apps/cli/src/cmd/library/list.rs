//! `lib list`, `lib shelf` and `lib search`: the items of a project, or of every one.

use super::common::{ItemSummary, ProjectDoc, fail, item_line, no_such_collection, path_str, project, project_doc, read_all, registry, summary};
use super::{ProjectArgs, schema};
use crate::out::{Fail, emit, note, print_json};
use crate::{Global, brand};
use clap::Args;
use lanti_library::columns::{Column, DateRange};
use lanti_library::registry::KnownProject;
use lanti_library::search::Filter;
use lanti_library::{Item, Library, Project, search, transfer};
use schemars::JsonSchema;
use serde::Serialize;

#[derive(Args, Debug)]
pub struct ListArgs {
    /// Only this collection and those under it (`transformers/vision`).
    #[arg(long, value_name = "PATH")]
    pub collection: Option<String>,
    /// Only items with this tag (repeat: all of them).
    #[arg(long = "tag", value_name = "TAG")]
    pub tags: Vec<String>,
    /// Only items with an author or editor whose name contains this (case and accents ignored).
    #[arg(long, value_name = "TEXT")]
    pub author: Option<String>,
    /// Only items from this year or range: 2017, 2015-2018, 2015-, -2018.
    #[arg(long, value_name = "YEARS", allow_hyphen_values = true)]
    pub year: Option<String>,
    /// Only items published in this time: 2017, 2017-06..2018-03, 2017-06-12.., ..2018 (compared as closely as the item's date is known).
    #[arg(long, value_name = "DATES")]
    pub date: Option<String>,
    /// Only items added to the project in this time (UTC, written as --date).
    #[arg(long, value_name = "DATES")]
    pub added: Option<String>,
    /// Only items whose ref.bib or metadata.toml last changed in this time (the files' own times, UTC).
    #[arg(long, value_name = "DATES")]
    pub modified: Option<String>,
    /// Only items whose `urldate` (when the web address was looked at) is in this time.
    #[arg(long, value_name = "DATES")]
    pub accessed: Option<String>,
    /// Only items whose paper was last opened in the app in this time (UTC, by the app's state store; an error without one).
    #[arg(long, value_name = "DATES")]
    pub last_read: Option<String>,
    /// Only items the app shows as unread (by the app's state store; an error without one).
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
    let filter = Filter { collection: a.collection.clone(), tags: a.tags.clone(), author: a.author.clone(), dates };
    let p = project(at)?;
    let lib = read_all(&p);
    if let Some(c) = &a.collection {
        let parts = transfer::parse_collection(c).map_err(fail)?;
        if !parts.is_empty() && !lib.collections.contains(&parts) {
            return Err(no_such_collection(&p, &parts));
        }
    }
    // The reading status, when the app's state store is there: wanted by --unread, else only
    // reported (without it the items list all the same).
    let statuses = match crate::library_state::Statuses::read(&[&p.root]) {
        Ok(s) => Some(s),
        Err(e) if a.unread || a.last_read.is_some() => return Err(e.hint("--unread and --last-read need what the app keeps of reading; without them the items list without it")),
        Err(_) => None,
    };
    let status = |i: &Item| statuses.as_ref().and_then(|s| s.of(i));
    let last_read = |i: &Item| statuses.as_ref().and_then(|s| s.last_read(i));
    let items: Vec<&Item> = lib.items.iter().filter(|i| filter.matches(i, last_read) && (!a.unread || status(i) == Some(lanti_state::ReadingStatus::Unread))).collect();
    if g.json {
        let summaries = items.iter().map(|i| ItemSummary { status: status(i).map(lanti_state::ReadingStatus::as_str), last_read: last_read(i).map(lanti_library::time::format_utc), ..summary(i) }).collect();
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
}

/// A registered project; one that can't be read is said, and the others go on.
fn open_known(kp: &KnownProject) -> lanti_library::Result<Project> {
    Project::open(&kp.path, brand::PROJECT_FILE).inspect_err(|e| note(format!("{}: {e}", kp.path.display())))
}

/// The app's reading shelf, by the library's own rule (`lanti_library::shelf`).
pub(super) fn shelf(a: &ShelfArgs, at: &ProjectArgs, g: &Global) -> Result<(), Fail> {
    use lanti_library::shelf::{Paper, Stage};
    use lanti_state::ReadingStatus;
    let projects = if a.all_projects {
        // One that can't be read has no row, as in the app.
        registry()?.projects().iter().filter_map(|kp| open_known(kp).ok()).collect()
    } else {
        vec![project(at)?]
    };
    let mut kept = crate::library_state::Statuses::read(&projects.iter().map(|p| p.root.as_path()).collect::<Vec<_>>())?;
    let mut shelves = Vec::new();
    for p in &projects {
        let lib = read_all(p);
        kept.look_at(&p.root);
        let papers = lanti_library::shelf::on_disk(&lib.items).map(|(index, i)| Paper {
            index,
            stage: kept.of(i).map(|s| match s {
                ReadingStatus::Unread => Stage::Unread,
                ReadingStatus::Reading => Stage::Reading,
                ReadingStatus::Read => Stage::Read,
            }),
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
                ShelfItem { item: ItemSummary { status: kept.of(i).map(ReadingStatus::as_str), last_read: kept.last_read(i).map(lanti_library::time::format_utc), ..summary(i) }, page: kept.page(i) }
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
                let page = kept.page(i).map_or_default(|p| format!("  (page {p})"));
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
    let hits: Vec<(&Library, &Item)> = libs.iter().flat_map(|l| l.items.iter().filter(|i| search::matches(i, &a.words)).map(move |i| (l, i))).collect();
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
