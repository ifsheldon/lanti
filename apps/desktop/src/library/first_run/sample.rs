//! The library of the browser build: one paper, in memory, to look at (`crate::library::ON_DISK`). The page
//! brings its PDF (assets/web/try.js) under the name [`PDF`]; until it's in, and if it never comes,
//! the paper shows as one whose attachment isn't here.

use crate::app::App;
use crate::library::{Data, Load, State};
use lanti_library::{Entry, Item, Library, LockEntry, Project};
use std::cell::Cell;
use std::path::{Path, PathBuf};

thread_local! {
    /// The paper was opened before its PDF was in: it opens when it comes.
    static WANTED: Cell<bool> = const { Cell::new(false) };
}

/// The name the page gives the paper's file, and the attachment's.
pub const PDF: &str = "Attention Is All You Need.pdf";
const ROOT: &str = "/library";
const REFS: &str = "refs";
const KEY: &str = "vaswani2017attention";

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

/// The path that stands for the paper's PDF, where the item has its attachment.
pub fn pdf_path() -> PathBuf {
    dir().join(PDF)
}

/// The paper is opened and its PDF isn't here: true while the page is still fetching it (and says
/// so), and then it opens once it's in.
pub fn wait() -> bool {
    let coming = crate::pwa::call("paperWanted", &[]).is_some_and(|v| v.is_truthy());
    WANTED.set(coming);
    coming
}

/// Its PDF is in: the paper has it. True when it was opened meanwhile, and is to open now.
pub fn came(s: &mut App) -> bool {
    s.library.show_sample(true);
    WANTED.take()
}

fn dir() -> PathBuf {
    Path::new(ROOT).join(REFS).join(KEY)
}

fn data(here: bool) -> Option<Data> {
    let bib = Entry::parse_one(BIB).inspect_err(|e| tracing::warn!("the sample's entry: {e}")).ok()?;
    // Named, with no hash: nothing here compares it.
    let lock = vec![LockEntry { name: PDF.to_string(), hash: None, url: None }];
    let tags = vec!["transformer".to_string()];
    let mut item = Item::in_memory(dir(), REFS, lanti_library::Collection::default(), bib, lock, tags);
    // As if added today (std's clock panics in a page; Rune's asks the browser).
    let now = rune::time::SystemTime::now().duration_since(rune::time::UNIX_EPOCH).ok().and_then(|d| i64::try_from(d.as_secs()).ok());
    item.added = now.map(lanti_library::time::format_utc);
    if here {
        item.files.push(PDF.to_string());
    }
    let config = lanti_library::project::ProjectConfig { name: None, refs: vec![REFS.to_string()] };
    let project = Project { root: PathBuf::from(ROOT), marker: crate::brand::PROJECT_FILE.to_string(), config };
    Some(Data::new(Library { project, items: vec![item], problems: Vec::new(), collections: Vec::new(), links: Vec::new() }))
}

impl State {
    /// The paper shown, picked so that its details do too; `here`, once its PDF is in.
    pub(in crate::library) fn show_sample(&mut self, here: bool) {
        self.data = data(here).map(std::rc::Rc::new);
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
