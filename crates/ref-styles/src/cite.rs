//! Writes one entry through a layout, citations of several, and the bibliography.

use std::collections::HashMap;
use std::mem::take;
use std::rc::Rc;
use std::sync::LazyLock;

use regex::Regex;

use crate::blob::{Body, Decor, Look};
use crate::chars::{ends_romanesque, space, starts_romanesque};
use crate::engine::{Area, Config, Engine};
use crate::item::{Cite, Item};
use crate::names::NameState;
use crate::punct::{Brackets, adjust, even, settle, single_stops};
use crate::queue::{How, Piece, untagged};
use crate::registry::Keys;
use crate::style::{Area as Laid, Collapse, Error, Mode, Position, SecondField};

/// What of a citation is written.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Part {
    /// All of it: `(Doe 1999)`.
    #[default]
    Whole,
    /// Only the author: `Doe` of `(Doe 1999)`.
    Author,
    /// All but the author.
    NoAuthor,
    /// The author, then the rest: `Doe (1999)`.
    Composite,
}

/// A citation: the items one place in a text names.
#[non_exhaustive]
#[derive(Clone, Default, Debug)]
pub struct Citation {
    /// The items, in the order they are named.
    pub cites: Vec<Cite>,
    /// The number of the note it is in; 0: it stands in the text.
    pub note: usize,
    /// Text before all of it, within its brackets.
    pub prefix: String,
    /// Text after all of it.
    pub suffix: String,
    /// Text between the author and the rest, for [`Part::Composite`].
    pub infix: String,
    /// What of it is written.
    pub part: Part,
    /// The cites stay in the order they are given.
    pub unsorted: bool,
}

impl Citation {
    /// These cites, in the text and not in a note.
    pub fn new(cites: Vec<Cite>) -> Self {
        Self { cites, ..Self::default() }
    }
}

/// A bibliography, and how it is to be laid out.
#[non_exhaustive]
#[derive(Clone, Default, Debug)]
pub struct Bibliography {
    /// Its entries, in the style's order. An item the style writes nothing for has none.
    pub entries: Vec<Entry>,
    /// The widest first field, in characters: how wide a column of numbers has to be.
    pub offset: usize,
    /// Where the first field stands, for a style that has it in a column of its own.
    pub second_field: Option<SecondField>,
    /// An entry's lines after its first are set in.
    pub hanging: bool,
    /// The height of a line, in lines.
    pub line_spacing: f64,
    /// The gap between two entries, in lines.
    pub entry_spacing: f64,
}

/// An item in a bibliography.
#[non_exhaustive]
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Entry {
    /// Which item it is of, by its place in the list given to [`Engine::set_items`].
    pub item: usize,
    /// It as it is written.
    pub text: String,
    /// The style writes nothing for the item. One whose citations are numbers can't leave its number out, and `text` says in
    /// English that there is nothing, as citeproc-js' does.
    pub empty: bool,
}

/// What a cite puts back in the registry when it is done.
pub struct Restore {
    names: Option<Config>,
    /// The settings came from the registry.
    own: bool,
}

/// What stands for a whole citation the style writes nothing for, as in citeproc-js.
const NO_FORM: &str = "[NO_PRINTED_FORM]";

/// The same for one cite, or an entry.
const NOTHING: &str = "[CSL STYLE ERROR: reference with no printed form.]";
static LABEL: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(r"^((?:vrs|sv|subpara|op|subch|add|amend|annot|app|art|bibliog|bk|ch|cl|col|cmt|dec|dept|div|ex|fig|fld|fol|n|hypo|illus|intro|l|no|p|pp|para|pt|pmbl|princ|pub|r|rn|sched|sec|ser|subdiv|subsec|supp|tbl|tit|vol)\.)\s+(.*)").ok()
});

/// What a prefix ends in, but for its tags and closing marks.
fn last_mark(s: &str) -> Option<char> {
    untagged(s).trim_end_matches(['"', '\'', '\u{201d}', '\u{2019}', '\u{bb}', '\u{202f}', '\u{a0}', ' ']).chars().next_back()
}

const fn ending(c: char) -> bool {
    matches!(c, ':' | '.' | ';' | '!' | '?')
}

