//! Identifiers: DOIs, arXiv ids and ISBNs, read from what people type or paste (an id, a
//! prefixed id, a URL) and from a BibTeX entry's fields, in one normal form each so that two
//! spellings of one paper compare equal (spec 7.2).

use ref_formats::bibtex::{Entry, Value};
use ref_formats::ids::{clean_doi, clean_isbn, to_isbn13};
use ref_formats::text::percent_decode;
use regex::Regex;
use std::sync::OnceLock;

/// An identifier the resolver takes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Identifier {
    /// `10.1038/nature14539`, as written (DOIs compare without case: [`doi_key`]).
    Doi(String),
    /// `1706.03762`, `1706.03762v5`, `hep-th/9901001`.
    Arxiv(String),
    /// Digits only (and a final `X` for ISBN-10), as given.
    Isbn(String),
}

impl Identifier {
    /// `doi`, `arxiv` or `isbn`: the resolver's and the fake's name for the kind.
    pub fn kind(&self) -> &'static str {
        match self {
            Identifier::Doi(_) => "doi",
            Identifier::Arxiv(_) => "arxiv",
            Identifier::Isbn(_) => "isbn",
        }
    }

    pub fn value(&self) -> &str {
        match self {
            Identifier::Doi(s) | Identifier::Arxiv(s) | Identifier::Isbn(s) => s,
        }
    }

    /// One identifier typed or pasted: a DOI (`10.…/…`, `doi:…`, a doi.org URL), an arXiv id
    /// (`1706.03762v5`, `arXiv:…`, an arxiv.org abs or pdf URL) or an ISBN (`ISBN …`, or ten or
    /// thirteen digits with a valid check digit).
    pub fn parse(s: &str) -> Option<Identifier> {
        if let Some(d) = parse_doi(s) {
            // arXiv's own DOIs name an arXiv paper: the arXiv route also fetches its PDF.
            return Some(match arxiv_of_doi(&d) {
                Some(a) => Identifier::Arxiv(a),
                None => Identifier::Doi(d),
            });
        }
        if let Some(a) = parse_arxiv(s) {
            return Some(Identifier::Arxiv(a));
        }
        parse_isbn(s).map(Identifier::Isbn)
    }
}

use crate::pattern::re;

fn doi_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    re(&R, r"^10\.\d{4,9}/\S+$")
}

/// New-style (`0704.0001` to `2412.12345`) and old-style (`hep-th/9901001`, `math.GT/0309136`)
/// ids, each with an optional `vN`.
fn arxiv_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    re(&R, r"^(?:\d{4}\.\d{4,5}|[a-z-]+(?:\.[A-Z]{2})?/\d{7})(?:v\d+)?$")
}

/// An arXiv id somewhere in a text: `arXiv:1706.03762`, `arxiv.org/abs/1706.03762v5`.
fn arxiv_in_text_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    re(&R, r"(?i)(?:arxiv(?:\.org/(?:abs|pdf))?[:/]\s*)(\d{4}\.\d{4,5}(?:v\d+)?|[a-z-]+(?:\.[a-z]{2})?/\d{7}(?:v\d+)?)")
}

/// `t` without the prefix `p` (ASCII, compared without case). `get` rather than slicing: the text
/// is what someone typed, and `p.len()` bytes into it may fall inside a character (`ab中文`).
fn strip_prefix_ci<'a>(t: &'a str, p: &str) -> Option<&'a str> {
    let (head, rest) = t.split_at_checked(p.len())?;
    head.eq_ignore_ascii_case(p).then_some(rest)
}

/// The path of a URL on one of `hosts` (scheme and host without case, as URLs compare them),
/// with its query and fragment cut: `https://arXiv.org/abs/1706.03762?context=cs#x` on
/// `arxiv.org` gives `abs/1706.03762`. Cutting is safe for the URL forms only: in a URL a raw `?`
/// or `#` always starts the query or fragment, so a DOI's own `?`/`#` arrive percent-encoded.
fn url_path<'a>(t: &'a str, hosts: &[&str]) -> Option<&'a str> {
    let rest = strip_prefix_ci(t, "https://").or_else(|| strip_prefix_ci(t, "http://"))?;
    let path = hosts.iter().find_map(|h| strip_prefix_ci(rest, h).and_then(|r| r.strip_prefix('/')))?;
    Some(path.split(['?', '#']).next().unwrap_or(path))
}

