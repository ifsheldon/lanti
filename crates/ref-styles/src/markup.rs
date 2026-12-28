//! The tags and quotation marks inside a field (`CSL.Util.FlipFlopper`): `<i>` in a title that is
//! slanted already stands upright, a quotation inside a quoted title has the other marks.

use crate::blob::{Attr, Blob, Body, Decor};
use crate::case::{CAPS, NOCASE, NODECOR, plain_spans};
use crate::chars::{romanesque, space};

/// A language's quotation marks.
#[derive(Clone, Default, Debug)]
pub struct Quotes {
    pub open: String,
    pub close: String,
    pub inner_open: String,
    pub inner_close: String,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    NoCase,
    NoDecor,
    Caps,
    Italic,
    Bold,
    Sup,
    Sub,
    /// `"` and the language's first marks.
    Double,
    Single,
    LocalDouble,
    LocalSingle,
}

const FIXED: [(&str, Kind, &str); 12] = [
    (NOCASE, Kind::NoCase, "</span>"),
    (NODECOR, Kind::NoDecor, "</span>"),
    (CAPS, Kind::Caps, "</span>"),
    ("<sc>", Kind::Caps, "</sc>"),
    ("<i>", Kind::Italic, "</i>"),
    ("<b>", Kind::Bold, "</b>"),
    ("<sup>", Kind::Sup, "</sup>"),
    ("<sub>", Kind::Sub, "</sub>"),
    (" \"", Kind::Double, "\""),
    (" '", Kind::Single, "'"),
    ("(\"", Kind::Double, "\""),
    ("('", Kind::Single, "'"),
];

const CLOSERS: [&str; 8] = ["</span>", "</sc>", "</i>", "</b>", "</sup>", "</sub>", "\"", "'"];

impl Quotes {
    fn local(&self) -> impl Iterator<Item = (&str, Kind, &str)> {
        let known = |o: &str, c: &str| !o.is_empty() && !c.is_empty() && !matches!(o, " \"" | " '" | "\"" | "'");
        let outer = known(&self.open, &self.close) && !(self.open == self.inner_open && known(&self.inner_open, &self.inner_close));
        outer
            .then_some((self.open.as_str(), Kind::LocalDouble, self.close.as_str()))
            .into_iter()
            .chain(known(&self.inner_open, &self.inner_close).then_some((self.inner_open.as_str(), Kind::LocalSingle, self.inner_close.as_str())))
    }

    fn opener(&self, tag: &str) -> Option<(Kind, &str)> {
        FIXED.into_iter().chain(self.local()).find(|(o, ..)| *o == tag).map(|(_, k, c)| (k, c))
    }

    /// The length of the tag or mark that `s` begins with.
    fn tag(&self, s: &str) -> Option<usize> {
        let fixed = || FIXED.iter().map(|(o, ..)| *o);
        fixed().chain(self.local().map(|(o, ..)| o)).chain(CLOSERS).chain(self.local().map(|(.., c)| c)).find(|t| s.starts_with(t)).map(str::len)
    }

    /// Whether a text may hold one.
    fn may_hold(&self, s: &str) -> bool {
        s.contains(['"', '\'', '<', '’']) || self.local().any(|(o, _, c)| s.contains(o) || s.contains(c))
    }
}

struct Open {
    kind: Kind,
    closer: String,
    at: usize,
}

struct Pieces {
    tags: Vec<String>,
    texts: Vec<String>,
    /// Whether a space was put before the mark that follows a tag directly; one for each opening tag
    /// but the last, as in citeproc-js.
    spaced: Vec<bool>,
}

fn split(s: &str, q: &Quotes) -> Pieces {
    let s = if s.contains("<span") { plain_spans(s, CAPS) } else { s.to_owned() };
    let (mut tags, mut texts) = (Vec::new(), Vec::new());
    let (mut from, mut at) = (0, 0);
    while let Some(left) = s.get(at..).filter(|l| !l.is_empty()) {
        if let Some(n) = q.tag(left) {
            texts.push(s.get(from..at).unwrap_or_default().to_owned());
            tags.push(left.get(..n).unwrap_or_default().to_owned());
            at += n;
            from = at;
        } else {
            at += left.chars().next().map_or(1, char::len_utf8);
        }
    }
    texts.push(s.get(from..).unwrap_or_default().to_owned());
    let mut spaced = Vec::new();
    for i in 1..tags.len() {
        if tags.get(i - 1).is_none_or(|t| q.opener(t).is_none()) {
            continue;
        }
        let bare = texts.get(i).is_some_and(String::is_empty);
        let mark = tags.get_mut(i).filter(|t| bare && matches!(t.as_str(), "\"" | "'"));
        spaced.push(mark.is_some());
        if let Some(t) = mark {
            t.insert(0, ' ');
        }
    }
    Pieces { tags, texts, spaced }
}

