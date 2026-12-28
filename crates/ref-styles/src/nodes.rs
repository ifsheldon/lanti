//! Runs the elements of a style over an entry: citeproc-js' tokens and what wraps each of them
//! (`substituteStart`, `substituteEnd`).

use std::rc::Rc;
use std::sync::LazyLock;

use regex::Regex;

use crate::blob::{Blob, Body, Decor, Look, Num, Numeral};
use crate::case::{self, Case};
use crate::engine::{Area, Context, Engine, Trace};
use crate::locale::resolve;
use crate::numbers::Parsed;
use crate::queue::How;
use crate::style::{Again, Branch, Call, Collapse, Label, Match, Names, Node, Place, Position, Test, Text, What, is_date, is_name, is_numeric};
use crate::title;

/// What kind of element it is, for what a cite without its author, or of its author alone, leaves out.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Text,
    Number,
    Date,
    Names,
    Group,
}

static HOST: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"(.*\.[^/]+)/.*").ok());
static SEVERAL: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"(?:,\s|\s(?:tot\sen\smet|līdz|oraz|and|bis|έως|και|och|až|do|en|et|in|ir|ja|og|sa|to|un|und|és|și|i|u|y|à|e|a|и|-|–)\s|—|&)").ok());

/// The fields that hold a title or a name, which has its own short form and case.
fn is_title(v: &str) -> bool {
    matches!(
        v,
        "archive" | "archive_collection" | "archive_location" | "archive-place" | "authority" | "collection-title" | "container-title" | "country" | "division" | "edition" | "event" | "event-place"
            | "event-title" | "genre" | "jurisdiction" | "medium" | "original-publisher" | "original-publisher-place" | "original-title" | "part-title" | "publisher" | "publisher-place"
            | "reviewed-genre" | "reviewed-title" | "section" | "source" | "title" | "title-short" | "volume-title"
    )
}

fn is_count(v: &str) -> bool {
    matches!(v, "page" | "page-first" | "chapter-number" | "collection-number" | "edition" | "issue" | "number" | "number-of-pages" | "number-of-volumes" | "volume")
}

const DOI: &str = "https://doi.org/";

