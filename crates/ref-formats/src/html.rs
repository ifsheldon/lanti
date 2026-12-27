//! HTML in a record's text: as plain text, and a note's plain text as HTML.
//!
//! `unescapeHTML` is Zotero's (`utilities.js`), Copyright © 2009 Center for History and New
//! Media, George Mason University, Fairfax, Virginia, USA. Licensed under the GNU Affero General
//! Public License, version 3 or later.

use std::collections::HashMap;

/// A tag in a text: where its `<` is and where it ends (bytes), and its name in lowercase.
struct Tag {
    at: (usize, usize),
    name: String,
    end: bool,
    /// It is one whatever else is there: an end, one that closes itself (`<br/>`), one with an
    /// attribute (`<a href="…">`), or one that HTML has without an end.
    alone: bool,
}

/// The markup in `s`. Zotero's (`<[^>]+>`) takes `p<0.05 and q>3`, `17:15<1661::AID-SIM968>3.0` and
/// `Vec<T>` for tags too, and a DOI that goes through it is another's. No list says which names are
/// tags, as every publisher has its own (`<inf>`, `<ce:italic>`, `<mml:mi>`): one that starts is a
/// tag when its end comes after it.
fn tags(s: &str) -> Vec<Tag> {
    /// HTML's that are written without an end.
    const ALONE: [&str; 12] = ["br", "hr", "img", "wbr", "p", "li", "dt", "dd", "tr", "td", "th", "jats:p"];
    let mut found: Vec<Tag> = s.match_indices('<').filter_map(|(at, _)| {
        let after = s.get(at + 1..)?;
        // One tag doesn't start inside another, so each character is looked at once.
        let len = after.find(['<', '>']).filter(|n| after.get(*n..).is_some_and(|r| r.starts_with('>')))?;
        let inside = after.get(..len)?;
        let (end, body) = inside.strip_prefix('/').map_or((false, inside), |b| (true, b));
        let (name, rest) = body.split_at(body.find(|c: char| c.is_whitespace() || c == '/').unwrap_or(body.len()));
        if !name.starts_with(|c: char| c.is_ascii_alphabetic()) || !name.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b':' | b'-' | b'_' | b'.')) {
            return None;
        }
        // After the name come attributes, or nothing (`<b and c>`).
        let attributes = rest.trim().trim_end_matches('/');
        if !attributes.is_empty() && !attributes.contains('=') {
            return None;
        }
        let name = name.to_ascii_lowercase();
        let alone = end || rest.ends_with('/') || attributes.contains(['"', '\'']) || ALONE.contains(&name.as_str());
        Some(Tag { at: (at, at + 1 + len + 1), name, end, alone })
    }).collect();
    // From the last back, how many ends of each name still have no start.
    let mut ends: HashMap<String, usize> = HashMap::new();
    let mut is = Vec::with_capacity(found.len());
    for t in found.iter().rev() {
        let open = ends.entry(t.name.clone()).or_default();
        let paired = !t.end && *open > 0;
        *open = if t.end { *open + 1 } else { open.saturating_sub(1) };
        is.push(paired || t.alone);
    }
    found.retain(|_| is.pop().unwrap_or_default());
    found
}

/// `Zotero.Utilities.unescapeHTML`: HTML as plain text. Tags go (a `<br>` or the end of a `<p>`
/// as a line break) and so do comments, entities are decoded, and runs of spaces become one. Text
/// without `<` or `&` is returned as it is.
pub(crate) fn unescape_html(s: &str) -> String {
    if !s.contains(['<', '&']) {
        return s.to_string();
    }
    let mut text = String::with_capacity(s.len());
    let (mut rest, mut comments) = (s, true);
    let mut tags = tags(s).into_iter().peekable();
    while let Some((before, after)) = rest.split_once('<') {
        text.push_str(before);
        let at = s.len() - after.len() - 1;
        // Those in a comment went with it.
        while tags.next_if(|t| t.at.0 < at).is_some() {}
        rest = if let Some(tag) = tags.next_if(|t| t.at.0 == at) {
            if tag.name == "br" || (tag.name == "p" && tag.end) {
                text.push('\n');
            }
            s.get(tag.at.1..).unwrap_or_default()
        } else if let Some((_, next)) = after.strip_prefix("!--").filter(|_| comments).and_then(|c| c.split_once("-->")) {
            next
        } else {
            // An end that isn't there is looked for once, not from every `<!--`.
            comments &= !after.starts_with("!--");
            text.push('<');
            after
        };
    }
    text.push_str(rest);
    let out = decode_entities(&text);
    let mut collapsed = String::with_capacity(out.len());
    for c in out.chars() {
        if c == ' ' && collapsed.ends_with(' ') {
            continue;
        }
        collapsed.push(c);
    }
    collapsed.trim_end_matches('\n').to_string()
}

