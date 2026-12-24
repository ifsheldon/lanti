//! Annotations to and from other PDF programs (spec 5.2, 15): a copy of a paper with its
//! annotations drawn on it, the annotations alone as XFDF, and either brought into an item: a file
//! picked, one dropped on a paper, what a PDF just added came with, or the ones a paper's own PDF
//! has, which can be changed once they are in the annotation file. `lanti_library_pdf::own` does it, as it
//! does for the command line's `annotate export`, `annotate import` and `lib export`; the files are
//! read and written on a thread, and what came of it is said in the library's notice (or its error
//! pill), over the paper too when it was asked for there.

use super::jobs::guarded;
use super::{Failed, annotations, notice, why};
use crate::app::App;
use lanti_library::{annotate, fsio, xfdf};
use lanti_library_pdf::own::{self, Differs, Source};
use reader_core::Document;
use reader_i18n::t;
use reader_ops::edit::{EditDoc, SaveMode, SaveOptions};
use reader_ops::inspect::Inspector;
use rune::{El, Tx, col, el, row, text};
use rune_kit::{Button, ButtonVariant, Checkbox, Dialog, Kit};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};

/// The attachment whose annotations go out or come in.
#[derive(Clone, Debug)]
pub struct Paper {
    dir: PathBuf,
    key: String,
    file: String,
}

impl Paper {
    /// Its main PDF.
    pub(super) fn of(item: &lanti_library::Item) -> Option<Paper> {
        let path = super::main_attachment(item)?;
        Some(Paper { dir: item.dir.clone(), key: item.key.clone(), file: path.file_name()?.to_string_lossy().into_owned() })
    }

    fn path(&self) -> PathBuf {
        self.dir.join(&self.file)
    }
}

/// Where marks come from.
#[derive(Clone)]
enum From {
    File(PathBuf),
    /// The paper's own PDF.
    Itself,
}

enum News {
    Exported { count: usize, left: usize, to: PathBuf },
    Imported { paper: Paper, done: own::Imported, skipped: usize },
    Differ { paper: Paper, from: From, count: usize },
    /// A PDF just added has marks to bring in.
    Came(Paper),
    Failed { title: &'static str, why: String },
}

#[derive(Default)]
pub struct Exchange {
    rx: Vec<Receiver<News>>,
    /// The dialog for the marked copy, and whether the XFDF goes in it.
    marked: Option<(Paper, bool)>,
    /// Which annotations to take, asked of one after another: several files can be picked at once.
    differ: VecDeque<(Paper, From, usize)>,
    /// Asked for over a paper: what came of it is said there.
    reading: bool,
}

/// The paper in view, or the one item selected in the library.
fn paper(s: &App) -> Option<Paper> {
    if super::shown(s) {
        let [one] = super::targets(s)[..] else { return None };
        return Paper::of(one);
    }
    let m = annotations::mode(s, s.active).filter(|m| !m.shown.gone)?;
    Some(Paper { dir: m.dir.clone(), key: m.key.clone(), file: m.file.clone() })
}

pub fn can(s: &App) -> bool {
    super::ON_DISK && paper(s).is_some()
}

/// The paper in view has annotations of its own PDF's.
pub fn can_bring_own(s: &App) -> bool {
    can(s) && !super::shown(s) && annotations::has_own(s, s.active)
}

fn run(s: &mut App, title: &'static str, f: impl FnOnce(&Sender<News>) -> Result<(), String> + Send + 'static) {
    let (tx, rx) = channel();
    s.library.exchange.rx.push(rx);
    s.library.exchange.reading = !super::shown(s);
    let spare = tx.clone();
    let spawned = crate::background::spawn("library-exchange", move || {
        if let Err(why) = guarded(|| f(&tx)).unwrap_or_else(|e| Err(why::why(&e))) {
            drop(tx.send(News::Failed { title, why }));
        }
        super::wake();
    });
    if let Err(e) = spawned {
        drop(spare.send(News::Failed { title, why: e.to_string() }));
    }
}

// ---- Out ----

/// "PDF with annotations…": the dialog.
pub fn marked(s: &mut App, _tx: &mut Tx) {
    if let Some(p) = paper(s) {
        s.library.exchange.marked = Some((p, true));
    }
}

/// Where a file goes unless another place is picked: the item's name, the last folder used.
fn save(title: &str, name: String, kind: (&str, &'static [&'static str]), tx: &mut Tx, then: impl FnOnce(&mut App, PathBuf) + 'static) {
    let options = rune::FileDialogOptions { title: title.to_string(), file_name: Some(name), ..Default::default() }.filter(kind.0, kind.1);
    tx.save_file(options, move |s: &mut App, result, _tx| {
        if let Ok(Some(to)) = result {
            then(s, to);
        }
    });
}