/// A DOI typed or pasted, without its `doi:` prefix or doi.org URL (`doi.org`, `dx.doi.org`,
/// `www.doi.org`, any case; the URL's query and fragment dropped, its percent escapes decoded);
/// `None` when it isn't one. The form is `clean_doi`'s, as for a record of a reference file, so
/// the two compare equal: a full stop or a comma after it is the sentence's.
pub fn parse_doi(s: &str) -> Option<String> {
    let t = s.trim();
    let url = url_path(t, &["doi.org", "dx.doi.org", "www.doi.org"]);
    let t = url.or_else(|| strip_prefix_ci(t, "doi:").map(str::trim_start)).unwrap_or(t).replace("%2F", "/").replace("%2f", "/");
    if !doi_re().is_match(&t) {
        return None;
    }
    // It decodes what says it is an address.
    let doi = if url.is_some() { clean_doi(&format!("https://doi.org/{t}")) } else { clean_doi(&t) };
    doi.filter(|d| doi_re().is_match(d))
}

/// The form DOIs are compared in: lowercase (DOIs are case-insensitive).
pub fn doi_key(doi: &str) -> String {
    doi.to_ascii_lowercase()
}

const ARXIV_HOSTS: [&str; 3] = ["arxiv.org", "www.arxiv.org", "export.arxiv.org"];

/// Whether text is the address of a PDF on arXiv, not of a paper's page.
pub fn is_arxiv_pdf_url(s: &str) -> bool {
    url_path(s.trim(), &ARXIV_HOSTS).is_some_and(|p| p.starts_with("pdf/"))
}

/// An arXiv id typed or pasted, without its `arXiv:` prefix or URL (an abs or pdf page on
/// arxiv.org, www. or export., any case; its query and fragment dropped); `None` when it isn't one.
pub fn parse_arxiv(s: &str) -> Option<String> {
    let mut t = s.trim();
    if let Some(rest) = strip_prefix_ci(t, "arxiv:") {
        t = rest.trim_start();
    } else if let Some(path) = url_path(t, &ARXIV_HOSTS) {
        t = path.strip_prefix("abs/").or_else(|| path.strip_prefix("pdf/"))?;
        t = t.trim_end_matches('/').trim_suffix(".pdf");
    }
    arxiv_re().is_match(t).then(|| t.to_string())
}

/// arXiv's DOIs (`10.48550/arXiv.1706.03762`) name an arXiv paper.
pub(crate) fn arxiv_of_doi(doi: &str) -> Option<String> {
    let id = strip_prefix_ci(doi, "10.48550/arxiv.")?;
    arxiv_re().is_match(id).then(|| id.to_string())
}

/// An arXiv id without its version: `1706.03762v5` is `1706.03762`.
pub fn arxiv_unversioned(id: &str) -> &str {
    match id.rsplit_once('v') {
        Some((head, v)) if head.ends_with(|c: char| c.is_ascii_digit()) && !v.is_empty() && v.bytes().all(|c| c.is_ascii_digit()) => head,
        _ => id,
    }
}

/// A paper on arXiv, as two ids are compared, and which of its versions, when that is written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArxivPaper {
    /// An old-style id is its archive's and number alone: `math.GT/0309136` is `math/0309136`, and
    /// arXiv answers to both.
    pub id: String,
    pub version: Option<u32>,
}

impl ArxivPaper {
    /// The one `id` names (`1706.03762v5`).
    pub fn of(id: &str) -> ArxivPaper {
        let base = arxiv_unversioned(id);
        let paper = match base.split_once('/') {
            Some((archive, n)) => format!("{}/{n}", archive.split('.').next().unwrap_or(archive).to_ascii_lowercase()),
            None => base.to_string(),
        };
        ArxivPaper { id: paper, version: id.get(base.len() + 1..).and_then(|v| v.parse().ok()) }
    }

    /// The one whose page or PDF `url` is (`https://arxiv.org/pdf/1706.03762v7`).
    pub fn of_url(url: &str) -> Option<ArxivPaper> {
        Some(ArxivPaper::of(&arxiv_in_text_re().captures(url)?[1]))
    }
}

/// Its id as arXiv writes it: `1706.03762v5`, or without a version.
impl std::fmt::Display for ArxivPaper {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.id)?;
        self.version.map_or(Ok(()), |v| write!(f, "v{v}"))
    }
}

/// An ISBN typed or pasted (`ISBN 978-0-262-03561-3`, `0262035618`): its digits when the check
/// digit is right.
pub fn parse_isbn(s: &str) -> Option<String> {
    let mut t = s.trim();
    for p in ["isbn-13:", "isbn-10:", "isbn13:", "isbn10:", "isbn:", "isbn"] {
        if let Some(rest) = strip_prefix_ci(t, p) {
            t = rest;
            break;
        }
    }
    let d: String = t.chars().filter(|c| !matches!(c, ' ' | '-')).collect::<String>().to_ascii_uppercase();
    clean_isbn(&d).filter(|i| *i == d)
}

