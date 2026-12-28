//! Names: which of a list are written, how much of each, and what joins them
//! (`CSL.NameOutput`, `CSL.Registry.NameReg`).

use std::collections::{HashMap, HashSet};

use crate::blob::{Blob, Body, Decor, Look, Who};
use crate::chars::{self, romanesque, space, starts_romanesque};
use crate::engine::Engine;
use crate::item::Person;
use crate::style::{Demote, GivenRule, Institution, Label, Name, NameOpts, Names, Position};

/// What the names of one cite have come to.
#[derive(Default)]
pub struct NameState {
    /// The variables whose names are written next; a `<substitute>` changes them.
    pub variables: Vec<String>,
    pub base: usize,
    pub offset: usize,
    use_last: Option<bool>,
    first_creator: Option<String>,
}

/// Family names in use, their initials and given names, to tell people of one name apart.
#[derive(Default)]
pub struct NameReg {
    families: HashMap<String, Family>,
}

#[derive(Default)]
struct Family {
    initials: HashMap<String, HashSet<String>>,
}

struct Keys {
    family: String,
    initials: String,
    given: String,
}

/// A person's name as one place writes it.
#[derive(Clone, Default)]
struct Shown {
    p: Person,
    fixed: bool,
    reversed: bool,
    in_full: bool,
    no_initials: bool,
}

/// What stands before the last name, after two names and after more.
#[derive(Clone, Default)]
struct Pair {
    single: Option<Blob>,
    multiple: Option<Blob>,
}

impl Pair {
    fn of(&self, more: bool) -> Option<Blob> {
        if more { self.multiple.clone() } else { self.single.clone() }
    }
}

/// How the names of one `<names>` are written: the settings around it, its own over them.
struct Way<'a> {
    names: &'a Names,
    name: &'a Name,
    opts: NameOpts,
    delimiter: String,
    and: Pair,
    institution_and: Pair,
    ellipsis: Pair,
    et_al: Pair,
    min: usize,
    first: usize,
    last: bool,
    family: Look,
    given: Look,
}

/// One variable's names.
struct List {
    variable: String,
    people: Vec<Person>,
    count: usize,
    /// 0: all are written; 1: `et al.` follows; 2: an ellipsis and the last one.
    cut: u8,
}

/// `et al.` typed as a part of a name: there are more after it.
fn typed(p: &Person) -> bool {
    let rest = p.dropping.strip_prefix("et").map(|r| if r.starts_with("al") { r } else { chars::rest(r) }).and_then(|r| r.strip_prefix("al"));
    rest.is_some_and(|r| r.chars().count() == 1 && !r.starts_with(|c: char| c.is_ascii_lowercase()))
}

fn plain(l: Option<&Look>) -> Look {
    l.map_or_else(Look::default, |l| Look { prefix: String::new(), suffix: String::new(), ..l.clone() })
}

fn no_periods(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        let c = if c == '.' || space(c) { ' ' } else { c };
        if c != ' ' || !out.ends_with(' ') {
            out.push(c);
        }
    }
    out.truncate(out.trim_end().len());
    out
}

/// Whether it ends in what the next part of the name is written right after.
fn joining(b: Option<&Blob>) -> bool {
    match b.map(|b| &b.body) {
        Some(Body::Text(t)) => t.ends_with(['\u{2019}', '\'', '-', ' ']),
        Some(Body::Many(k)) => joining(k.last()),
        None => false,
    }
}

/// How the letters of the name stand: 0 no alphabet's, 1 an East Asian name in one, 2 the rest.
fn script(p: &Person, language: Option<&str>) -> u8 {
    if !p.family.contains(|c| c != '"' && romanesque(c)) {
        return u8::from(starts_romanesque(&p.given));
    }
    if language.and_then(|l| l.get(..2)).is_some_and(|l| l == "ja" || l == "zh") { 1 } else { 2 }
}

impl Engine {
    /// The names a variable of the entry holds.
    fn people(&self, variable: &str) -> Vec<Person> {
        self.t.item.people(variable).to_vec()
    }

    /// `<names>` begins (`NameOutput.init`).
    pub(crate) fn names_start(&mut self, variables: Vec<String>) {
        self.t.name_top = 0;
        self.t.name_kids.clear();
        if self.t.term_predecessor {
            self.t.again_ok = false;
        }
        self.t.names.base += self.t.names.offset;
        self.t.names.offset = 0;
        self.t.rendered_name.clear();
        self.t.named = true;
        self.t.label_blob = None;
        self.t.group().attempt = true;
        self.t.found_names = variables.iter().any(|v| !self.t.item.people(v).is_empty());
        self.t.names.variables = variables;
    }

    /// Other people stand in for those of the names around them (`reinit`).
    pub(crate) fn names_instead(&mut self, variables: Vec<String>) {
        if self.t.substituting() {
            self.t.names.offset = 0;
            if variables.iter().any(|v| !self.t.item.people(v).is_empty()) {
                self.t.set_substitute(false);
            }
            self.t.names.variables = variables;
        }
    }

    /// Joins what there is of the pieces, each in a level of its own (`_join`).
    fn joined(&mut self, parts: impl IntoIterator<Item = Option<Blob>>, delimiter: &str, last: Option<Blob>) -> Option<Blob> {
        let mut parts: Vec<Blob> = parts.into_iter().flatten().filter(|b| !b.is_empty()).collect();
        if parts.is_empty() {
            return None;
        }
        let n = parts.len();
        if n > 1 {
            let plain = if last.is_some() { n - 2 } else { n - 1 };
            for b in parts.iter_mut().take(plain) {
                b.suffix.push_str(delimiter);
            }
            if let Some(l) = last {
                parts.insert(n - 1, l);
            }
        }
        let mut out = self.level_blob(&Look::default());
        for b in parts {
            out.push(Blob::new(Body::Many(vec![b]), &Look::default()));
        }
        Some(out)
    }

