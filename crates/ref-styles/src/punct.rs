//! Punctuation where two pieces meet (`CSL.Output.Queue.adjust`): a style writes `. ` after a title
//! that ends in `?`, and a quotation mark takes the comma after it inside, where the language does.

use crate::blob::{Attr, Blob, Body};
use crate::chars::punct;

/// What the first and the second mark become together; `None` keeps both.
const fn joined(a: char, b: char) -> Option<&'static str> {
    Some(match (a, b) {
        ('!', '.' | ':') => "!",
        ('!', '?') => "!?",
        ('!', ',') => "!,",
        ('!', ';') => "!;",
        ('?', '!') => "?!",
        ('?', '.' | ':') => "?",
        ('?', ',') => "?,",
        ('?', ';') => "?;",
        ('.', '!') => ".!",
        ('.', '?') => ".?",
        ('.', ':') => ".:",
        ('.', ',') => ".,",
        ('.', ';') => ".;",
        (':' | ';', '!') => "!",
        (':' | ';', '?') => "?",
        (':', '.') => ":",
        (':', ',') => ":,",
        (':', ';') => ":;",
        (',', '!') => ",!",
        (',', '?') => ",?",
        (',', ':') => ",:",
        (',', '.') => ",.",
        (',', ';') => ",;",
        (';', ':' | '.') => ";",
        (';', ',') => ";,",
        _ => return None,
    })
}

const fn swaps_in(c: char) -> bool {
    matches!(c, '!' | '?' | '.' | ',')
}

const fn swaps_out(c: char) -> bool {
    matches!(c, ':' | ',' | ';')
}

fn first(s: &str) -> Option<char> {
    s.chars().next()
}

fn last(s: &str) -> Option<char> {
    s.chars().next_back()
}

fn cut_first(s: &mut String) {
    if !s.is_empty() {
        s.remove(0);
    }
}

/// Joins the end of the first and the start of the second, on the left or on the right.
fn merge(a: &mut String, b: &mut String, right: bool) {
    let (x, y) = (last(a), first(b));
    if x == y {
        if right {
            a.pop();
        } else {
            cut_first(b);
        }
        return;
    }
    let sign = if right { x } else { y };
    let Some(sign) = sign.filter(|c| punct(*c)) else { return };
    let both = x.zip(y).and_then(|(x, y)| joined(x, y));
    match (right, both) {
        (true, Some(m)) => {
            a.pop();
            cut_first(b);
            b.insert_str(0, m);
        }
        (true, None) => {
            b.insert(0, sign);
            a.pop();
        }
        (false, Some(m)) => {
            a.pop();
            cut_first(b);
            a.push_str(m);
        }
        (false, None) => {
            a.push(sign);
            cut_first(b);
        }
    }
}

fn is_number(b: &Blob) -> bool {
    b.num.is_some() || b.kids().is_some_and(|k| matches!(k.as_slice(), [one] if one.num.is_some()))
}

fn ends_in_number(b: &Blob) -> bool {
    b.num.is_some() || b.kids().and_then(|k| k.last()).is_some_and(ends_in_number)
}

fn decorated(b: &Blob, quotes: bool) -> bool {
    b.decor.iter().any(|d| match d.attr() {
        Attr::Style | Attr::Variant | Attr::Weight | Attr::Underline | Attr::Align => true,
        Attr::Quotes => quotes,
        _ => false,
    })
}

fn ends_in_quotes(b: &Blob) -> bool {
    b.decor.iter().any(|d| d.quotes()) || b.kids().and_then(|k| k.last()).is_some_and(ends_in_quotes)
}

/// Whether what it ends in becomes one mark with what follows.
fn ends_in_merging(after: char, b: &Blob) -> bool {
    let end = last(&b.suffix).or_else(|| match &b.body {
        Body::Text(t) => last(t),
        Body::Many(_) => None,
    });
    if end.and_then(|c| joined(c, after)).is_some_and(|m| m.len() == 1) {
        return true;
    }
    b.kids().and_then(|k| k.last()).is_some_and(|k| ends_in_merging(after, k))
}

