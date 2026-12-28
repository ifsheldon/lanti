//! The columns a list of items can show: Zotero's (its item tree's, all but the ones about who
//! in a group added or changed an item and about feeds, which a project doesn't have), and tags.
//! What each says of an item is read from its entry when it's asked for: only the rows on
//! screen ask, so a column nobody shows costs nothing.
//!
//! The date columns can be filtered by a range ([`DateRange`]), in the app and by `lib list`.

use crate::bibtex::Entry;
use crate::item::Item;
use crate::item_type::ItemType;
use crate::time;
use std::borrow::Cow;

/// A column, by what it shows and sorts on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Column {
    Title,
    Authors,
    ItemType,
    Date,
    Year,
    Venue,
    Publisher,
    Tags,
    Added,
    Modified,
    LastRead,
    Attachment,
    Annotations,
    Extra,
    CitationKey,
    JournalAbbreviation,
    Volume,
    Issue,
    Number,
    Pages,
    Edition,
    Series,
    SeriesTitle,
    Place,
    Language,
    ShortTitle,
    Accessed,
    Type,
    Medium,
    System,
    Court,
    Rights,
    Catalog,
    CallNumber,
    Archive,
    ArchiveLocation,
}

impl Column {
    /// Every column, in the order a table that shows them all starts with.
    pub const ALL: [Column; 36] = [
        Column::Title,
        Column::Authors,
        Column::ItemType,
        Column::Date,
        Column::Year,
        Column::Venue,
        Column::Publisher,
        Column::Tags,
        Column::Added,
        Column::Modified,
        Column::LastRead,
        Column::Attachment,
        Column::Annotations,
        Column::Extra,
        Column::CitationKey,
        Column::JournalAbbreviation,
        Column::Volume,
        Column::Issue,
        Column::Number,
        Column::Pages,
        Column::Edition,
        Column::Series,
        Column::SeriesTitle,
        Column::Place,
        Column::Language,
        Column::ShortTitle,
        Column::Accessed,
        Column::Type,
        Column::Medium,
        Column::System,
        Column::Court,
        Column::Rights,
        Column::Catalog,
        Column::CallNumber,
        Column::Archive,
        Column::ArchiveLocation,
    ];

    /// The columns a list shows until the person picks others.
    pub const DEFAULT: [Column; 6] = [Column::Title, Column::Authors, Column::Year, Column::Venue, Column::Tags, Column::Added];

