//! The library's table: a row for each item, the ones "recognising…" first, and below the open ones
//! what they hold (`below`).

use super::{Whose, below, columns, row_drag, row_menu, rows};
use crate::app::App;
use crate::library::backend::remember;
use crate::library::{State, TABLE, clip, drop_layer, ingest, item_type, links, table};
use crate::tokens;
use lanti_library::columns::Column;
use lanti_library::listing::Attached;
use reader_i18n::t;
use rune::{Color, El, Tx, el, icon, row, text};
use rune_kit::{Cell, Kit};
use rune_theme_opencode::icons as ic;

/// What comes before a title in its cell: the unread dot, the type's icon and their gaps.
const LEAD_W: f32 = 6.0 + 4.0 + item_type::MARK + 8.0;
/// The attachment's mark, at the cell's end, and with the gap before it.
const CLIP: f32 = 14.0;
const CLIP_W: f32 = 8.0 + CLIP;
/// How much of a row that is cut and waiting to be pasted still shows.
pub const CUT: f32 = 0.45;
/// A tag's chip: its text, the padding either side together, and the gap between two.
const CHIP_FONT: rune::TextStyle = rune::TextStyle::new(12.0, 400.0).lh(16.0);
const CHIP_PAD: f32 = 12.0;
const CHIP_GAP: f32 = 4.0;