/// A note's text as Zotero's HTML; one that has tags is HTML already.
pub(crate) fn note_html(s: String) -> String {
    if !tags(&s).is_empty() {
        return s;
    }
    format!("<p>{}</p>", s.replace("\n\n", "</p><p>").replace('\n', "<br/>").replace('\t', "&nbsp;&nbsp;&nbsp;&nbsp;").replace("  ", "&nbsp;&nbsp;"))
}

/// HTML's character references as their characters: any number, and the names of `entity`. One it
/// doesn't know stays as it is.
pub fn decode_entities(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some((before, after)) = rest.split_once('&') {
        out.push_str(before);
        // Only as far as an entity goes: to the end of the text for each `&` is quadratic.
        let end = after.bytes().take(11).position(|b| b == b';');
        let decoded = end.and_then(|n| Some((entity(after.get(..n)?)?, after.get(n + 1..)?)));
        match decoded {
            Some((c, next)) => {
                out.push(c);
                rest = next;
            }
            None => {
                out.push('&');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// Latin-1's named characters, U+00A0 to U+00FF in order.
const LATIN1: [&str; 96] = [
    "nbsp", "iexcl", "cent", "pound", "curren", "yen", "brvbar", "sect", "uml", "copy", "ordf", "laquo", "not", "shy", "reg", "macr", "deg", "plusmn", "sup2", "sup3", "acute", "micro", "para", "middot", "cedil", "sup1", "ordm", "raquo", "frac14", "frac12", "frac34", "iquest", "Agrave", "Aacute", "Acirc", "Atilde", "Auml", "Aring", "AElig", "Ccedil", "Egrave", "Eacute", "Ecirc", "Euml", "Igrave", "Iacute", "Icirc", "Iuml", "ETH", "Ntilde", "Ograve", "Oacute", "Ocirc", "Otilde", "Ouml", "times", "Oslash", "Ugrave", "Uacute", "Ucirc", "Uuml", "Yacute", "THORN", "szlig", "agrave", "aacute", "acirc", "atilde", "auml", "aring", "aelig", "ccedil", "egrave", "eacute", "ecirc", "euml", "igrave", "iacute", "icirc", "iuml", "eth", "ntilde", "ograve", "oacute", "ocirc", "otilde", "ouml", "divide", "oslash", "ugrave", "uacute", "ucirc", "uuml", "yacute", "thorn", "yuml",
];

/// An HTML entity's character: any number, the common names and Latin-1's.
fn entity(e: &str) -> Option<char> {
    if let Some(n) = e.strip_prefix('#') {
        let code = match n.strip_prefix(['x', 'X']) {
            Some(hex) => u32::from_str_radix(hex, 16).ok()?,
            None => n.parse().ok()?,
        };
        return char::from_u32(code);
    }
    Some(match e {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "ndash" => '\u{2013}',
        "mdash" => '\u{2014}',
        "hellip" => '\u{2026}',
        "lsquo" => '\u{2018}',
        "rsquo" => '\u{2019}',
        "ldquo" => '\u{201c}',
        "rdquo" => '\u{201d}',
        "euro" => '\u{20ac}',
        _ => {
            let i = LATIN1.iter().position(|n| *n == e)?;
            return char::from_u32(0xa0 + u32::try_from(i).ok()?);
        }
    })
}