    /// A stable id, for settings files and the table's column ids.
    pub fn id(self) -> &'static str {
        match self {
            Column::Title => "title",
            Column::Authors => "authors",
            Column::ItemType => "item-type",
            Column::Date => "date",
            Column::Year => "year",
            Column::Venue => "venue",
            Column::Publisher => "publisher",
            Column::Tags => "tags",
            Column::Added => "added",
            Column::Modified => "modified",
            Column::LastRead => "last-read",
            Column::Attachment => "attachment",
            Column::Annotations => "annotations",
            Column::Extra => "extra",
            Column::CitationKey => "citation-key",
            Column::JournalAbbreviation => "journal-abbreviation",
            Column::Volume => "volume",
            Column::Issue => "issue",
            Column::Number => "number",
            Column::Pages => "pages",
            Column::Edition => "edition",
            Column::Series => "series",
            Column::SeriesTitle => "series-title",
            Column::Place => "place",
            Column::Language => "language",
            Column::ShortTitle => "short-title",
            Column::Accessed => "accessed",
            Column::Type => "type",
            Column::Medium => "medium",
            Column::System => "system",
            Column::Court => "court",
            Column::Rights => "rights",
            Column::Catalog => "catalog",
            Column::CallNumber => "call-number",
            Column::Archive => "archive",
            Column::ArchiveLocation => "archive-location",
        }
    }

    pub fn from_id(id: &str) -> Option<Column> {
        Column::ALL.into_iter().find(|c| c.id() == id)
    }

    /// One of the many a picker keeps apart from the usual ones, as Zotero's "More Columns" does.
    pub fn is_more(self) -> bool {
        !matches!(
            self,
            Column::Title | Column::Authors | Column::ItemType | Column::Date | Column::Year | Column::Venue | Column::Publisher | Column::Tags | Column::Added | Column::Modified | Column::LastRead | Column::Attachment | Column::Annotations | Column::Extra
        )
    }

    /// Holds dates: it can be filtered by a range.
    pub fn is_date(self) -> bool {
        matches!(self, Column::Date | Column::Year | Column::Accessed | Column::Added | Column::Modified | Column::LastRead)
    }

    /// Whether it is sorted downwards to start with: the latest date first, the most annotations.
    pub fn starts_descending(self) -> bool {
        self.is_date() || self == Column::Annotations
    }

    /// The BibTeX fields it shows, the first the entry has.
    fn fields(self) -> &'static [&'static str] {
        match self {
            Column::Publisher => &["publisher", "school", "institution", "organization"],
            Column::Extra => &["note"],
            Column::JournalAbbreviation => &["shortjournal", "journalabbreviation"],
            Column::Volume => &["volume"],
            Column::Pages => &["pages"],
            Column::Edition => &["edition"],
            Column::Series => &["series"],
            Column::SeriesTitle => &["seriestitle"],
            Column::Place => &["address", "location"],
            Column::Language => &["language", "langid"],
            Column::ShortTitle => &["shorttitle"],
            Column::Type => &["type"],
            Column::Medium => &["medium"],
            Column::System => &["system"],
            Column::Court => &["court"],
            Column::Rights => &["copyright", "rights"],
            Column::Catalog => &["librarycatalog", "library"],
            Column::CallNumber => &["lccn", "callnumber"],
            Column::Archive => &["archive"],
            Column::ArchiveLocation => &["archivelocation", "archive_location"],
            // Not one field of the entry's: worked out in `text` or by `listing`.
            Column::Title | Column::Authors | Column::ItemType | Column::Date | Column::Year | Column::Venue | Column::Tags | Column::Added | Column::Modified | Column::LastRead | Column::Attachment | Column::Annotations | Column::CitationKey | Column::Issue | Column::Number | Column::Accessed => &[],
        }
    }

    /// Sorts by the number it starts with (volume 9 before 10).
    pub(crate) fn is_number(self) -> bool {
        matches!(self, Column::Volume | Column::Issue | Column::Number | Column::Pages | Column::Edition | Column::Annotations)
    }

    /// What the column says of `item`, empty when it has nothing: every column but the ones
    /// [`crate::listing::Listing`] keeps ready (title, authors, venue, tags) and the attachment
    /// mark. `last_read`: when its paper was last opened (Unix seconds), which the project
    /// doesn't record.
    pub fn text(self, item: &Item, last_read: Option<i64>) -> String {
        let bib = item.bib.as_ref();
        // BibTeX has one field, `number`, for an article's issue and for a report's, a patent's or
        // a series' number, which are two columns.
        let numbered = |article: bool| bib.filter(|e| matches!(e.kind.as_str(), "article" | "periodical") == article).and_then(|e| e.clean("number"));
        match self {
            Column::ItemType => bib.map_or_default(|e| ItemType::of(e).id().to_string()),
            Column::CitationKey => item.key.clone(),
            Column::Annotations => if item.annotation_count == 0 { String::new() } else { item.annotation_count.to_string() },
            Column::Issue => bib.and_then(|e| e.clean("issue")).or_else(|| numbered(true)).unwrap_or_default(),
            Column::Number => numbered(false).unwrap_or_default(),
            c if c.is_date() => match c.date(item, last_read) {
                Some(d) => d.text(),
                // Written in a way that isn't a date to compare (`in press`): as it is.
                None => bib.filter(|_| c == Column::Date).and_then(|e| e.clean("date").or_else(|| e.clean("year"))).unwrap_or_default(),
            },
            c => bib.and_then(|e| c.fields().iter().find_map(|f| e.clean(f))).unwrap_or_default(),
        }
    }

    /// The date a date column has for `item`; `None` for another column and for an item without
    /// one.
    pub fn date(self, item: &Item, last_read: Option<i64>) -> Option<Date> {
        match self {
            Column::Year => item.bib.as_ref()?.year().and_then(|y| Date::parse(&y)),
            Column::Date => published(item.bib.as_ref()?),
            Column::Accessed => Date::parse(&item.bib.as_ref()?.clean("urldate")?),
            // A date alone, written by hand, is that day everywhere.
            Column::Added => item.added.as_deref().and_then(Date::of_time),
            Column::Modified => Date::local(item.modified?),
            Column::LastRead => Date::local(last_read?),
            _ => None,
        }
    }
}

/// When a work was published, as closely as its entry says: BibLaTeX's `date` (a range's start),
/// else `year` with `month` (a macro, a name or a number) and `day`.
fn published(e: &Entry) -> Option<Date> {
    if let Some(d) = e.clean("date").and_then(|d| Date::parse(d.split_once('/').map_or(d.as_str(), |(a, _)| a))) {
        return Some(d);
    }
    let year = e.year()?.parse().ok()?;
    let Some(month) = e.get("month").and_then(|m| month_of(&m.latex())) else { return Date::new(year, None, None) };
    // `month = {12~June}` and `jun # "~12"` say the day too.
    let day = e.clean("day").and_then(|d| d.parse().ok());
    Date::new(year, Some(month), day).or_else(|| Date::new(year, Some(month), None))
}

