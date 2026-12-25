use crate::Global;
use crate::input::Common;
use crate::out::{Fail, emit, par_map, print_json};
use clap::{Args, ValueEnum};
use reader_core::{CancelToken, Document, OcrCache, OcrEngine, OcrPage, OcrParams};
use lanti_library_pdf::ocr::{PageOcr, plain};

/// When `text` and `search` recognise text in images.
#[derive(Clone, Copy, Debug, ValueEnum, PartialEq, Eq)]
pub enum OcrMode {
    /// Only the PDF's own text.
    Off,
    /// Also recognise scanned pages and large images that have no text.
    Auto,
    /// Recognise every selected page as an image (drops nothing the PDF already has).
    Force,
}

/// Recognition options shared by `ocr`, `text` and `search`.
#[derive(Args, Clone, Debug)]
pub struct OcrOpts {
    /// Language hints, BCP-47 (`en`, `de`, `ja`, `ar`); repeat or comma-separate. Default: automatic.
    #[arg(long, value_delimiter = ',')]
    pub lang: Vec<String>,
    /// Faster, less accurate recognition.
    #[arg(long)]
    pub fast: bool,
    /// Render resolution for recognition.
    #[arg(long, default_value_t = 300.0)]
    pub dpi: f32,
    /// PP-OCR model directory (default: $READER_OCR_MODELS or ~/.cache/reader-ocr/models).
    #[arg(long)]
    pub models: Option<std::path::PathBuf>,
    /// Force an engine: `vision` (Apple platforms), `windows` (Windows' own) or `paddle` (PP-OCR, needs models).
    #[arg(long)]
    pub engine: Option<String>,
    /// Recognise again instead of reading results the app or an earlier run stored (they are
    /// kept in the app's cache folder, keyed by the file's content, the engine and the settings).
    #[arg(long)]
    pub no_cache: bool,
}

impl OcrOpts {
    pub fn engine(&self) -> Result<OcrEngine, Fail> {
        if let Some(m) = &self.models {
            crate::confine::read(&m.to_string_lossy())?;
        }
        let installed = || std::env::var_os("READER_OCR_MODELS").is_none().then(installed_models).flatten();
        let models = self.models.clone().or_else(installed);
        Ok(OcrEngine::platform_default(models.as_deref(), self.lang.clone(), self.fast).map_err(Fail::from)?.with_engine(self.engine.clone()))
    }
}

/// The models the Windows installer adds when asked (`ocr-models` beside `bin`, where the CLI is).
fn installed_models() -> Option<std::path::PathBuf> {
    let dir = std::env::current_exe().ok()?.parent()?.parent()?.join("ocr-models");
    dir.is_dir().then_some(dir)
}

/// Recognise `pages` of `doc` (in parallel, up to four at a time) so its text includes OCR words.
pub fn prepare(doc: &Document, pages: &[usize], mode: OcrMode, opts: &OcrOpts) -> Result<Vec<Option<std::sync::Arc<OcrPage>>>, Fail> {
    if mode == OcrMode::Off {
        return Ok(vec![None; pages.len()]);
    }
    let engine = opts.engine()?;
    let params = OcrParams { force: mode == OcrMode::Force, dpi: opts.dpi };
    // The desktop app's cache folder: its id is spelled in one place (AGENTS.md, "Naming").
    let cache = if opts.no_cache { None } else { OcrCache::default_dir(crate::brand::BUNDLE_ID).map(|d| OcrCache::new(d, OcrCache::DEFAULT_MAX_BYTES)) };
    par_map(pages, 4, |&p| doc.recognize_cached(p, &engine, params, cache.as_ref(), &CancelToken::new()).map(Some).map_err(Fail::from))
        .into_iter()
        .collect()
}

#[derive(Args, Debug)]
pub struct OcrArgs {
    #[command(flatten)]
    pub common: Common,
    #[command(flatten)]
    pub opts: OcrOpts,
    /// Recognise every selected page, even pages with their own text and no large images.
    #[arg(long)]
    pub force: bool,
    /// Print what is recognised, but keep nothing beside a library item's PDF.
    #[arg(long)]
    pub dry_run: bool,
}

pub fn run(a: &OcrArgs, g: &Global) -> Result<(), Fail> {
    a.common.each(g.json, |input| {
        let mode = if a.force { OcrMode::Force } else { OcrMode::Auto };
        let doc = input.doc_for_ocr(mode)?;
        let pages = a.common.pages(input)?;
        // A library attachment's result is kept beside it (`library::ocr`), the PDF never changed.
        let keep = if a.dry_run { None } else { crate::cmd::library::ocr::keep(&input.name, &doc) };
        let results = prepare(&doc, &pages, mode, &a.opts)?;
        // Kept before it is printed: `| head` ends the command as it prints. What went wrong is said
        // after, for the words are there all the same.
        let saved = keep.map(|keep| {
            let records = pages.iter().zip(&results).map(|(&p, o)| PageOcr::of(&doc, p, o.as_ref().expect("auto or force"), &input.name));
            crate::cmd::library::ocr::save(&keep, records.collect::<Result<_, _>>()?)
        });
        for (i, (&p, o)) in pages.iter().zip(results).enumerate() {
            let o = o.expect("auto or force");
            if g.json {
                print_json(&PageOcr::of(&doc, p, &o, &input.name)?)?;
                continue;
            }
            let mut s = if i > 0 { "\x0c".to_string() } else { String::new() };
            s.push_str(&plain(&o));
            s.push('\n');
            emit(s.as_bytes())?;
        }
        saved.unwrap_or(Ok(()))
    })
}