    /// An empty piece as it would be opened here, without counting its brackets.
    fn level_blob(&self, look: &Look) -> Blob {
        let mut b = Blob::new(Body::default(), look);
        if let Some(top) = self.t.stack.last() {
            b.alldecor.extend_from_slice(&top.alldecor);
        }
        b
    }

    fn between(&mut self, term: Option<&str>, single: &str, multiple: &str, suffix: &str) -> Pair {
        let Some(b) = term.and_then(|t| self.aside(t, &Look::default())) else { return Pair::default() };
        let with = |p: &str| Some(Blob { prefix: p.to_owned(), suffix: suffix.to_owned(), ..b.clone() });
        Pair { single: with(single), multiple: with(multiple) }
    }

    fn and_term(&mut self, and: Option<&str>) -> Option<String> {
        match and {
            Some("text") => self.term("and", "long", Some(0), None),
            Some("symbol") => Some("&".to_owned()),
            _ => None,
        }
    }

    /// What `and` and its spaces are (the exec of `name` and of `institution`).
    fn and(&mut self, term: Option<&str>, precedes: Option<&str>, delimiter: &str, inverted: bool) -> Pair {
        let Some(term) = term else {
            let b = (!delimiter.is_empty()).then(|| Blob::text(delimiter));
            return Pair { single: b.clone(), multiple: b };
        };
        let (mut single, mut multiple, suffix) = if starts_romanesque(term) { (" ", delimiter, " ") } else { ("", "", "") };
        match precedes {
            Some("always") => single = delimiter,
            Some("never") if !multiple.is_empty() => multiple = " ",
            Some("after-inverted-name") if inverted => {
                if !single.is_empty() {
                    single = delimiter;
                }
                if !multiple.is_empty() {
                    multiple = " ";
                }
            }
            _ => {}
        }
        self.between(Some(term), single, multiple, suffix)
    }

    fn way<'a>(&mut self, names: &'a Names, name: &'a Name) -> Way<'a> {
        let opts = name.opts.or(&self.own_area().names);
        let delimiter = opts.delimiter.clone().unwrap_or_else(|| ", ".to_owned());
        let term = self.and_term(opts.and.as_deref());
        let and = self.and(term.as_deref(), opts.precedes_last.as_deref(), &delimiter, true);
        let institution_and = {
            let own = names.institution.opts.or(&self.own_area().names);
            let d = names.institution.opts.delimiter.as_ref().unwrap_or(&delimiter);
            let its = if own.and.as_deref() == Some("none") { Some(d.clone()) } else { self.and_term(own.and.as_deref()).or(term) };
            self.and(its.as_deref(), own.precedes_last.as_deref(), d, false)
        };
        let last = opts.last.unwrap_or(false);
        let ellipsis = if last {
            let dots = |p: &str| Some(Blob { prefix: p.to_owned(), suffix: " ".to_owned(), ..Blob::text("\u{2026}") });
            Pair { single: dots(" "), multiple: dots(&delimiter) }
        } else {
            Pair::default()
        };
        self.t.et_al_min = self.t.et_al_min.or(opts.min);
        self.t.et_al_first = self.t.et_al_first.or(opts.first);
        self.t.et_al_last = self.t.et_al_last.or(opts.last);
        let et_al = {
            let (look, term) = names.et_al.as_ref().map_or_else(|| (Look::default(), "et-al"), |(l, t)| (l.clone(), t.as_deref().unwrap_or("et-al")));
            let term = self.term(term, "long", Some(0), None).unwrap_or_default();
            let (mut single, mut multiple) = match opts.precedes_et_al.as_deref() {
                Some("always") => (delimiter.as_str(), delimiter.as_str()),
                Some("never") => (" ", " "),
                Some("after-inverted-name") => (delimiter.as_str(), " "),
                _ => (" ", delimiter.as_str()),
            };
            if !starts_romanesque(&term) {
                for p in [&mut single, &mut multiple] {
                    if *p == " " {
                        *p = "";
                    }
                }
            }
            let b = self.aside(&term, &look);
            let with = |p: &str| b.clone().map(|b| Blob { prefix: p.to_owned(), suffix: String::new(), ..b });
            Pair { single: with(single), multiple: with(multiple) }
        };
        let (min, first) = if self.t.later() {
            (opts.later_min.filter(|n| *n > 0).or(opts.min), opts.later_first.filter(|n| *n > 0).or(opts.first))
        } else {
            self.t.names.use_last = self.t.et_al_last.or(Some(last));
            (self.t.et_al_min.filter(|n| *n > 0).or(opts.min), self.t.et_al_first.filter(|n| *n > 0).or(opts.first))
        };
        let (min, first) = (min.unwrap_or(0), first.unwrap_or(usize::MAX));
        if self.t.et_al_min.unwrap_or(0) == 0 {
            self.t.et_al_min = Some(min);
        }
        let last = self.t.names.use_last.unwrap_or(false);
        Way { names, name, opts, delimiter, and, institution_and, ellipsis, et_al, min, first, last, family: plain(names.family.as_ref()), given: plain(names.given.as_ref()) }
    }