fn spaced_prefix(s: &str) -> String {
    let gap = last_mark(s).is_some_and(|c| ending(c) || matches!(c, ')' | ']' | ',') || c.is_ascii_digit() || c == '&' || ends_romanesque(c.encode_utf8(&mut [0; 4])));
    let mut out = String::with_capacity(s.len() + 1);
    for c in s.chars().chain(gap.then_some(' ')) {
        if !space(c) {
            out.push(c);
        } else if !out.ends_with(' ') {
            out.push(' ');
        }
    }
    out
}

fn spaced_suffix(s: &str) -> String {
    if starts_romanesque(s) || s.starts_with(['[', '(']) { format!(" {s}") } else { s.to_owned() }
}

impl Engine {
    /// The layout for an entry's language, if the style has one of its own for it, and that language.
    /// `any`: also when it is the style's own language.
    pub(crate) fn layout_for(&self, item: &Item, area: &Laid, any: bool) -> Option<(usize, usize)> {
        if area.layouts.len() < 2 {
            return None;
        }
        let main = &self.locales[self.main].lang;
        let own = crate::locale::resolve(item.language.as_deref()?, main);
        if own.best == *main && !any {
            return None;
        }
        area.layouts.iter().enumerate().find_map(|(i, l)| {
            if !(l.locales.iter().any(|s| s.best == own.best) || l.bare.contains(&own.bare)) {
                return None;
            }
            let lang = &l.locales.first()?.best;
            Some((i, self.locales.iter().position(|l| l.lang == *lang)?))
        })
    }

    pub(crate) fn cite_start(&mut self, item: &Rc<Item>, cite: Option<Rc<Cite>>, request: Option<Config>) -> Restore {
        self.refill();
        let t = &mut self.t;
        t.item = Rc::clone(item);
        t.letters = item.language.as_deref().map(crate::case::Letters::of);
        t.renders = false;
        t.probably_rendered = false;
        t.numbers.clear();
        t.disambiguate_count = 0;
        t.disambiguate_most = 0;
        t.again_ok = !t.plain;
        t.have_collapsed = t.area == Area::Citation && self.style.citation.collapse != Collapse::None;
        t.render_seen = false;
        t.other_column = false;
        let entry = self.registry.entries.get(item.index).map(|e| &e.config);
        let mut own = false;
        t.requested = false;
        t.settings = match (request, entry) {
            (Some(c), _) if !t.overridden => {
                t.requested = true;
                c
            }
            (_, Some(c)) if !t.overridden => {
                own = true;
                t.requested = true;
                c.clone()
            }
            (_, c) => {
                let mut out = Config::default();
                if t.area == Area::Bibliography && let Some(c) = c {
                    if self.style.add_names {
                        out.names.clone_from(&c.names);
                    }
                    if self.style.add_given {
                        t.requested = true;
                        out.givens.clone_from(&c.givens);
                    }
                }
                out
            }
        };
        let first = !t.just_looking && cite.as_ref().is_some_and(|c| c.position == Position::First);
        let names = if t.area != Area::Citation || first { entry.cloned() } else { None };
        t.years_used.clear();
        t.names_max.clear();
        t.done_year_suffix = false;
        t.last_cite_layout = None;
        t.names = NameState::default();
        t.trace.clear();
        t.cite = cite;
        self.t.splice = self.layout_delimiter().to_owned();
        Restore { names, own }
    }

    pub(crate) fn cite_end(&mut self, index: usize, restore: Restore) {
        if let Some(e) = self.registry.entries.get_mut(index) {
            if let Some(c) = restore.names {
                e.config.names = c.names;
                e.config.givens = c.givens;
            } else if restore.own {
                e.config.names.clone_from(&self.t.settings.names);
                e.config.givens.clone_from(&self.t.settings.givens);
            }
        }
        self.t.last_years_used = take(&mut self.t.years_used);
        self.t.requested = false;
        self.t.cite_layouts.push(self.t.last_cite_layout);
    }

