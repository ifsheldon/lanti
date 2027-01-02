//! Annotations to and from other PDF programs (spec 5.2, 15): a copy of a paper with its
//! annotations drawn on it, the annotations alone as XFDF, and either brought into an item: a file
//! picked, one dropped on a paper, what a PDF just added came with, or the ones a paper's own PDF
//! has, which can be changed once they are in the annotation file. `lanti_library_pdf::exchange` does it, as it
//! does for the command line's `annotate export`, `annotate import` and `lib export`; the files are
//! read and written on a thread, and what came of it is said in the library's notice (or its error
//! pill), over the paper too when it was asked for there.

use crate::library::backend::jobs::Job;
use crate::library::backend::moved::Moved;
use crate::library::{Failed, annotations, ask, errors, kit, notice};
use crate::app::App;
use lanti_library::{FileKind, Run, annotate, fsio, xfdf};
use lanti_library_pdf::book_marks::{self, BookText};
use lanti_library_pdf::exchange::{self, Differs, Pdf, Source, Xfdf};
use reader_core::Document;
use reader_i18n::t;
use reader_ops::edit::{EditDoc, SaveMode, SaveOptions};
use rune::{El, Tx, col, el, text};
use rune_kit::{Button, ButtonVariant, Checkbox, Kit};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};

/// The attachment whose annotations go out or come in.
#[derive(Clone, Debug)]
pub struct Paper {
    dir: PathBuf,
    key: String,
    file: String,
}

impl Paper {
    /// Its main attachment.
    pub fn of(item: &lanti_library::Item) -> Option<Paper> {
        let path = item.main_on_disk()?;
        Some(Paper { dir: item.dir.clone(), key: item.key.clone(), file: path.file_name()?.to_string_lossy().into_owned() })
    }

    fn path(&self) -> PathBuf {
        self.dir.join(&self.file)
    }

    /// It is a PDF: a mark in a book has no place in an XFDF, and what other programs make isn't
    /// brought into one.
    pub fn is_pdf(&self) -> bool {
        FileKind::of_name(&self.file) == Some(FileKind::Pdf)
    }

    pub fn follow(&mut self, moved: &Moved) {
        let Some(now) = moved.path(&self.path()) else { return };
        if let Some(dir) = now.parent() {
            *self = Paper { dir: dir.to_path_buf(), key: crate::library::name_of(dir), file: crate::library::name_of(&now) };
        }
    }
}

/// Where marks come from.
#[derive(Clone)]
pub enum From {
    File(PathBuf),
    /// The paper's own PDF.
    Itself,
}

pub enum News {
    Exported { count: usize, left: usize, to: PathBuf },
    Imported { paper: Paper, done: exchange::Imported },
    Differ { paper: Paper, from: From, count: usize },
    /// PDFs just added that have marks to bring in.
    Came(Vec<Paper>),
    Failed { title: &'static str, why: String },
}

/// What a thread did, if there's something to say of it; or why it couldn't.
pub type Done = Result<Option<News>, String>;

#[derive(Default)]
pub struct Exchange {
    /// The dialog for the marked copy, and whether the XFDF goes in it.
    marked: Option<(Paper, bool)>,
    /// Which annotations to take, asked of one after another: several files can be picked at once.
    differ: VecDeque<(Paper, From, usize)>,
    /// Asked for over a paper: what came of it is said there.
    reading: bool,
}

impl Exchange {
    /// The papers its questions are about are elsewhere now perhaps.
    pub fn follow(&mut self, moved: &Moved) {
        self.marked.iter_mut().map(|(p, _)| p).chain(self.differ.iter_mut().map(|(p, ..)| p)).for_each(|p| p.follow(moved));
    }
}

/// The paper in view, or the one item selected in the library.
fn paper(s: &App) -> Option<Paper> {
    if crate::library::shown(s) {
        let [one] = crate::library::targets(s)[..] else { return None };
        return Paper::of(one);
    }
    let m = annotations::mode(s, s.active).filter(|m| !m.shown.gone)?;
    Some(Paper { dir: m.dir.clone(), key: m.key.clone(), file: m.file.clone() })
}

pub fn can(s: &App) -> bool {
    crate::library::ON_DISK && paper(s).is_some()
}

/// The same, and a PDF, for what goes by XFDF.
pub fn can_xfdf(s: &App) -> bool {
    crate::library::ON_DISK && paper(s).is_some_and(|p| p.is_pdf())
}

/// The paper in view has annotations of its own PDF's.
pub fn can_bring_own(s: &App) -> bool {
    can_xfdf(s) && !crate::library::shown(s) && annotations::has_own(s, s.active)
}

fn run(s: &mut App, title: &'static str, f: impl FnOnce() -> Done + Send + 'static) {
    s.library.backend.exchanging.borrow_mut().add(s.library.me, title, Job::spawn("library-exchange", f));
    s.library.exchange.reading = !crate::library::shown(s);
}

// ---- Out ----

/// The paper to draw on.
fn open(path: &Path) -> Result<EditDoc, String> {
    let doc = Document::open(path).map_err(|e| e.message)?;
    let pdf = doc.engine_pdf().ok_or_else(|| t::library_couldnt_export_annotations().to_string())?;
    reader_ops::edit::open_engine(pdf, None, Some(path)).map_err(|e| e.message)
}

/// "PDF with annotations…": the dialog, for what a PDF's copy can carry besides. A book's has nothing
/// to choose.
pub fn marked(s: &mut App, tx: &mut Tx) {
    match paper(s) {
        Some(p) if p.is_pdf() => s.library.exchange.marked = Some((p, true)),
        Some(p) => save_as(p, false, tx),
        None => {}
    }
}

/// Where a file goes unless another place is picked: the item's name, the last folder used.
fn save(title: &str, name: String, kind: (&str, &'static [&'static str]), tx: &mut Tx, then: impl FnOnce(&mut App, PathBuf) + 'static) {
    let options = rune::FileDialogOptions { title: title.to_string(), file_name: Some(name), ..Default::default() }.filter(kind.0, kind.1);
    crate::files::ask_save(tx, options, move |s, to, _tx| then(s, crate::files::path_of(&to)));
}

