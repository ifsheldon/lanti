//! Reading status (spec 8): what it can be, and what it is for a paper the app's state store has
//! nothing of. The store itself is `lanti-state`'s; these rules are here because the app in a
//! browser, which has no store, shows statuses too.

use crate::time;

/// How far a paper has been read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum ReadingStatus {
    #[default]
    Unread,
    Reading,
    Read,
}

impl ReadingStatus {
    pub const ALL: [ReadingStatus; 3] = [ReadingStatus::Unread, ReadingStatus::Reading, ReadingStatus::Read];

    pub fn as_str(self) -> &'static str {
        match self {
            ReadingStatus::Unread => "unread",
            ReadingStatus::Reading => "reading",
            ReadingStatus::Read => "read",
        }
    }

    pub fn parse(s: &str) -> Option<ReadingStatus> {
        Some(match s {
            "unread" => ReadingStatus::Unread,
            "reading" => ReadingStatus::Reading,
            "read" => ReadingStatus::Read,
            _ => return None,
        })
    }
}

/// A paper's status before something that may have made it another, and after: for that to be taken
/// back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StatusChange {
    pub was: ReadingStatus,
    pub now: ReadingStatus,
}

/// How many recent searches are kept for a project.
pub const RECENT_SEARCHES: usize = 20;

/// The reading status an item shows (spec 8), by its main attachment: `kept`, the store's row
/// for that attachment's hash, decides when there is one (opened here, or marked by hand).
/// Without one the attachment was never opened here, or was in the project before the store first
/// saw it (`first_seen`, Unix seconds: a library brought from another machine, or built with the
/// command line), and only the first is unread: unread only when the item's `added` (Unix
/// seconds) is later than `first_seen`.
///
/// The same second counts as before: `added` and `first_seen` are both whole seconds, and an item
/// there when the project was first seen can share that second with it (a script adding items,
/// then opening the app), while one added afterwards comes after the project is on screen and the
/// person has pasted, dropped or waited for a lookup, so a second later at least. No `added` (or
/// one with no offset, so no known instant): read, as a library brought in.
///
/// A project the store has never seen would get a first-seen time of now or later
/// (`Store::first_seen`), after every item already in it: pass `i64::MAX` to ask about one
/// without recording it.
pub fn reading_status(kept: Option<ReadingStatus>, added: Option<i64>, first_seen: i64) -> ReadingStatus {
    match kept {
        Some(s) => s,
        None if added.is_some_and(|a| a > first_seen) => ReadingStatus::Unread,
        None => ReadingStatus::Read,
    }
}

/// The status of a paper the store has nothing of that was opened in another program (Zotero): no
/// longer unread. Being read, or read when the rule above says so (its item is older than the
/// project here).
pub fn read_elsewhere(added: Option<i64>, first_seen: i64) -> ReadingStatus {
    match reading_status(None, added, first_seen) {
        ReadingStatus::Unread => ReadingStatus::Reading,
        s => s,
    }
}

/// The latest of these items' `added` (Unix seconds), 0 when none has one: what the store is given
/// when it first sees their project (`Store::first_seen`).
pub fn latest_added<'a>(added: impl Iterator<Item = Option<&'a str>>) -> i64 {
    added.filter_map(|a| time::parse_utc(a?)).max().unwrap_or(0)
}