fn save_marked(s: &mut App, tx: &mut Tx) {
    let Some((paper, embed)) = s.library.exchange.marked.take() else { return };
    save(t::library_export_marked_long(), format!("{}-annotated.pdf", paper.key), ("PDF", &["pdf"]), tx, move |s, to| {
        run(s, t::library_couldnt_export_annotations(), move |tx| {
            annotations::guard(&to).map_err(|e| e.to_string())?;
            let f = annotate::read(&paper.dir).map_err(|e| super::why::why(&e))?;
            let (_, mut edit) = open(&paper.path())?;
            let done = own::draw_on(&mut edit, &f, &paper.file, embed).map_err(|e| e.message)?;
            // Rewritten: an update after the paper would keep what was taken off its pages.
            edit.save(&to, false, &SaveOptions { mode: SaveMode::Rewrite, new_file: true, ..SaveOptions::default() }).map_err(|e| e.message)?;
            drop(tx.send(News::Exported { count: done.drawn, left: done.unlocated + done.skipped, to }));
            Ok(())
        });
    });
}

/// "Annotations (XFDF)…".
pub fn export(s: &mut App, tx: &mut Tx) {
    let Some(paper) = paper(s) else { return };
    save(t::library_export_xfdf_long(), format!("{}.xfdf", paper.key), ("XFDF", &["xfdf"]), tx, move |s, to| {
        run(s, t::library_couldnt_export_annotations(), move |tx| {
            annotations::guard(&to).map_err(|e| e.to_string())?;
            let f = annotate::read(&paper.dir).map_err(|e| super::why::why(&e))?;
            let out = xfdf::write(&f.annotations, &paper.file);
            fsio::save(&to, out.xml.as_bytes()).map_err(|e| super::why::why(&e))?;
            drop(tx.send(News::Exported { count: out.count, left: out.unlocated + out.skipped.values().sum::<usize>(), to }));
            Ok(())
        });
    });
}

// ---- In ----

fn open(path: &Path) -> Result<(Document, EditDoc), String> {
    let doc = Document::open(path).map_err(|e| e.message)?;
    let pdf = doc.engine_pdf().ok_or_else(|| t::library_couldnt_import_annotations().to_string())?;
    let edit = reader_ops::edit::open_engine(pdf, None, Some(path)).map_err(|e| e.message)?;
    Ok((doc, edit))
}

fn inspect(doc: &Document) -> Result<Inspector, String> {
    doc.engine_pdf().map(Inspector::from_engine).ok_or_else(|| t::library_couldnt_import_annotations().to_string())
}

/// "Import annotations…": an XFDF file, or a PDF, picked.
pub fn import(s: &mut App, tx: &mut Tx) {
    let Some(paper) = paper(s) else { return };
    let options = rune::FileDialogOptions { title: t::library_import_annotations().trim_end_matches('…').trim_end().to_string(), ..Default::default() }.filter("XFDF, PDF", &["xfdf", "pdf"]);
    tx.open_files(options, move |s: &mut App, result, _tx| {
        for f in result.ok().flatten().unwrap_or_default() {
            bring(s, paper.clone(), From::File(f), None);
        }
    });
}

/// The paper's own PDF's annotations into its annotation file, where they can be changed.
pub fn bring_own(s: &mut App, _tx: &mut Tx) {
    if let Some(p) = paper(s) {
        bring(s, p, From::Itself, None);
    }
}

/// Files named as XFDF, dropped on an item: into its main PDF's annotations. False when they
/// aren't all, or the item has no PDF.
pub fn dropped(s: &mut App, files: &[PathBuf], item: usize) -> bool {
    if !all_xfdf(files) {
        return false;
    }
    let Some(paper) = s.library.data.as_ref().and_then(|d| d.lib.items.get(item)).and_then(Paper::of) else { return false };
    for f in files {
        bring(s, paper.clone(), From::File(f.clone()), None);
    }
    true
}

