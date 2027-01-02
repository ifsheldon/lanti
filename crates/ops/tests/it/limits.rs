//! Hostile files from fuzzing (fuzz/regressions) and the security review: reading their
//! cross-reference sections and objects fails or recovers, never panics or overflows the stack.

use reader_ops::Bytes;
use reader_ops::edit::{self, SaveMode, SaveOptions};
use reader_ops::inspect::Inspector;
use std::sync::Arc;

fn regression(name: &str) -> Vec<u8> {
    std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fuzz/regressions").join(name)).unwrap()
}

/// Inspect the file and rewrite it whole, as `info` and a save do.
fn inspect_and_rewrite(bytes: Vec<u8>) {
    let bytes = Arc::new(Bytes::Owned(bytes));
    if let Ok(inspector) = Inspector::open(bytes.clone(), None) {
        let _ = inspector.summary();
    }
    if let Ok(doc) = edit::open(bytes, None, None) {
        let _ = doc.to_bytes(&SaveOptions { mode: SaveMode::Rewrite, ..Default::default() });
    }
}

/// Objects 1.. (the first the catalog), then `tail`: a cross-reference section with its own
/// numbering, and `startxref` to it.
fn pdf(objects: &[&[u8]], tail: impl FnOnce(&[usize]) -> Vec<u8>) -> Vec<u8> {
    let mut out = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::new();
    for (i, o) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
        out.extend_from_slice(o);
        out.extend_from_slice(b"\nendobj\n");
    }
    let at = out.len();
    out.extend(tail(&offsets));
    out.extend_from_slice(format!("\nstartxref\n{at}\n%%EOF\n").as_bytes());
    out
}

const CATALOG: &[u8] = b"<</Type /Catalog /Pages 2 0 R>>";
const PAGES: &[u8] = b"<</Type /Pages /Kids [3 0 R] /Count 1>>";
const PAGE: &[u8] = b"<</Type /Page /Parent 2 0 R /MediaBox [0 0 10 10]>>";

// FUZZ-06: `startxref` past the end of the file sliced past it.
fn fuzz_06_xref_past_the_end() {
    inspect_and_rewrite(regression("fuzz-06-ops-parse-oob.pdf"));
}

// A table subsection numbered up to `u32::MAX`: its object numbers overflowed.
fn xref_table_numbers_past_u32() {
    inspect_and_rewrite(pdf(&[CATALOG, PAGES, PAGE], |o| {
        let rows: String = o.iter().map(|o| format!("{o:010} 00000 n \n")).collect();
        format!("xref\n4294967295 3\n{rows}trailer\n<</Size 4 /Root 1 0 R>>").into_bytes()
    }));
}

// The same in a cross-reference stream's `/Index`.
fn xref_stream_numbers_past_u32() {
    inspect_and_rewrite(pdf(&[CATALOG, PAGES, PAGE], |o| {
        let mut rows = Vec::new();
        for off in o {
            rows.extend_from_slice(&[1, (off >> 8) as u8, *off as u8, 0]);
        }
        let mut s = format!("4 0 obj\n<</Type /XRef /Size 4 /Root 1 0 R /W [1 2 1] /Index [4294967295 3] /Length {}>>\nstream\n", rows.len()).into_bytes();
        s.extend(rows);
        s.extend_from_slice(b"\nendstream\nendobj");
        s
    }));
}

// A cross-reference stream's `/W` too wide to add up.
fn xref_stream_field_widths_past_usize() {
    inspect_and_rewrite(pdf(&[CATALOG, PAGES, PAGE], |_| {
        b"4 0 obj\n<</Type /XRef /Size 4 /Root 1 0 R /W [18446744073709551615 1 1] /Length 4>>\nstream\n\x01\x02\x03\x04\nendstream\nendobj".to_vec()
    }));
}

/// Fuzz and security-review repros of the cross-reference reader: each fails or recovers, never panics or overflows.
#[test]
fn hostile_cross_references_fail_cleanly() {
    let cases: &[(&str, fn())] = &[
        ("fuzz_06_xref_past_the_end", fuzz_06_xref_past_the_end),
        ("xref_table_numbers_past_u32", xref_table_numbers_past_u32),
        ("xref_stream_numbers_past_u32", xref_stream_numbers_past_u32),
        ("xref_stream_field_widths_past_usize", xref_stream_field_widths_past_usize),
    ];
    for (name, case) in cases {
        eprintln!("case: {name}");
        case();
    }
}

/// A page with a word on it and, from object 6, `more`: numbered from 6 in `catalog`.
fn one_page(catalog: &str, more: impl IntoIterator<Item = String>) -> Vec<u8> {
    let mut objects = vec![
        format!("<</Type /Catalog /Pages 2 0 R {catalog}>>"),
        "<</Type /Pages /Kids [3 0 R] /Count 1>>".into(),
        "<</Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R /Resources <</Font <</F1 5 0 R>>>> /Annots [6 0 R]>>".into(),
        "<</Length 36>>\nstream\nBT /F1 12 Tf 10 50 Td (Secret) Tj ET \nendstream".into(),
        "<</Type /Font /Subtype /Type1 /BaseFont /Helvetica>>".into(),
        "<</Type /Annot /Subtype /Widget /FT /Tx /T (w) /Rect [0 40 90 70]>>".to_string(),
    ];
    objects.extend(more);
    let objects: Vec<&[u8]> = objects.iter().map(|o| o.as_bytes()).collect();
    pdf(&objects, |o| {
        let rows: String = o.iter().map(|o| format!("{o:010} 00000 n \n")).collect();
        format!("xref\n0 {0}\n0000000000 65535 f \n{rows}trailer\n<</Size {0} /Root 1 0 R>>", o.len() + 1).into_bytes()
    })
}