    /// Writes the names found for `<names>` (`outputNames`).
    pub(crate) fn names_end(&mut self, names: &Names) {
        let variables = std::mem::take(&mut self.t.names.variables);
        let default;
        let name = match &names.name {
            Some(n) => n,
            None => {
                default = Name { look: Look::default(), opts: NameOpts::default(), suppress_min: 0, suppress_max: 0 };
                &default
            }
        };
        let way = self.way(names, name);
        let most = self.own_area().most_names;
        let mut lists: Vec<List> = Vec::with_capacity(variables.len());
        for v in &variables {
            let mut people = self.people(v);
            if name.suppress_min > 0 && people.len() >= name.suppress_min || name.suppress_max > 0 && people.len() <= name.suppress_max {
                people.clear();
            }
            if !people.is_empty() {
                self.t.names.offset += 1;
            }
            // `Smith, Doe and others` are three at least.
            let count = people.len() + usize::from(people.last().is_some_and(typed));
            if most > 0 && count > 50 && count > most + 2 {
                let last = people.pop();
                people.truncate(most + 1);
                people.extend(last);
            }
            lists.push(List { variable: v.clone(), people, count, cut: 0 });
        }
        for (i, l) in lists.iter().enumerate() {
            self.levels(&way, &l.people, self.t.names.base + i);
        }
        let mut count = 0;
        for (i, l) in lists.iter_mut().enumerate().filter(|(_, l)| !l.people.is_empty()) {
            self.t.names_max.push(l.people.len());
            self.constrain(&way, l, self.t.names.base + i);
            count += l.people.len();
        }
        if way.opts.form.as_deref() == Some("count") && name.opts.form.is_some() {
            if self.t.sorting() || count != 0 {
                self.write_plain(&count.to_string());
                self.t.group().success = true;
            }
            self.names_done();
            return;
        }
        let sorting = self.t.sorting();
        for l in &mut lists {
            l.cut = match l.people.len() < l.count && !sorting {
                true if way.last => 2,
                true => 1,
                false => 0,
            };
        }
        let common = self.common_term(names, &lists);
        let mut rendered = Vec::with_capacity(lists.len());
        for (i, l) in lists.iter_mut().enumerate() {
            rendered.push(if l.people.is_empty() { None } else { self.list(&way, l, self.t.names.base + i) });
        }
        let mut top = self.level_blob(&Look { delimiter: Some(names.look.delimiter.clone().or_else(|| way.opts.names_delimiter.clone()).unwrap_or_default()), ..Look::default() });
        for (l, b) in lists.iter().zip(rendered) {
            if let Some(b) = b {
                let Some(b) = self.joined([Some(b)], "", None) else { continue };
                let b = if sorting { b } else { self.labelled(names, b, common.as_deref().unwrap_or(&l.variable), l.count) };
                top.push(b);
                if common.is_some() {
                    break;
                }
            }
        }
        if !self.t.just_looking && !top.is_empty() {
            self.t.probably_rendered = true;
        }
        top.mark = self.t.mark();
        self.t.name_top = top.mark;
        let forget = self.collapse(&variables, &mut top);
        self.write_in(top, &names.look);
        if self.t.term_predecessor_name {
            self.t.term_predecessor = true;
        }
        if forget {
            self.t.term_predecessor = false;
        }
        self.names_done();
    }

    fn names_done(&mut self) {
        self.t.et_al_first = None;
        self.t.et_al_min = None;
        self.t.et_al_last = None;
    }

    /// The term for people who are both, when they are: `editortranslator`.
    fn common_term(&mut self, names: &Names, lists: &[List]) -> Option<String> {
        let label = names.before.as_ref().or(names.after.as_ref())?;
        if lists.len() < 2 {
            return None;
        }
        let mut v: Vec<&str> = lists.iter().map(|l| l.variable.as_str()).collect();
        v.sort_unstable();
        let term = v.concat();
        self.term(&term, label.form.as_deref().unwrap_or("long"), Some(0), None).filter(|t| !t.is_empty())?;
        let same = |a: &List, b: &List| a.people.is_empty() && b.people.is_empty() || a.cut == b.cut && a.people == b.people;
        lists.windows(2).all(|w| matches!(w, [a, b] if same(a, b))).then_some(term)
    }

    /// A label's words (`castLabel`).
    pub(crate) fn label_text(&mut self, l: &Label, term: &str, plural: usize) -> String {
        let t = self.term(term, l.form.as_deref().unwrap_or("long"), Some(plural), None).unwrap_or_default();
        if self.t.strip_periods > 0 || l.look.decor.contains(&Decor::StripPeriods) { t.replace('.', "") } else { t }
    }

    fn labelled(&mut self, names: &Names, b: Blob, term: &str, count: usize) -> Blob {
        let many = usize::from(count > 1);
        let mut out = self.level_blob(&Look::default());
        if let Some(l) = &names.before {
            let t = self.label_text(l, term, l.plural.unwrap_or(many));
            if let Some(t) = self.aside(&t, &l.look) {
                out.push(t);
            }
            out.push(b);
        } else if let Some(l) = &names.after {
            out.push(b);
            let t = self.label_text(l, term, l.plural.unwrap_or(many));
            self.t.label_blob = self.aside(&t, &l.look);
            if let Some(t) = &self.t.label_blob {
                out.push(t.clone());
            }
        } else {
            return b;
        }
        out
    }

    /// Leaves out names that the cite before had too, or that the cite says to
    /// (`_collapseAuthor`). True: what follows counts as the first again.
    fn collapse(&mut self, variables: &[String], top: &mut Blob) -> bool {
        let Some(kids) = top.kids_mut().filter(|k| !k.is_empty()) else { return false };
        let has = variables.first().filter(|v| !self.t.item.people(v).is_empty());
        if self.t.names.base == 0 && self.t.names.first_creator.is_none() {
            self.t.names.first_creator = has.cloned();
        }
        // Only a citation has either.
        let (collapses, groups) = match self.t.area {
            crate::engine::Area::Citation => {
                let a = &self.style.citation;
                (a.collapse != crate::style::Collapse::None, a.group_delimiter.is_some())
            }
            _ => (false, false),
        };
        if !collapses && !groups || !self.t.authors_wanted && (self.t.just_looking || self.t.plain) {
            return false;
        }
        let last = kids.last().and_then(Blob::kids).cloned().unwrap_or_default();
        let (counting, offset) = (self.t.counting, self.t.offset);
        let pieces = self.pieces(last, None);
        let text = match self.join(pieces, "", None) {
            crate::queue::Piece::Text(t) => t,
            crate::queue::Piece::Num(_) => String::new(),
        };
        self.t.counting = counting;
        self.t.offset = offset;
        if self.t.authors_wanted {
            self.t.authors = Some(text);
            return false;
        }
        if self.t.last_names.as_ref() == Some(&text) {
            if self.t.suppress_author() || collapses {
                kids.pop();
                self.t.name_kids.clear();
            }
            self.t.use_group_delimiter |= groups;
            return false;
        }
        self.t.last_names = Some(text);
        let own = self.t.names.first_creator.as_ref().is_some_and(|f| variables.contains(f)) && self.t.suppress_author() && self.t.item.kind != "legal_case";
        if own {
            kids.pop();
            self.t.name_kids.clear();
        }
        self.t.have_collapsed = false;
        if groups {
            self.t.use_group_delimiter = false;
        }
        own
    }

