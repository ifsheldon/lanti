//! What an item is ([`ItemType`]): in words, and the menu to pick it from.

use crate::own_menu::{Item as MenuItem, Rows};
use lanti_library::ItemType;
use reader_i18n::t;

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

/// The rows to pick one from, by its id: the common ones, with the one it is `now` checked, and the
/// rest in a submenu.
pub fn rows(now: Option<ItemType>) -> Rows {
    let (common, rest) = ItemType::ALL.split_at(ItemType::COMMON);
    // What it is stands in the first list, however rare.
    let rare = now.filter(|now| rest.contains(now));
    let row = |rows: Rows, ty: &ItemType| {
        let item = MenuItem::new(ty.id(), name(*ty));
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
