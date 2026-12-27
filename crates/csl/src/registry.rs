//! The entries a style is run over: their order, their numbers, and the keys they are sorted by
//! (`CSL.Registry`, `CSL.getSortKeys`).

use std::cmp::Ordering;
use std::collections::HashMap;
use std::rc::Rc;

use crate::blob::Look;
use crate::engine::{Area, Config, Engine};
use crate::item::Item;
use crate::style::{Key, KeyOf, Mode, Place, Style, Text, What, is_name};

pub type Keys = Vec<Option<String>>;

#[derive(Default)]
pub struct Entry {
    pub item: Rc<Item>,
    /// Its place in the bibliography, from 1.
    pub seq: usize,
    /// How wide its first field is.
    pub offset: usize,
    pub config: Config,
    /// Which of the groups of entries whose shortest cites are the same it is in.
    pub group: usize,
    pub keys: Keys,
    /// How often it is cited.
    pub cited: usize,
    pub first_note: Option<usize>,
}

#[derive(Default)]
pub struct Registry {
    pub entries: Vec<Entry>,
    /// Entries whose shortest cites are the same.
    pub groups: Vec<Vec<usize>>,
    by_cite: HashMap<String, usize>,
    /// The entries in the bibliography's order.
    pub order: Vec<usize>,
}

/// A number as digits that sort as it does (`CSL.Util.padding`).
fn padded(s: &str) -> String {
    let at = s.find(|c: char| c.is_ascii_digit());
    let Some(at) = at else { return s.to_owned() };
    let digits: String = s.get(at..).unwrap_or_default().chars().take_while(char::is_ascii_digit).collect();
    let digits = digits.trim_start_matches('0');
    if s.get(..at).is_some_and(|b| b.ends_with('-')) && !digits.is_empty() {
        let n: u128 = digits.parse().unwrap_or(u128::MAX);
        return 100_000_000_000_000_000_000_u128.saturating_sub(n).to_string();
    }
    format!("{digits:0>20}")
}

impl Engine {
    /// The entries to write, all at once (`updateItems`).
    pub fn set_entries(&mut self, items: Vec<Item>) {
        self.registry = Registry::default();
        self.names = crate::names::NameReg::default();
        for (index, mut item) in items.into_iter().enumerate() {
            item.index = index;
            if self.options.capital_subtitles {
                crate::title::find(&mut item, self.locales[self.main].lang.starts_with("fr"));
            }
            if let Some(short) = item.text("container-title").and_then(|t| self.shorten.as_ref()?(t)) {
                item.set("container-title-short", short);
            }
            let item = Rc::new(item);
            let cite = self.ambiguous(&item, None, false);
            let config = self.t.settings.clone();
            let next = self.registry.groups.len();
            let group = *self.registry.by_cite.entry(cite).or_insert(next);
            if group == next {
                self.registry.groups.push(Vec::new());
            }
            if let Some(g) = self.registry.groups.get_mut(group) {
                g.push(index);
            }
            self.registry.entries.push(Entry { item, seq: index + 1, config, group, ..Entry::default() });
        }
        let n = self.registry.entries.len();
        for i in 0..n {
            let keys = self.sort_keys(i, Area::BibliographySort);
            if let Some(e) = self.registry.entries.get_mut(i) {
                e.keys = keys;
            }
        }
        for g in 0..self.registry.groups.len() {
            self.tell_apart(g);
        }
        let mut order: Vec<usize> = (0..n).collect();
        order.sort_by(|a, b| self.by_keys(*a, *b));
        for (i, at) in order.iter().enumerate() {
            if let Some(e) = self.registry.entries.get_mut(*at) {
                e.seq = i + 1;
            }
        }
        self.registry.order = order;
    }

    /// The order of two entries in the bibliography.
    pub fn by_keys(&self, a: usize, b: usize) -> Ordering {
        let e = &self.registry.entries;
        let (Some(x), Some(y)) = (e.get(a), e.get(b)) else { return a.cmp(&b) };
        let sort = self.style.bibliography.as_ref().map_or(&[][..], |b| &b.sort);
        self.compare(&x.keys, &y.keys, |i| sort.get(i).is_some_and(|k| k.descending)).then(x.seq.cmp(&y.seq))
    }

    /// Compares keys one by one; one without a key goes last.
    pub fn compare(&self, a: &Keys, b: &Keys, down: impl Fn(usize) -> bool) -> Ordering {
        for (i, (x, y)) in a.iter().zip(b).enumerate() {
            let o = match (x, y) {
                (None, None) => Ordering::Equal,
                (None, _) => return Ordering::Greater,
                (_, None) => return Ordering::Less,
                (Some(x), Some(y)) if x == y => Ordering::Equal,
                (Some(x), Some(y)) => self.collator.as_borrowed().compare(x, y),
            };
            if o != Ordering::Equal {
                return if down(i) { o.reverse() } else { o };
            }
        }
        Ordering::Equal
    }