    /// Runs an entry through its layout (`CSL.getCite`).
    fn entry(&mut self, item: &Rc<Item>, cite: Option<Rc<Cite>>, request: Option<Config>) {
        let style = Rc::clone(&self.style);
        let (area, citing) = match (self.t.area, &style.bibliography) {
            (Area::Bibliography, Some(b)) => (b, false),
            _ => (&style.citation, true),
        };
        let restore = self.cite_start(item, cite.clone(), request);
        self.t.done_vars.clear();
        if self.t.author_only() {
            self.t.done_vars.push("locator".to_owned());
        }
        self.t.named = false;
        self.t.rendered_name.clear();
        self.open_empty();
        if let Some(p) = cite.as_ref().map(|c| &c.prefix).filter(|p| citing && !p.is_empty()) {
            let mut p = spaced_prefix(p);
            if !self.t.just_looking {
                self.t.brackets.update(&mut p);
            }
            let unseen = last_mark(&p).is_some_and(ending) && p.trim().contains(' ');
            if unseen {
                self.t.term_predecessor = false;
            }
            self.write(&p, &Look::default(), How { unseen, ..How::default() });
        }
        let own = self.layout_for(item, area, false);
        let layout = own.and_then(|(i, _)| area.layouts.get(i)).or_else(|| area.main());
        if let Some((i, lang)) = own {
            self.lang = lang;
            self.t.last_cite_layout = Some(i);
            self.open_empty();
            if let Some(b) = self.t.stack.last_mut() {
                b.locale = Some(lang);
            }
        }
        if let Some(l) = layout {
            self.run(&l.nodes);
            if !citing {
                let suffix = l.look.suffix.clone();
                if let Some(top) = self.t.stack.last_mut() {
                    if style.displays {
                        if let Some(b) = top.kids_mut().and_then(|k| k.last_mut()) {
                            b.suffix = suffix;
                        }
                    } else {
                        top.suffix = suffix;
                    }
                }
            }
            if self.t.other_column {
                self.t.other_column = false;
                self.close();
            }
        }
        if own.is_some() {
            self.close();
            self.lang = self.main;
        }
        if let Some(s) = cite.as_ref().map(|c| &c.suffix).filter(|s| citing && !s.is_empty()) {
            let mut s = spaced_suffix(s);
            if !self.t.just_looking {
                self.t.brackets.update(&mut s);
            }
            self.write_plain(&s);
        }
        self.close();
        self.cite_end(item.index, restore);
    }

    /// The cite an entry has with these settings, to see whether another's is the same; the settings
    /// become what came of them (`getAmbiguousCite`).
    pub(crate) fn ambiguous(&mut self, item: &Rc<Item>, base: Option<&mut Config>, visual: bool) -> String {
        let groups = self.t.groups.clone();
        let was = (self.t.area, self.t.plain, self.t.just_looking);
        let mut cite = Cite { position: Position::Subsequent, near: true, ..Cite::new(item.index) };
        if visual && self.style.given_rule == crate::style::GivenRule::ByCite {
            cite.first_note = self.registry.entries.get(item.index).and_then(|e| e.first_note);
        }
        self.t.area = Area::Citation;
        self.t.plain = true;
        self.t.just_looking = true;
        let request = base.as_ref().map(|b| (**b).clone());
        self.entry(item, Some(Rc::new(cite)), request);
        if let Some(b) = base {
            b.names.clone_from(&self.t.settings.names);
            b.givens.clone_from(&self.t.settings.givens);
        }
        let inside = self.locales[self.main].punct_in_quote;
        for b in &mut self.t.root {
            b.purge();
        }
        adjust(&mut self.t.root, inside);
        let out = self.finish_text();
        (self.t.area, self.t.plain, self.t.just_looking) = was;
        self.t.groups = groups;
        out
    }

    /// What goes between a cite and the one before (`getSpliceDelimiter`).
    fn splice_after(&self, had_locator: bool, was_collapsed: bool, at: usize) -> String {
        let c = &self.style.citation;
        let now = self.t.have_collapsed;
        if let Some(after) = &c.after_collapse_delimiter {
            if had_locator || was_collapsed && !now || !was_collapsed && !now && c.collapse != Collapse::YearSuffix {
                return after.clone();
            }
            return self.layout_delimiter().to_owned();
        }
        if self.t.use_group_delimiter {
            return c.group_delimiter.clone().unwrap_or_default();
        }
        if now && !self.style.info.notes && self.style.mode != Mode::Numeric {
            return ", ".to_owned();
        }
        let before = at.checked_sub(1).and_then(|i| self.t.cite_layouts.get(i).copied().flatten());
        before.and_then(|i| c.layouts.get(i)?.look.delimiter.clone()).filter(|d| !d.is_empty()).unwrap_or_else(|| self.t.splice.clone())
    }

