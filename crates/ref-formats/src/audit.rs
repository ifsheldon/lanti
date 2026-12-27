//! What a conversion loses. Both halves can lose something, and both are told: reading, which
//! takes the fields Zotero's import would and passes over the rest, and writing, since the other
//! format may have no place for something.
//!
//! Neither half is told by the readers and writers themselves, 25 of them full of small choices
//! (a repeated tag whose last value wins, a name found twice): it is seen from what came out.
//! - Reading: every reader records its source's fields as they are ([`Item::source`]); one whose
//!   words the item hasn't got was lost.
//! - Writing: what was written is read back by this crate's own reader, and compared.

use crate::date::{MONTHS, MONTHS_SHORT, first_day, run_together};
use crate::html::unescape_html;
use crate::item::{Creator, Item};
use crate::schema::base_field;
use std::collections::{HashMap, HashSet};

/// What kind of thing a conversion doesn't keep.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum LossKind {
    /// The item's type.
    Type,
    /// A person or an institution, or the role they have.
    Creator,
    /// A keyword.
    Tag,
    /// A note.
    Note,
    /// A link to a file.
    Attachment,
    /// A comment of the file's.
    Comment,
    /// A field, by its name: the source's own (`AD`, `annote`) when it was lost in reading, Zotero's
    /// (`callNumber`) in writing.
    Field(String),
}

impl LossKind {
    /// Its name: `type`, `creator`, `tag`, `note`, `attachment`, `comment`, or the field's.
    pub fn as_str(&self) -> &str {
        match self {
            LossKind::Type => "type",
            LossKind::Creator => "creator",
            LossKind::Tag => "tag",
            LossKind::Note => "note",
            LossKind::Attachment => "attachment",
            LossKind::Comment => "comment",
            LossKind::Field(name) => name,
        }
    }
}

impl std::fmt::Display for LossKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Something a conversion doesn't keep.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Loss {
    /// What it is.
    pub kind: LossKind,
    /// What the source has there.
    pub value: String,
    /// What it became, when something is left: a type that says less, a year without its month.
    pub became: Option<String>,
}

impl Loss {
    fn field(name: &str, value: &str, became: Option<&str>) -> Self {
        Loss::new(LossKind::Field(name.to_string()), value, became)
    }

    fn new(kind: LossKind, value: &str, became: Option<&str>) -> Self {
        Loss { kind, value: value.to_string(), became: became.map(str::to_string) }
    }
}

/// Fields that say how a record is stored or what its type is, not what the work is.
const HOUSEKEEPING: &[&str] = &["TY", "ER", "RT", "VR", "FN", "PT", "DT", "0", "database", "source-app", "rec-number", "ref-type", "key", "db-id", "ID", "clientId", "providerId", "schemaVersion", "state", "agency", "lang", "type", "entrysubtype"];

/// The text's words as they are compared: lowercase, without marks, numbers without zeros at
/// their start (`c2003` is one), and a month's name as its number.
fn words(s: &str) -> Vec<String> {
    use unicode_normalization::UnicodeNormalization;
    let plain = unescape_html(s);
    let folded: String = plain.nfkd().filter(|c| !unicode_normalization::char::is_combining_mark(*c)).flat_map(char::to_lowercase).collect();
    folded
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(|w| {
            // `c2003` is the year.
            let w = w.strip_prefix(['c', 'p']).filter(|y| y.len() == 4 && y.bytes().all(|b| b.is_ascii_digit())).unwrap_or(w);
            if w.bytes().all(|b| b.is_ascii_digit()) {
                if let Some(d) = run_together(w) {
                    return d.split('-').map(|p| p.trim_start_matches('0')).collect();
                }
                let n = w.trim_start_matches('0');
                return if n.is_empty() { "0".to_string() } else { n.to_string() };
            }
            let month = MONTHS_SHORT.iter().zip(MONTHS).position(|(short, name)| w.starts_with(short) && (w.len() == 3 || name.eq_ignore_ascii_case(w)));
            month.map_or_else(|| w.to_string(), |m| (m + 1).to_string())
        })
        .collect()
}

/// The words run together: an ISBN with and without its dashes, a link and the DOI in it.
fn squashed(s: &str) -> String {
    words(s).concat()
}