    /// How much of each given name is written (`_runDisambigNames`).
    fn levels(&mut self, way: &Way<'_>, people: &[Person], pos: usize) {
        let form = way.opts.form.as_deref().unwrap_or("long");
        let initials = way.opts.initialize_with.is_some();
        let by_cite = self.style.given_rule == GivenRule::ByCite;
        for (i, p) in people.iter().enumerate() {
            if p.given.is_empty() && p.family.is_empty() {
                continue;
            }
            let keys = self.keys(p);
            self.register(&keys, i);
            if self.t.settings.givens.len() <= pos {
                self.t.settings.givens.resize(pos + 1, Vec::new());
            }
            let asked = self.given_level(&keys, i, 0, form, initials);
            if self.t.settings.givens[pos].len() <= i {
                self.t.settings.givens[pos].push(asked);
            }
            let mut level = asked;
            if self.t.requested {
                level = self.t.settings.givens[pos].get(i).copied().unwrap_or(asked);
                if level == 1 && by_cite && (!initials || p.given.is_empty()) {
                    level = 2;
                }
                if self.style.add_given && !p.given.is_empty() {
                    level = self.given_level(&keys, i, level, form, initials);
                }
            }
            if !self.t.just_looking && self.t.cite.as_ref().is_some_and(|c| c.position == Position::First) {
                level = level.max(asked);
            }
            if !self.t.sorting()
                && let Some(g) = self.t.settings.givens[pos].get_mut(i)
            {
                *g = level;
            }
        }
    }

    /// Cuts the list to as many names as are written (`_imposeNameConstraints`).
    fn constrain(&mut self, way: &Way<'_>, l: &mut List, pos: usize) {
        let asked = self.t.settings.names.get(pos).copied().filter(|n| self.t.requested && *n > 0);
        let long = l.count >= way.min;
        let mut wanted = if self.t.plain {
            asked.or_else(|| long.then_some(way.first))
        } else {
            let mut w = match asked.filter(|n| *n > way.first) {
                Some(n) => Some(if long { n } else { l.count }),
                None => long.then_some(way.first),
            };
            if way.last {
                let most = way.min.saturating_sub(2);
                w = w.or(self.t.et_al_min).map(|w| w.min(most));
            }
            w
        }
        .or(self.t.et_al_min)
        .unwrap_or(usize::MAX);
        let over = l.count > wanted;
        if wanted > l.count {
            wanted = l.people.len();
        }
        if way.min >= way.first && over {
            let last = l.people.last().cloned();
            l.people.truncate(wanted);
            if way.last {
                l.people.extend(last);
            }
        }
        self.t.settings.set_names(pos, l.people.len());
    }

    /// One variable's names joined (`_renderNames`, `joinPersons`).
    fn list(&mut self, way: &Way<'_>, l: &mut List, pos: usize) -> Option<Blob> {
        let mut out: Vec<Blob> = Vec::with_capacity(l.people.len());
        for (i, p) in l.people.iter().enumerate() {
            if self.t.area == crate::engine::Area::Bibliography {
                self.t.rendered_name.push(p.whole());
            }
            if p.is_person() {
                let mut cut = l.cut;
                let b = self.person(way, p, pos, i, &mut cut);
                l.cut = cut;
                if let Some(b) = b {
                    let mut w = self.level_blob(&way.name.look);
                    w.push(b);
                    out.push(w);
                }
            } else if let Some(b) = self.institution(&way.names.institution, p, &way.delimiter) {
                if typed(p) {
                    l.cut = 1;
                }
                out.push(b);
            }
        }
        out.retain(|b| !b.is_empty());
        let n = out.len();
        let more = n > 2;
        let inverted = |fin: Option<Blob>, out: &[Blob]| {
            let mut fin = fin?;
            if way.opts.precedes_last.as_deref() == Some("after-inverted-name")
                && out.iter().rev().nth(1).and_then(Blob::kids).and_then(|k| k.first()).is_some_and(|b| b.who == Who::Inverted)
            {
                fin.prefix.clone_from(&way.delimiter);
            }
            Some(fin)
        };
        match l.cut {
            1 => {
                let all = self.joined(out.into_iter().map(Some), &way.delimiter, None)?;
                self.open(&Look { delimiter: None, ..way.name.look.clone() });
                self.put(all);
                if let Some(b) = way.et_al.of(n > 1) {
                    self.put(b);
                }
                self.close();
                self.take_last()
            }
            2 => {
                let fin = (n > 1).then(|| inverted(way.ellipsis.of(more), &out)).flatten();
                self.joined(out.into_iter().map(Some), &way.delimiter, fin)
            }
            _ if self.t.sorting() => self.joined(out.into_iter().map(Some), &way.delimiter, None),
            _ => {
                let pair = if out.last().is_some_and(|b| b.who == Who::Institution) { &way.institution_and } else { &way.and };
                let fin = (n > 1).then(|| inverted(pair.of(more), &out)).flatten();
                self.joined(out.into_iter().map(Some), &way.delimiter, fin)
            }
        }
    }