    /// A citation as it is written (`getCitationCluster`); `None` when there is nothing for it, or for its first cite.
    fn cluster(&mut self, cites: &[Rc<Cite>], c: &Citation, part: Part) -> Option<String> {
        let style = Rc::clone(&self.style);
        let said = self.options.citeproc_messages;
        let main = style.citation.main()?;
        if main.nodes.is_empty() {
            return said.then(|| NO_FORM.to_owned());
        }
        let mut nothing = false;
        self.t.area = Area::Citation;
        self.t.brackets = Brackets::new(style.info.notes);
        self.t.last_names = None;
        self.t.last_years_used.clear();
        self.t.cite_layouts.clear();
        self.t.root.clear();
        self.t.groups.clear();
        let mut prefix = main.look.prefix.clone();
        if !c.prefix.is_empty() {
            prefix.push_str(&spaced_prefix(&c.prefix));
        }
        self.t.brackets.update(&mut prefix);
        let mut cites = cites.to_vec();
        if let Some(first) = cites.first_mut().filter(|_| part != Part::Whole) {
            let mut one = (**first).clone();
            one.author_only = part == Part::Author;
            one.suppress_author = part == Part::NoAuthor && !style.info.notes;
            *first = Rc::new(one);
        }
        // How each cite is joined to the one before, and whether it is plain.
        let mut joints: Vec<(String, bool)> = Vec::with_capacity(cites.len());
        let mut plain = false;
        for (at, cite) in cites.iter().enumerate() {
            let Some(item) = self.registry.entries.get(cite.item).map(|e| Rc::clone(&e.item)) else { continue };
            let was_collapsed = self.t.have_collapsed;
            let before = at.checked_sub(1).and_then(|i| cites.get(i));
            self.t.in_cite_predecessor = false;
            if at == 0 {
                self.t.term_predecessor = false;
            }
            self.entry(&item, Some(Rc::clone(cite)), None);
            let mut splice = self.splice_after(before.is_some_and(|b| !b.locator.is_empty()), was_collapsed, at);
            plain |= cite.author_only;
            self.t.plain = plain;
            if let Some(b) = before {
                let marks = [';', '.', ','];
                let starts = b.suffix.is_empty() && cite.prefix.starts_with(marks);
                if starts {
                    splice.clear();
                } else if b.suffix.ends_with(marks) {
                    splice.drain(..splice.find(' ').unwrap_or(splice.len()));
                }
            }
            joints.push((splice, plain));
            if cite.author_only {
                break;
            }
        }
        let own = self.t.cite_layouts.last().copied().flatten().and_then(|i| style.citation.layouts.get(i)).map(|l| l.look.suffix.as_str()).filter(|s| !s.is_empty());
        let mut suffix = own.unwrap_or(&main.look.suffix);
        if suffix.starts_with(ending) {
            suffix = suffix.get(..1).unwrap_or_default();
        }
        let mut suffix = [spaced_suffix(&c.suffix).as_str(), suffix].concat();
        self.t.brackets.update(&mut suffix);
        let mut blobs = take(&mut self.t.root);
        for b in &mut blobs {
            b.purge();
        }
        if !plain {
            if let Some(l) = blobs.last_mut() {
                l.suffix = suffix;
            }
            if let Some(f) = blobs.first_mut() {
                f.prefix = prefix;
            }
        }
        settle(&mut blobs);
        if style.info.notes {
            even(&mut blobs, &mut Vec::new());
        }
        adjust(&mut blobs, self.locales[self.main].punct_in_quote);
        single_stops(&mut blobs);
        let last = blobs.len().saturating_sub(1);
        let mut out: Vec<Piece> = Vec::new();
        let silent = cites.last().is_some_and(|c| c.suppress_author);
        for ((at, b), (splice, plain)) in blobs.into_iter().enumerate().zip(joints) {
            self.t.plain = plain;
            let mut pieces = self.pieces(vec![b], None);
            self.t.plain = false;
            let splice = self.escaped(&splice);
            if pieces.is_empty() && !silent {
                if at == 0 {
                    nothing = true;
                    let end = if last == 0 { main.look.suffix.as_str() } else { "" };
                    pieces.push(Piece::Text([self.escaped(&main.look.prefix).as_str(), NOTHING, &self.escaped(end)].concat()));
                } else if at == last {
                    let end = self.escaped(&main.look.suffix);
                    match out.last_mut() {
                        Some(Piece::Text(t)) => t.push_str(&end),
                        Some(Piece::Num(n)) => n.suffix.push_str(&end),
                        None => {}
                    }
                }
            }
            let mut rest = pieces.into_iter();
            let Some(first) = rest.next() else { continue };
            let mut buffer = vec![first];
            for p in rest {
                buffer.push(match p {
                    Piece::Text(t) => Piece::Text([splice.as_str(), &t].concat()),
                    n @ Piece::Num(_) => n,
                });
            }
            if buffer.len() > 1 && matches!(buffer.first(), Some(Piece::Num(_))) {
                buffer = vec![self.join(buffer, "", None)];
            }
            match buffer.first_mut() {
                Some(Piece::Text(t)) if at > 0 => t.insert_str(0, &splice),
                Some(Piece::Num(b)) => {
                    if let Some(n) = &mut b.num {
                        n.splice = if at > 0 { splice } else { String::new() };
                    }
                }
                _ => {}
            }
            out.append(&mut buffer);
        }
        let mut s = match self.join(out, "", None) {
            Piece::Text(s) => s,
            Piece::Num(_) => String::new(),
        };
        if s.is_empty() || nothing && !said {
            return said.then(|| NO_FORM.to_owned());
        }
        if !cites.first().is_some_and(|c| c.author_only) {
            for d in main.look.decor.iter().filter(|d| !d.normal()) {
                s = self.options.format.decorate(*d, s, &self.locales[self.main].quotes);
            }
        }
        Some(s)
    }