/// The table, `table_w` wide.
pub fn items(s: &App, k: &Kit, dark: bool, table_w: f32) -> El {
    let tk = tokens::tokens(dark);
    let sel = tokens::selected(dark);
    let faint = tk.text_faint;
    let muted = tk.text_muted;
    let chip_font = CHIP_FONT;
    let chip_fill = tk.hover();
    let chip_ink = tk.text;
    let spin_ink = k.c.icon_muted;
    let skit = k.clone();
    let wide = columns::title_leads(&s.library.table);
    let room = below::room(s, wide, table_w);
    let tb = table::table(Whose::Library, s, table_w, rows::count, |s: &App, i| rows::row_id(s, i), k)
        .key(TABLE)
        .name(t::library_tab())
        .row_nesting(move |s: &App, i| below::nesting(s, i, wide))
        .tree_column(Column::Title.id())
        .tree_indent(below::INDENT)
        .on_toggle(|s: &mut App, id, open, _| below::toggle(s, id, open));
    let tb = tb.cell(move |s: &App, i, col| {
        if let Some((under, n)) = rows::below_at(s, i) {
            return below::cell(under, n, col, room, &skit, dark);
        }
        let Some(d) = &s.library.data else { return Cell::text("") };
        let Some(r) = rows::item_at(s, i).map(|r| &d.rows[r]) else {
            // A row "recognising…": what came in, and that it's being worked on.
            let Some(p) = rows::pending(s).get(i) else { return Cell::text("") };
            if col != "title" {
                return Cell::text("");
            }
            let spin = rune_kit::Spinner::new().size(14.0).color(spin_ink).build(&skit);
            let words = text(p.label.clone()).font(table::title_font(&skit)).color(muted).truncate().shrink().min_w(0.0);
            let doing = text(t::library_recognising().to_string()).font(skit.ty.small).color(faint);
            return Cell::el(row().gap(8.0).center_y().w_full().shrink().min_w(0.0).child(spin).child(words).child(doing)).label(t::library_label_with_state(&p.label, t::library_recognising()));
        };
        match col {
            "title" => {
                let words = table::title(&r.title, &skit);
                // Left by ingest to be completed: a faint pencil after the title, named in its
                // tooltip and to assistive technology.
                let todo = r.incomplete.then(|| icon(&ic::PENCIL_LINE, 12.0).color(faint).help(t::library_incomplete()));
                // Unread (added since the project was first seen and not opened yet, or marked
                // so): a small dot before the icon, as a mail list marks what's unread (visual.md:
                // a quiet mark, no column). Reading and read show nothing here; the details pane
                // says which.
                let unread = r.attached == Attached::OnDisk
                    && rows::item_at(s, i).and_then(|ix| remember::item_status(s, &d.lib.items[ix])) == Some(remember::Status::Unread);
                let dot = row().size(6.0, 14.0).center().child(if unread { el().size(6.0, 6.0).radius(3.0).fill(muted).help(t::library_unread()) } else { el().size(6.0, 6.0) });
                // Only a link here: the mark, saying where the item itself is.
                let elsewhere = rows::item_at(s, i).and_then(|ix| links::where_it_is(&s.library, &d.lib.items[ix]));
                let mut label = item_type::label(r);
                if r.incomplete {
                    label = t::library_label_with_state(&label, t::library_incomplete());
                }
                if unread {
                    label = t::library_label_with_state(&label, t::library_unread());
                }
                if let Some(w) = &elsewhere {
                    label = t::library_label_with_state(&label, w);
                }
                let link = elsewhere.map(|w| links::mark(w, muted));
                let lead = row().gap(4.0).center_y().child(dot).child(item_type::mark(r, muted));
                let title = row().gap(8.0).center_y().grow(1.0).min_w(0.0).child(words).children(todo);
                // Room for the mark in every row: titles too long for the column end in one line.
                let clip = clip_mark(r.attached, muted, faint).unwrap_or_else(|| el().size(CLIP, CLIP));
                Cell::el(row().gap(8.0).center_y().w_full().shrink().min_w(0.0).child(lead).children(link).child(title).child(clip)).label(label)
            }
            "tags" => {
                let Some(ix) = rows::item_at(s, i) else { return Cell::text("") };
                let tags = &d.lib.items[ix].tags;
                let room = columns::tags_width(&s.library.table, table_w) - 2.0 * table::CELL_PAD;
                let chip = |t: &str| row().h(20.0).px(6.0).center().radius(4.0).fill(chip_fill).min_w(0.0).shrink().child(text(t.to_string()).font(chip_font).color(chip_ink).truncate().min_w(0.0));
                let (shown, more) = tag_chips(tags, room);
                let rest = (more > 0).then(|| text(t::library_more_tags(more as u64)).font(chip_font.features(crate::chrome::TNUM)).color(muted));
                let cell = row().gap(4.0).center_y().w_full().min_w(0.0).clip_soft(0.0).children(tags[..shown].iter().map(|t| chip(t))).children(rest);
                // What "+N" stands for, on hover.
                let cell = if more > 0 { cell.help(r.tags.clone()) } else { cell };
                Cell::el(cell).label(r.tags.clone())
            }
            // The attachment's mark again, for a list that shows or sorts by it.
            "attachment" => clip_mark(r.attached, muted, faint).map_or_else(|| Cell::text(""), |mark| Cell::el(mark).label(attached_words(r.attached))),
            col => match (Column::from_id(col), rows::item_at(s, i)) {
                (Some(c), Some(ix)) => Cell::text(columns::cell_text(&s.library, d, ix, c).into_owned()).color(muted),
                _ => Cell::text(""),
            },
        }
    })
    .row(move |s: &App, i, e| {
        if let Some((under, n)) = rows::below_at(s, i) {
            return below::row_el(s, under, n, e, dark);
        }
        let Some(ix) = rows::item_at(s, i) else { return e };
        let Some(d) = &s.library.data else { return e };
        let id = d.ids[ix].clone();
        // One PDF over an item without an attachment: it would become its attachment, so the row
        // shows picked, raised over the drag's veil (`drop_layer`).
        let target = s.library.drop_at.as_deref() == Some(id.as_str()) && (drop_layer::attaches(s, &d.lib.items[ix]) || drop_layer::annotates(s, &d.lib.items[ix]));
        let picked = s.library.table.is_selected(&id);
        let e = if target { e.fill(sel).raise() } else { table::filled(e, picked, dark) };
        // Cut and waiting to be pasted: dimmed (`clip`).
        let e = if clip::dims(s, &d.lib.items[ix]) { e.opacity(CUT) } else { e };
        let e = row_drag::source(e, &id);
        let menu_id = id.clone();
        takes_files(e, id).on_secondary_press(move |s: &mut App, p: rune::PointerPress, _tx: &mut Tx| row_menu::open(s, &menu_id, p.into()))
    })
    .on_select(|s: &mut App, _id, _| crate::library::selected(s))
    .on_open(|s: &mut App, id, tx| match s.library.data.as_ref().and_then(|d| d.by_id.get(id)) {
        Some(&i) => crate::library::open_item(s, i, tx),
        None => below::open(s, id, tx),
    });
    table::laid(tb, s, k)
}

