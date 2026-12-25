//! The library's table: a row for each item, the ones "recognising…" first.

use super::{Whose, columns, row_drag, row_menu, rows};
use crate::app::App;
use crate::library::backend::remember;
use crate::library::{State, TABLE, clip, drop_layer, ingest, links, table};
use crate::tokens;
use lanti_library::columns::Column;
use lanti_library::listing::Attached;
use reader_i18n::t;
use rune::{El, Tx, el, icon, row, text};
use rune_kit::{Cell, Kit};
use rune_theme_opencode::icons as ic;

/// What comes before a title in its cell: the unread dot, the attachment's mark and their gaps.
const UNREAD_MARK_W: f32 = 6.0 + 4.0 + 14.0 + 8.0;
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
    let tb = table::table(Whose::Library, s, table_w, |s: &App| rows::pending(s).len() + s.library.visible.len(), |s: &App, i| rows::row_id(s, i), k).key(TABLE).name(t::library_tab());
    let tb = tb.cell(move |s: &App, i, col| {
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
            return Cell::el(row().gap(8.0).center_y().w_full().min_w(0.0).child(spin).child(words).child(doing)).label(t::library_label_with_state(&p.label, t::library_recognising()));
        };
        match col {
            "title" => {
                // The leading mark: a PDF on disk in the muted ink, one that isn't here faint
                // (visual.md 7.1), none for an item with no attachment.
                let mark: El = match r.attached {
                    Attached::OnDisk => icon(&ic::FILE_DOCUMENT, 14.0).color(muted).a11y_hidden(),
                    Attached::Missing => icon(&ic::FILE_DOCUMENT, 14.0).color(faint).opacity(0.6).a11y_hidden(),
                    Attached::None => el().size(14.0, 14.0),
                };
                let words = table::title(&r.title, &skit);
                // Left by ingest to be completed: a faint pencil after the title, named in its
                // tooltip and to assistive technology.
                let todo = r.incomplete.then(|| icon(&ic::PENCIL_LINE, 12.0).color(faint).help(t::library_incomplete()));
                // Unread (added since the project was first seen and not opened yet, or marked
                // so): a small dot before the mark, as a mail list marks what's unread (visual.md:
                // a quiet mark, no column). Reading and read show nothing here; the details pane
                // says which.
                let unread = r.attached == Attached::OnDisk
                    && rows::item_at(s, i).and_then(|ix| remember::item_status(s, &d.lib.items[ix])) == Some(remember::Status::Unread);
                let dot = row().size(6.0, 14.0).center().child(if unread { el().size(6.0, 6.0).radius(3.0).fill(muted).help(t::library_unread()) } else { el().size(6.0, 6.0) });
                // Only a link here: the mark, saying where the item itself is.
                let elsewhere = rows::item_at(s, i).and_then(|ix| links::where_it_is(&s.library, &d.lib.items[ix]));
                let mut label = if r.incomplete { t::library_label_with_state(&r.title, t::library_incomplete()) } else { r.title.clone() };
                if unread {
                    label = t::library_label_with_state(&label, t::library_unread());
                }
                if let Some(w) = &elsewhere {
                    label = t::library_label_with_state(&label, w);
                }
                let link = elsewhere.map(|w| links::mark(w, muted));
                Cell::el(row().gap(8.0).center_y().w_full().min_w(0.0).child(row().gap(4.0).center_y().child(dot).child(mark)).children(link).child(words).children(todo)).label(label)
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
            "attachment" => match r.attached {
                Attached::OnDisk => Cell::el(icon(&ic::FILE_DOCUMENT, 14.0).color(muted)).label(t::library_col_attachment()),
                Attached::Missing => Cell::el(icon(&ic::FILE_DOCUMENT, 14.0).color(faint).opacity(0.6)).label(t::library_attachment_missing()),
                Attached::None => Cell::text(""),
            },
            col => match (Column::from_id(col), rows::item_at(s, i)) {
                (Some(c), Some(ix)) => Cell::text(columns::cell_text(&s.library, d, ix, c).into_owned()).color(muted),
                _ => Cell::text(""),
            },
        }
    })
    .row(move |s: &App, i, e| {
        let Some(ix) = rows::item_at(s, i) else { return e };
        let Some(d) = &s.library.data else { return e };
        let id = d.ids[ix].clone();
        // One PDF over an item without an attachment: it would become its attachment, so the row
        // shows picked, raised over the drag's veil (`drop_layer`).
        let target = s.library.drop_at.as_deref() == Some(id.as_str()) && (drop_layer::attaches(s, &d.lib.items[ix]) || drop_layer::annotates(s, &d.lib.items[ix]));
        let picked = s.library.table.is_selected(&id);
        let e = if target { e.fill(sel).raise() } else { table::filled(e, picked, dark) };
        // Cut and waiting to be pasted: dimmed (`clip`).
        let e = if clip::dims(s, &d.lib.items[ix]) { e.opacity(0.45) } else { e };
        let e = row_drag::source(e, &id);
        let (menu_id, named_id, drop_id) = (id.clone(), id.clone(), id);
        e.on_secondary_press(move |s: &mut App, p: rune::PointerPress, _tx: &mut Tx| row_menu::open(s, &menu_id, p.into()))
            .on_drop_files(move |s: &mut App, files: &[std::path::PathBuf], _tx: &mut Tx| {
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
                    s.library.drop_named = Some(drop_id.clone());
                    s.library.drop_at = Some(drop_id.clone());
                } else if s.library.drop_at.as_deref() == Some(drop_id.as_str()) {
                    s.library.drop_at = None;
                }
            })
    })
    .on_select(|s: &mut App, _id, _| crate::library::selected(s))
    .on_open(|s: &mut App, id, tx| {
        if let Some(&i) = s.library.data.as_ref().and_then(|d| d.by_id.get(id)) {
            crate::library::open_item(s, i, tx);
        }
    });
    table::laid(tb, s, k)
}

/// How wide column `c` is with every item it lists shown whole: scrolled out of view or not.
pub fn widest(st: &State, c: Column, k: &Kit) -> f32 {
    let Some(d) = &st.data else { return 0.0 };
    let font = if c == Column::Title { table::title_font(k) } else { table::style(k).font };
    let width = |ix: usize| match c {
        Column::Title => UNREAD_MARK_W + if links::where_it_is(st, &d.lib.items[ix]).is_some() { links::MARK_W } else { 0.0 } + columns::measure(&d.rows[ix].title, font) + if d.rows[ix].incomplete { 20.0 } else { 0.0 },
        Column::Tags => tag_chips_width(&d.lib.items[ix].tags),
        Column::Attachment => 14.0,
        c => columns::measure(&columns::cell_text(st, d, ix, c), font),
    };
    st.visible.iter().map(|&ix| width(ix)).fold(0.0, f32::max)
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
