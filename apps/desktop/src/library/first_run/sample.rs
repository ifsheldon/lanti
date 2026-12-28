//! The library of the browser build, in memory, to look at (`crate::library::ON_DISK`): a paper, and
//! the short story in the app's language. The page (assets/web/try.js) knows the stories and brings
//! the PDFs, each under the name of its attachment; until one is in, and if it never comes, it shows
//! as an item whose attachment isn't here.

use crate::app::App;
use crate::library::{Data, Load, State};
use js_sys::Array;
use lanti_library::{Collection, Entry, Item, Library, LockEntry, Project};
use reader_i18n::Language;
use std::cell::{Cell, OnceCell, RefCell};
use std::path::{Path, PathBuf};
use wasm_bindgen::JsCast;

/// Something the library can have: its entry, and its PDF's name.
struct Text {
    bib: Entry,
    pdf: String,
    tags: Vec<String>,
    /// The language it is written in, for a story: it's in the library while the app speaks that.
    language: Option<String>,
}

impl Text {
    fn dir(&self) -> PathBuf {
        Path::new(ROOT).join(REFS).join(&self.bib.key)
    }

    /// The path that stands for its PDF, where the item has its attachment.
    fn path(&self) -> PathBuf {
        self.dir().join(&self.pdf)
    }
}

thread_local! {
    static TEXTS: OnceCell<Vec<Text>> = const { OnceCell::new() };
    /// The PDFs that are in.
    static HERE: RefCell<Vec<PathBuf>> = const { RefCell::new(Vec::new()) };
    /// The language the library's story was last chosen by.
    static SHOWN: Cell<Option<Language>> = const { Cell::new(None) };
    /// `card`.
    static CARD: Cell<f32> = const { Cell::new(0.0) };
}

const PDF: &str = "Attention Is All You Need.pdf";
const ROOT: &str = "/library";
const REFS: &str = "refs";

/// The abstract is arXiv's (its metadata is public domain, CC0).
const BIB: &str = r"@inproceedings{vaswani2017attention,
  title = {Attention Is All You Need},
  author = {Vaswani, Ashish and Shazeer, Noam and Parmar, Niki and Uszkoreit, Jakob and Jones, Llion and Gomez, Aidan N. and Kaiser, {\L}ukasz and Polosukhin, Illia},
  booktitle = {Advances in Neural Information Processing Systems},
  volume = {30},
  year = {2017},
  doi = {10.48550/arXiv.1706.03762},
  url = {https://arxiv.org/abs/1706.03762},
  abstract = {The dominant sequence transduction models are based on complex recurrent or convolutional neural networks that include an encoder and a decoder. The best performing models also connect the encoder and decoder through an attention mechanism. We propose a new simple network architecture, the Transformer, based solely on attention mechanisms, dispensing with recurrence and convolutions entirely. Experiments on two machine translation tasks show these models to be superior in quality while being more parallelizable and requiring significantly less time to train. Our model achieves 28.4 BLEU on the WMT 2014 English-to-German translation task, improving over the existing best results, including ensembles, by over 2 BLEU. On the WMT 2014 English-to-French translation task, our model establishes a new single-model state-of-the-art BLEU score of 41.8 after training for 3.5 days on eight GPUs, a small fraction of the training costs of the best models from the literature. We show that the Transformer generalizes well to other tasks by applying it successfully to English constituency parsing both with large and limited training data.},
}
";

fn texts<T>(f: impl FnOnce(&[Text]) -> T) -> T {
    TEXTS.with(|t| f(t.get_or_init(read)))
}

/// The paper, after every language's story as the page has them: its language, its PDF's name, its BibTeX.
fn read() -> Vec<Text> {
    let text = |bib: &str, pdf: String, tags: Vec<String>, language: Option<String>| {
        Entry::parse_one(bib).inspect_err(|e| tracing::warn!("the entry of {pdf}: {e}")).ok().map(|bib| Text { bib, pdf, tags, language })
    };
    let stories = crate::pwa::call("stories", &[]).and_then(|l| l.dyn_into::<Array>().ok()).unwrap_or_default();
    let stories = stories.iter().filter_map(|s| {
        let s = s.dyn_into::<Array>().ok()?;
        text(&s.get(2).as_string()?, s.get(1).as_string()?, Vec::new(), Some(s.get(0).as_string()?))
    });
    stories.chain(text(BIB, PDF.to_string(), vec!["transformer".to_string()], None)).collect()
}

