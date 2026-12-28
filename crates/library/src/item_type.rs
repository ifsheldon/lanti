//! What an item is: Zotero's item types, by which a list tells a preprint from a web page where
//! BibTeX has one `misc` for both. `ref.bib` says it as `ref-formats` reads and writes it
//! ([`bibtex_item::type_of`]): by its entry type, which stays as it is, and where BibTeX has none
//! for it by BibLaTeX's `entrysubtype`.

use crate::bibtex::Entry;
use crate::bibtex_item;
use crate::key::fold_search;

/// Zotero's types, with the two degrees a thesis is for told apart as BibTeX does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ItemType {
    JournalArticle,
    ConferencePaper,
    Preprint,
    Book,
    BookSection,
    DoctoralThesis,
    MastersThesis,
    Report,
    Webpage,
    ComputerProgram,
    Dataset,
    Presentation,
    Patent,
    Manuscript,
    /// Zotero's `document`: BibTeX's `misc`, when nothing says what it is.
    Document,
    /// A thesis that doesn't say for which degree.
    Thesis,
    Standard,
    MagazineArticle,
    NewspaperArticle,
    EncyclopediaArticle,
    DictionaryEntry,
    BlogPost,
    ForumPost,
    Letter,
    Email,
    InstantMessage,
    Interview,
    VideoRecording,
    Film,
    TvBroadcast,
    AudioRecording,
    RadioBroadcast,
    Podcast,
    Artwork,
    Map,
    Case,
    Statute,
    Bill,
    Hearing,
}

impl ItemType {
    /// All of them, in the order a menu has them: first the [`Self::COMMON`] ones that most
    /// libraries are made of.
    pub const ALL: [ItemType; 39] = [
        ItemType::JournalArticle,
        ItemType::ConferencePaper,
        ItemType::Preprint,
        ItemType::Book,
        ItemType::BookSection,
        ItemType::DoctoralThesis,
        ItemType::MastersThesis,
        ItemType::Report,
        ItemType::Webpage,
        ItemType::ComputerProgram,
        ItemType::Dataset,
        ItemType::Presentation,
        ItemType::Patent,
        ItemType::Manuscript,
        ItemType::Document,
        ItemType::Thesis,
        ItemType::Standard,
        ItemType::MagazineArticle,
        ItemType::NewspaperArticle,
        ItemType::EncyclopediaArticle,
        ItemType::DictionaryEntry,
        ItemType::BlogPost,
        ItemType::ForumPost,
        ItemType::Letter,
        ItemType::Email,
        ItemType::InstantMessage,
        ItemType::Interview,
        ItemType::VideoRecording,
        ItemType::Film,
        ItemType::TvBroadcast,
        ItemType::AudioRecording,
        ItemType::RadioBroadcast,
        ItemType::Podcast,
        ItemType::Artwork,
        ItemType::Map,
        ItemType::Case,
        ItemType::Statute,
        ItemType::Bill,
        ItemType::Hearing,
    ];

    /// How many of [`Self::ALL`] are the common ones; the rest are a step further away.
    pub const COMMON: usize = 15;

