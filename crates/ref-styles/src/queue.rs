//! What has been written so far, and how it becomes text (`CSL.Output.Queue`).

use std::mem::take;
use std::rc::Rc;

use crate::blob::{Attr, Blob, Body, Decor, Look, Num, Numeral, Status};
use crate::case;
use crate::chars::{self, romanesque, space};
use crate::engine::{Area, Engine};
use crate::markup;

/// How a text is put in.
#[derive(Clone, Copy, Default)]
pub struct How {
    /// It is a part of something being made, not yet written.
    pub aside: bool,
    /// What follows still counts as the first.
    pub unseen: bool,
    pub keep_periods: bool,
}

pub const ASIDE: How = How { aside: true, unseen: true, keep_periods: false };

/// Finished text, or a number that may still join its neighbour.
#[derive(Debug)]
pub enum Piece {
    Text(String),
    Num(Box<Blob>),
}

/// Periods go, but for those inside a word (`strip-periods`).
pub fn strip_periods(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c != '.' {
            out.push(c);
            continue;
        }
        match chars.next() {
            // The pattern takes the character after a period with it, even another period.
            Some(n) if n.is_ascii_lowercase() => out.extend([c, n]),
            Some(n) => out.push(n),
            None => {}
        }
    }
    out
}

/// The narrow space French puts before `:`, and what else is evened out in every text.
fn spaces(s: &str, aside: bool) -> Option<String> {
    let french = s.contains('\u{ab}') || s.contains(" :") || s.contains(" ;") || s.contains(" ?") || s.contains(" !") || s.contains('\u{bb}');
    if !french && !s.contains('\'') {
        return None;
    }
    let mut out = String::with_capacity(s.len() + 4);
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            ' ' if chars.peek().is_some_and(|n| matches!(n, ':' | ';' | '?' | '!' | '\u{bb}')) => out.push('\u{202f}'),
            '\u{ab}' if chars.peek() == Some(&' ') => {
                chars.next();
                out.push_str("\u{ab}\u{202f}");
            }
            '\'' => {
                let kept = out.trim_end_matches(space).len();
                if kept < out.len() {
                    out.truncate(kept);
                    out.push(' ');
                } else if out.is_empty() && !aside {
                    out.push(' ');
                }
                out.push(c);
            }
            c => out.push(c),
        }
    }
    Some(out)
}

/// The texts of the blobs as they are, one after another.
fn written(blobs: &[Blob]) -> String {
    let of = |b: &Blob| match &b.body {
        Body::Text(s) => format!("{}{s}{}", b.prefix, b.suffix),
        Body::Many(kids) => format!("{}{}{}", b.prefix, written(kids), b.suffix),
    };
    blobs.iter().map(of).collect()
}

const ROMAN: [&str; 4] = [",i,ii,iii,iv,v,vi,vii,viii,ix", ",x,xx,xxx,xl,l,lx,lxx,lxxx,xc", ",c,cc,ccc,cd,d,dc,dcc,dccc,cm", ",m,mm,mmm,mmmm,mmmmm"];

pub fn roman(num: i64) -> String {
    let mut out = String::new();
    if !(0..6000).contains(&num) {
        return out;
    }
    for (row, digit) in ROMAN.iter().zip(num.to_string().bytes().rev()) {
        out.insert_str(0, row.split(',').nth(usize::from(digit - b'0')).unwrap_or_default());
    }
    out
}

/// `a`, `b`, … `z`, `aa`, …
pub fn letters(num: i64) -> String {
    let mut n = num + 1;
    let mut out = String::new();
    while n > 0 {
        let x = if n % 26 == 0 { 26 } else { n % 26 };
        out.insert(0, u8::try_from(x).map_or('a', |x| char::from(b'a' + x - 1)));
        n = (n - x) / 26;
    }
    out
}

impl Engine {
    /// Opens a level: what is written until it is closed goes in it.
    pub(crate) fn open(&mut self, look: &Look) {
        self.spend_on(look, "");
        let mut b = if self.t.date_macro && self.t.sorting() { Blob::default() } else { Blob::new(Body::default(), look) };
        if let Some(top) = self.t.stack.last() {
            b.alldecor.extend_from_slice(&top.alldecor);
        }
        if !self.t.just_looking {
            self.t.brackets.update(&mut b.prefix);
        }
        self.t.stack.push(b);
    }

    pub(crate) fn open_empty(&mut self) {
        self.open(&Look::default());
    }