fn list_ends_in(kids: &[Blob], c: char) -> bool {
    kids.last().is_some_and(|k| match last(&k.suffix) {
        Some(x) => x == c,
        None => match &k.body {
            Body::Text(t) => t.ends_with(c),
            Body::Many(k) => list_ends_in(k, c),
        },
    })
}

/// A suffix that says again what the text ends in.
fn trim_said(text: &str, suffix: &mut String) {
    if first(suffix).is_some_and(|c| punct(c) && text.ends_with(c)) {
        cut_first(suffix);
    }
}

const fn or_space(c: char) -> bool {
    matches!(c, '!' | '?' | '.' | ':' | ',' | ';' | ' ' | '\u{a0}')
}

fn upward(b: &mut Blob) {
    let quiet = decorated(b, true);
    let kids = match &mut b.body {
        Body::Text(t) => return trim_said(t, &mut b.suffix),
        Body::Many(k) => k,
    };
    let n = kids.len();
    for (i, kid) in kids.iter_mut().enumerate().rev() {
        upward(kid);
        if i == 0 {
            if b.prefix.ends_with(' ') && kid.prefix.starts_with(' ') {
                cut_first(&mut kid.prefix);
            }
            if let Some(c) = first(&kid.prefix)
                && !quiet
                && or_space(c)
                && b.prefix.is_empty()
            {
                b.prefix.push(c);
                cut_first(&mut kid.prefix);
            }
        }
        if i + 1 == n && !quiet && kid.suffix.ends_with(' ') {
            if !b.suffix.starts_with(' ') {
                b.suffix.insert(0, ' ');
            }
            kid.suffix.pop();
        }
        if i > 0
            && let Some(c) = b.delimiter.as_deref().and_then(last)
            && or_space(c)
            && kid.prefix.starts_with(c)
        {
            cut_first(&mut kid.prefix);
        }
    }
}

fn leftward(b: &mut Blob) {
    let joined = b.delimiter.as_ref().is_some_and(|d| !d.is_empty());
    let Body::Many(kids) = &mut b.body else { return };
    for i in (0..kids.len()).rev() {
        let Some((kid, after)) = kids.get_mut(i..).and_then(<[Blob]>::split_first_mut) else { continue };
        leftward(kid);
        let Some(next) = after.first_mut().filter(|_| !joined) else { continue };
        if decorated(kid, false) || decorated(next, false) {
            continue;
        }
        let Some(c) = first(&next.prefix).filter(|c| punct(*c)) else { continue };
        let said = kid.suffix.ends_with(c) || kid.suffix.is_empty() && matches!(&kid.body, Body::Text(t) if t.ends_with(c));
        if said {
            cut_first(&mut next.prefix);
        } else {
            merge(&mut kid.suffix, &mut next.prefix, false);
        }
    }
}

