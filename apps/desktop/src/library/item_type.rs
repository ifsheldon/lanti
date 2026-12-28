//! What an item is ([`ItemType`]): in words, as an icon, and the menu to pick it from.

use super::icons;
use crate::own_menu::{Item as MenuItem, Rows};
use lanti_library::ItemType;
use lanti_library::listing::Listing;
use reader_i18n::t;
use rune::{Color, El, Icon, el};
use rune_theme_opencode::icons as ic;

pub fn name(ty: ItemType) -> &'static str {
    match ty {
        ItemType::JournalArticle => t::library_kind_article(),
        ItemType::ConferencePaper => t::library_kind_inproceedings(),
        ItemType::Preprint => t::library_kind_preprint(),
        ItemType::Book => t::library_kind_book(),
        ItemType::BookSection => t::library_kind_incollection(),
        ItemType::DoctoralThesis => t::library_kind_phdthesis(),
        ItemType::MastersThesis => t::library_kind_mastersthesis(),
        ItemType::Report => t::library_kind_techreport(),
        ItemType::Webpage => t::library_kind_webpage(),
        ItemType::ComputerProgram => t::library_kind_software(),
        ItemType::Dataset => t::library_kind_dataset(),
        ItemType::Presentation => t::library_kind_presentation(),
        ItemType::Patent => t::library_kind_patent(),
        ItemType::Manuscript => t::library_kind_unpublished(),
        ItemType::Document => t::library_kind_misc(),
        ItemType::Thesis => t::library_kind_thesis(),
        ItemType::Standard => t::library_kind_standard(),
        ItemType::MagazineArticle => t::library_kind_magazine(),
        ItemType::NewspaperArticle => t::library_kind_newspaper(),
        ItemType::EncyclopediaArticle => t::library_kind_encyclopedia(),
        ItemType::DictionaryEntry => t::library_kind_dictionary(),
        ItemType::BlogPost => t::library_kind_blog(),
        ItemType::ForumPost => t::library_kind_forum(),
        ItemType::Letter => t::library_kind_letter(),
        ItemType::Email => t::library_kind_email(),
        ItemType::InstantMessage => t::library_kind_message(),
        ItemType::Interview => t::library_kind_interview(),
        ItemType::VideoRecording => t::library_kind_video(),
        ItemType::Film => t::library_kind_film(),
        ItemType::TvBroadcast => t::library_kind_tv(),
        ItemType::AudioRecording => t::library_kind_audio(),
        ItemType::RadioBroadcast => t::library_kind_radio(),
        ItemType::Podcast => t::library_kind_podcast(),
        ItemType::Artwork => t::library_kind_artwork(),
        ItemType::Map => t::library_kind_map(),
        ItemType::Case => t::library_kind_case(),
        ItemType::Statute => t::library_kind_statute(),
        ItemType::Bill => t::library_kind_bill(),
        ItemType::Hearing => t::library_kind_hearing(),
    }
}

/// One for each common type; the rare ones share theirs with their like.
pub fn icon(ty: ItemType) -> &'static Icon {
    match ty {
        ItemType::JournalArticle => &icons::ARTICLE,
        ItemType::ConferencePaper => &icons::SPEAKER,
        ItemType::Preprint => &icons::PREPRINT,
        ItemType::Book => &icons::BOOK,
        ItemType::BookSection => &icons::OPEN_BOOK,
        ItemType::DoctoralThesis | ItemType::MastersThesis | ItemType::Thesis => &icons::CAP,
        ItemType::Report => &icons::REPORT,
        ItemType::Webpage => &ic::GLOBE,
        ItemType::ComputerProgram => &ic::CODE,
        ItemType::Dataset => &icons::DATASET,
        ItemType::Presentation => &icons::BOARD,
        ItemType::Patent => &icons::BULB,
        ItemType::Manuscript => &icons::MANUSCRIPT,
        ItemType::Document => &icons::PAGE,
        ItemType::Standard => &icons::STANDARD,
        ItemType::MagazineArticle | ItemType::NewspaperArticle => &icons::NEWSPAPER,
        ItemType::EncyclopediaArticle | ItemType::DictionaryEntry => &icons::LEXICON,
        ItemType::BlogPost => &icons::POST,
        ItemType::ForumPost | ItemType::InstantMessage => &icons::BUBBLE,
        ItemType::Letter | ItemType::Email => &icons::ENVELOPE,
        ItemType::Interview | ItemType::Podcast => &icons::MICROPHONE,
        ItemType::VideoRecording | ItemType::Film | ItemType::TvBroadcast => &icons::FILM,
        ItemType::AudioRecording | ItemType::RadioBroadcast => &icons::SOUND,
        ItemType::Artwork => &icons::PICTURE,
        ItemType::Map => &icons::MAP,
        ItemType::Case | ItemType::Statute | ItemType::Bill | ItemType::Hearing => &icons::SCALES,
    }
}

/// The icon's size in a list.
pub const MARK: f32 = 16.0;

/// What stands before an item's title in a list: its type's icon, which says the type on hover;
/// nothing for an item whose `ref.bib` doesn't read.
pub fn mark(r: &Listing, ink: Color) -> El {
    match r.item_type {
        Some(ty) => rune::icon(icon(ty), MARK).color(ink).help(name(ty)),
        None => el().size(MARK, MARK),
    }
}

/// An item's title with its type, for assistive technology.
pub fn label(r: &Listing) -> String {
    r.item_type.map_or_else(|| r.title.clone(), |ty| t::library_label_with_state(&r.title, name(ty)))
}

/// The rows to pick one from, by its id: the common ones, with the one it is `now` checked, and the
/// rest in a submenu.
pub fn rows(now: Option<ItemType>) -> Rows {
    let (common, rest) = ItemType::ALL.split_at(ItemType::COMMON);
    // What it is stands in the first list, however rare.
    let rare = now.filter(|now| rest.contains(now));
    let row = |rows: Rows, ty: &ItemType| {
        let item = MenuItem::new(ty.id(), name(*ty)).icon(icon(*ty));
        rows.item(if let Some(now) = now { item.checked(now == *ty) } else { item })
    };
    let rest = rest.iter().filter(|ty| Some(**ty) != rare).fold(Rows::new(), row);
    common.iter().chain(&rare).fold(Rows::new(), row).group().item(MenuItem::new("more", t::library_more_types()).submenu(rest.done()))
}

/// The `n`th of the common ones, and what the command that makes one is called: as before there were
/// others, by BibTeX's name, for the keys a person has given it.
pub fn command(n: u8) -> (ItemType, &'static str) {
    let ty = ItemType::ALL.get(usize::from(n)).copied().unwrap_or(ItemType::Document);
    let id = match ty {
        ItemType::JournalArticle => "article",
        ItemType::ConferencePaper => "inproceedings",
        ItemType::BookSection => "incollection",
        ItemType::DoctoralThesis => "phdthesis",
        ItemType::MastersThesis => "mastersthesis",
        ItemType::Report => "techreport",
        ItemType::ComputerProgram => "software",
        ItemType::Manuscript => "unpublished",
        ItemType::Document => "misc",
        ty => ty.id(),
    };
    (ty, id)
}