/// Fields written inline have no number to be known by: with one array of kids for both of them at
/// every level, the form had 2^31 fields, and listing them took all the memory there was.
#[test]
fn inline_fields_that_share_their_kids_are_read_once() {
    let kids = (8..=38).map(|next| format!("[<</T (a) /Kids {next} 0 R>> <</T (b) /Kids {next} 0 R>>]"));
    let file = one_page("/AcroForm <</Fields 7 0 R>>", kids.chain(["[<</T (end) /FT /Tx /V (last)>>]".into()]));
    let form = Inspector::open(Arc::new(Bytes::Owned(file)), None).unwrap().form();
    assert!(form.fields.iter().any(|f| f.value == Some("last".into())), "the field at the end is listed");
    assert!(form.fields.len() < 100, "{} fields", form.fields.len());
}

/// The same with a tree of names, which a redaction reads for its scripts and its attachments.
#[test]
fn a_name_tree_that_shares_its_kids_is_read_once() {
    let kids = (8..=38).map(|next| format!("[<</Kids {next} 0 R>> <</Kids {next} 0 R>>]"));
    let script = "[<</Names [(x) <</S /JavaScript /JS (1)>>]>>]";
    let file = one_page("/Names <</JavaScript <</Kids 7 0 R>> /EmbeddedFiles <</Kids 7 0 R>>>>", kids.chain([script.into()]));
    let mut doc = edit::open(Arc::new(Bytes::Owned(file)), None, None).unwrap();
    let report = edit::redact::redact(&mut doc, &[(0, vec![[0.0, 30.0, 90.0, 60.0]])], &[], None, &["Secret".into()], true).unwrap();
    assert_eq!(report.annotations_removed, 1);
}

/// And what only reads the file goes through it: what it has in it, its scripts, and writing it again.
#[test]
fn a_name_tree_that_shares_its_kids_is_looked_through_once() {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let kids = (8..=36).map(|next| format!("[<</Kids {next} 0 R>> <</Kids {next} 0 R>>]"));
        let tree = "<</Kids [<</Kids 7 0 R>> <</Names [(x) <</S /JavaScript /JS (last)>>]>>]>>";
        let file = one_page(&format!("/Names <</JavaScript {tree} /EmbeddedFiles {tree}>>"), kids.chain(["[]".into()]));
        let doc = edit::open(Arc::new(Bytes::Owned(file.clone())), None, None).unwrap();
        let scripts = reader_ops::action::document_actions(&doc);
        inspect_and_rewrite(file);
        tx.send(format!("{scripts:?}"))
    });
    let scripts = rx.recv_timeout(std::time::Duration::from_secs(5)).expect("read in no time");
    assert!(scripts.contains("last"), "{scripts}");
}

fn redacted(file: Vec<u8>) -> (edit::redact::RedactReport, Vec<u8>) {
    let mut doc = edit::open(Arc::new(Bytes::Owned(file)), None, None).unwrap();
    let report = edit::redact::redact(&mut doc, &[(0, vec![[0.0, 30.0, 90.0, 60.0]])], &[], None, &[], false).unwrap();
    (report, doc.to_bytes(&SaveOptions { mode: SaveMode::Rewrite, ..Default::default() }).unwrap())
}

/// A redaction reads the names of the fields that stay, where the same sharing took 2^31 steps.
#[test]
fn inline_fields_that_share_their_kids_are_swept_once() {
    let kids = (9..=39).map(|next| format!("[<</T (a) /Kids {next} 0 R>> <</T (b) /Kids {next} 0 R>>]"));
    let file = one_page("/AcroForm <</Fields [7 0 R]>>", ["<</T (p) /Kids 8 0 R>>".into()].into_iter().chain(kids).chain(["[<</T (end) /FT /Tx>>]".into()]));
    assert_eq!(redacted(file).0.annotations_removed, 1);
}

/// And the actions that follow one another: six at every level that go on to the same array of six
/// were 6^12 to go through, and as many to write where the last of them went with the widget.
#[test]
fn actions_that_share_the_next_ones_are_swept_once() {
    let next = (8..=19).map(|next| format!("[{}]", format!("<</S /URI /URI (x) /Next {next} 0 R>>").repeat(6)));
    let file = one_page("/OpenAction <</S /Hide /T (q) /Next 7 0 R>>", next.chain(["[<</S /Hide /T (w)>> <</S /Hide /T (q)>>]".into()]));
    let (report, saved) = redacted(file);
    assert!(report.actions_removed > 0);
    let has = |what: &[u8]| saved.windows(what.len()).any(|w| w == what);
    assert!(has(b"(q)") && !has(b"(w)"), "what hides the removed widget is gone, the rest stays");
    assert!(saved.len() < 20_000_000, "{} bytes", saved.len());
}