    /// Its name for a program: Zotero's, but for the two degrees.
    pub fn id(self) -> &'static str {
        match self {
            ItemType::JournalArticle => "journalArticle",
            ItemType::ConferencePaper => "conferencePaper",
            ItemType::Preprint => "preprint",
            ItemType::Book => "book",
            ItemType::BookSection => "bookSection",
            ItemType::DoctoralThesis => "doctoralThesis",
            ItemType::MastersThesis => "mastersThesis",
            ItemType::Report => "report",
            ItemType::Webpage => "webpage",
            ItemType::ComputerProgram => "computerProgram",
            ItemType::Dataset => "dataset",
            ItemType::Presentation => "presentation",
            ItemType::Patent => "patent",
            ItemType::Manuscript => "manuscript",
            ItemType::Document => "document",
            ItemType::Thesis => "thesis",
            ItemType::Standard => "standard",
            ItemType::MagazineArticle => "magazineArticle",
            ItemType::NewspaperArticle => "newspaperArticle",
            ItemType::EncyclopediaArticle => "encyclopediaArticle",
            ItemType::DictionaryEntry => "dictionaryEntry",
            ItemType::BlogPost => "blogPost",
            ItemType::ForumPost => "forumPost",
            ItemType::Letter => "letter",
            ItemType::Email => "email",
            ItemType::InstantMessage => "instantMessage",
            ItemType::Interview => "interview",
            ItemType::VideoRecording => "videoRecording",
            ItemType::Film => "film",
            ItemType::TvBroadcast => "tvBroadcast",
            ItemType::AudioRecording => "audioRecording",
            ItemType::RadioBroadcast => "radioBroadcast",
            ItemType::Podcast => "podcast",
            ItemType::Artwork => "artwork",
            ItemType::Map => "map",
            ItemType::Case => "case",
            ItemType::Statute => "statute",
            ItemType::Bill => "bill",
            ItemType::Hearing => "hearing",
        }
    }

    pub fn from_id(id: &str) -> Option<ItemType> {
        Self::ALL.into_iter().find(|t| t.id() == id)
    }

    /// Zotero's name for it, which a thesis has whatever its degree.
    pub fn zotero(self) -> &'static str {
        match self {
            ItemType::DoctoralThesis | ItemType::MastersThesis => ItemType::Thesis.id(),
            t => t.id(),
        }
    }

    /// Those Zotero calls `name`, in any case: the three theses, or one.
    pub fn named(name: &str) -> impl Iterator<Item = ItemType> {
        Self::ALL.into_iter().filter(move |t| t.zotero().eq_ignore_ascii_case(name))
    }

    /// What the work `e` is.
    pub fn of(e: &Entry) -> ItemType {
        match Self::from_id(bibtex_item::type_of(e)) {
            Some(ItemType::Thesis) => degree_of(e).unwrap_or(ItemType::Thesis),
            Some(t) => t,
            None => ItemType::Document,
        }
    }

    /// The BibTeX entry type a work of it is written as, and the `entrysubtype` that says what it
    /// is where the entry type doesn't.
    fn written(self) -> (&'static str, Option<String>) {
        match self {
            // BibLaTeX's: BibTeX has none that leaves the degree open.
            ItemType::Thesis => ("thesis", None),
            ItemType::MastersThesis => ("mastersthesis", None),
            t => bibtex_item::entry_type(t.zotero()),
        }
    }

    /// An entry of it with nothing else in it yet.
    pub fn entry(self) -> Entry {
        let (kind, sub) = self.written();
        let mut e = Entry::new(kind, "");
        if let Some(sub) = sub {
            e.set("entrysubtype", sub);
        }
        e
    }

    /// Make `e` a work of it, when it isn't one. Its fields stay, but for the venue where the new
    /// entry type keeps the same thing under another name: a paper's journal and its proceedings, a
    /// book's publisher and a thesis's school. Whether anything changed.
    pub(crate) fn put(self, e: &mut Entry) -> bool {
        if ItemType::of(e) == self {
            return false;
        }
        let (kind, sub) = self.written();
        let (from, to) = (venue(&e.kind), venue(kind));
        let alike = [&["journal", "booktitle"][..], &["publisher", "school", "institution"]].iter().any(|g| g.contains(&from) && g.contains(&to));
        if alike && e.get(to).is_none() && let Some(f) = e.fields.iter_mut().find(|f| f.name == from) {
            f.name = to.to_string();
        }
        // What said it was something else goes: `type = {PhD thesis}`, a subtype that is a type's
        // name.
        if (is_thesis(&e.kind) || is_thesis(kind)) && degree_said(e).is_some_and(|d| d != self) {
            e.remove("type");
        }
        if subtype_says(e) {
            e.remove("entrysubtype");
        }
        e.kind = kind.to_string();
        // Not where the entry says it already: what is on arXiv is a preprint, unless told not to be.
        if ItemType::of(e) != self {
            e.set("entrysubtype", sub.unwrap_or_else(|| self.zotero().to_lowercase()));
        }
        true
    }

    /// What a work of it usually has besides its title, authors, year, venue and addresses: the
    /// empty fields to show while one is being filled in.
    pub fn fields(self) -> &'static [&'static str] {
        match self {
            ItemType::JournalArticle | ItemType::MagazineArticle | ItemType::NewspaperArticle => &["volume", "number", "pages"],
            ItemType::ConferencePaper => &["pages", "publisher"],
            ItemType::BookSection | ItemType::EncyclopediaArticle | ItemType::DictionaryEntry => &["editor", "publisher", "pages"],
            ItemType::Book => &["edition", "isbn"],
            ItemType::Report | ItemType::Preprint | ItemType::Patent | ItemType::Standard | ItemType::Case | ItemType::Statute | ItemType::Bill => &["number"],
            ItemType::ComputerProgram | ItemType::Dataset => &["version"],
            ItemType::Webpage | ItemType::BlogPost | ItemType::ForumPost => &["urldate"],
            ItemType::Presentation => &["address"],
            ItemType::Manuscript | ItemType::Document => &["note"],
            _ => &[],
        }
    }
}

/// Whether `e` has an `entrysubtype` that says its type, not something else of the person's own.
pub fn subtype_says(e: &Entry) -> bool {
    e.clean("entrysubtype").is_some_and(|s| matches!(s.to_lowercase().as_str(), "magazine" | "newspaper") || ItemType::named(&s).next().is_some())
}

fn is_thesis(kind: &str) -> bool {
    matches!(kind, "phdthesis" | "mastersthesis" | "thesis")
}

/// The degree a thesis is for. BibTeX has an entry type for each, but many programs write
/// `@phdthesis` for all: what its `type` says goes first.
fn degree_of(e: &Entry) -> Option<ItemType> {
    degree_said(e).or(match e.kind.as_str() {
        "phdthesis" => Some(ItemType::DoctoralThesis),
        "mastersthesis" => Some(ItemType::MastersThesis),
        _ => None,
    })
}

/// The degree in a thesis's `type`: BibLaTeX's `phdthesis` and `mathesis`, or words.
fn degree_said(e: &Entry) -> Option<ItemType> {
    let said = fold_search(&e.clean("type")?);
    let has = |words: &[&str]| words.iter().any(|w| said.contains(w));
    if has(&["phd", "ph.d", "doct", "dokt", "докт", "博士"]) {
        Some(ItemType::DoctoralThesis)
    } else if has(&["master", "mathesis", "msc", "m.sc", "硕士", "碩士", "修士"]) {
        Some(ItemType::MastersThesis)
    } else {
        None
    }
}

/// The field that says where a work of this entry type appeared.
pub(crate) fn venue(kind: &str) -> &'static str {
    match kind {
        "inproceedings" | "conference" | "incollection" | "inbook" => "booktitle",
        "book" | "proceedings" | "manual" | "booklet" | "software" | "dataset" => "publisher",
        "phdthesis" | "mastersthesis" | "thesis" => "school",
        "techreport" | "report" => "institution",
        "misc" | "online" | "unpublished" => "howpublished",
        _ => "journal",
    }
}