/// The row `e` takes files dropped on it for the item whose row is `id`: its own, or one below it.
pub fn takes_files(e: El, id: String) -> El {
    let named_id = id.clone();
    e.on_drop_files(move |s: &mut App, files: &[std::path::PathBuf], _tx: &mut Tx| {
        s.drop_hover = false;
        s.library.drop_at = None;
        if drop_layer::named(s, &named_id) {
            ingest::drop_on_item(s, files, &named_id);
        } else {
            ingest::drop_files(s, files, None);
        }
    })
    .on_drop_hover(move |s: &mut App, over: bool, tx: &mut Tx| {
        tx.instant();
        if over {
            // The row hears of a drag before the body does: begun after, the drag would
            // forget the row it came in on.
            drop_layer::begin(s, tx);
            s.library.drop_named = Some(id.clone());
            s.library.drop_at = Some(id.clone());
        } else if s.library.drop_at.as_deref() == Some(id.as_str()) {
            s.library.drop_at = None;
        }
    })
}

/// The mark of an attachment, which says on hover whether it is here: a paperclip in the muted ink,
/// faint for one that isn't on this computer (visual.md 7.1); none for an item without.
fn clip_mark(attached: Attached, muted: Color, faint: Color) -> Option<El> {
    let (ink, opacity) = match attached {
        Attached::OnDisk => (muted, 1.0),
        Attached::Missing => (faint, 0.6),
        Attached::None => return None,
    };
    Some(icon(&crate::tools::PAPERCLIP, CLIP).color(ink).opacity(opacity).help(attached_words(attached)))
}

fn attached_words(attached: Attached) -> &'static str {
    match attached {
        Attached::OnDisk => t::library_col_attachment(),
        Attached::Missing => t::library_attachment_missing(),
        Attached::None => "",
    }
}

/// How wide each item listed is in column `c`, scrolled out of view or not.
pub fn widths(st: &State, c: Column, k: &Kit) -> Vec<f32> {
    let Some(d) = &st.data else { return Vec::new() };
    let font = if c == Column::Title { table::title_font(k) } else { table::style(k).font };
    let width = |ix: usize| match c {
        Column::Title => below::CHEVRON_W + LEAD_W + CLIP_W + if links::where_it_is(st, &d.lib.items[ix]).is_some() { links::MARK_W } else { 0.0 } + columns::measure(&d.rows[ix].title, font) + if d.rows[ix].incomplete { 20.0 } else { 0.0 },
        Column::Tags => tag_chips_width(&d.lib.items[ix].tags),
        Column::Attachment => CLIP,
        c => columns::measure(&columns::cell_text(st, d, ix, c), font),
    };
    st.visible.iter().map(|&ix| width(ix)).collect()
}

fn chip_text_width(t: &str) -> f32 {
    rune::text::measure(t, &[], CHIP_FONT, None).0.ceil()
}

/// How wide a cell showing every one of `tags` is.
fn tag_chips_width(tags: &[String]) -> f32 {
    tags.iter().map(|t| chip_text_width(t) + CHIP_PAD + CHIP_GAP).sum::<f32>() - if tags.is_empty() { 0.0 } else { CHIP_GAP }
}

/// How many of `tags` show as whole chips in `room` points, and how many are left for "+N"
/// (spec 10): a chip is never cut ("typesett" reads as another tag). A first tag that fits only
/// without its "+N" gives way to "+N" for all of them; one too wide for the column even alone
/// is the only chip that ends in "…", rather than a long tag never showing.
fn tag_chips(tags: &[String], room: f32) -> (usize, usize) {
    let mut used = 0.0;
    for (i, t) in tags.iter().enumerate() {
        let more = tags.len() - i - 1;
        let plus = if more > 0 { CHIP_GAP + chip_text_width(&t::library_more_tags(more as u64)) } else { 0.0 };
        let next = used + if i > 0 { CHIP_GAP } else { 0.0 } + chip_text_width(t) + CHIP_PAD;
        if next + plus > room {
            return if i == 0 && next > room { (1, more) } else { (i, tags.len() - i) };
        }
        used = next;
    }
    (tags.len(), 0)
}