    pub(crate) fn close(&mut self) {
        let Some(mut b) = self.t.stack.pop() else { return };
        if !self.t.just_looking {
            self.t.brackets.update(&mut b.suffix);
        }
        self.level().push(b);
    }

    /// The pieces of the level that is open.
    pub(crate) fn level(&mut self) -> &mut Vec<Blob> {
        match self.t.stack.last_mut() {
            Some(Blob { body: Body::Many(k), .. }) => k,
            _ => &mut self.t.root,
        }
    }

    /// Takes back the last piece.
    pub(crate) fn take_last(&mut self) -> Option<Blob> {
        self.level().pop()
    }

    /// Puts a piece in the open level, whatever the cite leaves out.
    pub(crate) fn put(&mut self, b: Blob) {
        match self.t.stack.last_mut() {
            Some(top) => top.push(b),
            None => self.t.root.push(b),
        }
    }

    /// Writes a text. Nothing is written while a sort key's macro holds a date, nor for a cite that
    /// leaves this out.
    pub(crate) fn write(&mut self, s: &str, look: &Look, how: How) -> bool {
        if !how.aside && (self.t.date_macro || self.t.muted()) {
            return false;
        }
        self.spend_on(look, s);
        if self.spent() {
            return false;
        }
        let evened = spaces(s, how.aside);
        let s = evened.as_deref().unwrap_or(s);
        if how.aside {
            self.t.term_predecessor_name = true;
        } else if !how.unseen {
            self.t.term_predecessor = true;
            self.t.in_cite_predecessor = true;
        }
        let mut b = Blob::new(Body::default(), look);
        // The marks it begins with are settled with what stands before it, and neither the case nor
        // `strip-periods` touches them.
        let kept = if s.starts_with(' ') { s } else { s.trim_start_matches([':', '.', ';', '!', '?', ' ']) };
        let (lead, kept) = if kept.is_empty() { ("", s) } else { s.split_at(s.len() - kept.len()) };
        let mut text = match look.case {
            Some(c) => self.cased(c, kept),
            None => kept.to_owned(),
        };
        if self.t.strip_periods > 0 && !how.keep_periods {
            text = strip_periods(&text);
        }
        // Inside quotation marks they stay: citeproc-js writes `...“...And Justice for All”`, before
        // the marks, and a second time after them where the style changes the case.
        if look.decor.iter().any(|d| d.quotes()) {
            text.insert_str(0, lead);
        } else {
            b.prefix.push_str(lead);
        }
        if !text.contains(romanesque) {
            b.decor.retain(|d| d.attr() != Attr::Style);
        }
        b.body = Body::Text(text);
        self.put(b);
        let style = Rc::clone(&self.style);
        let layout: &[Decor] = if self.t.area == Area::Citation { style.citation.main().map_or(&[], |l| &l.look.decor) } else { &[] };
        let quotes = std::mem::take(&mut self.locales[self.lang].quotes);
        if let Some(b) = self.level().last_mut() {
            markup::read(b, &quotes, layout);
        }
        self.locales[self.lang].quotes = quotes;
        true
    }

    pub(crate) fn write_plain(&mut self, s: &str) -> bool {
        self.write(s, &Look::default(), How::default())
    }

    /// Writes a piece already made, as it is.
    pub(crate) fn write_blob(&mut self, b: Blob) -> bool {
        if self.t.date_macro || self.t.muted() {
            return false;
        }
        self.put(b);
        true
    }

    /// Writes a piece already made, in one of this look.
    pub(crate) fn write_in(&mut self, b: Blob, look: &Look) -> bool {
        if self.t.date_macro || self.t.muted() {
            return false;
        }
        let out = Blob::new(Body::Many(vec![b]), look);
        self.put(out);
        true
    }

    /// A text as a piece of something else.
    pub(crate) fn aside(&mut self, s: &str, look: &Look) -> Option<Blob> {
        self.write(s, look, ASIDE);
        self.take_last()
    }

    pub(crate) fn cased(&self, c: case::Case, s: &str) -> String {
        let l = &self.locales[self.lang];
        let small = self.title_language().then_some(l.small.as_ref().or(self.locales[self.main].small.as_ref())).flatten();
        case::apply(c, s, self.t.letters.unwrap_or(l.letters), small)
    }

    fn escape_to(&self, s: &str, out: &mut String) {
        if self.t.sorting() { out.push_str(s) } else { self.options.format.escape_to(s, out) }
    }

    pub(crate) fn escaped(&self, s: &str) -> String {
        let mut out = String::with_capacity(s.len());
        self.escape_to(s, &mut out);
        out
    }

