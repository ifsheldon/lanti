//! Tells apart entries whose shortest cites are the same: by more names, by given names, by a letter
//! after the year, by more words where the style has them (`CSL.Disambiguation`).

use std::rc::Rc;

use crate::engine::{Config, Engine};
use crate::style::GivenRule;

#[derive(Clone, Copy, PartialEq, Eq)]
enum How {
    Names,
    Years,
    Words,
}

/// Which of the two settings a list of entries is written with.
#[derive(Clone, Copy)]
enum Which {
    Base,
    Better,
}

struct Try {
    modes: Vec<How>,
    mode: usize,
    lists: Vec<(Which, Vec<usize>)>,
    base: Config,
    better: Config,
    set: usize,
    name: usize,
    clashes: [usize; 2],
    partners: Vec<usize>,
    others: Vec<usize>,
    names_most: Option<usize>,
    sets_most: Option<usize>,
    givens_most: Option<u8>,
    first: bool,
}

impl Try {
    fn given(&self) -> Option<u8> {
        self.base.givens.get(self.set)?.get(self.name).copied()
    }

    /// One more given name, or one more name; whether there is no more to add.
    fn more(&mut self, add_names: bool) -> bool {
        if self.first {
            self.first = false;
            return false;
        }
        match self.modes.get(self.mode) {
            Some(How::Names) => {}
            Some(How::Words) => {
                self.base.disambiguate += 1;
                self.better.disambiguate += 1;
                return false;
            }
            _ => return false,
        }
        let mut names = true;
        if let Some(most) = self.givens_most
            && let Some(g) = self.base.givens.get_mut(self.set).and_then(|g| g.get_mut(self.name)).filter(|g| **g < most)
        {
            *g += 1;
            names = false;
        }
        let mut sets = self.names_most.is_none();
        if let Some(most) = self.names_most.filter(|_| names) {
            sets = !(add_names && self.name < most);
            if !sets {
                if let Some(n) = self.base.names.get_mut(self.set) {
                    *n += 1;
                }
                self.name += 1;
            }
        }
        if sets && self.sets_most.is_some_and(|m| self.set < m) {
            self.set += 1;
            if let Some(n) = self.base.names.get_mut(self.set) {
                *n = 1;
            }
            self.name = 0;
        }
        self.sets_most.is_none_or(|m| m == self.set) && (!add_names || self.names_most.is_none_or(|m| m == self.name)) && self.givens_most.is_none_or(|m| self.given().is_none_or(|g| g == m))
    }

    fn capture(&mut self, by_cite: bool) {
        if by_cite && !self.base.givens.is_empty() && let Some(g) = self.given() {
            if self.better.givens.len() < self.base.givens.len() {
                self.better.givens.clone_from(&self.base.givens);
            }
            if let Some(b) = self.better.givens.get_mut(self.set) {
                if b.len() <= self.name {
                    b.resize(self.name + 1, 0);
                }
                if let Some(b) = b.get_mut(self.name) {
                    *b = g;
                }
            }
        }
        if let Some(n) = self.base.names.get(self.set) {
            if self.better.names.len() <= self.set {
                self.better.names.resize(self.set + 1, 0);
            }
            if let Some(b) = self.better.names.get_mut(self.set) {
                *b = *n;
            }
        }
    }

    fn put(&mut self, at: usize, which: Which, list: Vec<usize>) {
        match self.lists.get_mut(at) {
            Some(l) => *l = (which, list),
            None => self.lists.push((which, list)),
        }
    }

    fn of(&mut self, which: Which) -> &mut Config {
        match which {
            Which::Base => &mut self.base,
            Which::Better => &mut self.better,
        }
    }
}

impl Engine {
    fn keep(&mut self, index: usize, c: &Config) {
        if let Some(e) = self.registry.entries.get_mut(index) {
            e.config.clone_from(c);
        }
    }

    fn entry_item(&self, index: usize) -> Option<Rc<crate::item::Item>> {
        self.registry.entries.get(index).map(|e| Rc::clone(&e.item))
    }

