//! A browser's bookmarks file (the "Netscape bookmark file" every browser exports and imports,
//! `<DT><A HREF=…>`): one web page per bookmark, its title, URL, description and tags.
//!
//! A port of the import half of Zotero's "Bookmarks" translator (`Bookmarks.js`), Copyright ©
//! 2011 Avram Lyon, licensed under the GNU General Public License, version 3 or later (which lets
//! it be combined with this AGPL crate). Its regular expressions are kept, read over the whole
//! text at once: the translator reads line by line, which finds the same matches. Two of them use
//! a back-reference (the quote that opened a value closes it), which the `regex` crate doesn't
//! have: each is written as its two quoted forms. The folders (Zotero's collections) are left
//! out: an item has nowhere to say it is in one.

use crate::item::{Item, trim_internal, unescape_html};
use crate::pattern::re;
use crate::{Format, Reader, Source};
use regex::Regex;
use std::sync::OnceLock;

pub const FORMAT: Format = Format { id: "bookmarks", name: "Bookmarks", extensions: &["html", "htm"], detect, reader: Reader::Text(read) };

fn bookmark() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    re(&R, r#"(?i)<DT>\s*<A[^>]+HREF\s*=\s*(?:"([^"]+)"|'([^"]+)')[^>]*>([^<\n]+?)</A>"#)
}

fn folder() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    re(&R, r"(?i)<DT>\s*<H3[^>]*>([^<]+?)</H3>")
}

fn folder_end() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    re(&R, r"(?i)</DL>")
}

/// `<DD>` up to the next `<DT>`, `</DL>` or `<HR>` (the translator's look-ahead: the match ends
/// before it).
fn description() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    re(&R, r"(?is)<DD>(.*?)<(?:DT|/DL|HR)>")
}

/// A bookmark's attributes. `[s\r\n]` around `=` is the translator's (a slip for `[\s\r\n]`).
fn details() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    re(&R, r#"(?is)\s(HREF|TAGS|ADD_DATE|SHORTCUTURL|DESCRIPTION)[s\r\n]*=[s\r\n]*(?:"(.*?)"|'(.*?)')"#)
}

/// The bookmark's URL: the double- or the single-quoted form.
fn href<'t>(m: &regex::Captures<'t>) -> &'t str {
    m.get(1).or_else(|| m.get(2)).map_or("", |g| g.as_str())
}

/// `detectImport`: a bookmark that isn't a `place:` query within the first 150 lines. The
/// bookmark file's DOCTYPE makes it sure; without it, HTML with a definition list of links is
/// claimed less surely.
fn detect(src: &Source) -> u8 {
    let Some(text) = src.text else { return 0 };
    let head = text.split_inclusive('\n').take(150).collect::<String>();
    let found = bookmark().captures_iter(&head).any(|m| !href(&m).to_uppercase().starts_with("PLACE:"));
    if !found {
        0
    } else if head.trim_start().get(..35).is_some_and(|s| s.eq_ignore_ascii_case("<!DOCTYPE NETSCAPE-Bookmark-file-1>")) {
        95
    } else {
        50
    }
}

/// Every bookmark of the file (`doImport`): the first match of any of the patterns, in turn.
pub fn read(text: &str) -> Vec<Result<Item, String>> {
    let mut items: Vec<Item> = Vec::new();
    // The bookmark a `<DD>` would describe.
    let mut open: Option<usize> = None;
    let mut pos = 0;
    let patterns = [bookmark(), folder(), folder_end(), description()];
    // Each pattern's next match from `pos`, kept until `pos` passes its start: searching again
    // from every match would read a long file over and over.
    let mut next: [Option<Option<regex::Captures>>; 4] = Default::default();
    loop {
        for (k, slot) in next.iter_mut().enumerate() {
            let stale = match slot {
                Some(Some(m)) => m.get(0).is_none_or(|g| g.start() < pos),
                Some(None) => false,
                None => true,
            };
            if stale && let Some(p) = patterns.get(k) {
                *slot = Some(p.captures_at(text, pos));
            }
        }
        // The earliest; on a tie the first pattern, as the translator's loop keeps it. A
        // description only for an open bookmark.
        let Some((kind, _)) = next.iter().enumerate().filter(|(k, _)| *k != 3 || open.is_some()).filter_map(|(k, m)| Some((k, m.as_ref()?.as_ref()?.get(0)?.start()))).min_by_key(|(k, start)| (*start, *k)) else { break };
        let Some(Some(m)) = next.get_mut(kind).and_then(Option::take) else { break };
        let Some(whole) = m.get(0) else { break };
        let end = match kind {
            // The description ends where the next tag starts.
            3 => m.get(1).map_or_else(|| whole.end(), |g| g.end()),
            _ => whole.end(),
        };
        match kind {
            0 => {
                let title = m.get(3).map_or("", |g| g.as_str()).trim();
                let url = href(&m);
                if title.is_empty() || url.to_uppercase().starts_with("PLACE:") {
                    open = None;
                } else {
                    let mut item = Item::new("webpage");
                    item.set("title", Some(unescape_html(title)));
                    for d in details().captures_iter(whole.as_str()) {
                        let value = d.get(2).or_else(|| d.get(3)).map_or("", |g| g.as_str());
                        match d.get(1).map(|g| g.as_str().to_uppercase()).as_deref() {
                            Some("HREF") => item.set("url", Some(value)),
                            Some("DESCRIPTION") => item.set("abstractNote", Some(value)),
                            Some("TAGS" | "SHORTCUTURL") => item.tags.extend(split_tags(value)),
                            Some("ADD_DATE") => item.set("accessDate", added(value)),
                            _ => {}
                        }
                    }
                    open = Some(items.len());
                    items.push(item);
                }
            }
            3 => {
                if let Some(i) = open.take()
                    && let Some(item) = items.get_mut(i)
                {
                    item.set("abstractNote", Some(trim_internal(m.get(1).map_or("", |g| g.as_str()))));
                }
            }
            // A folder starts or ends: the open bookmark is done.
            _ => open = None,
        }
        // Never stand still: an empty match can't loop for ever.
        pos = end.max(pos + 1);
        if pos >= text.len() {
            break;
        }
    }
    items.into_iter().map(Ok).collect()
}

/// `split(/[\s\r\n]*,[\s\r\n]*/)`: empty pieces kept, as JavaScript's split keeps them (Zotero
/// drops empty tags when it saves).
fn split_tags(s: &str) -> impl Iterator<Item = String> + '_ {
    s.split(',').map(|t| t.trim().to_string()).filter(|t| !t.is_empty())
}

/// `convertDate`: seconds since 1970 as `YYYY-MM-DD hh:mm:ss` in UTC; `None` when it isn't a
/// number JavaScript's `Date` takes.
fn added(s: &str) -> Option<String> {
    let secs: i64 = s.trim().parse().ok()?;
    // `Date`'s range: ±8.64e15 ms.
    if secs.unsigned_abs() > 8_640_000_000_000 {
        return None;
    }
    let (days, rem) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    // Days to a civil date (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    Some(format!("{year:04}-{month:02}-{day:02} {:02}:{:02}:{:02}", rem / 3600, rem % 3600 / 60, rem % 60))
}