    /// The keys an entry is sorted by.
    pub fn sort_keys(&mut self, index: usize, area: Area) -> Keys {
        let style = Rc::clone(&self.style);
        let of = match area {
            Area::BibliographySort => style.bibliography.as_ref(),
            _ => Some(&style.citation),
        };
        let Some(of) = of.filter(|o| !o.sort.is_empty()) else { return Vec::new() };
        let Some(item) = self.registry.entries.get(index).map(|e| Rc::clone(&e.item)) else { return Vec::new() };
        let was = (self.t.area, self.t.plain);
        self.t.area = area;
        self.t.plain = true;
        self.t.overridden = true;
        let restore = self.cite_start(&item, None, None);
        if let Some(l) = self.layout_for(&item, of, true) {
            self.lang = l.1;
        }
        let mut out = Vec::with_capacity(of.sort.len());
        for k in &of.sort {
            self.t.done_vars.clear();
            self.open_empty();
            let o = k.opts.or(&of.names);
            self.t.et_al_min = o.min.or(self.t.et_al_min);
            self.t.et_al_first = o.first.or(self.t.et_al_first);
            self.t.et_al_last = o.last.or(self.t.et_al_last);
            self.key(k, &item);
            self.t.et_al_min = None;
            self.t.et_al_first = None;
            self.t.et_al_last = None;
            self.close();
            let s = self.finish_text();
            out.push((!s.is_empty()).then(|| s.replace(' ', self.sort_sep()) + self.sort_sep()));
            if k.date && area == Area::CitationSort {
                let n = self.registry.entries.get(index).and_then(|e| e.config.year_suffix).unwrap_or(0);
                out.push(Some(format!("{n:020}")));
            }
        }
        self.lang = self.main;
        self.cite_end(index, restore);
        self.t.overridden = false;
        (self.t.area, self.t.plain) = was;
        out
    }

    fn key(&mut self, k: &Key, item: &Item) {
        let plain = Look::default();
        match &k.of {
            KeyOf::Names(n) => self.names(n),
            KeyOf::Macro(index) => self.call(&crate::style::Call { place: Place::default(), look: plain, index: *index }),
            KeyOf::Title => {
                if item.text("title").is_some() {
                    self.titled(&Text { place: Place::default(), look: plain, what: What::Nothing, short: false, noise: None }, "title");
                }
            }
            KeyOf::Date(d) => self.date_key(&d.variable, &[crate::style::Unit::Year, crate::style::Unit::Month, crate::style::Unit::Day]),
            KeyOf::CitationLabel => {
                let l = self.citation_label();
                self.write_plain(&l);
            }
            KeyOf::CitationNumber => {
                if let Some(n) = self.number_of(item.index) {
                    self.write_plain(&format!("{n:020}"));
                }
            }
            KeyOf::Number(v) => {
                if let Some(s) = item.text(v) {
                    self.write_plain(&padded(s));
                }
            }
            KeyOf::Variable(v) => {
                if let Some(s) = item.text(v) {
                    self.write_plain(s);
                }
            }
        }
    }

    /// The number a style with numbers gives an entry.
    pub fn number_of(&self, index: usize) -> Option<usize> {
        let n = self.registry.entries.get(index)?.seq;
        let down = self.t.area != Area::BibliographySort && numbered_down(&self.style);
        Some(if down { self.registry.entries.len() + 1 - n } else { n })
    }

    /// The label a style makes of names and the year: `Doe99` (`getCitationLabel`).
    pub fn citation_label(&self) -> String {
        let item = &self.t.item;
        if let Some(l) = item.text("citation-label") {
            return l.to_owned();
        }
        let part = |s: &str, n: usize| -> String {
            let mut c = s.chars().take(n);
            c.next().map(|f| f.to_uppercase().chain(c.flat_map(char::to_lowercase)).collect()).unwrap_or_default()
        };
        let mut label = String::new();
        if let Some(people) = item.kinds_of_people().find(|(k, _)| is_name(k)).map(|(_, p)| p) {
            let sizes: &[usize] = match people.len() {
                1 => &[4],
                2 => &[2, 2],
                3 => &[2, 1, 1],
                _ => &[1, 1, 1, 1],
            };
            for (p, n) in people.iter().zip(sizes) {
                let mut name = if p.family.is_empty() { p.literal.as_str() } else { p.family.trim_start_matches(|c: char| matches!(c, ' ' | '\'' | '\u{2019}' | 'a'..='z')) };
                if name.is_empty() {
                    name = &p.family;
                }
                for a in ["a ", "an ", "the "] {
                    if name.get(..a.len()).is_some_and(|s| s.eq_ignore_ascii_case(a)) {
                        name = name.get(a.len()..).unwrap_or_default().trim_start();
                        break;
                    }
                }
                let letters: String = name.chars().filter(|c| crate::chars::romanesque(*c)).collect();
                label.push_str(&part(&letters, *n));
            }
        }
        if label.is_empty() && let Some(t) = item.text("title") {
            let words: String = t.split_whitespace().filter(|w| !self.locale().skipped(w)).collect();
            label = part(&words, 4);
        }
        let year = item.date("issued").and_then(|d| d.from[0]).unwrap_or(0);
        format!("{label}{:02}", year.rem_euclid(100))
    }
}

/// Whether the bibliography is sorted by its own numbers, the last first.
fn numbered_down(style: &Style) -> bool {
    style.bibliography.as_ref().is_some_and(|b| b.sort.iter().any(|k| k.descending && matches!(k.of, KeyOf::CitationNumber)))
}

impl Style {
    /// Cites of one author in a citation stand together, whatever they are sorted by.
    pub fn groups_cites(&self) -> bool {
        !self.note && self.mode == Mode::Plain && (self.citation.collapse != crate::style::Collapse::None || self.citation.group_delimiter.is_some())
    }

    pub fn sorts_cites_by_number(&self) -> bool {
        self.citation.sort.iter().any(|k| matches!(k.of, KeyOf::CitationNumber))
    }
}