fn save_marked(s: &mut App, tx: &mut Tx) {
    if let Some((paper, embed)) = s.library.exchange.marked.take() {
        save_as(paper, embed, tx);
    }
}

fn save_as(paper: Paper, embed: bool, tx: &mut Tx) {
    save(t::library_export_marked_long(), format!("{}-annotated.pdf", paper.key), ("PDF", &["pdf"]), tx, move |s, to| {
        run(s, t::library_couldnt_export_annotations(), move || {
            annotations::guard(&to).map_err(|e| e.to_string())?;
            let f = annotate::read(&paper.dir).map_err(|e| errors::why(&e))?;
            let (edit, done) = if paper.is_pdf() {
                let mut edit = open(&paper.path())?;
                let done = exchange::draw_on(&mut edit, &f, &paper.file, if embed { Xfdf::Attach } else { Xfdf::LeaveOut }).map_err(|e| e.message)?;
                (edit, done)
            } else {
                // On the pages it has here, at the size its text is read at.
                let doc = Document::open(paper.path()).and_then(crate::book_style::as_read).map_err(|e| e.message)?;
                let doc = book_marks::settled(doc).map_err(|e| errors::why(&e))?;
                exchange::book_as_pdf(&BookText::of(&doc), &f, &paper.file).map_err(|e| errors::why(&e))?
            };
            // Rewritten: an update after the paper would keep what was taken off its pages.
            edit.save(&to, false, &SaveOptions { mode: SaveMode::Rewrite, new_file: true, ..SaveOptions::default() }).map_err(|e| e.message)?;
            Ok(Some(News::Exported { count: done.drawn, left: done.unlocated + done.skipped, to }))
        });
    });
}

/// "Annotations (XFDF)…".
pub fn export(s: &mut App, tx: &mut Tx) {
    let Some(paper) = paper(s) else { return };
    save(t::library_export_xfdf_long(), format!("{}.xfdf", paper.key), ("XFDF", &["xfdf"]), tx, move |s, to| {
        run(s, t::library_couldnt_export_annotations(), move || {
            annotations::guard(&to).map_err(|e| e.to_string())?;
            let f = annotate::read(&paper.dir).map_err(|e| errors::why(&e))?;
            let out = xfdf::write(&f.annotations, &paper.file);
            fsio::save(&to, out.xml.as_bytes()).map_err(|e| errors::why(&e))?;
            Ok(Some(News::Exported { count: out.count, left: out.unlocated + out.skipped.values().sum::<usize>(), to }))
        });
    });
}

// ---- In ----