/// Dropped on the paper being read.
pub fn dropped_on_page(s: &mut App, files: &[PathBuf]) -> bool {
    if super::shown(s) || !all_xfdf(files) {
        return false;
    }
    let Some(p) = paper(s) else { return false };
    for f in files {
        bring(s, p.clone(), From::File(f.clone()), None);
    }
    true
}

pub fn all_xfdf(files: &[PathBuf]) -> bool {
    !files.is_empty() && files.iter().all(|f| f.extension().is_some_and(|e| e.eq_ignore_ascii_case("xfdf")))
}

fn bring(s: &mut App, paper: Paper, from: From, which: Option<Source>) {
    run(s, t::library_couldnt_import_annotations(), move |tx| {
        let (doc, edit) = open(&paper.path())?;
        let pdf = |doc: &Document, edit: &EditDoc, hidden: &[&str]| -> Result<_, String> {
            let brought = own::bring(edit, &inspect(doc)?, hidden, which);
            if let Ok(own::Brought { unread: Some(e), .. }) = &brought {
                tracing::warn!("the XFDF in a PDF doesn't read: {e}");
            }
            Ok(brought)
        };
        let brought = match &from {
            From::Itself => {
                let f = annotate::read(&paper.dir).map_err(|e| super::why::why(&e))?;
                pdf(&doc, &edit, &f.hidden(&paper.file))?
            }
            From::File(p) if lanti_library::ingest::looks_like_pdf(p) => {
                let (doc, edit) = open(p)?;
                pdf(&doc, &edit, &[])?
            }
            From::File(p) => {
                let bytes = std::fs::read(p).map_err(|e| super::why::why_io(p, e))?;
                let x = xfdf::read_bytes(&bytes).map_err(|e| super::why::why(&e))?;
                Ok(own::Brought { marks: x.marks, source: Source::Embedded, pages_only: 0, skipped: x.skipped, unread: None })
            }
        };
        let news = match brought {
            Err(Differs(count)) => News::Differ { paper, from, count },
            Ok(b) => {
                let done = own::import(&paper.dir, &paper.file, (&doc, &edit), b.marks, false).map_err(|e| super::why::why(&e))?;
                News::Imported { paper, done, skipped: b.skipped.values().sum() }
            }
        };
        drop(tx.send(news));
        Ok(())
    });
}

/// An item was added in `dir`: whether its PDF is one exported with its annotations in it, to be
/// asked about.
pub fn added(s: &mut App, dir: &Path) {
    let dir = dir.to_path_buf();
    let reading = s.library.exchange.reading;
    run(s, t::library_couldnt_import_annotations(), move |tx| {
        let item = lanti_library::Item::load(&dir, "", Vec::new());
        // Not said when it doesn't open: adding it said so, and nothing was asked of this.
        if let Some(p) = Paper::of(&item)
            && let Ok((doc, _)) = open(&p.path())
            && own::embedded(&inspect(&doc)?).is_some_and(|x| x.is_ok_and(|x| !x.marks.is_empty()))
        {
            drop(tx.send(News::Came(p)));
        }
        Ok(())
    });
    s.library.exchange.reading = reading;
}

/// The notice's button: those papers' annotations brought in.
pub(super) fn bring_all(s: &mut App, papers: Vec<Paper>) {
    for p in papers {
        bring(s, p, From::Itself, Some(Source::Embedded));
    }
}

/// What came of it.
pub fn poll(s: &mut App) -> bool {
    let mut news = Vec::new();
    s.library.exchange.rx.retain(|rx| loop {
        match rx.try_recv() {
            Ok(n) => news.push(n),
            Err(e) => return e == std::sync::mpsc::TryRecvError::Empty,
        }
    });
    let any = !news.is_empty();
    for n in news {
        match n {
            News::Exported { count, left, to } => {
                let mut words = t::library_exported_annotations(count as u64, to.file_name().map_or_default(|n| n.to_string_lossy().into_owned()));
                if left > 0 {
                    words = format!("{words} {}", t::library_annotations_not_exported(left as u64));
                }
                notice::show(s, words, None);
            }
            News::Imported { paper, done, skipped } => {
                annotations::written(s, &paper.dir);
                let n = done.merged.added.len();
                let mut words = vec![if n == 0 { t::library_no_new_annotations(&paper.key) } else { t::library_imported_annotations(n as u64, &paper.key) }];
                if !done.merged.conflicts.is_empty() {
                    words.push(t::library_annotations_differ_kept(done.merged.conflicts.len() as u64));
                }
                if skipped + done.no_page > 0 {
                    words.push(t::library_annotations_not_added((skipped + done.no_page) as u64));
                }
                notice::show(s, words.join(" "), None);
            }
            News::Differ { paper, from, count } => s.library.exchange.differ.push_back((paper, from, count)),
            News::Came(paper) => {
                // Several added at once: one notice for them all.
                let mut papers = match s.library.notice.take_if(|n| n.brings()) {
                    Some(n) => n.papers(),
                    None => Vec::new(),
                };
                papers.push(paper);
                notice::show(s, t::library_came_with_annotations(papers.len() as u64), Some(notice::Action::BringIn(papers)));
            }
            News::Failed { title, why } => s.library.failed = Some(Failed { title: title.to_string(), details: Some(why), shown: false }),
        }
    }
    any
}

