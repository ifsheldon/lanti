//! What the library's stored quotes need of the search (`search.rs`): written the way it reads a page,
//! and found again where the lines break elsewhere.

use crate::error::Result;
use crate::search::{Query, SearchOptions, expand, walk_page};
use crate::text::TextPage;
use std::ops::Range;

impl TextPage {
    /// The page's own characters in `range`, written the way the search reads them: a word split over
    /// two lines whole, lines joined as the search joins them, whitespace as single spaces, invisible
    /// characters left out. A search for it finds it.
    pub fn as_searched(&self, range: Range<usize>) -> String {
        let mut out = String::new();
        let mut done = None;
        walk_page(self, |c, i, _| {
            if !range.contains(&i) {
                return;
            }
            if c == ' ' {
                out.push(' ');
            } else if done.replace(i) != Some(i) {
                out.push(self.chars[i].c);
            }
        });
        out
    }
}

impl Query {
    /// `text` in another version of its document, whose lines break elsewhere: what a line's end stands
    /// for (a space, a hyphen, nothing) can't be read off a page, so spaces and hyphens don't count.
    pub fn across_layouts(text: &str, opts: SearchOptions) -> Result<Query> {
        let mut pattern = String::new();
        for c in text.chars() {
            // In the search's own form first: a full-width bracket is a plain one there.
            expand(c, |e| {
                if !e.is_whitespace() && e != '-' {
                    if !pattern.is_empty() {
                        pattern.push_str("[ -]*");
                    }
                    pattern.push_str(&regex::escape(e.encode_utf8(&mut [0; 4])));
                }
            });
        }
        Query::new(&pattern, SearchOptions { regex: true, ..opts })
    }
}