    /// What of the name is written here, and in which order (`getName`). In sorting and in telling
    /// names apart the language's own rules hold; in the text only those that go by the letters.
    fn shown(&self, p: &Person, own: bool) -> Shown {
        let language = self.t.item.language.as_deref();
        let mut out = Shown { p: p.clone(), ..Shown::default() };
        out.fixed = script(p, language) == 0 || matches!(language, Some("vi" | "hu"));
        if own && let Some(l) = language {
            let spec = crate::locale::resolve(l, &self.locales[self.main].lang);
            let rules = self.locales.iter().find(|x| x.lang == spec.best).unwrap_or(&self.locales[self.main]);
            let bare = l.split('-').next().unwrap_or_default();
            let has = |v: &[String]| v.iter().any(|x| x == bare);
            out.reversed = has(&rules.reverse_order);
            out.fixed = has(&rules.static_order) && !out.reversed;
            out.in_full = has(&rules.never_short);
            out.no_initials = out.fixed;
        }
        if !out.p.literal.is_empty() {
            out.p.family.clear();
            out.p.given.clear();
        }
        let quoted = out.p.family.strip_prefix('"').and_then(|f| f.strip_suffix('"')).map(str::to_owned);
        if let Some(q) = quoted {
            out.p.family = q;
        }
        out
    }

    fn piece(&mut self, s: &str, look: &Look) -> Option<Blob> {
        if s.is_empty() {
            return None;
        }
        if self.t.strip_periods > 0 || look.decor.contains(&Decor::StripPeriods) {
            return self.aside(&s.replace('.', ""), look);
        }
        self.aside(s, look)
    }

    /// One person's name (`_renderOnePersonalName`).
    fn person(&mut self, way: &Way<'_>, p: &Person, pos: usize, i: usize, cut: &mut u8) -> Option<Blob> {
        let sorting = self.t.sorting();
        let s = self.shown(p, sorting);
        let p = &s.p;
        let bare = |s: &str| if sorting { s.replacen(['\'', '\u{2019}'], "", 1) } else { s.to_owned() };
        let mut dropping = if typed(p) {
            // Where a list too long has its last name after an ellipsis, citeproc-js puts this one there. It isn't
            // the last.
            *cut = 1;
            None
        } else {
            self.piece(&bare(&p.dropping), &way.given)
        };
        let mut family = self.piece(&p.family, &way.family);
        let particle = self.piece(&bare(&p.non_dropping), &way.family);
        let (given, level) = self.given(way, &s, pos, i);
        let mut suffix = self.suffix(way, &p.suffix);
        if level == 0 {
            dropping = None;
            suffix = None;
        }
        let mut sep = way.opts.sort_separator.clone().unwrap_or_default();
        let romanesque = script(p, self.t.item.language.as_deref());
        let hyphenated = joining(particle.as_ref());
        let nb = if self.locales[self.main].lang.get(..2).is_some_and(|l| matches!(l, "fr" | "ru" | "cs")) { "\u{a0}" } else { " " };
        let affix = |b: &mut Option<Blob>, l: Option<&Look>| {
            if let (Some(b), Some(l)) = (b, l) {
                b.prefix.clone_from(&l.prefix);
                b.suffix.clone_from(&l.suffix);
            }
        };
        let (family_look, given_look) = (way.names.family.as_ref(), way.names.given.as_ref());
        let order = way.opts.sort_order.as_deref();
        let mut out = if romanesque == 0 {
            self.joined([particle, family, given], "", None)
        } else if romanesque == 1 || s.fixed {
            let first = self.joined([particle, family], nb, None);
            self.joined([first, given], " ", None)
        } else if s.reversed {
            let last = self.joined([particle, family], nb, None);
            self.joined([given, last], " ", None)
        } else if sorting {
            let sort_sep = self.sort_sep();
            let whole = if self.style.demote == Demote::Never {
                let first = self.joined([particle, family], nb, None);
                let first = self.joined([first, dropping], " ", None);
                self.joined([first, given], sort_sep, None)
            } else {
                let second = self.joined([given, dropping, particle], " ", None);
                self.joined([family, second], sort_sep, None)
            };
            self.joined([whole, suffix], " ", None)
        } else if order == Some("all") || order == Some("first") && i == 0 {
            if matches!(p.given.as_str(), "Lord" | "Lady") {
                ", ".clone_into(&mut sep);
            }
            let mut second = self.joined([given, dropping], " ", None);
            let mut first = if self.style.demote == Demote::DisplayAndSort {
                second = self.joined([second, particle], " ", None);
                family
            } else {
                self.joined([particle, family], if hyphenated { "" } else { nb }, None)
            };
            affix(&mut second, given_look);
            affix(&mut first, family_look);
            let whole = self.joined([first, second], &sep, None);
            let mut b = self.joined([whole, suffix], &sep, None);
            if let Some(b) = &mut b {
                b.who = Who::Inverted;
            }
            b
        } else {
            if !p.dropping.is_empty() && !p.family.is_empty() && p.non_dropping.is_empty() && p.dropping.ends_with(['\'', '\u{2bc}', '\u{2019}', '-']) && !matches!(p.dropping.strip_suffix(['\'', '\u{2bc}', '\u{2019}', '-']), Some("de")) {
                family = self.joined([dropping.take(), family], "", None);
            }
            let last = if hyphenated {
                let last = self.joined([particle, family], "", None);
                self.joined([dropping, last], nb, None)
            } else {
                self.joined([dropping, particle, family], nb, None)
            };
            let mut last = self.joined([last, suffix], if p.comma_suffix { ", " } else { " " }, None);
            affix(&mut last, family_look);
            let mut given = given;
            affix(&mut given, given_look);
            let tight = level == 1 && way.opts.initialize_with.as_ref().is_some_and(|w| w.contains(['\u{a0}', '\u{feff}']));
            self.joined([given, last], if tight { nb } else { " " }, None)
        };
        self.t.group().success = true;
        self.t.set_substitute(false);
        self.t.term_predecessor = true;
        let mark = self.t.mark();
        self.t.name_kids.push(mark);
        if let Some(b) = &mut out {
            b.mark = mark;
        }
        out
    }