/// Escapes what would end a DOI's address (`encodeDoiForUrl`).
fn doi_address(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut buf = [0; 4];
    for c in s.chars() {
        if matches!(c, '\0'..=' ' | '"' | '#' | '%' | '<' | '>' | '?' | '[' | '\\' | ']' | '^' | '`' | '{' | '|' | '}' | '\u{7f}'..='\u{9f}') {
            for b in c.encode_utf8(&mut buf).bytes() {
                out.push('%');
                for n in [b >> 4, b & 15] {
                    out.push(char::from_digit(n.into(), 16).unwrap_or('0').to_ascii_uppercase());
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn unescape(s: &str) -> String {
    let mut out = Vec::with_capacity(s.len());
    let mut rest = s.as_bytes();
    while let [b, tail @ ..] = rest {
        rest = tail;
        if *b == b'%'
            && let [h, l, after @ ..] = tail
            && let (Some(h), Some(l)) = (char::from(*h).to_digit(16), char::from(*l).to_digit(16))
        {
            out.push(u8::try_from(h * 16 + l).unwrap_or(b'%'));
            rest = after;
        } else {
            out.push(*b);
        }
    }
    String::from_utf8(out).unwrap_or_else(|_| s.to_owned())
}

fn web(s: &str) -> bool {
    s.starts_with("http://") || s.starts_with("https://")
}

impl Engine {
    pub(crate) fn run(&mut self, nodes: &[Node]) {
        for n in nodes {
            self.node(n);
        }
    }

    fn node(&mut self, n: &Node) {
        self.spend(1, 0);
        if self.spent() {
            return;
        }
        match n {
            Node::Text(t) => {
                let of = if let What::Variable(v) = &t.what { std::slice::from_ref(v) } else { &[] };
                self.element(t.place, &t.look, Kind::Text, of, t.short, &[], |e, left| e.text(t, left.first().map(String::as_str)));
            }
            Node::Number(n) => self.element(n.place, &n.look, Kind::Number, std::slice::from_ref(&n.variable), false, &[], |e, left| {
                let Some(v) = left.first() else { return };
                if v == "locator" && (e.t.just_looking || !e.t.cite.as_ref().is_some_and(|c| !c.locator.is_empty())) || v != "locator" && !e.t.item.has(v) {
                    return;
                }
                e.write_number(v, &n.look, n.numeral);
                if v == "locator" {
                    e.t.done_vars.push(v.clone());
                }
            }),
            Node::Date(d) => {
                let form = self.date_look(d);
                let units: Vec<_> = form.parts.iter().map(|p| p.unit).collect();
                self.element(d.place, &d.look, Kind::Date, std::slice::from_ref(&d.variable), false, &units, |e, left| {
                    if e.t.sorting() {
                        if let Some(v) = left.first() {
                            e.date_key(v, &units);
                        }
                    } else {
                        e.date(&form, left.first().map(String::as_str));
                    }
                });
            }
            Node::Names(n) => self.names(n),
            Node::Group(g) => self.element(g.place, &g.look, Kind::Group, &[], false, &[], |e, _| e.group(&g.look, |e| e.run(&g.kids))),
            Node::Call(c) => self.call(c),
            Node::Choose(branches) => self.choose(branches),
            Node::Label(l) => self.label(l),
        }
    }

    pub(crate) fn names(&mut self, n: &Names) {
        self.element(n.place, &n.look, Kind::Names, &n.variables, false, &[], |e, left| {
            if n.name.is_none() {
                e.t.stood_in = true;
                e.names_instead(left);
                return;
            }
            e.t.can_substitute.push(true);
            e.names_start(left);
            if !e.t.found_names && !n.substitute.is_empty() {
                e.t.can_block_substitute = true;
                e.run(&n.substitute);
            }
            e.names_end(n);
            if e.t.can_substitute.pop() == Some(false) {
                e.t.set_substitute(false);
            }
            if e.t.can_substitute.is_empty() {
                e.t.can_block_substitute = false;
            }
        });
    }

    pub(crate) fn call(&mut self, c: &Call) {
        let style = Rc::clone(&self.style);
        let Some(m) = style.macros.get(c.index) else { return };
        self.element(c.place, &c.look, Kind::Group, &[], false, &[], |e, _| {
            // The call and the macro are a level each: what is `normal` looks just past the first,
            // a sort key's date leaves the call's own affixes, and the call's level stays when
            // nothing came of the macro.
            e.open(&c.look);
            e.t.date_macro |= m.has_date && e.t.sorting();
            e.group(&Look::default(), |e| {
                e.run(&m.nodes);
                e.t.date_macro &= !m.has_date;
            });
            e.close();
        });
    }

    /// What is around each element: its column, whether it still stands in for missing names, the
    /// variables left to write, and what the cite leaves out.
    #[expect(clippy::too_many_arguments, reason = "one place for what every kind of element shares")]
    fn element(&mut self, place: Place, look: &Look, kind: Kind, of: &[String], short: bool, units: &[crate::style::Unit], write: impl FnOnce(&mut Self, Vec<String>)) {
        let columns = place.top && self.t.area == Area::Bibliography && self.own_area().second_field.is_some();
        let first = if columns { (!self.t.render_seen).then_some(Decor::LeftMargin) } else { place.display };
        if let Some(d) = first {
            self.open(&Look { decor: vec![d], ..Look::default() });
            let item = self.t.item.index;
            if let Some(b) = self.t.stack.last_mut() {
                b.first_field = Some(item);
            }
        }
        if !place.substitute || self.t.substituting() {
            let left = if of.is_empty() { Vec::new() } else { self.variables(of, kind, short, units) };
            let strip = look.decor.contains(&Decor::StripPeriods);
            self.t.strip_periods += u32::from(strip);
            self.trace(kind);
            write(self, left);
            self.t.strip_periods = self.t.strip_periods.saturating_sub(u32::from(strip));
            let again = match kind {
                Kind::Text => of.first().is_some_and(|v| self.t.item.has(v)),
                Kind::Names => true,
                _ => false,
            };
            if again && !std::mem::take(&mut self.t.stood_in) {
                self.again();
            }
            if kind != Kind::Group {
                self.t.trace.pop();
            }
        }
        if first.is_some() {
            self.close();
        }
        if columns && !self.t.render_seen {
            self.t.render_seen = true;
            self.t.other_column = true;
            self.open(&Look { decor: vec![Decor::RightInline], ..Look::default() });
        }
    }

    /// Those not written yet, and whether there is anything in them (`@variable`).
    fn variables(&mut self, of: &[String], kind: Kind, short: bool, units: &[crate::style::Unit]) -> Vec<String> {
        let mut left = Vec::with_capacity(of.len());
        for v in of {
            if !self.t.done_vars.contains(v) {
                left.push(v.clone());
            }
            if self.t.can_block_substitute {
                self.t.done_vars.push(v.clone());
            }
        }
        let item = Rc::clone(&self.t.item);
        let cite = self.t.cite.as_ref();
        let mut found = false;
        for v in &left {
            let v = match v.as_str() {
                "title" if short && !item.has("title") => "title-short",
                "container-title" if short && !item.has("container-title") => "container-title-short",
                v => v,
            };
            match v {
                "year-suffix" | "locator-date" | "citation-number" | "citation-label" => found = true,
                "locator" => found = cite.is_some_and(|c| !c.locator.is_empty()),
                "first-reference-note-number" => found = cite.is_some_and(|c| c.first_note.is_some()),
                v if is_date(v) => {
                    found = item.date(v).is_some_and(|d| {
                        let [y, m, day] = d.from;
                        !d.literal.is_empty() || units.iter().any(|u| match u {
                            crate::style::Unit::Year => y,
                            crate::style::Unit::Month => m,
                            crate::style::Unit::Day => day,
                        }.is_some_and(|n| n != 0))
                    });
                    if found { break }
                    continue;
                }
                v if kind == Kind::Names || !item.people(v).is_empty() => {
                    if item.has(v) { break }
                    continue;
                }
                v => {
                    found = item.text(v).is_some();
                    if found { break }
                    continue;
                }
            }
            break;
        }
        if found {
            for v in of {
                if v != "citation-number" || self.t.area != Area::Bibliography {
                    self.t.renders = true;
                }
                self.t.group().success = true;
                if self.t.substituting() && self.t.area == Area::Bibliography && let Some(s) = item.text(v) {
                    self.t.name_top = self.mark_level();
                    self.t.rendered_name.push(s.to_owned());
                }
            }
            self.t.set_substitute(false);
        } else {
            self.t.group().attempt = true;
        }
        left
    }

    /// Marks the level that is open, to find it again.
    fn mark_level(&mut self) -> u32 {
        let mark = self.t.mark();
        match self.t.stack.last_mut() {
            Some(b) if b.mark != 0 => b.mark,
            Some(b) => {
                b.mark = mark;
                mark
            }
            None => 0,
        }
    }

    /// What a cite of the author alone, or without them, leaves out.
    fn trace(&mut self, kind: Kind) {
        let (only, without) = (self.t.author_only() && !self.t.just_looking, self.t.suppress_author());
        if !only && !without {
            return;
        }
        let rendered = self.t.probably_rendered;
        match kind {
            Kind::Group => {}
            _ if kind == Kind::Names || self.t.trace.last() == Some(&Trace::Author) => {
                if only && rendered || without && !self.t.just_looking && !rendered {
                    self.t.trace.push(Trace::Mute);
                }
            }
            Kind::Date => {
                if only && rendered {
                    self.t.trace.push(Trace::Mute);
                }
            }
            _ => {
                if only {
                    if rendered || !self.t.can_block_substitute {
                        self.t.trace.push(Trace::Mute);
                    }
                } else if without {
                    self.t.trace.push(Trace::Keep);
                }
            }
        }
    }

    /// Writes what stands for the authors when they are those of the entry before.
    fn again(&mut self) {
        if self.t.area != Area::Bibliography || self.t.plain || !self.t.again_ok || !self.t.named {
            return;
        }
        let Some((again, rule)) = self.style.bibliography.as_ref().and_then(|b| Some((b.again.clone()?, b.again_rule))) else { return };
        let names = self.t.rendered_name.clone();
        let last = self.t.last_rendered_name.take();
        let kids = self.t.name_kids.clone();
        let put = |e: &mut Self, mark: u32| {
            if let Some(b) = e.marked(mark) {
                b.body = Body::Many(vec![Blob::text(again.clone())]);
            }
        };
        match rule {
            Again::PartialEach | Again::PartialFirst => {
                for (i, kid) in kids.iter().enumerate() {
                    if names.get(i).is_none_or(|n| last.as_ref().and_then(|l| l.get(i)) != Some(n)) {
                        break;
                    }
                    put(self, *kid);
                    if rule == Again::PartialFirst {
                        break;
                    }
                }
                self.t.last_rendered_name = Some(names);
            }
            _ if names.iter().all(String::is_empty) => self.t.last_rendered_name = last,
            _ => {
                if last.as_ref() == Some(&names) {
                    if rule == Again::CompleteEach {
                        for kid in kids {
                            put(self, kid);
                        }
                    } else {
                        let label = self.t.label_blob.take();
                        let top = self.t.name_top;
                        if let Some(Body::Many(list)) = self.marked(top).map(|b| &mut b.body) {
                            let sub = Blob::text(again);
                            match (label, list.first_mut()) {
                                (Some(l), _) => *list = vec![sub, l],
                                (None, Some(first)) => first.body = Body::Many(vec![sub]),
                                (None, None) => list.push(sub),
                            }
                        }
                    }
                }
                self.t.last_rendered_name = Some(names);
            }
        }
        self.t.again_ok = false;
    }

    /// The piece marked so, in what has been written.
    fn marked(&mut self, mark: u32) -> Option<&mut Blob> {
        if mark == 0 {
            return None;
        }
        self.t.stack.iter_mut().chain(self.t.root.iter_mut()).find_map(|b| if b.mark == mark { Some(b) } else { b.find(mark) })
    }

    /// Writes a group, unless its variables are all empty.
    fn group(&mut self, look: &Look, inside: impl FnOnce(&mut Self)) {
        let before = self.t.term_predecessor;
        self.open(look);
        self.t.group();
        self.t.groups.push(Context::default());
        inside(self);
        self.close();
        let own = self.t.groups.pop().unwrap_or_default();
        if own.success || own.term_intended && !own.attempt {
            self.t.group().success = true;
        } else {
            self.t.term_predecessor = before;
            self.t.group().attempt = own.attempt;
            self.take_last();
        }
    }

    fn write_text(&mut self, s: &str, look: &Look) {
        self.write(s, look, How::default());
    }

    fn text(&mut self, t: &Text, left: Option<&str>) {
        let v = match &t.what {
            What::Nothing => return,
            What::Value(s) => {
                self.t.group().term_intended = true;
                self.write_text(s, &t.look);
                if self.t.can_block_substitute {
                    self.t.set_substitute(false);
                }
                return;
            }
            What::Term { name, form, plural } => {
                let gender = self.locale().genders.get(&self.t.item.kind).copied();
                let mut s = self.term(name, form, Some(*plural), gender).unwrap_or_default();
                if !s.is_empty() {
                    self.t.group().term_intended = true;
                    if !self.t.term_predecessor && (self.style.info.notes || self.t.area != Area::Citation) {
                        s = self.cased(Case::First, &s);
                    }
                    if self.t.strip_periods > 0 {
                        s = s.replace('.', "");
                    }
                    self.write_text(&s, &t.look);
                }
                if self.t.can_block_substitute {
                    self.t.set_substitute(false);
                }
                return;
            }
            What::Variable(v) => v.as_str(),
        };
        match v {
            "citation-number" => return self.citation_number(&t.look),
            "year-suffix" => {
                if !self.t.just_looking && self.year_suffix(&t.look, false) && self.t.groups.iter().any(|g| !g.success && (g.attempt || !g.term_intended)) && !self.t.sorting() && let Some(d) = self.own_area().year_suffix_delimiter.clone() {
                    self.t.splice = d;
                }
                return;
            }
            "citation-label" => {
                let mut label = self.citation_label();
                if !self.t.just_looking && let Some(n) = self.registry.entries.get(self.t.item.index).and_then(|e| e.config.year_suffix) {
                    label.push_str(&crate::queue::letters(i64::try_from(n).unwrap_or(0)));
                }
                self.write_text(&label, &t.look);
                return;
            }
            "locator" => {}
            _ => self.t.have_collapsed = false,
        }
        let Some(left) = left else { return };
        let item = Rc::clone(&self.t.item);
        if is_title(v) {
            self.titled(t, left);
        } else if v == "locator" || v == "first-reference-note-number" {
            if v == "first-reference-note-number" {
                let Some(n) = self.t.cite.as_ref().and_then(|c| c.first_note) else { return };
                self.t.numbers.insert(v.to_owned(), Parsed::plain(v, n));
            } else if self.t.cite.as_ref().is_none_or(|c| c.locator.is_empty()) {
                return;
            }
            self.write_number(v, &t.look, Numeral::Plain);
            if v == "locator" && !self.t.just_looking {
                self.t.done_vars.push(v.to_owned());
            }
        } else if is_count(v) {
            if item.text(left).is_some() {
                self.write_number(left, &t.look, Numeral::Plain);
            }
        } else if let Some(s) = item.text(left) {
            if v == "URL" || v == "DOI" {
                self.address(t, v, s);
            } else {
                self.write_text(&s.replace('\\', ""), &t.look);
            }
        }
    }

    fn citation_number(&mut self, look: &Look) {
        if self.t.just_looking {
            return;
        }
        let Some(n) = self.number_of(self.t.item.index) else { return };
        if self.t.sorting() {
            self.write_text(&format!("{n:020}"), look);
            return;
        }
        if self.t.author_only() && let Some(l) = self.t.trace.last_mut() {
            *l = Trace::Mute;
        }
        let delimiter = self.layout_delimiter().to_owned();
        let range = if self.own_area().collapse == Collapse::CitationNumber { self.term("citation-range-delimiter", "long", Some(0), None) } else { None };
        let mut b = Blob::new(Body::default(), look);
        b.num = Some(Box::new(Num { num: i64::try_from(n).unwrap_or(0), successor: delimiter.clone(), splice: delimiter, range, no_splice: self.t.in_cite_predecessor, ..Num::default() }));
        self.write_blob(b);
    }

    /// A DOI or an address, with the link to it where links are wanted.
    fn address(&mut self, t: &Text, v: &str, s: &str) {
        let mut s = s.to_owned();
        if v == "URL" && t.short {
            if let Some(p) = HOST.as_ref() {
                s = p.replace(&s, "$1").into_owned();
            }
            if s.contains("//www.") {
                s = s.replacen("https://", "", 1).replacen("http://", "", 1);
            }
        }
        let mut look = t.look.clone();
        let resolver = v == "DOI" && look.prefix.ends_with(DOI);
        let how = How { keep_periods: true, ..How::default() };
        if !self.options.links {
            if resolver && !web(&s) {
                s = doi_address(&s);
            }
            self.write(&s, &look, how);
            return;
        }
        let mut before = None;
        if resolver {
            if let Some(rest) = s.strip_prefix("https://doi.org/").or_else(|| s.strip_prefix("http://doi.org/")) {
                s = unescape(rest);
            }
            if !web(&s) {
                before = Some(Blob::text(DOI));
            }
            look.prefix.truncate(look.prefix.len() - DOI.len());
        }
        if v == "DOI" && !web(&s) {
            s = doi_address(&s);
        }
        let mut b = Blob { body: Body::Many(before.into_iter().chain([Blob::text(s)]).collect()), ..Blob::default() };
        b.decor.push(if v == "DOI" { Decor::Doi } else { Decor::Url });
        self.write_in(b, &look);
    }

    /// Titles, and the other fields that have a short form (`getOutputFunction`).
    pub(crate) fn titled(&mut self, t: &Text, v: &str) {
        let item = Rc::clone(&self.t.item);
        let short = if t.short && !v.ends_with("-short") { item.text(&format!("{v}-short")) } else { None };
        let full = item.text(v);
        if short.or(full).is_none() || self.t.suppress_author() && !self.t.just_looking && !self.t.probably_rendered && !self.t.can_substitute.is_empty() {
            return;
        }
        let mut look = t.look.clone();
        let french = self.locales[self.main].lang.starts_with("fr");
        let mut s = short.or(full).unwrap_or_default().to_owned();
        if matches!(v, "title" | "container-title") && matches!(look.case, None | Some(Case::Sentence)) {
            let sentence = look.case.take().is_some();
            if short.is_none() {
                s = match item.split.as_ref().filter(|p| v == "title" && !p[0].is_empty() && !p[2].is_empty()) {
                    Some([main, joint, sub]) if sentence => [&self.cased(Case::Sentence, main), joint, &self.cased(Case::Sentence, sub)].map(String::as_str).concat(),
                    Some([main, joint, sub]) if self.options.capital_subtitles => [main, joint, &self.cased(Case::First, sub)].map(String::as_str).concat(),
                    Some(p) => p.concat(),
                    None if sentence => self.cased(Case::Sentence, &s),
                    None if self.options.capital_subtitles => title::capitals(&s, french, |p| self.cased(Case::First, p)),
                    None => s,
                };
            }
        }
        if look.case == Some(Case::Title) && !self.title_language() {
            look.case = Some(Case::Keep);
        }
        if v == "title" && look.case == Some(Case::Title) && let Some(calm) = case::calm(&s, self.locales[self.main].letters) {
            s = calm;
        }
        if v == "title" && let Some(how) = &t.noise {
            s = self.noise(&s, how == "demote");
        }
        self.write_text(&s, &look);
        // `Second edition., vol. 3`, but `Rev. ed., vol. 3` and the German `2., vol. 3`.
        if v == "edition" && look.suffix == "." && s.ends_with(char::is_alphabetic) && !s.ends_with("ed") && let Some(b) = self.level().last_mut() {
            b.stop = true;
        }
        self.t.probably_rendered = true;
        if self.t.can_block_substitute {
            let mark = self.mark_level();
            self.t.name_kids.push(mark);
        }
    }

    /// `The Origin` as `Origin, The`, or without the word.
    fn noise(&self, s: &str, keep: bool) -> String {
        let words: Vec<&str> = s.split_whitespace().collect();
        let n = words.iter().take_while(|w| self.locale().noise.contains(&w.to_lowercase())).count();
        let (first, rest) = words.split_at(n);
        if keep && n > 0 { format!("{}, {}", rest.join(" "), first.join(" ")) } else { rest.join(" ") }
    }

    fn label(&mut self, l: &Label) {
        let Some(of) = l.term.as_deref() else { return };
        let mut term = match self.t.cite.as_ref().map(|c| c.label.as_str()).filter(|_| of == "locator") {
            Some("sub verbo") => "sub-verbo",
            Some("") | None if of == "locator" => "page",
            Some(label) => label,
            None => of,
        }
        .to_owned();
        let mut plural = l.plural;
        let there = if of == "locator" { self.t.cite.as_ref().is_some_and(|c| !c.locator.is_empty()) } else { self.t.item.text(of).is_some() };
        if plural.is_none() && there {
            let p = self.parsed(of);
            plural = Some(usize::from(p.plural));
            if p.label_form.is_none() && !p.labelled {
                p.label_form.clone_from(&l.form);
            }
            if !p.labelled {
                p.label_decor.clone_from(&l.look.decor);
            }
            p.labelled = true;
            if matches!(of, "locator" | "number" | "page") && let Some(own) = p.label {
                own.clone_into(&mut term);
            }
        }
        let s = self.label_text(l, &term, plural.unwrap_or(0));
        if !s.is_empty() {
            self.t.group().term_intended = true;
            if !s.contains("%s") {
                self.write_text(&s, &l.look);
            }
        }
    }

    fn choose(&mut self, branches: &[Branch]) {
        for b in branches {
            if b.test.as_ref().is_none_or(|(how, tests)| self.all_of(*how, tests)) {
                return self.run(&b.kids);
            }
        }
    }

    fn all_of(&mut self, how: Match, tests: &[Test]) -> bool {
        match how {
            Match::All => tests.iter().all(|t| self.test(t)),
            Match::Any => tests.iter().any(|t| self.test(t)),
            Match::None => !tests.iter().any(|t| self.test(t)),
            Match::Nand => !tests.iter().all(|t| self.test(t)),
        }
    }

    fn test(&mut self, t: &Test) -> bool {
        let item = Rc::clone(&self.t.item);
        let cite = self.t.cite.clone();
        let entry = self.registry.entries.get(item.index);
        let set = |n: Option<i64>| n.is_some_and(|n| n != 0);
        match t {
            Test::Never => false,
            Test::Of(how, tests) => self.all_of(*how, tests),
            Test::Disambiguate => {
                let upto = if self.t.area == Area::Bibliography {
                    entry.map_or(0, |e| e.config.disambiguate)
                } else {
                    self.t.disambiguate_most += 1;
                    self.t.settings.disambiguate
                };
                let yes = self.t.disambiguate_count < upto;
                self.t.disambiguate_count += usize::from(yes);
                yes
            }
            Test::CheckAmbiguity => entry.is_some_and(|e| e.config.disambiguate > 0 && e.cited > 1),
            Test::Numeric(v) => {
                let text = if v == "locator" { cite.as_ref().map(|c| c.locator.as_str()).filter(|l| !l.is_empty()) } else { item.text(v) };
                match text {
                    None => false,
                    Some(_) if is_numeric(v) => self.parsed(v).numeric,
                    Some(s) => v == "title" && s.ends_with(|c: char| c.is_ascii_digit()),
                }
            }
            Test::Uncertain(v) => item.date(v).is_some_and(|d| d.circa),
            Test::Locator(l) => {
                let own = self.parsed("locator").label;
                let label = own.unwrap_or_else(|| cite.as_ref().map(|c| c.label.as_str()).filter(|l| !l.is_empty()).unwrap_or("page"));
                label == l
            }
            Test::Position(p) => {
                let at = cite.map_or(Position::First, |c| c.position);
                self.t.area != Area::Bibliography && if *p == Position::First { at == Position::First } else { at >= *p }
            }
            Test::Near(near) => cite.is_some_and(|c| if *near { c.position >= Position::Subsequent && c.near } else { c.position == Position::Subsequent && !c.near }),
            Test::Type(kinds) => kinds.contains(&item.kind),
            Test::Variable(v) => match (v.as_str(), &cite) {
                ("locator", Some(c)) => !c.locator.is_empty(),
                ("first-reference-note-number", Some(c)) => c.first_note.is_some(),
                ("locator-date", Some(c)) => c.locator_date.is_some(),
                (v, _) if is_name(v) => !item.people(v).is_empty(),
                (v, _) if is_date(v) => item.date(v).is_some_and(|d| !d.is_empty()),
                (v, _) => item.text(v).is_some(),
            },
            Test::Bibliography(yes) => *yes == matches!(self.t.area, Area::Bibliography | Area::BibliographySort),
            Test::YearOnly(v) => item.date(v).is_some_and(|d| !set(d.from[1]) && d.season.is_empty()),
            Test::ToMonth(v) => item.date(v).is_some_and(|d| (set(d.from[1]) || !d.season.is_empty()) && !set(d.from[2])),
            Test::Day(v) => item.date(v).is_some_and(|d| set(d.from[2])),
            Test::Plural(v) => item.people(v).len() > 1,
            Test::Multiple(v) => item.text(v).is_some_and(|s| SEVERAL.as_ref().is_some_and(|p| p.is_match(s))),
            Test::Language { which, bare } => {
                let main = &self.locales[self.main].lang;
                let own = resolve(item.language.as_deref().unwrap_or(main), main);
                which.iter().any(|s| s.best == own.best) || bare.contains(&own.bare)
            }
        }
    }
}
