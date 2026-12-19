//! What the recogniser is sent from a PDF (spec 7, first step): the information dictionary, the
//! page count, and each of the first five pages' words by line, read with styles so each word
//! says its size, font, and whether it is bold or italic.
//!
//! Words follow the engine's word boxes, with one change to match what Zotero's client sends:
//! punctuation (`?.,;!¡¿。、·(){}[]/$:`) stands as a word of its own, without a space after it,
//! so `Attention,` is two words.

use reader_core::Document;
use reader_core::text::{TextChar, TextPage};
use reader_library::net::{PageWords, RECOGNIZER_PAGES, RecognizerInput, Word};
use std::collections::BTreeMap;
use std::path::Path;

const PUNCTUATION: &str = "?.,;!¡¿。、·(){}[]/$:";

/// Read `path`. `file_name` is the name the recogniser is told (the original's, for a download).
pub fn input(path: &Path, file_name: &str) -> Result<RecognizerInput, String> {
    let doc = Document::open(path).map_err(|e| e.message)?;
    let info = doc.info();
    let mut metadata = BTreeMap::new();
    for (k, v) in [
        ("Title", info.title),
        ("Author", info.author),
        ("Subject", info.subject),
        ("Keywords", info.keywords),
        ("Creator", info.creator),
        ("Producer", info.producer),
        ("CreationDate", info.creation_date),
        ("ModDate", info.modification_date),
    ] {
        if let Some(v) = v {
            metadata.insert(k.to_string(), v);
        }
    }
    let total_pages = doc.page_count();
    let pages = (0..total_pages.min(RECOGNIZER_PAGES))
        .map(|p| match doc.styled_page(p) {
            Ok((tp, _)) => page_words(&tp),
            // A page that doesn't read is sent empty, as a page without text.
            Err(_) => doc.page_size(p).map(|s| PageWords { width: s.w, height: s.h, lines: Vec::new() }).unwrap_or_default(),
        })
        .collect();
    Ok(RecognizerInput { file_name: file_name.to_string(), metadata, total_pages, pages })
}

fn page_words(tp: &TextPage) -> PageWords {
    // Fonts by name in order of first use: a word's `font_index`.
    let mut fonts: Vec<String> = Vec::new();
    let mut lines = Vec::new();
    for line in &tp.lines {
        let mut words: Vec<Word> = Vec::new();
        let ws = &tp.words[line.words.clone()];
        for w in ws {
            let chars: Vec<&TextChar> = tp.chars[w.chars.clone()].iter().filter(|c| !c.synthetic && !c.c.is_whitespace()).collect();
            // The engine's word, cut before and after each punctuation mark.
            let mut runs: Vec<Vec<&TextChar>> = Vec::new();
            for c in chars {
                let punct = PUNCTUATION.contains(c.c);
                match runs.last_mut() {
                    Some(r) if !punct && !r.last().is_some_and(|l| PUNCTUATION.contains(l.c)) => r.push(c),
                    _ => runs.push(vec![c]),
                }
            }
            let n = runs.len();
            for (i, run) in runs.into_iter().enumerate() {
                let mut word = word(tp, &run, &mut fonts);
                // A space follows the engine's word, not the pieces cut from inside it.
                word.space_after = i + 1 == n;
                words.push(word);
            }
        }
        if let Some(last) = words.last_mut() {
            last.space_after = false;
        }
        if !words.is_empty() {
            lines.push(words);
        }
    }
    PageWords { width: tp.size.w, height: tp.size.h, lines }
}

fn word(tp: &TextPage, run: &[&TextChar], fonts: &mut Vec<String>) -> Word {
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for c in run {
        let b = c.quad.bbox();
        x0 = x0.min(b.x0);
        y0 = y0.min(b.y0);
        x1 = x1.max(b.x1);
        y1 = y1.max(b.y1);
    }
    let first = run[0];
    let style = (first.style as usize).checked_sub(1).and_then(|i| tp.styles.get(i));
    let font_index = match style {
        Some(s) => fonts.iter().position(|f| *f == s.name).unwrap_or_else(|| {
            fonts.push(s.name.clone());
            fonts.len() - 1
        }),
        None => 0,
    };
    // The engine's boxes run from the font's ascent to its descent; the baseline isn't kept, so
    // it is put a fifth of the way up from the bottom, where it sits in most text faces.
    let b = first.quad.bbox();
    let baseline = b.y1 - (b.y1 - b.y0) * 0.2;
    Word {
        x_min: x0,
        y_min: y0,
        x_max: x1,
        y_max: y1,
        font_size: first.size,
        space_after: false,
        baseline,
        bold: style.is_some_and(|s| s.bold || s.weight >= 600),
        italic: style.is_some_and(|s| s.italic),
        font_index,
        text: run.iter().map(|c| c.c).collect(),
    }
}