/// Everything an item says, for looking things up in.
struct Said {
    words: HashSet<String>,
    /// The letters a word starts with, for initials.
    starts: HashSet<char>,
    /// Each value on its own, run together, the people with either name first. One that is there
    /// is looked up before each is searched: 50,000 keywords took 5.7 s.
    values: HashSet<String>,
    /// Of a record with a great many values, every [`PIECE`] bytes in a row that one has: what
    /// isn't in them needs no search. 20,000 lost fields among 60,000 kept took over 100 s.
    pieces: Option<HashSet<[u8; PIECE]>>,
}

/// How long a value has to be to be looked for inside another.
const PIECE: usize = 5;
/// From how many values on [`Said::pieces`] is worth making.
const MANY: usize = 1000;

impl Said {
    fn of(item: &Item) -> Said {
        let names = item.creators.iter().map(|c| format!("{} {}", c.first.as_deref().unwrap_or_default(), c.last.as_deref().unwrap_or_default()));
        let last_first = item.creators.iter().map(|c| squashed(&c.name()));
        let all = item.fields().map(|(_, v)| v.to_string()).chain(names).chain(item.tags.iter().cloned()).chain(item.notes.iter().cloned()).chain(item.attachments.iter().flat_map(|a| [a.path.clone(), a.title.clone(), a.mime_type.clone().unwrap_or_default()]));
        let mut said = Said { words: HashSet::new(), starts: HashSet::new(), values: last_first.collect(), pieces: None };
        for v in all {
            let w = words(&v);
            said.values.insert(w.concat());
            said.words.extend(w);
        }
        said.starts = said.words.iter().filter_map(|w| w.chars().next()).collect();
        if said.values.len() > MANY {
            said.pieces = Some(said.values.iter().flat_map(|v| v.as_bytes().array_windows().copied()).collect());
        }
        said
    }

    /// Whether `value` is said somewhere: run together inside one value, or nearly all of its
    /// words here and there (`[doi]` after a DOI, an author's address in brackets after the name
    /// may go). A value too short to be told from another by its letters (an issue's `2`) has to
    /// be a whole word.
    fn has(&self, value: &str) -> bool {
        let w = words(value);
        let whole = w.concat();
        if whole.is_empty() || self.values.contains(&whole) {
            return true;
        }
        let (mut all, mut missing) = (0, 0);
        for x in &w {
            // What joins BibTeX's names isn't one: next to `张, 三` it is most of the letters.
            if x == "and" {
                continue;
            }
            // An initial stands for a name that is there in full.
            let mut letters = x.chars();
            let initial = letters.next().filter(|c| w.len() > 1 && c.is_alphabetic() && letters.next().is_none());
            let there = self.words.contains(x) || initial.is_some_and(|c| self.starts.contains(&c));
            all += x.chars().count();
            if !there {
                missing += x.chars().count();
            }
        }
        // Last: it goes through every value.
        missing * 3 < all || (whole.len() >= PIECE && self.may_hold(&whole) && self.values.iter().any(|v| v.contains(&whole)))
    }

    /// False when no value can have `whole` in it.
    fn may_hold(&self, whole: &str) -> bool {
        self.pieces.as_ref().is_none_or(|p| whole.as_bytes().array_windows().all(|w| p.contains(w)))
    }
}

/// A JSON record's fields as they are, `issued/date-parts` and its values.
pub(crate) fn json_leaves(v: &serde_json::Value) -> Vec<(String, String)> {
    fn add(v: &serde_json::Value, name: &str, out: &mut Vec<(String, String)>) {
        match v {
            serde_json::Value::Object(o) => {
                for (k, v) in o {
                    add(v, &if name.is_empty() { k.clone() } else { format!("{name}/{k}") }, out);
                }
            }
            serde_json::Value::Array(a) => a.iter().for_each(|v| add(v, name, out)),
            serde_json::Value::String(s) if !s.trim().is_empty() => out.push((name.to_string(), s.clone())),
            serde_json::Value::Number(n) => out.push((name.to_string(), n.to_string())),
            // `null`, `false` and an empty text say nothing; `true` says it by its name alone.
            _ => {}
        }
    }
    let mut out = Vec::new();
    add(v, "", &mut out);
    out
}

/// A number for the computer: 32 hexadecimal digits with dashes, a reference manager's own.
fn is_guid(s: &str) -> bool {
    s.len() == 36 && s.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-')
}

