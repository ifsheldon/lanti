//! What a book's formulas read as (spec 6).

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
