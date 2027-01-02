//! `lib export KEY --pdf`: a copy of an item's PDF with its annotations drawn on it (spec 5.2); of a
//! book (EPUB), the book as a PDF with them.

use super::annotations::item_named;
use super::common::warn;
use super::{fail, schema};
use crate::Global;
use crate::input::Input;
use crate::out::{Fail, line, print_json};
use crate::write::{WriteOpts, Written};
use clap::Args;
use lanti_library::annotate;
use lanti_library_pdf::book_marks::{self, BookText};
use lanti_library_pdf::exchange::{self, Xfdf};
use reader_ops::edit::SaveOptions;
use schemars::JsonSchema;
use serde::Serialize;

#[derive(Args, Debug)]
pub struct ExportArgs {
    /// The item, KEY or @KEY (@KEY/FILE for another of its attachments).
    pub key: String,
    /// The PDF, its annotations drawn on it. A book (EPUB) is made into a PDF.
    #[arg(long, required = true)]
    pub pdf: bool,
    /// The file to write.
    #[arg(short, long, value_name = "FILE.pdf")]
    pub output: String,
    /// Put the annotations in the PDF as XFDF too, with the text they mark and their ids, for
    /// another Lanti to read back. Their comments go with them either way.
    #[arg(long)]
    pub embed_xfdf: bool,
    #[command(flatten)]
    pub password: crate::secret::PasswordArgs,
}

/// `lanti.lib-export/1`
#[derive(Serialize, JsonSchema)]
pub struct LibExportDoc {
    schema: String,
    key: String,
    file: String,
    output: Written,
    /// Annotations drawn on it.
    annotations: usize,
    /// Left out: not found again in the item's PDF as it is now.
    unlocated: usize,
    /// Left out: of a kind that isn't drawn.
    skipped: usize,
    /// The XFDF is in it.
    embedded_xfdf: bool,
}

pub fn run(a: &ExportArgs, g: &Global) -> Result<(), Fail> {
    let password = a.password.get()?;
    let arg = if a.key.starts_with('@') { a.key.clone() } else { format!("@{}", a.key) };
    let r = item_named(&arg)?;
    let f = annotate::read(&r.item.dir).map_err(fail)?;
    let input = Input::open(&r.path.to_string_lossy(), password)?;
    let (edit, drawn) = if book_marks::by_text(input.doc()?) {
        if a.embed_xfdf {
            return Err(Fail::unsupported(format!("{} is a book, and XFDF has no place for a mark in one", r.file)).hint("leave out --embed-xfdf"));
        }
        exchange::book_as_pdf(&BookText::of(&crate::input::settle(input.doc()?.clone())?), &f, &r.file).map_err(fail)?
    } else {
        let mut edit = crate::cmd::edit::open(&input, password)?;
        let xfdf = if a.embed_xfdf { Xfdf::Attach } else { Xfdf::LeaveOut };
        let drawn = exchange::draw_on(&mut edit, &f, &r.file, xfdf).map_err(Fail::from)?;
        (edit, drawn)
    };
    crate::confine::write(&a.output)?;
    let w = WriteOpts { output: Some(a.output.clone()), in_place: false, dry_run: false, rewrite: true, incremental: false };
    let pages = edit.page_count();
    let written = crate::cmd::edit::save_doc(&edit, &a.output, false, &w, SaveOptions::default(), pages)?;
    if drawn.unlocated > 0 {
        warn(format!("{} annotations left out: they weren't found again in the PDF as it is now", drawn.unlocated));
    }
    if drawn.skipped > 0 {
        warn(format!("{} annotations left out: of kinds that aren't drawn", drawn.skipped));
    }
    let doc = LibExportDoc {
        schema: schema("lib-export"),
        key: r.item.key.clone(),
        file: r.file,
        output: written,
        annotations: drawn.drawn,
        unlocated: drawn.unlocated,
        skipped: drawn.skipped,
        embedded_xfdf: a.embed_xfdf,
    };
    if a.output == "-" {
        return Ok(());
    }
    if g.json {
        return print_json(&doc);
    }
    line(format!("wrote {} with {} annotations", doc.output.path, doc.annotations))
}