    /// The given name, and how much of it is written.
    fn given(&mut self, way: &Way<'_>, s: &Shown, pos: usize, i: usize) -> (Option<Blob>, u8) {
        let with = way.opts.initialize_with.as_deref();
        let mut initials = with.is_some() && !s.no_initials;
        let level = if s.in_full {
            2
        } else {
            let own = if way.opts.form.as_deref().unwrap_or("long") != "long" { 0 } else if initials { 1 } else { 2 };
            self.t.settings.givens.get(pos).and_then(|g| g.get(i)).map_or(own, |g| own.max(*g))
        };
        initials |= self.style.given_rule.initials();
        let text = match level {
            0 => return (None, 0),
            1 if initials && !s.p.family.is_empty() => self.initials(&s.p.given, with.unwrap_or_default(), way.opts.no_initialize),
            _ => s.p.given.clone(),
        };
        (self.piece(&text, &way.given), level)
    }

    fn suffix(&mut self, way: &Way<'_>, s: &str) -> Option<Blob> {
        if s.is_empty() {
            return None;
        }
        let s = way.opts.initialize_with.as_ref().map_or_else(|| s.to_owned(), |w| self.initials(s, w, true));
        let s = if self.t.strip_periods > 0 || way.family.decor.contains(&Decor::StripPeriods) { s.replace('.', "") } else { s };
        // The period goes after it, to meet the punctuation that follows.
        let (s, dot) = s.strip_suffix('.').map_or((s.as_str(), ""), |r| (r, "."));
        let mut b = self.aside(s, &Look::default())?;
        b.suffix.insert_str(0, dot);
        Some(b)
    }

    /// An organisation's name (`_renderInstitutionName`). `A | B` is one part of another.
    fn institution(&mut self, way: &Institution, p: &Person, delimiter: &str) -> Option<Blob> {
        let s = self.shown(p, self.t.sorting());
        let whole = if s.p.literal.is_empty() { &s.p.family } else { &s.p.literal };
        let parts = || {
            let all: Vec<String> = whole.split('|').map(|x| chars::trim(x).to_owned()).collect();
            let mut out = trimmed(way, &all);
            if way.reverse {
                out.reverse();
            }
            out
        };
        let long = parts();
        let separator = way.separator.as_deref().unwrap_or(delimiter);
        let mut out = match way.parts.as_deref() {
            Some("short") => {
                let b = self.institution_part(&long, &way.short, separator);
                self.joined([b], " ", None)
            }
            // Without a list of short names the short one is the same, and is left out.
            Some("short-long" | "long-short") => {
                let look = way.long_with_short.as_ref().unwrap_or(&way.long);
                let b = self.institution_part(&long, look, separator);
                self.joined([b], " ", None)
            }
            _ => {
                let look = way.long_with_short.as_ref().unwrap_or(&way.long);
                let b = self.institution_part(&long, look, separator);
                self.joined([b], " ", None)
            }
        };
        let mark = self.t.mark();
        self.t.name_kids.push(mark);
        if let Some(b) = &mut out {
            b.who = Who::Institution;
            b.mark = mark;
        }
        out
    }

    fn institution_part(&mut self, parts: &[String], look: &Look, separator: &str) -> Option<Blob> {
        let mut out = Vec::with_capacity(parts.len());
        for p in parts.iter().filter(|p| !p.is_empty()) {
            self.t.group().success = true;
            self.t.set_substitute(false);
            out.push(self.piece(p, look));
        }
        self.joined(out, separator, None)
    }

    fn keys(&self, p: &Person) -> Keys {
        let s = self.shown(p, true);
        let mut family = no_periods(&s.p.family);
        if self.style.demote == Demote::Never && !s.p.non_dropping.is_empty() && !s.p.family.is_empty() {
            family = format!("{family} {}", s.p.non_dropping);
        }
        let mut given = no_periods(&s.p.given);
        // "John, jr" is told apart by "John", and so is "John van".
        let from = given.rfind(',').map_or(0, |i| i + 1);
        if let Some((first, last)) = given.split_at_checked(from).and_then(|(_, r)| r.split_once(' '))
            && !last.is_empty()
            && last.to_lowercase() == last
        {
            given.truncate(from + first.len());
            given.truncate(given.trim_end_matches([',', '!']).len());
        }
        let initials = self.initials(&given, "%s", false);
        if self.style.given_rule == GivenRule::ByCite {
            family.insert_str(0, &self.t.item.index.to_string());
        }
        Keys { family, initials, given }
    }

    fn register(&mut self, k: &Keys, pos: usize) {
        if pos != 0 && matches!(self.style.given_rule, GivenRule::PrimaryName | GivenRule::PrimaryNameInitials) || k.family.is_empty() {
            return;
        }
        if !self.names.families.contains_key(&k.family) {
            self.names.families.insert(k.family.clone(), Family::default());
        }
        let Some(f) = self.names.families.get_mut(&k.family).filter(|_| !k.initials.is_empty()) else { return };
        if !f.initials.contains_key(&k.initials) {
            f.initials.insert(k.initials.clone(), HashSet::new());
        }
        if let Some(i) = f.initials.get_mut(&k.initials).filter(|i| !k.given.is_empty() && !i.contains(&k.given)) {
            i.insert(k.given.clone());
        }
    }