    fn whole(&mut self, cites: &[Rc<Cite>], c: &Citation) -> Option<String> {
        if c.part != Part::Composite {
            return self.cluster(cites, c, c.part);
        }
        let mut author = self.cluster(cites, c, Part::Author);
        let mut infix = String::new();
        if !c.infix.is_empty() {
            self.write_plain(&c.infix);
            infix = self.finish_text();
        }
        let rest = self.cluster(cites, c, Part::NoAuthor);
        if author.is_none() && rest.is_none() {
            return None;
        }
        if infix.starts_with(['.', '!', '?', ':', ',', ';', '\u{2019}', '\'']) && let Some(author) = &mut author {
            author.push_str(&take(&mut infix));
        }
        Some([author.unwrap_or_default(), infix, rest.unwrap_or_default()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" "))
    }

    /// `p. 5` typed as the place in an entry is page 5, `ch. 2|2001-02-03` chapter 2 of that day's.
    fn ready(&self, mut c: Cite) -> Cite {
        if let Some((l, more)) = c.locator.split_once('|') {
            c.locator_date = more.get(..10).filter(|d| d.bytes().enumerate().all(|(i, b)| if i == 4 || i == 7 { b == b'-' } else { b.is_ascii_digit() })).map(crate::dates::parse);
            c.locator = l.to_owned();
        }
        c.locator.truncate(c.locator.trim_end().len());
        let legal = self.registry.entries.get(c.item).is_some_and(|e| matches!(e.item.kind.as_str(), "bill" | "gazette" | "legislation" | "regulation" | "treaty"));
        if !legal
            && matches!(c.label.as_str(), "" | "page")
            && let Some(m) = LABEL.as_ref().and_then(|p| p.captures(&c.locator))
            && let Some(l) = crate::numbers::long_label(m.get(1).map_or("", |m| m.as_str())).filter(|l| self.locale().has(l))
        {
            let rest = m.get(2).map_or("", |m| m.as_str()).to_owned();
            l.clone_into(&mut c.label);
            c.locator = rest;
        }
        c
    }