    fn wrapped(&self, prefix: &str, s: &str, suffix: &str) -> String {
        let mut out = String::with_capacity(prefix.len() + s.len() + suffix.len());
        self.escape_to(prefix, &mut out);
        out.push_str(s);
        self.escape_to(suffix, &mut out);
        out
    }

    /// `normal` where nothing around it is anything else says nothing.
    fn idle(&self, d: Decor, all: &[Decor]) -> bool {
        d.normal() && {
            let other = |o: &Decor| o.attr() == d.attr() && !o.normal();
            !(all.iter().any(other) || self.t.area == Area::Citation && self.style.citation.main().is_some_and(|l| l.look.decor.iter().any(other)))
        }
    }

    fn decorate(&self, d: Decor, s: String) -> String {
        self.options.format.decorate(d, s, &self.locales[self.lang].quotes)
    }

    /// All that was written, as text and numbers still to be joined; nothing is left.
    pub(crate) fn finish(&mut self) -> Vec<Piece> {
        self.t.stack.clear();
        let all = take(&mut self.t.root);
        self.pieces(all, None)
    }

    /// The same as one text.
    pub(crate) fn finish_text(&mut self) -> String {
        let p = self.finish();
        match self.join(p, "", None) {
            Piece::Text(s) => s,
            Piece::Num(_) => String::new(),
        }
    }

    pub(crate) fn pieces(&mut self, blobs: Vec<Blob>, parent: Option<&mut Blob>) -> Vec<Piece> {
        let mut out: Vec<Piece> = Vec::new();
        if blobs.is_empty() {
            return out;
        }
        if parent.is_none() {
            self.t.counting = false;
            self.t.offset = 0;
        }
        let outer_lang = self.lang;
        if let Some(l) = parent.as_ref().and_then(|p| p.locale) {
            self.lang = l;
        }
        // Where a link leads is what was written, not what the format makes of it.
        let leads = parent.as_ref().filter(|p| p.decor.iter().any(|d| d.link())).map(|_| written(&blobs)).unwrap_or_default();
        // What the last piece had around it decides for the whole; only `normal` asks.
        let asks = parent.as_ref().is_some_and(|p| p.decor.iter().any(|d| d.normal()));
        let mut last_all: Vec<Decor> = Vec::new();
        for mut b in blobs {
            let first = b.first_field;
            if first.is_some() {
                self.t.counting = true;
            }
            if asks {
                last_all.clone_from(&b.alldecor);
            }
            match take(&mut b.body) {
                _ if b.num.is_some() => out.push(Piece::Num(Box::new(b))),
                Body::Text(s) if !s.is_empty() => {
                    let mut text = self.escaped(&s);
                    let shown = chars::len(&text);
                    if !self.t.plain {
                        for d in &b.decor {
                            if !self.idle(*d, &b.alldecor) {
                                text = self.decorate(*d, text);
                            }
                        }
                    }
                    if !text.is_empty() {
                        if !(b.prefix.is_empty() && b.suffix.is_empty()) {
                            text = self.wrapped(&b.prefix, &text, &b.suffix);
                        }
                        if self.t.counting {
                            self.t.offset += shown + chars::len(&b.prefix) + chars::len(&b.suffix);
                        }
                        out.push(Piece::Text(text));
                    }
                }
                Body::Text(_) => {}
                Body::Many(kids) => {
                    let mut inner = self.pieces(kids, Some(&mut b));
                    if let Some(d) = b.delimiter.as_deref().filter(|d| !d.is_empty())
                        && parent.is_some()
                        && inner.len() > 1
                    {
                        let (mut seen, d) = (false, self.escaped(d));
                        for p in &mut inner {
                            match p {
                                Piece::Num(_) => seen = true,
                                Piece::Text(s) if seen => s.insert_str(0, &d),
                                Piece::Text(_) => {}
                            }
                        }
                    }
                    out.append(&mut inner);
                }
            }
            if let Some(id) = first {
                self.set_offset(id);
                self.t.counting = false;
            }
        }
        let delimiter = parent.as_ref().and_then(|p| p.delimiter.clone()).unwrap_or_default();
        for i in 1..out.len() {
            let Some([a, b]) = out.get_mut(i - 1..=i) else { continue };
            if let (Piece::Num(a), Piece::Num(b)) = (a, b)
                && let Some(n) = &mut b.num
                && !n.delimited
            {
                a.suffix.push_str(&delimiter);
                n.successor.clear();
                n.delimited = true;
            }
        }
        let mut split = 0;
        for i in 0..out.len() {
            if !matches!(out.get(i), Some(Piece::Text(_))) {
                continue;
            }
            split = i + 1;
            let mut add = false;
            if let Some(Piece::Num(b)) = out.get_mut(i + 1)
                && let Some(n) = &mut b.num
            {
                add = !delimiter.is_empty() && !n.delimited;
                n.delimited = true;
            }
            if add {
                let d = self.escaped(&delimiter);
                if let Some(Piece::Text(s)) = out.get_mut(i) {
                    s.push_str(&d);
                }
            }
        }
        let Some(parent) = parent else {
            if split > 1 {
                let tail = out.split_off(split);
                let start = self.join(out, "", None);
                out = std::iter::once(start).filter(|p| !matches!(p, Piece::Text(s) if s.is_empty())).chain(tail).collect();
            }
            return out;
        };
        if !parent.decor.is_empty() || !parent.suffix.is_empty() {
            split = out.len();
        } else if !parent.prefix.is_empty()
            && let Some(i) = out.iter().position(|p| matches!(p, Piece::Num(_)))
        {
            split = i;
            if i == 0
                && let Some(Piece::Num(b)) = out.first_mut()
            {
                b.prefix.insert_str(0, &parent.prefix);
            }
        }
        let tail = out.split_off(split.min(out.len()));
        let start = self.join(out, &delimiter, Some(parent));
        let mut out = Vec::with_capacity(tail.len() + 1);
        match start {
            Piece::Num(_) => out.push(start),
            Piece::Text(s) if s.is_empty() => {}
            Piece::Text(mut s) => {
                if !self.t.plain {
                    for d in parent.decor.iter().filter(|d| !d.outer()) {
                        if d.link() {
                            s = self.options.format.link(*d, &leads, s);
                        } else if !self.idle(*d, &last_all) {
                            s = self.decorate(*d, s);
                        }
                    }
                }
                if !(parent.prefix.is_empty() && parent.suffix.is_empty()) {
                    s = self.wrapped(&parent.prefix, &s, &parent.suffix);
                }
                if self.t.counting {
                    self.t.offset += chars::len(&parent.prefix) + chars::len(&parent.suffix);
                }
                if !self.t.plain {
                    for d in parent.decor.iter().filter(|d| d.outer()) {
                        s = self.decorate(*d, s);
                    }
                }
                out.push(Piece::Text(s));
            }
        }
        out.extend(tail);
        self.lang = outer_lang;
        out
    }

