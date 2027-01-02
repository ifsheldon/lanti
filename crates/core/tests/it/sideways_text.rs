//! A drag along text a page shows sideways or upside down selected nothing: the character nearest
//! the pointer was looked for from left to right alone. So on a page turned by `/Rotate`, on text
//! up a page's margin, and in the columns of vertical Japanese.

use super::cjk_and_jpx::{obj, pdf, stream};
use reader_core::{Document, Granularity, Point, Selection, TextPage};
use std::sync::Arc;

const W: f32 = 600.0;
const H: f32 = 300.0;

/// A `W` by `H` page shown turned `rotate` degrees: each of `lines` at its text matrix, `/F1`
/// across and `/F2` down, every character an em wide or 0.6 of one.
fn page(rotate: u16, lines: &[(&str, &str, &str)]) -> Arc<TextPage> {
    let hex = |s: &str| s.encode_utf16().map(|u| format!("{u:04X}")).collect::<String>();
    let content: String = lines.iter().map(|(font, m, text)| format!("BT /{font} 12 Tf {m} Tm <{}> Tj ET\n", hex(text))).collect();
    let font = |encoding: &str| obj(&format!("<< /Type /Font /Subtype /Type0 /BaseFont /Test /Encoding /{encoding} /DescendantFonts [6 0 R] /ToUnicode /Identity-H >>"));
    let bytes = pdf(&[
        obj("<< /Type /Catalog /Pages 2 0 R >>"),
        obj("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        obj(&format!("<< /Type /Page /Parent 2 0 R /Rotate {rotate} /MediaBox [0 0 {W} {H}] /Resources << /Font << /F1 4 0 R /F2 5 0 R >> >> /Contents 8 0 R >>")),
        font("Identity-H"),
        font("Identity-V"),
        obj("<< /Type /Font /Subtype /CIDFontType2 /BaseFont /Test /CIDSystemInfo << /Registry (Test) /Ordering (Identity) /Supplement 0 >> /FontDescriptor 7 0 R /DW 600 >>"),
        obj("<< /Type /FontDescriptor /FontName /Test /Flags 32 /FontBBox [0 -200 1000 900] /ItalicAngle 0 /Ascent 900 /Descent -200 /CapHeight 700 /StemV 80 >>"),
        stream("", content.as_bytes()),
    ]);
    Document::from_bytes(bytes, None).unwrap().text_page(0).unwrap()
}

/// What a drag from `from` to `to` selects.
fn dragged(tp: &TextPage, from: Point, to: Point) -> String {
    let mut sel = Selection::start(tp, tp.caret_at(from), Granularity::Char);
    sel.extend(tp, sel.caret_at(tp, to));
    sel.page_range(tp.page, tp.chars.len()).map_or(String::new(), |r| tp.text_range(r))
}

#[test]
fn a_turned_page_is_selected_as_it_is_upright() {
    let lines = [
        ("F1", "1 0 0 1 72 220", "Alpha bravo charlie delta echo"),
        ("F1", "1 0 0 1 72 200", "foxtrot golf hotel"),
        ("F1", "1 0 0 1 72 180", "אבגד הוזח"),
        ("F1", "1 0 0 1 72 120", "India juliet kilo lima mike november oscar"),
    ];
    let upright = page(0, &lines);
    for rotate in [90, 180, 270] {
        let turned = page(rotate, &lines);
        assert_eq!(turned.text(), upright.text(), "{rotate}");
        for (i, j) in (0..120).flat_map(|i| (0..43).map(move |j| (i, j))) {
            let (x, y) = (3.1 + 5.0 * i as f32, 2.3 + 7.0 * j as f32);
            let at = match rotate {
                90 => Point::new(H - y, x),
                180 => Point::new(W - x, H - y),
                _ => Point::new(y, W - x),
            };
            assert_eq!(turned.caret_at(at), upright.caret_at(Point::new(x, y)), "{rotate}: the caret at {x}, {y}");
            assert_eq!(turned.char_near(at), upright.char_near(Point::new(x, y)), "{rotate}: the character at {x}, {y}");
        }
    }
}

#[test]
fn text_up_the_margin_and_down_a_column_is_dragged_over() {
    // The label runs up the page beside three lines, its box over the start of the second: 7.2
    // points a character, from y 250 (from the top) to 149.2.
    let body = ["One two three four", "five six seven eight", "nine ten eleven"];
    let tp = page(
        0,
        &[
            ("F1", "0 1 -1 0 90 50", "Margin label 1"),
            ("F1", "1 0 0 1 120 200", body[0]),
            ("F1", "1 0 0 1 120 120", body[1]),
            ("F1", "1 0 0 1 80 30", body[2]),
        ],
    );
    let on = |chars: f32| Point::new(86.0, 250.0 - 7.2 * chars);
    assert_eq!(dragged(&tp, on(0.1), on(5.9)), "Margin");
    assert_eq!(dragged(&tp, on(11.9), on(7.1)), "label");
    // On past its ends, beside the first line and just short of the last: still the label's.
    assert_eq!(dragged(&tp, on(7.1), on(18.0)), "label 1");
    assert_eq!(dragged(&tp, on(13.9), on(-1.0)), "Margin label 1");
    // Past the start of the line beside it, nearer the label: still the line's.
    assert_eq!(dragged(&tp, Point::new(148.0, 176.0), Point::new(97.0, 176.0)), "five");
    // A drag along a line under the label, a little above it, stays on the line.
    assert_eq!(dragged(&tp, Point::new(80.5, 265.0), Point::new(108.5, 257.0)), "nine");

    // A press in the gap between two lines beside the label is on the nearer one, as a word found
    // there is; one just off the label is on the label.
    let (one, two) = (("F1", "1 0 0 1 120 130", "five six seven"), ("F1", "1 0 0 1 120 114", "eight nine ten"));
    let tp = page(0, &[("F1", "0 1 -1 0 90 50", "Margin label 1"), one, two]);
    assert_eq!(dragged(&tp, Point::new(156.5, 173.0), Point::new(177.0, 173.0)), "six");
    assert_eq!(dragged(&tp, Point::new(163.7, 174.9), Point::new(191.0, 174.9)), "nine");
    assert_eq!(tp.char_near(Point::new(165.0, 173.0)).map(|i| tp.chars[i].c), Some('i'));
    assert_eq!(dragged(&tp, Point::new(77.0, 249.0), Point::new(77.0, 207.5)), "Margin");

    let tp = page(0, &[("F2", "1 0 0 1 240 260", "吾輩は猫である"), ("F2", "1 0 0 1 200 260", "どこで生れたか")]);
    let on = |x: f32, chars: f32| Point::new(x, 40.0 + 12.0 * chars);
    assert_eq!(dragged(&tp, on(240.0, 3.1), on(240.0, 6.9)), "猫である");
    assert_eq!(dragged(&tp, on(240.0, 5.1), on(200.0, 2.9)), "ある\nどこで");
}