/// The identifiers an entry carries, each in its compared form.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EntryIds {
    /// Lowercase.
    pub doi: Option<String>,
    pub arxiv: Option<ArxivPaper>,
    /// ISBN-13 each.
    pub isbns: Vec<String>,
}

impl EntryIds {
    /// Those of a paper, given or recognised. An ISBN beside a DOI or an arXiv id is that of the
    /// volume the paper is in; alone, it names a book.
    pub fn of(list: &[Identifier]) -> EntryIds {
        let mut ids = EntryIds::default();
        for id in list {
            match id {
                Identifier::Doi(d) => drop(ids.doi.get_or_insert_with(|| doi_key(d))),
                Identifier::Arxiv(a) => drop(ids.arxiv.get_or_insert_with(|| ArxivPaper::of(a))),
                Identifier::Isbn(i) => ids.isbns.extend(to_isbn13(i)),
            }
        }
        if ids.doi.is_some() || ids.arxiv.is_some() {
            ids.isbns.clear();
        }
        ids
    }

    pub fn is_empty(&self) -> bool {
        self.doi.is_none() && self.arxiv.is_none() && self.isbns.is_empty()
    }

    /// With what these lack from `other`, the same paper's.
    pub fn or(mut self, other: EntryIds) -> EntryIds {
        self.doi = self.doi.or(other.doi);
        match (&mut self.arxiv, other.arxiv) {
            (None, theirs) => self.arxiv = theirs,
            (Some(ours @ ArxivPaper { version: None, .. }), Some(theirs)) if ours.id == theirs.id => ours.version = theirs.version,
            _ => {}
        }
        for i in other.isbns {
            if !self.isbns.contains(&i) {
                self.isbns.push(i);
            }
        }
        self
    }

    /// In the order ingest tries them (spec 7.1: arXiv, DOI, ISBN).
    pub fn identifiers(self) -> Vec<Identifier> {
        let arxiv = self.arxiv.map(|a| Identifier::Arxiv(a.to_string()));
        arxiv.into_iter().chain(self.doi.map(Identifier::Doi)).chain(self.isbns.into_iter().map(Identifier::Isbn)).collect()
    }
}

/// The address of the page a DOI leads to; `None` when `text` isn't one.
fn doi_page(text: &str) -> Option<String> {
    use std::fmt::Write as _;
    let doi = parse_doi(text)?;
    let mut out = String::from("https://doi.org/");
    for c in doi.chars() {
        // As a browser's address bar has them; `?`, `#`, `%` and the like would end the path.
        if c.is_ascii_alphanumeric() || "-._~/:;()".contains(c) {
            out.push(c);
        } else {
            for b in c.encode_utf8(&mut [0; 4]).bytes() {
                if write!(out, "%{b:02X}").is_err() {
                    return None;
                }
            }
        }
    }
    Some(out)
}

/// Whether `text` is the address of a page on the web.
fn is_web(text: &str) -> bool {
    ["https://", "http://"].iter().any(|scheme| text.get(..scheme.len()).is_some_and(|s| s.eq_ignore_ascii_case(scheme)) && text.len() > scheme.len())
}

/// The page on the web an entry's work has: the address it gives, else its DOI's, else arXiv's.
pub fn web_page(e: &Entry) -> Option<String> {
    let given = e.clean("url").filter(|u| is_web(u));
    given.or_else(|| {
        let doi = e.clean("doi").and_then(|d| doi_page(&d));
        doi.or_else(|| of_entry(e).arxiv.map(|a| format!("https://arxiv.org/abs/{}", a.id)))
    })
}

/// Write the identifiers into an entry that lacks them (an item left to be completed keeps
/// what was found, so it can be completed later).
pub fn write_missing(e: &mut Entry, list: &[Identifier]) {
    for id in list {
        match id {
            Identifier::Doi(d) if e.get("doi").is_none() => e.set("doi", d.clone()),
            Identifier::Arxiv(a) if e.get("eprint").is_none() => {
                e.set("eprint", a.clone());
                e.set("archiveprefix", "arXiv");
            }
            Identifier::Isbn(i) if e.get("isbn").is_none() => e.set("isbn", i.clone()),
            _ => {}
        }
    }
}