    /// Joins pieces to one text, numbers in runs (`renderBlobs`). A number alone in a citation
    /// stays one, with its parent's look, to be joined to the next cite's.
    pub(crate) fn join(&mut self, mut pieces: Vec<Piece>, delimiter: &str, parent: Option<&Blob>) -> Piece {
        if let (Some(p), [Piece::Num(b)]) = (parent, pieces.as_mut_slice())
            && self.t.area == Area::Citation
            && !self.t.just_looking
        {
            b.prefix.insert_str(0, &p.prefix);
            b.suffix.push_str(&p.suffix);
            b.decor.extend_from_slice(&p.decor);
            return pieces.pop().unwrap_or(Piece::Text(String::new()));
        }
        statuses(&mut pieces);
        let mut out = String::new();
        for (i, p) in pieces.into_iter().enumerate() {
            match p {
                Piece::Text(s) => {
                    let first = out.is_empty();
                    if first {
                        out = s;
                    } else {
                        self.escape_to(delimiter, &mut out);
                        out.push_str(&s);
                        if self.t.counting {
                            self.t.offset += chars::len(delimiter);
                        }
                    }
                }
                Piece::Num(b) => {
                    let b = *b;
                    let Some(n) = &b.num else { continue };
                    if n.status == Status::Suppress {
                        continue;
                    }
                    let (s, shown) = self.number(&b, n);
                    let add = match n.status {
                        Status::End => n.range.as_deref().unwrap_or_default(),
                        Status::Successor => &n.successor,
                        Status::Start if i > 0 && !n.no_splice => &n.splice,
                        Status::Seen => &n.splice,
                        _ => "",
                    };
                    self.escape_to(add, &mut out);
                    out.push_str(&s);
                    if self.t.counting {
                        self.t.offset += chars::len(add) + chars::len(&b.prefix) + shown + chars::len(&b.suffix);
                    }
                }
            }
        }
        Piece::Text(out)
    }