/// Over the paper, when it was asked for there: what the library would say.
pub fn pills(s: &App, k: &Kit) -> Vec<El> {
    if !s.library.exchange.reading {
        return Vec::new();
    }
    notice::pill(s, k).into_iter().chain(super::view::failed_pill(s, k)).collect()
}

// ---- The dialogs ----

fn differ_answer(s: &mut App, take: Option<Source>) {
    if let Some((paper, from, _)) = s.library.exchange.differ.pop_front()
        && take.is_some()
    {
        bring(s, paper, from, take);
    }
}

pub fn dialogs(s: &App, k: &Kit, layer: &mut Vec<El>) {
    if let Some((_, embed)) = &s.library.exchange.marked {
        let close = |s: &mut App| s.library.exchange.marked = None;
        let embed_box = Checkbox::new(*embed).label(t::library_export_embed()).on_toggle(|s: &mut App| {
            if let Some((_, embed)) = &mut s.library.exchange.marked {
                *embed = !*embed;
            }
        });
        let about = text(t::library_export_embed_about(crate::i18n::display_name())).font(k.ty.small).color(k.c.text_muted).wrap().w_full().pl(24.0);
        let buttons = row()
            .w_full()
            .padding(16.0)
            .gap(8.0)
            .child(el().grow(1.0))
            .child(Button::new(t::cancel()).variant(ButtonVariant::Ghost).on_press(close).build(k).key("library-marked-cancel"))
            .child(Button::new(t::export_button()).variant(ButtonVariant::Submit).shortcut("↩").on_press(save_marked).build(k).key("library-marked-save").default_button().autofocus());
        Dialog::new("library-marked", t::library_export_marked_long())
            .close_button(false)
            .description(t::library_export_marked_about())
            .width(480.0)
            .fit()
            .open(true)
            .on_close(close)
            .child(col().w_full().child(col().w_full().px(16.0).gap(4.0).child(embed_box.build(k).key("library-marked-embed")).child(about)).child(buttons))
            .build(k, layer);
    } else if let Some((_, from, count)) = s.library.exchange.differ.front() {
        let of = match from {
            From::File(p) => p.file_name().map(|n| n.to_string_lossy().into_owned()),
            From::Itself => None,
        };
        let of = of.map(|n| text(n).font(k.ty.small).color(k.c.text_muted).truncate().w_full().px(16.0));
        let buttons = row()
            .w_full()
            .padding(16.0)
            .gap(8.0)
            .child(Button::new(t::cancel()).variant(ButtonVariant::Ghost).on_press(|s: &mut App| differ_answer(s, None)).build(k).key("library-differ-cancel"))
            .child(el().grow(1.0))
            .child(Button::new(t::library_take_exported()).variant(ButtonVariant::Neutral).on_press(|s: &mut App| differ_answer(s, Some(Source::Embedded))).build(k).key("library-differ-exported"))
            .child(Button::new(t::library_take_pages()).variant(ButtonVariant::Submit).shortcut("↩").on_press(|s: &mut App| differ_answer(s, Some(Source::Pages))).build(k).key("library-differ-pages").default_button().autofocus());
        Dialog::new("library-differ", t::library_annotations_differ())
            .close_button(false)
            .description(t::library_annotations_differ_about(*count as u64))
            .width(480.0)
            .fit()
            .open(true)
            .on_close(|s: &mut App| differ_answer(s, None))
            .child(col().w_full().children(of).child(buttons))
            .build(k, layer);
    }
}