    /// `2020a, 2020b`, whichever was cited first: cites next to each other that only the letter tells apart,
    /// and that the style's own order leaves as they were. One with words of its own around it stays too.
    fn letters_in_order(&self, mut list: Vec<(Keys, Cite)>) -> Vec<Cite> {
        let of = |c: &Cite| self.registry.entries.get(c.item).and_then(|e| Some(((e.group, &e.config.names, &e.config.givens), e.config.year_suffix?)));
        let alike = |a: &(Keys, Cite), b: &(Keys, Cite)| of(&a.1).zip(of(&b.1)).is_some_and(|(a, b)| a.0 == b.0) && self.compare(&a.0, &b.0, |_| false).is_eq();
        for run in list.chunk_by_mut(alike) {
            let letter = |c: &Cite| of(c).map(|(_, letter)| letter);
            // A letter there twice is from two series: `Smith, Jones & Brown 1986a`, `Smith, Jones, Brown, et al. 1986a`.
            let twice = |i: usize, c: &Cite| run.iter().take(i).any(|(_, b)| b.item != c.item && letter(b) == letter(c));
            if run.iter().enumerate().all(|(i, (_, c))| c.prefix.is_empty() && c.suffix.is_empty() && !twice(i, c)) {
                run.sort_by_key(|(_, c)| letter(c));
            }
        }
        list.into_iter().map(|(_, c)| c).collect()
    }

    /// Puts a citation's cites in the order the style wants.
    fn sorted(&mut self, cites: Vec<Cite>, group: bool) -> Vec<Cite> {
        let style = Rc::clone(&self.style);
        if cites.len() < 2 || style.citation.sort.is_empty() {
            return self.letters_in_order(cites.into_iter().map(|c| (Keys::default(), c)).collect());
        }
        let mut down: Vec<bool> = style.citation.sort.iter().map(|k| k.descending).collect();
        let mut list: Vec<(Keys, Cite)> = cites.into_iter().map(|c| (self.sort_keys(c.item, Area::CitationSort), c)).collect();
        if group {
            down.insert(0, down.first().copied().unwrap_or(false));
            for (keys, c) in &mut list {
                let Some((item, mut config)) = self.registry.entries.get(c.item).map(|e| (Rc::clone(&e.item), e.config.clone())) else { continue };
                self.t.authors_wanted = true;
                self.t.authors = None;
                self.ambiguous(&item, Some(&mut config), false);
                self.t.authors_wanted = false;
                keys.insert(0, self.t.authors.take());
            }
            list.sort_by(|a, b| self.compare(&a.0, &b.0, |i| down.get(i).copied().unwrap_or(false)));
            let mut last: Option<Option<String>> = None;
            let mut key = String::new();
            for (i, (keys, _)) in list.iter_mut().enumerate() {
                let author = keys.first().cloned().flatten();
                if last.as_ref() != Some(&author) {
                    key = keys.get(1).cloned().flatten().unwrap_or_else(|| "undefined".to_owned());
                    last = Some(author);
                }
                if let Some(k) = keys.first_mut() {
                    *k = Some(format!("{key}{i}"));
                }
            }
        }
        list.sort_by(|a, b| self.compare(&a.0, &b.0, |i| down.get(i).copied().unwrap_or(false)));
        if group {
            // The place it was given among the others isn't the style's word.
            for (keys, _) in &mut list {
                keys.remove(0);
            }
        }
        self.letters_in_order(list)
    }

    /// One citation by itself, its cites' positions as they are given (`makeCitationCluster`). Zotero writes
    /// its citations with [`Self::citations`], which has an author's cites together where the style wants it.
    ///
    /// `None` when the style writes nothing for it, or for the first of its cites: that one is better left out of it. A later
    /// one it writes nothing for is passed over.
    ///
    /// # Errors
    ///
    /// [`Error::Endless`], as of all that writes: the style takes more than any needs.
    pub fn alone(&mut self, c: &Citation) -> Result<Option<String>, Error> {
        let cites = c.cites.iter().map(|c| self.ready(c.clone())).collect();
        let cites = if c.unsorted { cites } else { self.sorted(cites, false) };
        let cites: Vec<Rc<Cite>> = cites.into_iter().map(Rc::new).collect();
        let out = self.whole(&cites, c);
        self.within(out)
    }