/// `’` between two letters is `'`, which the pairing knows for an apostrophe.
fn plain_apostrophes(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 1);
    out.push(' ');
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    while let Some(&c) = chars.get(i) {
        out.push(c);
        if romanesque(c)
            && chars.get(i + 1) == Some(&'’')
            && let Some(&after) = chars.get(i + 2).filter(|c| romanesque(**c))
        {
            out.push('\'');
            out.push(after);
            i += 2;
        }
        i += 1;
    }
    out
}

impl Pieces {
    fn tag(&self, i: usize) -> &str {
        self.tags.get(i).map_or("", String::as_str)
    }

    fn give_up(&mut self, i: usize, with: &str) {
        if let Some(t) = self.texts.get_mut(i + 1) {
            t.insert_str(0, with);
        }
        if let Some(t) = self.tags.get_mut(i) {
            t.clear();
        }
    }

    /// Makes text of the tags and marks that have no other half.
    fn pair(&mut self, q: &Quotes) {
        let mut open: Vec<Open> = Vec::new();
        for i in 0..self.tags.len() {
            // `Rock 'n' roll`: both are apostrophes.
            if matches!(self.tag(i), " '" | "‘")
                && matches!(self.tag(i + 1), "'" | "’")
                && self.texts.get(i).is_some_and(|t| t.trim_end().ends_with(char::is_alphanumeric))
                && self.texts.get(i + 1).is_some_and(|t| t.eq_ignore_ascii_case("n"))
                && self.texts.get(i + 2).is_some_and(|t| t.starts_with(' '))
            {
                let before = if self.tag(i) == "‘" { "’" } else { " ’" };
                self.give_up(i, before);
                self.give_up(i + 1, "’");
            }
            let tag = self.tag(i).to_owned();
            if tag.is_empty() {
                continue;
            }
            let after = self.texts.get(i + 1).and_then(|t| t.chars().next());
            if tag == "'" && after.is_some_and(|c| !matches!(c, ',' | '.' | '?' | ':' | ';' | ' ')) {
                self.give_up(i, "’");
                continue;
            }
            if tag == " '" && after == Some(' ') {
                self.give_up(i, " ’");
                continue;
            }
            if let Some((kind, closer)) = q.opener(&tag) {
                open.push(Open { kind, closer: closer.to_owned(), at: i });
                continue;
            }
            loop {
                let at = match open.last() {
                    Some(o) if o.closer == tag => {
                        if let Some(o) = open.pop().filter(|o| o.kind == Kind::NoCase) {
                            for at in [o.at, i] {
                                if let Some(t) = self.tags.get_mut(at) {
                                    t.clear();
                                }
                            }
                        }
                        break;
                    }
                    Some(o) => o.at,
                    None => i,
                };
                if tag == "'" {
                    self.give_up(i, "’");
                } else {
                    let failed = self.tag(at);
                    let spaced = at > 0 && self.spaced.get(at - 1).is_some_and(|s| *s);
                    let failed = if spaced { crate::chars::rest(failed) } else { failed }.to_owned();
                    self.give_up(at, &failed);
                }
                if open.is_empty() || tag == "'" {
                    let left = self.tag(i).to_owned();
                    self.give_up(i, &left);
                    break;
                }
                open.pop();
            }
        }
        for o in open.iter().rev() {
            let tag = self.tag(o.at).to_owned();
            self.give_up(o.at, if tag == " '" || tag == "'" { " ’" } else { &tag });
        }
        for i in (0..self.tags.len()).rev() {
            if self.tag(i).is_empty() {
                self.tags.remove(i);
                if i + 1 < self.texts.len() {
                    let after = self.texts.remove(i + 1);
                    if let Some(t) = self.texts.get_mut(i) {
                        t.push_str(&after);
                    }
                }
            }
        }
    }
}

/// The look a tag gives, where `now` is the one its attribute has around it.
const fn flip(kind: Kind, now: Option<Decor>, double_first: bool) -> Decor {
    match (kind, now) {
        (Kind::NoCase | Kind::NoDecor, _) => Decor::Bare,
        (Kind::Caps, Some(Decor::SmallCaps)) => Decor::FullCaps,
        (Kind::Caps, _) => Decor::SmallCaps,
        (Kind::Italic, Some(Decor::Italic | Decor::Oblique)) => Decor::Upright,
        (Kind::Italic, _) => Decor::Italic,
        (Kind::Bold, Some(Decor::Bold)) => Decor::Regular,
        (Kind::Bold, _) => Decor::Bold,
        (Kind::Sup, _) => Decor::Sup,
        (Kind::Sub, _) => Decor::Sub,
        (_, Some(Decor::Quotes)) => Decor::InnerQuotes,
        (_, Some(_)) => Decor::Quotes,
        (Kind::Double, None) => {
            if double_first {
                Decor::Quotes
            } else {
                Decor::InnerQuotes
            }
        }
        (Kind::Single, None) => {
            if double_first {
                Decor::InnerQuotes
            } else {
                Decor::Quotes
            }
        }
        (Kind::LocalDouble, None) => Decor::Quotes,
        (Kind::LocalSingle, None) => Decor::InnerQuotes,
    }
}