fn downward(b: &mut Blob, in_quote: bool) {
    let Blob { body, suffix, delimiter, .. } = b;
    let kids = match body {
        Body::Text(t) => return trim_said(t, suffix),
        Body::Many(k) => k,
    };
    if let Some(d) = delimiter
        && let Some(c) = first(d).filter(|c| punct(*c))
        && !kids.is_empty()
    {
        let n = kids.len() - 1;
        for kid in kids.iter_mut().take(n) {
            if !kid.suffix.ends_with(c) {
                kid.suffix.push(c);
            }
        }
        cut_first(d);
    }
    let n = kids.len();
    for i in (0..n).rev() {
        let Some((kid, after)) = kids.get_mut(i..).and_then(<[Blob]>::split_first_mut) else { continue };
        let dressed = decorated(kid, true);
        let number = is_number(kid);
        if i + 1 == n {
            if let Some(c) = first(suffix).filter(|c| punct(*c))
                && (ends_in_merging(c, kid) || in_quote && ends_in_quotes(kid))
                && !ends_in_number(kid)
            {
                match &mut kid.body {
                    Body::Text(t) => merge(t, suffix, false),
                    Body::Many(_) => merge(&mut kid.suffix, suffix, false),
                }
                if suffix.starts_with('.') {
                    kid.suffix.push('.');
                    cut_first(suffix);
                }
            }
            if kid.suffix.ends_with([' ', '\u{a0}']) && suffix.starts_with(' ') {
                cut_first(suffix);
            }
            if let Some(c) = first(&kid.suffix).filter(|c| or_space(*c)) {
                if matches!(&kid.body, Body::Text(t) if t.ends_with(c)) {
                    cut_first(&mut kid.suffix);
                }
                if last(&kid.suffix) == first(suffix) {
                    suffix.pop();
                }
            }
            if let Some(c) = first(suffix).filter(|c| punct(*c))
                && list_ends_in(kids, c)
            {
                cut_first(suffix);
            }
        } else if let Some(d) = delimiter.as_deref().filter(|d| !d.is_empty()) {
            if first(d).is_some_and(|c| or_space(c) && kid.suffix.ends_with(c)) {
                kid.suffix.pop();
            }
        } else if let Some(next) = after.first_mut()
            && !number
            && !dressed
            && last(&kid.suffix).is_some_and(|c| or_space(c) && next.prefix.starts_with(c))
        {
            cut_first(&mut next.prefix);
        }
        let Some(kid) = kids.get_mut(i) else { continue };
        if !number
            && !dressed
            && first(&kid.suffix).is_some_and(punct)
            && let Body::Text(t) = &mut kid.body
        {
            merge(t, &mut kid.suffix, false);
        }
        downward(kid, in_quote);
    }
}

fn swap(b: &mut Blob, in_quote: bool) {
    let Blob { body, suffix, .. } = b;
    let inside = match body {
        Body::Text(t) => t,
        Body::Many(k) => match k.last_mut() {
            Some(k) => &mut k.suffix,
            None => return,
        },
    };
    if in_quote {
        while first(suffix).is_some_and(swaps_in) {
            merge(inside, suffix, false);
        }
    } else {
        while last(inside).is_some_and(swaps_out) {
            merge(inside, suffix, true);
        }
    }
}

fn fix(b: &mut Blob, in_quote: bool) {
    let Body::Many(kids) = &mut b.body else { return };
    for kid in kids {
        if kid.decor.iter().any(|d| d.quotes()) {
            swap(kid, in_quote);
        }
        fix(kid, in_quote);
    }
}

/// Settles the punctuation of a citation or an entry. `in_quote`: the language's quotation marks
/// take a full stop and a comma inside.
pub fn adjust(list: &mut [Blob], in_quote: bool) {
    for b in list {
        upward(b);
        leftward(b);
        downward(b, in_quote);
        fix(b, in_quote);
    }
}

/// A full stop after one, across what `adjust` leaves alone for its looks: `J. Mach. Learn. Res..`, whose
/// name is in italics. `...` stays.
pub fn single_stops(list: &mut [Blob]) {
    for b in list {
        run_on(b, &mut String::new());
    }
}

fn stopped(end: &str) -> bool {
    end.ends_with('.') && !end.ends_with("..")
}

/// `end`: how what was written so far ends.
fn run_on(b: &mut Blob, end: &mut String) {
    fn affix(s: &mut String, end: &mut String) {
        if s.starts_with('.') && !s.starts_with("..") && stopped(end) {
            s.remove(0);
        }
        said(s, end);
    }
    fn said(s: &str, end: &mut String) {
        if s.len() > 1 {
            end.clear();
        }
        end.push_str(s.char_indices().rev().nth(1).and_then(|(i, _)| s.get(i..)).unwrap_or(s));
    }
    let quoted = b.decor.iter().any(|d| d.quotes());
    affix(&mut b.prefix, end);
    if quoted {
        said("“", end);
    }
    match &mut b.body {
        _ if b.num.is_some() => said("0", end),
        // `<text value="."/>`, as IEEE ends its entries.
        Body::Text(t) if t == "." => affix(t, end),
        Body::Text(t) => said(t, end),
        Body::Many(k) => {
            let delimiter = b.delimiter.clone().unwrap_or_default();
            for i in 0..k.len() {
                if i > 0 {
                    if delimiter.starts_with('.') && !delimiter.starts_with("..") && stopped(end) && let Some(before) = k.get_mut(i - 1) {
                        drop_stop(before);
                    }
                    said(&delimiter, end);
                }
                if let Some(kid) = k.get_mut(i) {
                    run_on(kid, end);
                }
            }
        }
    }
    if quoted {
        said("”", end);
    }
    affix(&mut b.suffix, end);
}