    /// The citations of a text, in its order: each knows what was cited before it
    /// (`processCitationCluster`). As many come back as were given, each as [`Self::alone`] has it.
    ///
    /// # Errors
    ///
    /// As [`Self::alone`].
    pub fn citations(&mut self, list: &[Citation]) -> Result<Vec<Option<String>>, Error> {
        // This text is another one.
        for i in take(&mut self.registry.noted) {
            if let Some(e) = self.registry.entries.get_mut(i) {
                (e.cited, e.first_note) = Default::default();
            }
        }
        let style = Rc::clone(&self.style);
        let mut all: Vec<Vec<Cite>> = Vec::with_capacity(list.len());
        for c in list {
            let cites = c.cites.iter().map(|c| self.ready(c.clone())).collect();
            all.push(if c.unsorted { cites } else { self.sorted(cites, style.groups_cites) });
        }
        if style.mode == Mode::Position {
            self.place(list, &mut all);
        }
        let out = list.iter().zip(all).map(|(c, cites)| self.whole(&cites.into_iter().map(Rc::new).collect::<Vec<_>>(), c)).collect();
        self.within(out)
    }

    /// Which cites repeat one before: those in the text and those in notes apart.
    fn place(&mut self, list: &[Citation], all: &mut [Vec<Cite>]) {
        let mut touched: Vec<usize> = Vec::new();
        for (cites, c) in all.iter().zip(list) {
            let note = (c.note > 0).then_some(c.note);
            let mut seen: Vec<usize> = Vec::new();
            for c in cites {
                if !seen.contains(&c.item) {
                    seen.push(c.item);
                    if let Some(e) = self.registry.entries.get_mut(c.item) {
                        self.registry.noted.push(c.item);
                        e.cited += 1;
                        e.first_note = e.first_note.or(note);
                    }
                }
            }
        }
        for notes in [false, true] {
            let which: Vec<usize> = list.iter().enumerate().filter(|(_, c)| (c.note > 0) == notes).map(|(i, _)| i).collect();
            let mut first: HashMap<usize, usize> = HashMap::new();
            let mut last: HashMap<usize, usize> = HashMap::new();
            let mut in_note: HashMap<usize, usize> = HashMap::new();
            let mut before: Option<usize> = None;
            let mut two_before: Option<usize> = None;
            for i in which {
                let Some(here) = list.get(i) else { continue };
                let prev = before.and_then(|b| Some((list.get(b)?, all.get(b)?.clone())));
                if prev.as_ref().is_some_and(|(p, _)| here.note > 0 && p.note > here.note) {
                    first.clear();
                    last.clear();
                    in_note.clear();
                }
                let Some(cites) = all.get(i).cloned() else { continue };
                *in_note.entry(here.note).or_default() += cites.len();
                for (k, own) in cites.iter().enumerate() {
                    let id = own.item;
                    let mut c = own.clone();
                    c.first_note = None;
                    c.near = false;
                    if !last.contains_key(&id) && here.part != Part::Author {
                        first.insert(id, here.note);
                        last.insert(id, here.note);
                        c.position = Position::First;
                    } else {
                        let one: Option<&Cite> = if k > 0 {
                            cites.get(k - 1).filter(|p| p.item == id)
                        } else {
                            prev.as_ref().and_then(|(p, them)| {
                                if p.note == here.note {
                                    let end = if p.part == Part::Author { two_before.and_then(|t| all.get(t)?.last()) } else { them.last() };
                                    end.or_else(|| them.last()).filter(|e| e.item == id).and_then(|_| them.first())
                                } else {
                                    them.first().filter(|f| f.item == id && p.note + 1 >= here.note && (p.note == 0 || in_note.get(&p.note) == Some(&1)))
                                }
                            })
                        };
                        c.position = match one {
                            Some(p) if !p.locator.is_empty() && own.locator.is_empty() => Position::Subsequent,
                            Some(p) if p.locator == own.locator && (own.locator.is_empty() || p.label == own.label) => Position::Ibid,
                            Some(_) => Position::IbidWithLocator,
                            None => Position::Subsequent,
                        };
                        if one.is_none_or(|_| c.position == Position::Subsequent) && let std::collections::hash_map::Entry::Vacant(e) = first.entry(id) {
                            e.insert(here.note);
                            c.position = Position::ContainerSubsequent;
                        }
                        if here.part == Part::Author {
                            c.position = Position::First;
                        }
                        c.first_note = first.get(&id).copied().filter(|n| *n != here.note && *n > 0);
                        if let Some(n) = c.first_note && let Some(e) = self.registry.entries.get_mut(id) {
                            e.first_note = Some(n);
                            touched.push(id);
                        }
                    }
                    if here.note > 0 {
                        let far = here.note.saturating_sub(last.get(&id).copied().unwrap_or(0));
                        c.near = c.position != Position::First && far <= self.style.citation.near_note;
                        last.insert(id, here.note);
                    } else {
                        c.near = c.position != Position::First;
                    }
                    if let Some(to) = all.get_mut(i).and_then(|a| a.get_mut(k)) {
                        *to = c;
                    }
                }
                two_before = before;
                before = Some(i);
            }
        }
        if self.style.info.notes && self.style.asks_ambiguity {
            touched.extend(all.iter().flatten().map(|c| c.item));
        }
        let mut groups: Vec<usize> = touched.iter().filter_map(|i| self.registry.entries.get(*i)).map(|e| e.group).collect();
        groups.sort_unstable();
        groups.dedup();
        for g in groups {
            self.tell_apart(g);
        }
    }