    /// How much of the given name tells this person from the others (`evalname`).
    fn given_level(&self, k: &Keys, pos: usize, base: u8, form: &str, initials: bool) -> u8 {
        let mut level = if form == "short" {
            0
        } else if initials {
            1
        } else {
            2
        };
        let rule = self.style.given_rule;
        let Some((all, same)) = self.names.families.get(&k.family).and_then(|f| Some((f.initials.len(), f.initials.get(&k.initials)?.len()))) else {
            // `Smith, .` has nothing to add. What was asked for is said to be done, or telling two such
            // apart would ask for it again for ever, as citeproc-js does.
            return if rule == GivenRule::ByCite { level.max(base) } else { level };
        };
        if rule == GivenRule::ByCite && level <= base {
            return base;
        }
        if !self.style.add_given || pos > 0 && matches!(rule, GivenRule::PrimaryName | GivenRule::PrimaryNameInitials) {
            return level;
        }
        // An entry that is only being put in its group goes by the last name alone.
        if self.registry.entries.len() <= self.t.item.index {
            return level;
        }
        if rule.initials() {
            level = u8::from(all > 1);
        } else {
            if all > 1 {
                level = 1;
            }
            if same > 1 || all > 1 && !initials {
                level = 2;
            }
        }
        level
    }

    /// Given names as initials, or only their abbreviations evened out (`initializeWith`).
    pub(crate) fn initials(&self, name: &str, with: &str, only_even: bool) -> String {
        if name.is_empty() {
            return String::new();
        }
        if matches!(name, "Lord" | "Lady") || !starts_romanesque(untag(name)) && !with.contains("%s") {
            return name.to_owned();
        }
        let hyphens = if self.style.keep_hyphen { name.to_owned() } else { name.replace('-', " ") };
        let (mut strings, mut tags) = split(&even(&hyphens));
        if tags.is_empty()
            && let Some(only) = strings.first_mut()
        {
            let tail = only.rsplit('.').next().unwrap_or_default();
            let mut c = tail.chars();
            if let (Some(x), None) = (c.next(), c.next())
                && x.to_lowercase().next() != Some(x)
            {
                only.push('.');
            }
        }
        let text = if only_even { normalised(&mut strings, &mut tags, with) } else { self.initialised(&mut strings, &mut tags, with) };
        let mut out = String::with_capacity(text.len());
        let text = if name.starts_with(space) { text.as_str() } else { text.trim_start_matches(' ') };
        // Hyphens lose the spaces around them, and spaces that follow one another are one.
        for c in text.trim_end_matches(|c| matches!(c, '\t'..='\r' | ' ' | '\u{feff}' | '\u{a0}')).chars() {
            match c {
                '-' => {
                    out.truncate(out.trim_end_matches(space).len());
                    out.push('-');
                }
                '\t'..='\r' | ' ' if out.ends_with([' ', '-']) => {}
                '\t'..='\r' | ' ' => out.push(' '),
                c if space(c) && out.ends_with('-') => {}
                c => out.push(c),
            }
        }
        if out.contains('\u{2013}') {
            let mut back = String::with_capacity(out.len());
            let mut c = out.chars().peekable();
            while let Some(x) = c.next() {
                back.push(if x == '\u{2013}' && c.peek().is_some_and(char::is_ascii_lowercase) { '-' } else { x });
            }
            return back;
        }
        out
    }

    fn initialised(&self, strings: &mut [String], tags: &mut [String], with: &str) -> String {
        let letters = self.locales[self.lang].letters;
        let n = strings.len();
        let mut end = String::new();
        for i in 0..n {
            let Some(s) = strings.get_mut(i).filter(|s| !s.is_empty()) else { continue };
            let mut c = s.chars();
            let first = c.next().unwrap_or_default();
            let found = if initial(first) {
                let rest: &str = c.as_str();
                let end = rest.find(|c| !in_word(c)).unwrap_or(rest.len());
                let (word, after) = rest.split_at_checked(end).unwrap_or((rest, ""));
                Some((word.to_owned(), after.starts_with('.')))
            } else if !starts_romanesque(s) && chars::len(s) > 1 && with.contains("%s") {
                Some((c.as_str().to_owned(), false))
            } else {
                None
            };
            let dotted = found.as_ref().is_some_and(|f| f.1);
            let upper = first.to_uppercase().next() == Some(first);
            if let Some((word, dot)) = found.filter(|_| upper) {
                let short = if dot && !word.is_empty() {
                    format!("{first}{word}")
                } else {
                    let caps: String = word.chars().take_while(|c| c.to_uppercase().next() == Some(*c)).collect();
                    let extra = if caps.len() < word.len() { letters.lower(&caps) } else { String::new() };
                    format!("{first}{extra}")
                };
                *s = if with.contains("%s") { with.replacen("%s", &short, 1) } else { short };
                if with.contains("%s") {
                    continue;
                }
                match tags.get_mut(i) {
                    Some(t) if t.contains('-') => *t = [merged(&t.replacen('-', "", 1), with).as_str(), "-"].concat(),
                    Some(t) => *t = merged(t, with),
                    None => end.push_str(with),
                }
            } else if s.contains(romanesque) && !dotted {
                s.insert(0, ' ');
            }
        }
        let mut out = interleaved(strings, tags);
        out.push_str(&end);
        out
    }

    /// What stands between the parts of a sort key, whichever of the two comes before letters.
    pub(crate) const fn sort_sep(&self) -> &'static str {
        "|"
    }
}

fn trimmed(way: &Institution, all: &[String]) -> Vec<String> {
    if way.use_first == 0 && way.use_last == 0 {
        return all.to_vec();
    }
    let mut out = Vec::new();
    let mut skip = way.stop_first;
    if way.use_first > 0 {
        let kept = all.len().saturating_sub(way.stop_last);
        out.extend(all.iter().take(kept.min(way.use_first)).cloned());
        skip = way.use_first;
    }
    if way.use_last > 0 {
        let rest = all.get(skip..).unwrap_or_default();
        out.extend(rest.iter().skip(rest.len().saturating_sub(way.use_last)).cloned());
    }
    out
}