fn drop_stop(b: &mut Blob) {
    if !b.suffix.is_empty() {
        b.suffix.pop();
        return;
    }
    match &mut b.body {
        Body::Text(t) => _ = t.pop(),
        Body::Many(k) => k.last_mut().into_iter().for_each(drop_stop),
    }
}

/// What a style's delimiters make of fields that already say it: `arXiv: arXiv:1706.03762`, where the
/// publisher and the number both name the archive, and `Second edition., vol. 3`.
pub fn settle(list: &mut [Blob]) {
    for b in list {
        let delimiter = b.delimiter.as_deref().unwrap_or_default();
        let (colon, comma) = (delimiter.trim() == ":", delimiter.starts_with(','));
        let Body::Many(kids) = &mut b.body else { continue };
        if colon {
            let mut i = 0;
            while i + 1 < kids.len() {
                let named = matches!(kids.get(i..i + 2), Some([a, b]) if a.prefix.is_empty() && a.suffix.is_empty() && {
                    let (a, b) = (words(a), words(b));
                    !a.is_empty() && b.get(..a.len()).is_some_and(|s| s.eq_ignore_ascii_case(&a)) && b.get(a.len()..).is_some_and(|r| r.starts_with(':'))
                });
                if named {
                    kids.remove(i);
                } else {
                    i += 1;
                }
            }
        }
        if comma && let Some((_, before)) = kids.split_last_mut() {
            before.iter_mut().for_each(comma_follows);
        }
        settle(kids);
    }
}

/// What a blob says, whatever it looks like.
fn words(b: &Blob) -> String {
    let inside = match (&b.body, &b.num) {
        (_, Some(n)) => format!("{}{}", n.particle, n.num),
        (Body::Text(t), _) => t.clone(),
        (Body::Many(k), _) => k.iter().map(words).collect(),
    };
    [&b.prefix, &inside, &b.suffix].map(String::as_str).concat()
}

fn comma_follows(b: &mut Blob) {
    if b.stop {
        b.suffix.clear();
    } else if b.suffix.is_empty() && let Body::Many(k) = &mut b.body && let Some(l) = k.last_mut() {
        comma_follows(l);
    }
}

/// Gives each closing bracket the shape of the one it closes. A style may open one before one element and
/// close it after another, and only one of the two is counted: `(accessed 2024]`.
pub fn even(list: &mut [Blob], open: &mut Vec<char>) {
    fn affix(s: &mut String, open: &mut Vec<char>) {
        if !s.contains(['(', ')', '[', ']']) {
            return;
        }
        let mut shape = |c| match c {
            '(' | '[' => {
                open.push(c);
                c
            }
            ')' | ']' => match open.pop() {
                Some('(') => ')',
                Some(_) => ']',
                None => c,
            },
            c => c,
        };
        *s = s.chars().map(&mut shape).collect();
    }
    for b in list {
        affix(&mut b.prefix, open);
        if let Body::Many(k) = &mut b.body {
            even(k, open);
        }
        affix(&mut b.suffix, open);
    }
}

/// A note's brackets inside brackets are square.
#[derive(Clone, Copy, Default, Debug)]
pub struct Brackets {
    pub on: bool,
    depth: i32,
}

impl Brackets {
    pub const fn new(on: bool) -> Self {
        Self { on, depth: 0 }
    }

    pub fn update(&mut self, s: &mut String) {
        if !self.on || !s.contains(['(', ')']) {
            return;
        }
        *s = s
            .chars()
            .map(|c| match c {
                '(' => {
                    let square = self.depth % 2 == 1;
                    self.depth += 1;
                    if square { '[' } else { c }
                }
                ')' => {
                    let square = self.depth % 2 == 0;
                    self.depth -= 1;
                    if square { ']' } else { c }
                }
                c => c,
            })
            .collect();
    }
}
