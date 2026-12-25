//! `links --preview`: what a link inside the document leads to, whole.

use crate::common::{json, pdf_bytes, stream_obj, tmp};
use std::fmt::Write;

/// A page's text: `(x, y from the top, words)` a line, at 10 points.
fn page(lines: &[(i32, i32, &str)]) -> Vec<u8> {
    let mut s = String::from("BT /F 10 Tf ");
    for (x, y, t) in lines {
        write!(s, "1 0 0 1 {x} {} Tm ({t}) Tj ", 792 - y).unwrap();
    }
    s.push_str("ET");
    stream_obj("", s.as_bytes())
}

/// The second of three references begins at the foot of the left column and ends at the head of
/// the right one: its preview is the whole of it, in two pieces, and nothing of the others.
#[test]
fn a_reference_over_a_column_break_is_shown_whole() {
    let mut refs = vec![];
    for y in (72..640).step_by(12) {
        refs.push((60, y, "Words of the paper's end, set to the full width"));
    }
    refs.extend([
        (60, 668, "[1] A. First. A paper that comes before, with a"),
        (78, 680, "title of two lines. Journal, 2001."),
        (60, 700, "[2] B. Second. The paper that is cited, with a"),
        (78, 712, "title that runs on from the foot of the one"),
        (330, 72, "column to the head of the other. Journal, 2002."),
        (312, 92, "[3] C. Third. A paper that comes after, with a"),
        (330, 104, "title of two lines. Journal, 2003."),
    ]);
    for y in (130..640).step_by(12) {
        refs.push((312, y, "Words of the appendix, set to the full width"));
    }
    let kid = |content: usize, more: &str| format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F 7 0 R >> >> /Contents {content} 0 R {more} >>").into_bytes();
    let pdf = pdf_bytes(&[
        b"<< /Type /Catalog /Pages 2 0 R /Dests << /cite.second [4 0 R /XYZ 60 102 null] >> >>".to_vec(),
        b"<< /Type /Pages /Count 2 /Kids [3 0 R 4 0 R] >>".to_vec(),
        kid(5, "/Annots [<< /Type /Annot /Subtype /Link /Rect [118 708 132 722] /Dest /cite.second >>]"),
        kid(6, ""),
        page(&[(60, 80, "As shown in [2], it is.")]),
        page(&refs),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
    ]);
    let file = tmp("link-preview").join("paper.pdf");
    std::fs::write(&file, pdf).unwrap();

    let shown = &json(&["links", file.to_str().unwrap(), "--preview"])["links"][0]["preview"];
    assert_eq!(shown["kind"], "reference", "{shown}");
    assert_eq!(shown["areas"].as_array().unwrap().len(), 2, "{shown}");
    let text = shown["text"].as_str().unwrap();
    assert!(text.starts_with("[2] B. Second.") && text.ends_with("Journal, 2002."), "{text}");
}