/// Without the tags it begins with.
fn untag(mut s: &str) -> &str {
    while let Some((tag, rest)) = s.strip_prefix('<').and_then(|r| r.split_once('>')) {
        if tag.is_empty() {
            break;
        }
        s = rest;
    }
    s
}

/// `NAME_INITIAL_REGEXP`'s first character.
fn initial(c: char) -> bool {
    matches!(c, 'A'..='Z' | '\u{e01}'..='\u{e5b}' | '\u{c0}'..='\u{17f}' | '\u{400}'..='\u{42f}' | '\u{590}'..='\u{5d4}' | '\u{5d6}'..='\u{5ff}' | '\u{600}'..='\u{6ff}'
        | '\u{370}' | '\u{372}' | '\u{376}' | '\u{386}' | '\u{388}'..='\u{3ab}' | '\u{3e2}' | '\u{3e4}' | '\u{3e6}' | '\u{3e8}' | '\u{3ea}' | '\u{3ec}' | '\u{3ee}' | '\u{3f4}' | '\u{3f7}' | '\u{3fd}'..='\u{3ff}')
}

/// And its second's.
fn in_word(c: char) -> bool {
    matches!(c, 'a'..='z' | 'A'..='Z' | '\u{e01}'..='\u{e5b}' | '\u{c0}'..='\u{17f}' | '\u{400}'..='\u{52f}' | '\u{600}'..='\u{6ff}' | '\u{370}'..='\u{3ff}' | '\u{1f00}'..='\u{1fff}')
}

/// Hyphens without spaces, one space between words and after a period; a hyphen before a small
/// letter is a dash, so that the name isn't taken apart there.
fn even(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if space(c) {
            while chars.next_if(|c| space(*c)).is_some() {}
            if chars.peek() != Some(&'-') && !out.ends_with(['-', '\u{2013}']) {
                out.push(' ');
            }
        } else if c == '-' {
            while chars.next_if(|c| space(*c)).is_some() {}
            out.push(if chars.peek().is_some_and(char::is_ascii_lowercase) { '\u{2013}' } else { '-' });
        } else {
            out.push(c);
            if c == '.' && chars.peek().is_some_and(|n| *n != ' ' && !space(*n)) {
                out.push(' ');
            }
        }
    }
    out
}

/// The words of a name, and what stands between them (`nameDoppel`).
fn split(s: &str) -> (Vec<String>, Vec<String>) {
    let mut words = vec![String::new()];
    let mut tags = Vec::new();
    let mut rest = s;
    let gap = |c: char| c == '-' || space(c);
    while let Some(c) = rest.chars().next() {
        let after = rest.trim_start_matches(gap);
        let tag = after.strip_prefix('<').and_then(|t| {
            let t = t.trim_start_matches('/');
            ["i", "sc", "b", "sub", "sup"].iter().find_map(|n| t.strip_prefix(n)?.strip_prefix('>'))
        });
        let end = match tag {
            Some(t) => t.trim_start_matches(gap),
            None if after.len() < rest.len() => after,
            None => {
                if let Some(w) = words.last_mut() {
                    w.push(c);
                }
                rest = chars::rest(rest);
                continue;
            }
        };
        tags.push(rest.get(..rest.len() - end.len()).unwrap_or_default().to_owned());
        words.push(String::new());
        rest = end;
    }
    (words, tags)
}

fn interleaved(strings: &[String], tags: &[String]) -> String {
    let mut out = String::new();
    for (i, s) in strings.iter().enumerate() {
        out.push_str(s);
        out.extend(tags.get(i).map(String::as_str));
    }
    out
}

/// The tags in a gap, with a hyphen next to them.
fn only_tags(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(at) = rest.find('<') {
        let (before, from) = rest.split_at_checked(at).unwrap_or((rest, ""));
        let Some((tag, after)) = from.split_once('>') else { break };
        out.push_str(before.get(before.trim_end_matches('-').len()..).unwrap_or_default());
        out.push_str(tag);
        out.push('>');
        let end = after.trim_start_matches('-');
        out.push_str(after.get(..after.len() - end.len()).unwrap_or_default());
        rest = end;
    }
    out
}

/// What follows an initial goes before the tags after it, its space after them.
fn merged(gap: &str, with: &str) -> String {
    let tags = only_tags(gap);
    if tags.is_empty() {
        return with.to_owned();
    }
    let kept = with.trim_end_matches(space);
    format!("{kept}{tags}{}", with.get(kept.len()..).unwrap_or_default())
}

/// Abbreviations end as the style says, and names stay whole (`doNormalize`).
fn normalised(strings: &mut [String], tags: &mut [String], with: &str) -> String {
    let short: Vec<bool> = strings
        .iter_mut()
        .map(|s| {
            let bare = untag(s);
            if chars::len(bare) > 1 && bare.ends_with('.') {
                s.pop();
                true
            } else {
                chars::len(s) == 1 && s.to_uppercase() == *s
            }
        })
        .collect();
    let n = strings.len();
    let only = |s: &str| if s.contains('<') { only_tags(s).replace('-', "") } else { s.to_owned() };
    for i in 0..n {
        if !short.get(i).copied().unwrap_or(false) {
            continue;
        }
        if i + 1 < n {
            let next_short = short.get(i + 1).copied().unwrap_or(false);
            let long = strings.get(i + 1).is_some_and(|s| chars::len(s) > 1);
            if let Some(t) = tags.get_mut(i) {
                *t = only(t);
                if !next_short {
                    t.push(' ');
                }
                *t = if long { format!("{}{t}", with.strip_suffix('\u{feff}').unwrap_or(with)) } else { merged(t, with) };
            }
        } else if let Some(s) = strings.get_mut(i) {
            s.push_str(with);
        }
    }
    interleaved(strings, tags)
}