/// What reading a record passed over.
pub fn read(item: &Item) -> Vec<Loss> {
    let said = Said::of(item);
    let mut out: Vec<Loss> = Vec::new();
    let mut lost = HashSet::new();
    for (name, value) in &item.source {
        let short = name.rsplit('/').next().unwrap_or(name);
        // What scheme a value is in, and what kind of value it is, go with it.
        let about = name.starts_with("types/") || ["Type", "Scheme", "SchemeUri", "schemeUri", "rightsIdentifier"].iter().any(|s| short.ends_with(s));
        // Zotero's own number for an item is an address.
        let address = short == "id" && value.starts_with("http");
        if about || address || HOUSEKEEPING.contains(&short) || is_guid(value.trim()) || said.has(value) {
            continue;
        }
        if lost.insert((name, value.trim())) {
            out.push(Loss::field(name, value.trim(), None));
        }
    }
    out
}

/// What `after`, read back from what was written for `before`, hasn't got. `key` says the
/// record's key was written where the reader looks for one: not RIS's `ID`.
pub(crate) fn written(before: &Item, after: &Item, key: bool) -> Vec<Loss> {
    let said = Said::of(after);
    let mut out = Vec::new();
    if before.item_type != after.item_type {
        out.push(Loss::new(LossKind::Type, &before.item_type, Some(&after.item_type)));
    }
    for (field, value) in before.fields() {
        if field == "citationKey" && !key {
            continue;
        }
        let base = base_field(&before.item_type, field);
        let there = after.get(field).or_else(|| after.legacy(base)).or_else(|| after.in_extra(if field == "citationKey" { "Citation Key" } else { field }));
        // What CSL has a name for and the item's type no field; and a number under another number's name.
        let there = there.or_else(|| after.in_extra(crate::schema::csl_variable(field)?)).or_else(|| after.get("issue").filter(|_| matches!(field, "number" | "seriesNumber")));
        let dated = field.to_lowercase().ends_with("date") || base == "date";
        // Before the common era, and about then: signs, which the words compared are without.
        let marks = |s: &str| (s.trim_start().starts_with('-'), s.trim_end().ends_with(['~', '?', '%']));
        let same = there.is_some_and(|t| squashed(t) == squashed(value) && (!dated || marks(t) == marks(value)));
        // A line of a note, where the format has no more.
        let line = format!("{field}: {value}");
        if same || after.notes.iter().any(|n| unescape_html(n).lines().any(|l| l.trim() == line)) {
            continue;
        }
        if dated {
            let (was, is) = (first_day(value), there.map_or_default(first_day));
            if was.year.is_some() && was == is && was.says_all(value) {
                continue;
            }
            // A day or a month gone, though the year is there; or a word (`Spring 2020`).
            out.push(Loss::field(field, value, there));
            continue;
        }
        // In another field, or in a note, it is still in the record. A number of a digit or two
        // could be any other.
        if squashed(value).len() >= 4 && said.has(value) {
            continue;
        }
        out.push(Loss::field(field, value, there));
    }
    // `KC` may be `K. C.` now, and `III` have moved: a name is known by its letters run together
    // and by its words in order.
    let known = |c: &Creator| {
        let mut w = words(&c.name());
        let whole = w.concat();
        w.sort();
        [whole, w.join(" ")]
    };
    let mut people: HashMap<String, Vec<&Creator>> = HashMap::new();
    for c in &after.creators {
        for k in known(c) {
            people.entry(k).or_default().push(c);
        }
    }
    for c in &before.creators {
        let name = c.name();
        if name.is_empty() {
            continue;
        }
        let same: Vec<&Creator> = known(c).iter().filter_map(|k| people.get(k)).flatten().copied().collect();
        if same.is_empty() {
            out.push(Loss::new(LossKind::Creator, &format!("{name} ({})", c.kind), None));
        } else if !same.iter().any(|a| a.kind == c.kind) && !(before.item_type != after.item_type && c.kind == crate::schema::primary_creator(&before.item_type) && same.iter().any(|a| a.kind == crate::schema::primary_creator(&after.item_type))) {
            out.push(Loss::new(LossKind::Creator, &format!("{name} ({})", c.kind), same.first().map(|a| format!("{name} ({})", a.kind)).as_deref()));
        }
    }
    let lists = [(LossKind::Tag, before.tags.clone()), (LossKind::Note, before.notes.clone()), (LossKind::Attachment, before.attachments.iter().map(|a| a.path.clone()).collect::<Vec<_>>())];
    for (kind, list) in lists {
        out.extend(list.iter().filter(|v| !said.has(v)).map(|v| Loss::new(kind.clone(), &unescape_html(v), None)));
    }
    out
}
