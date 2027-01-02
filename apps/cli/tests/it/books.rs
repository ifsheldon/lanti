//! What a book's words and formulas read as, and what its links lead to (spec 6).

use crate::common::*;
use std::process::Command;

/// A formula is shown, not the words its book has for a screen reader, which were all a textbook's ten
/// thousand formulas came to ("Alternative text not available"); in a line that can be read.
#[test]
fn a_formula_in_a_book_can_be_read() {
    let dir = tmp("book-formula");
    let math = |alt: &str, m: &str| format!("<p><math xmlns=\"http://www.w3.org/1998/Math/MathML\" alttext=\"{alt}\">{m}</math></p>");
    let sum = "<munderover><mo>∑</mo><mrow><mi>i</mi><mo>=</mo><mn>1</mn></mrow><mi>n</mi></munderover>\n<msub><mi>x</mi><mi>i</mi></msub><mo>=</mo><mfrac><mn>1</mn><mrow><mn>2</mn><mi>a</mi></mrow></mfrac>";
    let matrix = "<mi>A</mi><mo>=</mo><mfenced open=\"[\" close=\"]\"><mtable><mtr><mtd><mn>1</mn></mtd><mtd><mn>0</mn></mtd></mtr><mtr><mtd><mn>0</mn></mtd><mtd><mn>1</mn></mtd></mtr></mtable></mfenced>";
    let steps = "<mtable><mtr><mtd><mi>x</mi></mtd><mtd><mo>=</mo><mi>y</mi></mtd></mtr><mtr><mtd/><mtd><mo>=</mo><mn>2</mn></mtd></mtr></mtable>";
    let body = [math("none available", sum), math("none available", matrix), math("none available", steps), math("the words", "")].concat();
    let path = book(&dir, "m.epub", "<dc:title>m</dc:title>", &body);
    let out = Command::new(bin()).arg("text").arg(&path).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let text = String::from_utf8(out.stdout).unwrap();
    assert_eq!(text.split_whitespace().collect::<Vec<_>>().join(" "), "∑i=1n xi = 1/(2a) A = [1, 0; 0, 1] x = y = 2 the words");
}

/// A letter drawn in several pieces, a mark over an Arabic one or the parts of a Devanagari one, leaves
/// its word whole: a third of a Hindi book's words had a space in them, and weren't found.
#[test]
fn marks_on_letters_leave_words_whole() {
    let dir = tmp("book-marks");
    let (hindi, arabic) = ("हमारे दिवाली साल थी हिन्दी में", "جدّي قطّ أحدٌ صلّى رمضانًا");
    let path = book(&dir, "w.epub", "<dc:title>w</dc:title>", &format!("<p>{hindi}</p><p dir=\"rtl\">{arabic}</p>"));
    let out = Command::new(bin()).arg("text").arg(&path).output().unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    assert_eq!(text.split_whitespace().collect::<Vec<_>>().join(" "), format!("{hindi} {arabic}"));
}

/// A note is shown whole and alone, over two paragraphs where it has them, whether its book marks it
/// as one or only links to it. Hardly any book does mark them.
#[test]
fn a_note_in_a_book_is_shown_whole() {
    let dir = tmp("book-note");
    let body = "<p>Said here<a epub:type=\"noteref\" href=\"#a\">1</a> and there<a href=\"#b\">[2]</a>.</p>\
        <aside id=\"a\" epub:type=\"footnote\"><p>1. The first note.</p><p>Its second paragraph.</p></aside>\
        <p id=\"b\">[2] The second note.</p><p>Words that are in no note.</p>";
    let path = book(&dir, "n.epub", "<dc:title>n</dc:title>", body);
    let shown = json(&["links", path.to_str().unwrap(), "--preview"]);
    let texts: Vec<&str> = shown["links"].as_array().unwrap().iter().map(|l| l["preview"]["text"].as_str().unwrap()).collect();
    assert_eq!(texts, ["1. The first note. Its second paragraph.", "[2] The second note."]);
}