    /// A number as it is written, and how long it is on the page.
    fn number(&mut self, b: &Blob, n: &Num) -> (String, usize) {
        let text = match n.numeral {
            _ if !n.particle.is_empty() => format!("{}{}", n.particle, n.num),
            Numeral::Plain => n.num.to_string(),
            Numeral::Roman => roman(n.num),
            Numeral::Suffix => letters(n.num),
            Numeral::Ordinal => self.locales[self.lang].ordinal(n.num, n.gender),
            Numeral::LongOrdinal => self.long_ordinal(n.num, n.gender),
        };
        // Before the format makes anything of it, or its own words would be changed with the number's.
        let text = b.case.map_or_else(|| text.clone(), |c| self.cased(c, &text));
        let text = if self.t.strip_periods > 0 { strip_periods(&text) } else { text };
        let shown = if text.contains('<') { chars::len(&untagged(&text)) } else { chars::len(&text) };
        let counting = self.t.counting;
        let mut s = if text.bytes().all(|b| b.is_ascii_alphanumeric()) {
            self.t.offset = 0;
            text
        } else {
            self.write(&text, &Look::default(), ASIDE);
            let one = self.take_last();
            let pieces = self.pieces(one.into_iter().collect(), None);
            let mut all = String::new();
            for p in pieces {
                if let Piece::Text(t) = p {
                    all.push_str(&t);
                }
            }
            all
        };
        self.t.counting = counting;
        if !self.t.plain {
            for d in &b.decor {
                if !self.idle(*d, &b.alldecor) {
                    s = self.decorate(*d, s);
                }
            }
        }
        (self.wrapped(&b.prefix, &s, &b.suffix), shown)
    }
}

/// A text without its tags.
pub fn untagged(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some((before, after)) = rest.split_once('<') {
        out.push_str(before);
        match after.split_once('>') {
            Some((_, r)) => rest = r,
            None => {
                out.push('<');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// Which numbers follow one another (`checkNext` and `checkLast`).
fn statuses(pieces: &mut [Piece]) {
    let num = |p: Option<&Piece>| match p {
        Some(Piece::Num(b)) => b.num.as_ref().map(|n| (n.num, n.numeral, n.status)),
        _ => None,
    };
    let set = |p: Option<&mut Piece>, s: Status| {
        if let Some(Piece::Num(b)) = p
            && let Some(n) = &mut b.num
        {
            n.status = s;
        }
    };
    let mut start = true;
    for i in 0..pieces.len() {
        let Some((n, kind, mut status)) = num(pieces.get(i)) else {
            // A splice before the next number means that a cite has ended here.
            start = !matches!(pieces.get(i + 1), Some(Piece::Num(b)) if b.num.as_ref().is_some_and(|n| !n.splice.is_empty()));
            continue;
        };
        if start {
            status = Status::Start;
            set(pieces.get_mut(i), status);
            if let Some((m, ..)) = num(pieces.get(i + 1)) {
                let follows = m == n + 1;
                set(pieces.get_mut(i + 1), if follows { Status::Successor } else { Status::Seen });
            }
        } else {
            let next = num(pieces.get(i + 1)).filter(|(m, k, _)| *k == kind && *m == n + 1 && *m != 0);
            if next.is_none() {
                if status == Status::SuccessorOfSuccessor {
                    set(pieces.get_mut(i), Status::End);
                }
                set(pieces.get_mut(i + 1), Status::Seen);
            } else {
                match status {
                    Status::Start | Status::Seen => set(pieces.get_mut(i + 1), Status::Successor),
                    Status::Successor | Status::SuccessorOfSuccessor => {
                        let ranged = matches!(pieces.get(i), Some(Piece::Num(b)) if b.num.as_ref().is_some_and(|n| n.range.as_ref().is_some_and(|r| !r.is_empty())));
                        if ranged {
                            set(pieces.get_mut(i + 1), Status::SuccessorOfSuccessor);
                            set(pieces.get_mut(i), Status::Suppress);
                        } else {
                            set(pieces.get_mut(i + 1), Status::Successor);
                        }
                    }
                    _ => {}
                }
            }
        }
        start = false;
    }
    let mut open = true;
    for i in (1..pieces.len()).rev() {
        let Some((n, _, status)) = num(pieces.get(i)) else {
            open = true;
            continue;
        };
        let before = num(pieces.get(i - 1)).map(|(m, ..)| m);
        if open && (status == Status::Seen || before != Some(n - 1) && status == Status::Successor) {
            set(pieces.get_mut(i), Status::Successor);
            open = false;
        }
    }
}
