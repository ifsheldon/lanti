//! A list of text in a TOML file changed in place, when the person has laid it out over several
//! lines: what they wrote stays where it is, comments and all. `toml_edit` keeps a comment as part
//! of whatever comes after it, so the one at the end of a line would go with the next line's
//! value; here each stays with the line it is on.

use toml_edit::{Array, Decor, Value};

struct Entry {
    /// What stands before the value: with a line break, it starts a line; whole-line comments above
    /// it are in here.
    lead: String,
    value: Value,
    /// What follows its comma on the same line (a comment).
    tail: String,
}

fn starts_line(lead: &str) -> bool {
    lead.contains('\n')
}

/// `text` up to its last line break.
fn above(text: &str) -> &str {
    text.rsplit_once('\n').map_or("", |(a, _)| a)
}

/// `text` up to its first line break, and from there on.
fn at_first_break(text: &str) -> (String, String) {
    let (line, rest) = text.split_at_checked(text.find('\n').unwrap_or(0)).unwrap_or_default();
    (line.to_string(), rest.to_string())
}

fn before(d: &Decor, first: bool) -> &str {
    d.prefix().and_then(|p| p.as_str()).unwrap_or(if first { "" } else { " " })
}

fn after(d: &Decor) -> &str {
    d.suffix().and_then(|p| p.as_str()).unwrap_or_default()
}

/// `old` with the texts of `items` (each once), those it has where they are, in its order, and a
/// new one before the first that comes after it in `items`. A value that goes takes the comment on
/// its line along; whole-line comments stay. `None` for a list on one line: that one is written
/// anew.
pub(crate) fn changed(old: &Array, items: &[String]) -> Option<Array> {
    let last = old.trailing().as_str().unwrap_or_default();
    if !starts_line(last) && !old.iter().any(|v| starts_line(before(v.decor(), true)) || starts_line(after(v.decor()))) {
        return None;
    }
    let mut entries: Vec<Entry> = Vec::with_capacity(old.len());
    let mut gap = String::new();
    for (i, v) in old.iter().enumerate() {
        gap.push_str(before(v.decor(), i == 0));
        let lead = match entries.last_mut() {
            Some(e) => {
                let (tail, lead) = at_first_break(&gap);
                e.tail = tail;
                lead
            }
            None => gap,
        };
        gap = after(v.decor()).to_string();
        let mut value = v.clone();
        value.decor_mut().clear();
        entries.push(Entry { lead, value, tail: String::new() });
    }
    gap.push_str(last);
    let mut end = gap;
    if let Some(e) = entries.last_mut() {
        (e.tail, end) = at_first_break(&end);
    }

    let place = |v: &Value| items.iter().position(|i| Some(i.as_str()) == v.as_str());
    let mut kept: Vec<(usize, Entry)> = Vec::with_capacity(items.len());
    // The lead of values that went, for what comes after them.
    let mut left: Option<String> = None;
    let onto = |left: Option<String>, next: String| match left {
        Some(l) if !starts_line(&next) => l,
        Some(l) if l.contains('#') => format!("{}{next}", above(&l)),
        _ => next,
    };
    for mut e in entries {
        e.lead = onto(left.take(), e.lead);
        match place(&e.value) {
            Some(at) if kept.iter().all(|(k, _)| *k != at) => kept.push((at, e)),
            _ => left = Some(e.lead),
        }
    }
    // Before the bracket that closes the list nothing but comments is worth keeping.
    end = match left {
        Some(l) if l.contains('#') => format!("{}{}", above(&l), if starts_line(&end) { end } else { "\n".into() }),
        _ => end,
    };

    // A comment that is last now, its line's break gone with the values after it.
    if !starts_line(&end) && kept.last().is_some_and(|(_, e)| e.tail.contains('#')) {
        end.insert(0, '\n');
    }

    let indent = kept.iter().find_map(|(_, e)| e.lead.rsplit_once('\n').map(|(_, i)| i.to_string())).unwrap_or_else(|| "    ".into());
    let line = format!("\n{indent}");
    for (at, text) in items.iter().enumerate() {
        if kept.iter().any(|(k, _)| *k == at) {
            continue;
        }
        let i = kept.iter().position(|(k, _)| *k > at).unwrap_or(kept.len());
        let none = kept.is_empty();
        let lead = match kept.get_mut(i) {
            // First in the list: a comment beside the opening bracket stays there.
            Some((_, next)) if i == 0 => {
                let (beside, rest) = at_first_break(&next.lead);
                if starts_line(&rest) {
                    next.lead = rest;
                    format!("{beside}{line}")
                } else {
                    std::mem::replace(&mut next.lead, " ".into())
                }
            }
            Some((_, next)) if !starts_line(&next.lead) => " ".into(),
            Some(_) => line.clone(),
            None if none => {
                let lead = format!("{}{line}", above(&end));
                end = "\n".into();
                lead
            }
            None => line.clone(),
        };
        kept.insert(i, (at, Entry { lead, value: Value::from(text.as_str()), tail: String::new() }));
    }

    let mut out = String::from("[");
    let n = kept.len();
    for (i, (_, e)) in kept.iter().enumerate() {
        let comma = if i + 1 < n || old.trailing_comma() || old.is_empty() { "," } else { "" };
        out.extend([e.lead.as_str(), e.value.to_string().trim(), comma, e.tail.as_str()]);
    }
    out.push_str(&end);
    out.push(']');
    // Read back: a slip here must not write a file that doesn't read.
    match out.parse::<Value>() {
        Ok(Value::Array(a)) if a.len() == items.len() => Some(a),
        _ => None,
    }
}