    /// The bibliography of all the items (`makeBibliography`); `None` when the style has none.
    ///
    /// # Errors
    ///
    /// As [`Self::alone`].
    pub fn bibliography(&mut self) -> Result<Option<Bibliography>, Error> {
        let out = self.references();
        self.within(out)
    }

    fn references(&mut self) -> Option<Bibliography> {
        let style = Rc::clone(&self.style);
        let area = style.bibliography.as_ref()?;
        let main = area.main()?;
        self.t.area = Area::Bibliography;
        self.t.last_rendered_name = None;
        self.t.root.clear();
        self.t.groups.clear();
        self.t.plain = false;
        self.t.overridden = true;
        let mut look = Look { decor: vec![Decor::Entry], ..Look::default() };
        look.decor.extend_from_slice(&main.look.decor);
        let order = self.registry.order.clone();
        let mut out = Bibliography {
            second_field: area.second_field,
            hanging: area.hanging,
            line_spacing: area.line_spacing,
            entry_spacing: area.entry_spacing,
            ..Bibliography::default()
        };
        // Brackets in brackets are square in a note alone. Many styles open one before one element and
        // close it after another, which the counting would close with a square one: `(accessed 2024]`.
        self.t.brackets = Brackets::default();
        for i in order {
            let Some(item) = self.registry.entries.get(i).map(|e| Rc::clone(&e.item)) else { continue };
            self.open(&look);
            self.t.term_predecessor = false;
            self.entry(&item, None, None);
            self.close();
            if let Some(kids) = self.t.root.first_mut().and_then(|b| b.kids_mut()) {
                let deeper = matches!(kids.first().map(|b| &b.body), Some(Body::Many(k)) if !k.is_empty());
                let to = if deeper { kids.first_mut().and_then(|b| b.kids_mut()).and_then(|k| k.first_mut()) } else { kids.first_mut().filter(|b| !b.is_empty()) };
                if let Some(b) = to {
                    b.prefix.insert_str(0, &main.look.prefix);
                }
            }
            let inside = self.locales[self.main].punct_in_quote;
            for b in &mut self.t.root {
                b.purge();
            }
            settle(&mut self.t.root);
            adjust(&mut self.t.root, inside);
            single_stops(&mut self.t.root);
            let mut s = self.finish_text();
            let empty = s.is_empty();
            if empty && style.mode == Mode::Numeric {
                let n = out.entries.len() + 1;
                s = self.options.format.decorate(Decor::Entry, format!("{n}. {NOTHING}"), &self.locales[self.main].quotes);
            }
            if !s.is_empty() {
                out.entries.push(Entry { item: i, text: s, empty });
            }
        }
        self.t.overridden = false;
        out.offset = self.registry.entries.iter().map(|e| e.offset).max().unwrap_or(0);
        Some(out)
    }
}