/// Where the library has the PDF the page calls `name`, if it's one of its own.
pub fn path_of(name: &str) -> Option<PathBuf> {
    texts(|t| t.iter().find(|t| t.pdf == name).map(Text::path))
}

/// The PDFs that are in: each opens again from there, so its bytes stay.
pub fn paths() -> Vec<PathBuf> {
    HERE.with_borrow(Clone::clone)
}

/// An item is opened and its PDF isn't here: true while the page is still fetching it (and says
/// so), and then it opens once it's in.
pub fn wait(item: &Item) -> bool {
    item.main_attachment().is_some_and(|name| crate::pwa::call("paperWanted", &[name.into()]).is_some_and(|v| v.is_truthy()))
}

/// The PDF at `path` is in: its item has it. True when it's to open now: it was opened meanwhile, or
/// the page's address asked for it.
pub fn came(s: &mut App, path: PathBuf) -> bool {
    let open = path.file_name().and_then(|n| n.to_str()).and_then(|name| crate::pwa::call("paperCame", &[name.into()]));
    HERE.with_borrow_mut(|h| h.push(path));
    s.library.show_sample();
    open.is_some_and(|v| v.is_truthy())
}

/// Points of the window's foot, at the sidebar's end, that the page's card takes: 0 without one, or
/// once it's closed.
pub(in crate::library) fn card() -> f32 {
    CARD.get()
}

/// The page is asked again: true when the card takes more or less than it did.
#[expect(clippy::cast_possible_truncation, reason = "a height on the screen")]
pub(in crate::library) fn follow_card() -> bool {
    let now = crate::pwa::call("cardHeight", &[]).and_then(|h| h.as_f64()).unwrap_or_default() as f32;
    CARD.replace(now) != now
}

/// The app speaks another language: the story is that one's. True when it was changed.
pub(in crate::library) fn follow(s: &mut App) -> bool {
    let other = SHOWN.get() != Some(Language::current());
    if other {
        s.library.show_sample();
    }
    other
}

fn data() -> Data {
    // As if added today (std's clock panics in a page; Rune's asks the browser), the story last: the list
    // starts with what was.
    let now = rune::time::SystemTime::now().duration_since(rune::time::UNIX_EPOCH).ok().and_then(|d| i64::try_from(d.as_secs()).ok());
    let added = |before: i64| now.map(|t| lanti_library::time::format_utc(t - before));
    let tag = Language::current().tag();
    let item = |t: &Text| {
        // Named, with no hash: nothing here compares it.
        let lock = vec![LockEntry { name: t.pdf.clone(), hash: None, url: None }];
        let mut item = Item::in_memory(t.dir(), REFS, Collection::default(), t.bib.clone(), lock, t.tags.clone());
        item.added = added(i64::from(t.language.is_none()));
        if HERE.with_borrow(|h| h.contains(&t.path())) {
            item.files.push(t.pdf.clone());
        }
        item
    };
    let items = texts(|all| all.iter().filter(|t| t.language.as_deref().is_none_or(|l| l == tag)).map(item).collect());
    let config = lanti_library::project::ProjectConfig::new(None, vec![REFS.to_string()]);
    let project = Project { root: PathBuf::from(ROOT), marker: crate::brand::PROJECT_FILE.to_string(), config };
    Data::new(Library { project, items, problems: Vec::new(), collections: Vec::new(), links: Vec::new() })
}

impl State {
    /// What there is, with one picked so that its details show too.
    pub(in crate::library) fn show_sample(&mut self) {
        SHOWN.set(Some(Language::current()));
        self.data = Some(std::rc::Rc::new(data()));
        self.data_rev += 1;
        self.current = Some(PathBuf::from(ROOT));
        self.load = Load::Ready;
        self.resort();
        if self.table.cursor().is_none()
            && let Some(id) = self.data.as_ref().and_then(|d| d.ids.first().cloned())
        {
            self.table.select(id);
        }
    }
}