const fn attr(kind: Kind) -> Attr {
    match kind {
        Kind::NoCase | Kind::NoDecor => Attr::Class,
        Kind::Caps => Attr::Variant,
        Kind::Italic => Attr::Style,
        Kind::Bold => Attr::Weight,
        Kind::Sup | Kind::Sub => Attr::Align,
        Kind::Double | Kind::Single | Kind::LocalDouble | Kind::LocalSingle => Attr::Quotes,
    }
}

/// The most tags and marks inside one another that count: nothing people write has more than a few, and
/// each is a level of everything that walks the text after.
const DEEPEST: usize = 50;

/// Makes blobs of the tags and quotation marks in a text blob. `layout`: the decorations of the
/// whole citation or bibliography.
pub fn read(blob: &mut Blob, q: &Quotes, layout: &[Decor]) {
    let Body::Text(text) = &blob.body else { return };
    if !q.may_hold(text) {
        return;
    }
    let leading = text.starts_with(' ') && !text.trim_start_matches(space).starts_with(['\'', '"']);
    let mut p = split(&plain_apostrophes(text), q);
    if p.tags.is_empty() {
        return;
    }
    p.pair(q);
    // The kind of straight mark that comes first is the outer one.
    let mut double_first = None;
    for i in 0..p.tags.len() {
        let double = match p.tag(i) {
            " \"" | "(\"" => true,
            " '" | "('" => false,
            _ => continue,
        };
        double_first.get_or_insert(double);
        let before = p.tag(i).chars().next();
        if !(i > 0 && p.spaced.get(i - 1).is_some_and(|s| *s))
            && let Some((t, c)) = p.texts.get_mut(i).zip(before)
        {
            t.push(c);
        }
    }
    let double_first = double_first.unwrap_or(true);

    let mut stack = vec![Blob { body: Body::default(), ..std::mem::take(blob) }];
    let mut looks: Vec<Decor> = Vec::new();
    let mut texts = p.texts.into_iter();
    let put = |stack: &mut Vec<Blob>, s: String| {
        if s.is_empty() {
            return;
        }
        if let Some(top) = stack.last_mut() {
            let child = Blob { alldecor: top.alldecor.clone(), ..Blob::text(s) };
            if let Body::Many(k) = &mut top.body {
                k.push(child);
            }
        }
    };
    if let Some(mut s) = texts.next() {
        if leading {
            s.insert(0, ' ');
        }
        for _ in 0..2 {
            if s.starts_with(' ') {
                s.remove(0);
            }
        }
        put(&mut stack, s);
    }
    let close = |stack: &mut Vec<Blob>| {
        if stack.len() > 1
            && let Some(done) = stack.pop()
            && let Some(Body::Many(k)) = stack.last_mut().map(|t| &mut t.body)
        {
            k.push(done);
        }
    };
    // Opened past the deepest, and left out.
    let mut past = 0usize;
    for (tag, s) in p.tags.iter().zip(texts) {
        let opener = q.opener(tag);
        if opener.is_some() && stack.len() > DEEPEST {
            past += 1;
        } else if opener.is_none() && past > 0 {
            past -= 1;
        } else if let Some((kind, _)) = opener {
            let around = stack.last().map(|t| t.alldecor.clone()).unwrap_or_default();
            let on = attr(kind);
            let now = looks.iter().rev().find(|d| d.attr() == on).or_else(|| around.iter().rev().chain(layout.iter().rev()).find(|d| d.attr() == on));
            let look = flip(kind, now.copied(), double_first);
            looks.push(look);
            let mut b = Blob { alldecor: around, ..Blob::default() };
            if look == Decor::Bare {
                for d in b.alldecor.iter().rev().chain(layout.iter().rev()) {
                    let plain = match d.attr() {
                        Attr::Weight => Decor::Regular,
                        Attr::Style => Decor::Upright,
                        Attr::Variant => Decor::FullCaps,
                        _ => continue,
                    };
                    if !b.decor.contains(&plain) {
                        b.decor.push(plain);
                    }
                }
                b.alldecor.extend_from_slice(&b.decor);
            } else {
                b.decor.push(look);
                b.alldecor.push(look);
            }
            stack.push(b);
        } else {
            looks.pop();
            close(&mut stack);
        }
        put(&mut stack, s);
    }
    while stack.len() > 1 {
        close(&mut stack);
    }
    if let Some(b) = stack.pop() {
        *blob = b;
    }
}