/// Read an entry's identifiers: `doi`; the arXiv id from `eprint` (with `archiveprefix` or
/// `eprinttype` arXiv, or shaped like a new-style id), an arXiv DOI, an arxiv.org `url`, or
/// `arXiv:…` in `note`, `journal` or `howpublished` (how Google Scholar and Zotero's BibTeX export
/// write preprints); `isbn`, which may list several.
pub fn of_entry(e: &Entry) -> EntryIds {
    let mut ids = EntryIds::default();
    let raw = |n: &str| e.get(n).map(Value::latex).filter(|s| !s.trim().is_empty());
    if let Some(d) = e.clean("doi").and_then(|d| parse_doi(&d)) {
        ids.arxiv = arxiv_of_doi(&d).map(|a| ArxivPaper::of(&a));
        ids.doi = Some(doi_key(&d));
    }
    if ids.arxiv.is_none()
        && let Some(ep) = raw("eprint")
    {
        let prefix = raw("archiveprefix").or_else(|| raw("eprinttype")).unwrap_or_default();
        if let Some(a) = parse_arxiv(&ep).filter(|a| prefix.eq_ignore_ascii_case("arxiv") || a.contains('.')) {
            ids.arxiv = Some(ArxivPaper::of(&a));
        }
    }
    if ids.arxiv.is_none() {
        for f in ["url", "note", "journal", "howpublished", "arxiv"] {
            ids.arxiv = raw(f).and_then(|t| ArxivPaper::of_url(&t));
            if ids.arxiv.is_some() {
                break;
            }
        }
    }
    if let Some(i) = raw("isbn") {
        for part in i.split([',', ';', ' ']).filter(|p| !p.is_empty()) {
            if let Some(k) = parse_isbn(part).and_then(|n| to_isbn13(&n))
                && !ids.isbns.contains(&k)
            {
                ids.isbns.push(k);
            }
        }
        // `978-0-262 03561-3` written with spaces: the whole field as one.
        if ids.isbns.is_empty()
            && let Some(n) = parse_isbn(&i)
        {
            ids.isbns.extend(to_isbn13(&n));
        }
    }
    ids
}

/// The paper a link in a list of results leads to, when the address says: an arXiv page, doi.org, or
/// a publisher's page with the DOI in its path (`/doi/abs/10.1145/3292500.3330701`). What follows
/// a DOI there (`/full`) can't be told from the DOI, so such a link names none that exists.
pub fn of_link(link: &str) -> EntryIds {
    let path = link.split(['?', '#']).next().unwrap_or_default();
    let path = &percent_decode(path).unwrap_or_else(|| path.to_string());
    let doi = parse_doi(link).or_else(|| path.match_indices("/10.").find_map(|(at, _)| parse_doi(path.get(at + 1..)?)));
    let arxiv = parse_arxiv(link).or_else(|| doi.as_deref().and_then(arxiv_of_doi)).map(|a| ArxivPaper::of(&a)).or_else(|| ArxivPaper::of_url(path));
    EntryIds { doi: doi.as_deref().map(doi_key), arxiv, isbns: Vec::new() }
}

/// What arXiv stamps up the left margin of page 1 of every PDF it serves: which paper and which
/// version the file is, and the date that version was submitted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArxivStamp {
    /// Without the version (`1706.03762`, `hep-th/9711200`).
    pub id: String,
    pub version: u32,
    /// `2023-08-02`.
    pub date: String,
}

impl ArxivStamp {
    /// `1706.03762v7`.
    pub fn versioned(&self) -> String {
        format!("{}v{}", self.id, self.version)
    }
}

/// The whole stamp and nothing else: `arXiv:1706.03762v7 [cs.CL] 2 Aug 2023`, or an old-style id
/// with or without its category (`arXiv:hep-th/9711200v3 22 Jan 1998`,
/// `arXiv:math/0211159v1 [math.DG] 11 Nov 2002`). The version and the date are always there; a
/// reference in a bibliography (`arXiv:1607.06450, 2016`) never has both in this shape.
fn arxiv_stamp_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    re(&R, r"^arXiv:(\d{4}\.\d{4,5}|[a-z-]+(?:\.[A-Z]{2})?/\d{7})v(\d{1,3})(?: \[[A-Za-z.-]+\])? (\d{1,2}) (Jan|Feb|Mar|Apr|May|Jun|Jul|Aug|Sep|Oct|Nov|Dec) ((?:19|20)\d\d)$")
}

/// Read one line of text as arXiv's stamp (runs of spaces as one). Only the shape is checked
/// here: that the line stands where the stamp does is the PDF reader's to check.
pub fn parse_arxiv_stamp(line: &str) -> Option<ArxivStamp> {
    let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
    let c = arxiv_stamp_re().captures(&line)?;
    let version: u32 = c[2].parse().ok().filter(|v| *v > 0)?;
    let day: u32 = c[3].parse().ok().filter(|d| (1..=31).contains(d))?;
    let month = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"].iter().position(|m| *m == &c[4])? + 1;
    Some(ArxivStamp { id: c[1].to_string(), version, date: format!("{}-{month:02}-{day:02}", &c[5]) })
}

/// Where arXiv serves an id's PDF; a version pins the bytes.
pub fn arxiv_pdf_url(id: &str) -> String {
    format!("https://arxiv.org/pdf/{id}")
}