/// The month `s` names: `jun`, `June`, `6`, `June 12`.
fn month_of(s: &str) -> Option<u32> {
    const MONTHS: [&str; 12] = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];
    let s = s.trim().to_ascii_lowercase();
    if let Ok(n) = s.parse::<u32>() {
        return (1..=12).contains(&n).then_some(n);
    }
    let word = s.split(|c: char| !c.is_ascii_alphabetic()).find(|w| w.len() >= 3)?;
    let at = MONTHS.iter().position(|m| word.starts_with(m))?;
    u32::try_from(at + 1).ok()
}

/// A date known to the year, the month or the day.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Date {
    year: u32,
    month: Option<u32>,
    day: Option<u32>,
}

impl Date {
    fn new(year: u32, month: Option<u32>, day: Option<u32>) -> Option<Date> {
        let last = |m: u32| match m {
            2 if (year.is_multiple_of(4) && !year.is_multiple_of(100)) || year.is_multiple_of(400) => 29,
            2 => 28,
            4 | 6 | 9 | 11 => 30,
            _ => 31,
        };
        let ok = (1..=9999).contains(&year) && month.is_none_or(|m| (1..=12).contains(&m)) && day.is_none_or(|d| month.is_some_and(|m| (1..=last(m)).contains(&d)));
        ok.then_some(Date { year, month, day })
    }

    /// The day it is on this computer at `secs` since 1970: by its time zone, as its clock shows.
    pub fn local(secs: i64) -> Option<Date> {
        let (year, month, day) = time::local_day(secs)?;
        Date::new(year, Some(month), Some(day))
    }

    /// The day it was on this computer at a time as the library's files have it
    /// (`2026-12-20T10:00:00Z`); of one that isn't one instant, the date as written.
    pub fn of_time(s: &str) -> Option<Date> {
        time::parse_utc(s).map_or_else(|| Date::parse(s), Date::local)
    }

    /// `2026`, `2026-12` or `2026-12-21` (or with `/` or `.`), a time after it dropped.
    pub fn parse(s: &str) -> Option<Date> {
        let s = s.trim();
        let s = s.split(['T', 't', ' ']).next().unwrap_or(s);
        let mut parts = s.split(['-', '/', '.']);
        let mut next = |digits: std::ops::RangeInclusive<usize>| -> Option<Option<u32>> {
            let Some(p) = parts.next() else { return Some(None) };
            if digits.contains(&p.len()) && p.bytes().all(|b| b.is_ascii_digit()) { p.parse().ok().map(Some) } else { None }
        };
        let (year, month, day) = (next(4..=4)??, next(1..=2)?, next(1..=2)?);
        if parts.next().is_some() {
            return None;
        }
        Date::new(year, month, day)
    }

    /// `2026`, `2026-12` or `2026-12-21`.
    pub fn text(self) -> String {
        match (self.month, self.day) {
            (Some(m), Some(d)) => format!("{:04}-{m:02}-{d:02}", self.year),
            (Some(m), None) => format!("{:04}-{m:02}", self.year),
            _ => format!("{:04}", self.year),
        }
    }

    /// The first day it may be, as `yyyymmdd`: what it sorts by.
    pub(crate) fn first(self) -> u32 {
        self.year * 10_000 + self.month.unwrap_or(1) * 100 + self.day.unwrap_or(1)
    }

    /// The last day it may be.
    fn last(self) -> u32 {
        self.year * 10_000 + self.month.unwrap_or(12) * 100 + self.day.unwrap_or(31)
    }
}

/// From one date to another, either end open. An item's date is compared as closely as it is
/// known: one that says only 2017 is in every range that has a day of 2017.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DateRange {
    pub from: Option<Date>,
    pub to: Option<Date>,
}

impl DateRange {
    pub(crate) fn contains(&self, d: Date) -> bool {
        self.from.is_none_or(|f| d.last() >= f.first()) && self.to.is_none_or(|t| d.first() <= t.last())
    }

    /// `2026-06..2026-12`, `2026-06..`, `..2026-12`, or one date for the whole of it.
    pub fn parse(s: &str) -> Option<DateRange> {
        let end = |t: &str| -> Option<Option<Date>> { if t.trim().is_empty() { Some(None) } else { Date::parse(t).map(Some) } };
        let (from, to) = match s.split_once("..") {
            Some((a, b)) => (end(a)?, end(b)?),
            None => {
                let d = Date::parse(s)?;
                (Some(d), Some(d))
            }
        };
        (from.is_some() || to.is_some()).then_some(DateRange { from, to })
    }

    /// Years as `lib list --year` takes them: `2017`, `2015-2018`, `2015-`, `-2018`, or with `..`.
    pub fn parse_years(s: &str) -> Option<DateRange> {
        let years: Cow<'_, str> = if s.contains("..") { s.into() } else { s.replacen('-', "..", 1).into() };
        DateRange::parse(&years).filter(|r| [r.from, r.to].iter().flatten().all(|d| d.month.is_none()))
    }
}