    /// What is asked for so far, and how many names there could be.
    fn start_try(&mut self, group: usize) -> Option<Try> {
        let ids = self.registry.groups.get(group)?.clone();
        let mut t: Option<Try> = None;
        let mut most: Vec<(String, usize, Option<usize>)> = Vec::new();
        for i in &ids {
            let item = self.entry_item(*i)?;
            let mut asked = t.as_ref().map(|t| t.base.clone());
            self.ambiguous(&item, asked.as_mut(), false);
            let mut base = self.t.settings.clone();
            if let (Some(t), Some(a)) = (&mut t, asked) {
                t.base = a;
            }
            let max = &self.t.names_max;
            most.push((max.iter().map(usize::to_string).collect::<Vec<_>>().join(","), *i, max.first().copied()));
            let e = self.registry.entries.get_mut(*i)?;
            e.config.givens.clone_from(&base.givens);
            let sets = e.config.names.len().checked_sub(1);
            let t = t.get_or_insert_with(|| Try {
                modes: Vec::new(),
                mode: 0,
                lists: Vec::new(),
                base: base.clone(),
                better: base.clone(),
                set: 0,
                name: 0,
                clashes: [1, 0],
                partners: Vec::new(),
                others: Vec::new(),
                names_most: None,
                sets_most: None,
                givens_most: None,
                first: true,
            });
            t.sets_most = sets;
            if base.names.len() < t.base.names.len() {
                t.base = base.clone();
            }
            base.pad();
            for (j, n) in base.names.iter().enumerate() {
                if let Some(own) = t.base.names.get_mut(j).filter(|own| *n > **own) {
                    *own = *n;
                    if let (Some(to), Some(from)) = (t.base.givens.get_mut(j), base.givens.get(j)) {
                        to.clone_from(from);
                    }
                    t.better.names.clone_from(&t.base.names);
                }
            }
            t.base.pad();
            t.better.pad();
            t.better.givens.clone_from(&t.base.givens);
        }
        let mut t = t?;
        let id = |i: usize| self.registry.entries.get(i).map_or("", |e| e.item.id.as_str());
        most.sort_by(|a, b| {
            let (x, y) = (id(a.1), id(b.1));
            // Numbers before the rest: by their size among themselves and as text beside others, 9, 10 and 1a
            // would go round in a circle, and sorting by no order panics.
            let key = |id: &str| id.parse::<u64>().map_or((1, 0), |n| (0, n));
            a.0.cmp(&b.0).then_with(|| key(x).cmp(&key(y))).then_with(|| x.cmp(y))
        });
        t.names_most = most.first().and_then(|m| m.2);
        if ids.len() > 1 {
            t.lists.push((Which::Base, most.iter().map(|m| m.1).collect()));
        }
        for c in [&mut t.base, &mut t.better] {
            c.year_suffix = None;
            c.disambiguate = 0;
        }
        Some(t)
    }

    /// Tells the entries of a group apart as the style does.
    pub(crate) fn tell_apart(&mut self, group: usize) {
        let style = Rc::clone(&self.style);
        let by_cite = style.given_rule == GivenRule::ByCite;
        let mut modes = Vec::new();
        if style.add_names || style.add_given && by_cite {
            modes.push(How::Names);
        }
        if style.add_year_suffix {
            modes.push(How::Years);
        }
        if style.asks_ambiguity {
            modes.push(How::Words);
        }
        if modes.is_empty() {
            return;
        }
        let Some(mut t) = self.start_try(group) else { return };
        t.modes = modes;
        if by_cite && style.add_given {
            t.givens_most = Some(2);
        }
        // Each entry is written once for each it might be mistaken for, and for each name there is to add.
        // Past that nothing comes of it any more: they stay as they are.
        let n = self.registry.groups.get(group).map_or(0, Vec::len);
        let mut left = 50_000 + 2 * n * n + 10 * n * t.names_most.unwrap_or(0);
        while !t.lists.is_empty() {
            t.set = 0;
            t.name = 0;
            t.clashes = [1, 0];
            while let Some((_, list)) = t.lists.first().filter(|l| !l.1.is_empty()) {
                let list = list.clone();
                let Some(l) = left.checked_sub(list.len()) else { return };
                left = l;
                let most = t.more(style.add_names);
                self.scan(&mut t, &list);
                match t.modes.get(t.mode) {
                    Some(How::Names) => self.by_names(&mut t, most, by_cite),
                    Some(How::Years) => self.by_years(&mut t),
                    _ => self.by_words(&mut t, by_cite),
                }
                if most {
                    if t.mode + 1 < t.modes.len() {
                        t.mode += 1;
                    } else {
                        t.put(1, Which::Base, Vec::new());
                    }
                }
            }
            t.lists.remove(0);
        }
    }

