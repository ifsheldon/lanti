//! The icons of what a library holds: an item's type ([`super::item_type::icon`]), its files and
//! notes, and the annotations the toolbar has no icon of ([`super::parts`]). Drawn here, as the
//! theme's are (16 units, lines one wide on the half unit, so that they are sharp at 1x), in one
//! colour: a list of them is read by its shapes.

use rune::Icon;

macro_rules! icons {
    ($($name:ident = $id:literal $body:literal;)*) => {
        $(pub static $name: Icon = Icon { name: $id, view: 16.0, body: concat!(r#"<g fill="none" stroke="currentColor" stroke-linejoin="round">"#, $body, "</g>") };)*
    };
}

icons! {
    PAGE = "item-document" r#"<path d="M9.5 1.5H3.5V14.5H12.5V4.5L9.5 1.5ZM9.5 1.5V4.5H12.5"/>"#;
    ARTICLE = "item-article" r#"<path d="M9.5 1.5H3.5V14.5H12.5V4.5L9.5 1.5ZM9.5 1.5V4.5H12.5M5.5 7.5H10.5M5.5 9.5H10.5M5.5 11.5H8.5"/>"#;
    // Put up by its authors, before any journal had it.
    PREPRINT = "item-preprint" r#"<path d="M9.5 1.5H3.5V14.5H12.5V4.5L9.5 1.5ZM9.5 1.5V4.5H12.5M8 12V7.5M6 9.5L8 7.5L10 9.5"/>"#;
    REPORT = "item-report" r#"<path d="M9.5 1.5H3.5V14.5H12.5V4.5L9.5 1.5ZM9.5 1.5V4.5H12.5M5.5 12V9.5M8 12V7M10.5 12V8.5"/>"#;
    // Written by hand.
    MANUSCRIPT = "item-manuscript" r#"<path d="M9.5 1.5H3.5V14.5H12.5V4.5L9.5 1.5ZM9.5 1.5V4.5H12.5M5.5 8C6 6.7 6.7 6.7 7.2 8S8.4 9.3 8.9 8 10 6.9 10.5 7.5M5.5 11.5C6 10.2 6.7 10.2 7.2 11.5S8.4 12.6 8.9 11.5"/>"#;
    STANDARD = "item-standard" r#"<path d="M9.5 1.5H3.5V14.5H12.5V4.5L9.5 1.5ZM9.5 1.5V4.5H12.5M5.75 9.5L7.5 11.25L10.5 7.75"/>"#;
    // Someone speaking at a lectern.
    SPEAKER = "item-conference" r#"<circle cx="8" cy="3.25" r="1.75"/><path d="M2.5 8.5H13.5L12.5 11.5H3.5L2.5 8.5ZM5.5 11.5V14.5M10.5 11.5V14.5M4 14.5H12M4.75 8.5C4.75 7 6 6.5 8 6.5S11.25 7 11.25 8.5"/>"#;
    BOARD = "item-presentation" r#"<path d="M1.5 2.5H14.5M2.5 2.5V10.5H13.5V2.5M8 10.5V12M5 14.5L8 11.5L11 14.5M5 8L7 6L8.5 7.5L11 5"/>"#;
    BOOK = "item-book" r#"<path d="M12.5 11.5H5A1.5 1.5 0 0 0 5 14.5H12.5V1.5H5A1.5 1.5 0 0 0 3.5 3V13"/>"#;
    OPEN_BOOK = "item-chapter" r#"<path d="M8 4C6.5 2.5 4.5 2.5 1.5 2.5V12.5C4.5 12.5 6.5 12.5 8 14C9.5 12.5 11.5 12.5 14.5 12.5V2.5C11.5 2.5 9.5 2.5 8 4ZM8 4V14"/>"#;
    LEXICON = "item-lexicon" r#"<path d="M12.5 11.5H5A1.5 1.5 0 0 0 5 14.5H12.5V1.5H5A1.5 1.5 0 0 0 3.5 3V13M6.25 9.5L8 4.5L9.75 9.5M6.75 8H9.25"/>"#;
    CAP = "item-thesis" r#"<path d="M8 3.5L1.5 6.5L8 9.5L14.5 6.5L8 3.5ZM4.5 8V11.5C6 13.2 10 13.2 11.5 11.5V8M14.5 6.5V11.5"/>"#;
    POST = "item-post" r#"<path d="M1.5 2.5H14.5V13.5H1.5V2.5ZM1.5 5.5H14.5M4 8.5H12M4 10.5H9"/>"#;
    DATASET = "item-dataset" r#"<path d="M13.5 3.5C13.5 4.6 11 5.5 8 5.5S2.5 4.6 2.5 3.5 5 1.5 8 1.5 13.5 2.4 13.5 3.5ZM2.5 3.5V12.5C2.5 13.6 5 14.5 8 14.5S13.5 13.6 13.5 12.5V3.5M2.5 8C2.5 9.1 5 10 8 10S13.5 9.1 13.5 8"/>"#;
    BULB = "item-patent" r#"<path d="M6 11.5C6 9.8 3.5 9 3.5 6A4.5 4.5 0 0 1 12.5 6C12.5 9 10 9.8 10 11.5V13.5H6V11.5ZM6 11.5H10M7 14.75H9"/>"#;
    NEWSPAPER = "item-newspaper" r#"<path d="M3.5 4.5H1.5V12A1.5 1.5 0 0 0 4.5 12V2.5H14.5V12A1.5 1.5 0 0 1 13 13.5H3M7 5.5H9.5V8H7V5.5ZM11.5 5.5H12.5M11.5 7.5H12.5M7 10.5H12.5"/>"#;
    ENVELOPE = "item-letter" r#"<path d="M1.5 3.5H14.5V12.5H1.5V3.5ZM1.5 4L8 9L14.5 4"/>"#;
    BUBBLE = "item-message" r#"<path d="M1.5 2.5H14.5V11.5H7.5L4.5 14.5V11.5H1.5V2.5ZM4.5 5.5H11.5M4.5 8.5H9.5"/>"#;
    MICROPHONE = "item-interview" r#"<path d="M6 4A2 2 0 0 1 10 4V7.5A2 2 0 0 1 6 7.5V4ZM3.5 7V7.5A4.5 4.5 0 0 0 12.5 7.5V7M8 12V14.5M5.5 14.5H10.5"/>"#;
    FILM = "item-film" r#"<path d="M1.5 3.5H14.5V12.5H1.5V3.5ZM6.5 5.75V10.25L10.25 8L6.5 5.75Z"/>"#;
    SOUND = "item-sound" r#"<path d="M2.5 6.5V9.5M5.5 3.5V12.5M8.5 5.5V10.5M11.5 2.5V13.5M14.5 6.5V9.5"/>"#;
    SCALES = "item-law" r#"<path d="M8 1.5V13.5M4.5 13.5H11.5M2.5 4.5C5 4.5 6 3.5 8 3.5S11 4.5 13.5 4.5M3.5 4.5L1.5 9.5H5.5L3.5 4.5ZM12.5 4.5L10.5 9.5H14.5L12.5 4.5Z"/>"#;
    PICTURE = "item-artwork" r#"<path d="M1.5 2.5H14.5V13.5H1.5V2.5ZM1.5 11.5L5.5 7.5L8.5 10.5L10.5 8.5L14.5 12.5"/><circle cx="10.5" cy="5.5" r="1"/>"#;
    PDF = "file-pdf" r#"<path d="M3.5 6.5V1.5H9.5L12.5 4.5V6.5M9.5 1.5V4.5H12.5M1.5 14.5V9.5H3A1.4 1.4 0 0 1 3 12.4H1.5M6.5 9.5V14.5H7.2A2 2 0 0 0 9.2 12.5V11.5A2 2 0 0 0 7.2 9.5H6.5ZM11.5 14.5V9.5H14.25M11.5 12H13.75"/>"#;
    // A sheet with its corner turned up: a note file, and a note on a page.
    NOTE = "file-note" r#"<path d="M2.5 2.5H13.5V9.5L9.5 13.5H2.5V2.5ZM9.5 13.5V9.5H13.5M5 5.5H11M5 8H8"/>"#;
    AREA = "mark-area" r#"<path d="M2.5 3.5H13.5V12.5H2.5V3.5Z"/>"#;
    OVAL = "mark-oval" r#"<ellipse cx="8" cy="8" rx="6" ry="4.5"/>"#;
    LINE = "mark-line" r#"<path d="M3 13L13 3" stroke-linecap="round"/>"#;
    ARROW = "mark-arrow" r#"<path d="M3 13L12.5 3.5M7.5 3.5H12.5V8.5" stroke-linecap="round"/>"#;
    POLYGON = "mark-polygon" r#"<path d="M8 2.5L13.5 6.5L11.5 13.5H4.5L2.5 6.5L8 2.5Z"/>"#;
    POLYLINE = "mark-polyline" r#"<path d="M2.5 12.5L6 5.5L10 10.5L13.5 3.5" stroke-linecap="round"/>"#;
    CARET = "mark-caret" r#"<path d="M3.5 12.5C6 12 7.5 9 8 4.5C8.5 9 10 12 12.5 12.5" stroke-linecap="round"/>"#;
    TEXT_BOX = "mark-text" r#"<path d="M1.5 2.5H14.5V13.5H1.5V2.5ZM5 5.5H11M8 5.5V11"/>"#;
    MAP = "item-map" r#"<path d="M1.5 3.5L6 1.5L10 3.5L14.5 1.5V12.5L10 14.5L6 12.5L1.5 14.5V3.5ZM6 1.5V12.5M10 3.5V14.5"/>"#;
}