/// "Import annotations…": an XFDF file, or a PDF, picked.
pub fn import(s: &mut App, tx: &mut Tx) {
    let Some(paper) = paper(s) else { return };
    let options = rune::FileDialogOptions { title: t::library_import_annotations().trim_end_matches('…').trim_end().to_string(), ..Default::default() }.filter("XFDF, PDF", &["xfdf", "pdf"]);
    crate::files::ask_open(tx, options, move |s, files, _tx| {
        for f in files {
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
    let Some(paper) = s.library.data.as_ref().and_then(|d| d.lib.items.get(item)).and_then(Paper::of).filter(Paper::is_pdf) else { return false };
    for f in files {
        bring(s, paper.clone(), From::File(f.clone()), None);
    }
    true
}

/// Dropped on the paper being read.
pub fn dropped_on_page(s: &mut App, files: &[PathBuf]) -> bool {
    if crate::library::shown(s) || !all_xfdf(files) {
        return false;
    }
    let Some(p) = paper(s).filter(Paper::is_pdf) else { return false };
    for f in files {
        bring(s, p.clone(), From::File(f.clone()), None);
    }
    true
}

pub fn all_xfdf(files: &[PathBuf]) -> bool {
    !files.is_empty() && files.iter().all(|f| f.extension().is_some_and(|e| e.eq_ignore_ascii_case("xfdf")))
}

fn bring(s: &mut App, paper: Paper, from: From, which: Option<Source>) {
    run(s, t::library_couldnt_import_annotations(), move || {
        let pdf = Pdf::attachment(&paper.dir, &paper.file, None).map_err(|e| errors::why(&e))?;
        let brought = match &from {
            From::Itself => {
                let f = annotate::read(&paper.dir).map_err(|e| errors::why(&e))?;
                pdf.bring(&f.hidden(&paper.file), which)
            }
            From::File(p) if FileKind::of_file(p).is_ok_and(|k| k == Some(FileKind::Pdf)) => Pdf::open(p, None).map_err(|e| errors::why(&e))?.bring(&[], which),
            From::File(p) => {
                let bytes = std::fs::read(p).map_err(|e| errors::why_io(p, e))?;
                Ok(xfdf::read_bytes(&bytes).map_err(|e| errors::why(&e))?.into())
            }
        };
        Ok(Some(match brought {
            Err(Differs(count)) => News::Differ { paper, from, count },
            Ok(b) => {
                let done = exchange::import(&paper.dir, &paper.file, &pdf, b, Run::Real).map_err(|e| errors::why(&e))?;
                News::Imported { paper, done }
            }
        }))
    });
}

/// PDFs were added as the items in `dirs`: which of them were exported with their annotations
/// inside, to be asked about. Looked for here and not while they were added: it takes a look at
/// every page, which `lib add` would wait for and has nothing to say of.
pub fn added(s: &mut App, dirs: Vec<PathBuf>) {
    if dirs.is_empty() {
        return;
    }
    let reading = s.library.exchange.reading;
    run(s, t::library_couldnt_import_annotations(), move || {
        let papers = dirs.iter().filter_map(|dir| Paper::of(&lanti_library::Item::load(dir, "", lanti_library::Collection::default())));
        // Not said when one doesn't open: adding it said so, and nothing was asked of this.
        let came: Vec<Paper> = papers.filter(|p| p.is_pdf() && came(p).unwrap_or_default()).collect();
        Ok((!came.is_empty()).then_some(News::Came(came)))
    });
    s.library.exchange.reading = reading;
}

/// Whether this paper's PDF has annotations of ours to bring in.
fn came(paper: &Paper) -> Result<bool, String> {
    let pdf = Pdf::open(&paper.path(), None).map_err(|e| errors::why(&e))?;
    Ok(pdf.embedded().is_some_and(|x| x.is_ok_and(|x| !x.marks.is_empty())))
}

/// The notice's button: those papers' annotations brought in.
pub fn bring_all(s: &mut App, papers: Vec<Paper>) {
    for p in papers {
        bring(s, p, From::Itself, Some(Source::Embedded));
    }
}

/// What came of it.
pub fn poll(s: &mut App) -> bool {
    let mut news = Vec::new();
    {
        let backend = &s.library.backend;
        let mut jobs = backend.exchanging.borrow_mut();
        while let Some((title, done)) = jobs.poll(s.library.me, &backend.windows) {
            news.extend(done.unwrap_or_else(|e| Err(errors::why(&e))).unwrap_or_else(|why| Some(News::Failed { title, why })));
        }
    }
    let any = !news.is_empty();
    for n in news {
        match n {
            News::Exported { count, left, to } => {
                let mut words = t::library_exported_annotations(count as u64, crate::library::name_of(&to));
                if left > 0 {
                    words = format!("{words} {}", t::library_annotations_not_exported(left as u64));
                }
                notice::show(s, words, None);
            }
            News::Imported { paper, done } => {
                annotations::written(s, &paper.dir);
                let n = done.marks.added.len();
                let mut words = vec![if n == 0 { t::library_no_new_annotations(&paper.key) } else { t::library_imported_annotations(n as u64, &paper.key) }];
                if !done.marks.conflicts.is_empty() {
                    words.push(t::library_annotations_differ_kept(done.marks.conflicts.len() as u64));
                }
                let left = done.no_page + done.skipped.values().sum::<usize>();
                if left > 0 {
                    words.push(t::library_annotations_not_added(left as u64));
                }
                if done.pages_only > 0 {
                    words.push(t::library_annotations_on_pages(done.pages_only as u64));
                }
                if let Some(e) = done.unread {
                    tracing::warn!("the XFDF in a PDF doesn't read: {e}");
                    words.push(t::library_annotations_unread(crate::i18n::display_name()));
                }
                notice::show(s, notice::sentences(&words), None);
            }
            News::Differ { paper, from, count } => s.library.exchange.differ.push_back((paper, from, count)),
            News::Came(came) => {
                // Several added at once: one notice for them all.
                let mut papers = match s.library.notice.take_if(|n| n.brings()) {
                    Some(n) => n.papers(),
                    None => Vec::new(),
                };
                papers.extend(came);
                notice::show(s, t::library_came_with_annotations(papers.len() as u64), Some(notice::Action::BringIn(papers)));
            }
            News::Failed { title, why } => {
                s.library.backend.refuse();
                s.library.failed = Some(Failed { title: title.to_string(), details: Some(why), shown: false });
            }
        }
    }
    any
}

/// Over the paper, when it was asked for there: what the library would say.
pub fn pills(s: &App, k: &Kit) -> Vec<El> {
    let marks = crate::library::annotations::error_pill(s, k);
    if !s.library.exchange.reading {
        return marks.into_iter().collect();
    }
    marks.into_iter().chain(notice::pill(s, k)).chain(kit::failed_pill(s, k)).collect()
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
        let close: fn(&mut App) = |s| s.library.exchange.marked = None;
        let embed_box = Checkbox::new(*embed).label(t::library_export_embed()).on_toggle(|s: &mut App| {
            if let Some((_, embed)) = &mut s.library.exchange.marked {
                *embed = !*embed;
            }
        });
        let about = text(t::library_export_embed_about(crate::i18n::display_name())).font(k.ty.small).color(k.c.text_muted).wrap().w_full().pl(24.0);
        let embed = col().w_full().px(16.0).gap(4.0).child(embed_box.build(k).key("library-marked-embed")).child(about);
        let buttons = ask::buttons()
            .child(el().grow(1.0))
            .child(ask::cancel("library-marked-cancel", close, k))
            .child(ask::submit("library-marked-save", t::export_button(), save_marked, k));
        ask::dialog("library-marked", t::library_export_marked_long(), Some(t::library_export_marked_about().into()), close, k)
            .child(col().w_full().child(embed).child(buttons))
            .build(k, layer);
    } else if let Some((_, from, count)) = s.library.exchange.differ.front() {
        let of = match from {
            From::File(p) => Some(crate::library::name_of(p)),
            From::Itself => None,
        };
        let of = of.map(|n| text(n).font(k.ty.small).color(k.c.text_muted).truncate().w_full().px(16.0));
        let buttons = ask::buttons()
            .child(ask::cancel("library-differ-cancel", |s| differ_answer(s, None), k))
            .child(el().grow(1.0))
            .child(Button::new(t::library_take_exported()).variant(ButtonVariant::Neutral).on_press(|s: &mut App| differ_answer(s, Some(Source::Embedded))).build(k).key("library-differ-exported"))
            .child(ask::submit("library-differ-pages", t::library_take_pages(), |s: &mut App| differ_answer(s, Some(Source::Pages)), k));
        ask::dialog("library-differ", t::library_annotations_differ(), Some(t::library_annotations_differ_about(*count as u64)), |s| differ_answer(s, None), k)
            .child(col().w_full().children(of).child(buttons))
            .build(k, layer);
    }
}