    /// Which entries' cites are now the same as the first's.
    fn scan(&mut self, t: &mut Try, list: &[usize]) {
        t.partners.clear();
        t.others.clear();
        let mut first: Option<String> = None;
        for i in list {
            let Some(item) = self.entry_item(*i) else { continue };
            let cite = self.ambiguous(&item, Some(&mut t.base), true);
            match &first {
                Some(f) if *f != cite => t.others.push(*i),
                Some(_) => t.partners.push(*i),
                None => {
                    first = Some(cite);
                    t.partners.push(*i);
                }
            }
        }
        t.clashes = [t.clashes[1], t.partners.len().saturating_sub(1)];
    }

    fn by_names(&mut self, t: &mut Try, most: bool, by_cite: bool) {
        let clashes = t.clashes[1];
        let (partners, others) = (t.partners.clone(), t.others.clone());
        if clashes == 0 {
            t.capture(by_cite);
            if let [one] = others.as_slice() {
                self.keep(*one, &t.better);
            }
            if let Some(p) = partners.first() {
                self.keep(*p, &t.better);
            }
            if others.len() == 1 {
                t.put(0, Which::Better, Vec::new());
            } else {
                t.first |= !others.is_empty();
                t.put(0, Which::Better, others);
            }
        } else if let [one] = others.as_slice() {
            t.capture(by_cite);
            self.keep(*one, &t.better);
            t.put(0, Which::Better, partners);
        } else if clashes < t.clashes[0] {
            t.capture(by_cite);
            t.put(0, Which::Better, partners);
            t.lists.push((Which::Better, others));
        } else if most {
            t.put(0, Which::Better, others);
            t.lists.push((Which::Better, partners.clone()));
            if t.mode + 1 == t.modes.len() {
                for p in partners {
                    self.keep(p, &t.better);
                }
                t.put(0, Which::Better, Vec::new());
            }
        }
    }

    fn by_years(&mut self, t: &mut Try) {
        let Some((which, mut list)) = t.lists.first().cloned() else { return };
        if t.clashes[1] > 0 {
            list.sort_unstable();
            list.sort_by(|a, b| self.by_keys(*a, *b));
            for (n, i) in list.into_iter().enumerate() {
                let c = t.of(which);
                c.year_suffix = Some(n);
                self.keep(i, c);
            }
        }
        t.put(0, Which::Better, Vec::new());
    }

    fn by_words(&mut self, t: &mut Try, by_cite: bool) {
        let done = t.clashes[1] == 0 && t.others.len() < 2;
        let (count, all) = (self.t.disambiguate_count, self.t.disambiguate_most);
        let Some((which, list)) = t.lists.first().cloned() else { return };
        if !done && (t.base.disambiguate == 0 || count != all) {
            t.mode = 0;
            t.base.disambiguate = count;
            t.better.disambiguate = count;
            if count == 0 {
                t.first = true;
                t.base.disambiguate = 1;
            } else {
                self.by_names(t, false, by_cite);
            }
            return;
        }
        let last = done || t.mode + 1 == t.modes.len();
        if !last {
            t.mode = t.modes.len() - 1;
            t.of(which).disambiguate = 1;
        }
        for i in list {
            let c = t.of(which);
            self.keep(i, c);
        }
        if last {
            t.put(0, Which::Better, Vec::new());
        }
    }
}
