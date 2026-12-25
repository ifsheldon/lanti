//! The kinds of work an item can be made as by hand, and what each usually says of itself.
//! They are BibTeX's entry types: `ref.bib` has them as they are, and any other type it has
//! stays as it is.

/// The kinds offered, the commonest first. BibTeX has none for a preprint or a web page: `misc`.
pub const OFFERED: [&str; 9] = ["article", "inproceedings", "book", "incollection", "phdthesis", "mastersthesis", "techreport", "unpublished", "misc"];

/// The field that says where a work of this kind appeared.
pub fn venue(kind: &str) -> &'static str {
    match kind {
        "inproceedings" | "conference" | "incollection" | "inbook" => "booktitle",
        "book" | "proceedings" | "manual" | "booklet" | "software" | "dataset" => "publisher",
        "phdthesis" | "mastersthesis" | "thesis" => "school",
        "techreport" | "report" => "institution",
        "misc" | "online" | "unpublished" => "howpublished",
        _ => "journal",
    }
}

/// What a work of this kind usually has besides its title, authors, year, venue and addresses:
/// the empty fields to show while one is being filled in.
pub fn fields(kind: &str) -> &'static [&'static str] {
    match kind {
        "article" => &["volume", "number", "pages"],
        "inproceedings" | "conference" => &["pages", "publisher"],
        "incollection" | "inbook" => &["editor", "publisher", "pages"],
        "book" => &["edition", "isbn"],
        "techreport" => &["number"],
        "software" | "dataset" => &["version"],
        "unpublished" | "misc" => &["note"],
        _ => &[],
    }
}

/// Whether an entry can be of this type: a lowercase word that isn't one of BibTeX's commands.
pub fn is_valid(kind: &str) -> bool {
    !kind.is_empty() && kind.bytes().all(|b| b.is_ascii_lowercase()) && !matches!(kind, "comment" | "preamble" | "string")
}

/// Whether an entry can have a field of this name.
pub fn is_field_name(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_alphabetic()) && name.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'+' | b'.' | b':'))
}
