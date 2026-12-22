//! An item in several collections, by links (spec 3.1), as the table, the details pane and the
//! menus show it: the mark on one that is only a link here, the collections it is in, adding a
//! link and taking an item out of a collection, the links that lead nowhere, and the dialog that
//! says what a copy and a link are before one is made. `moves` does what is asked.

use super::moves::{self, Carry, Out, TakeOut, Todo};
use super::{Pick, State};
use crate::app::App;
use crate::own_menu::{Item as MenuItem, Row, Rows};
use lanti_library::Item;
use lanti_library::link::{Link, Unlinked};
use lanti_library::transfer::{Mode, What};
use reader_i18n::t;
use rune::{El, Tx, col, el, icon, row, text};
use rune_kit::{Button, ButtonVariant, Checkbox, Kit};
use rune_theme_opencode::icons as ic;

/// The settings file's keys: whether copies and links are explained before one is made. Only
/// "no" is written.
const EXPLAIN_COPIES: &str = "library.explain-copies";
const EXPLAIN_LINKS: &str = "library.explain-links";

/// How many broken links are named before "and n more", and collections in a notice.
const NAMED: usize = 3;

/// A collection as it is shown: `courses › deep-learning`.
pub(super) fn shown(collection: &[String]) -> String {
    collection.join(" › ")
}

/// `names`, the first few of them and how many more.
pub(super) fn some_of(names: &[String]) -> String {
    let first = names.iter().take(NAMED).cloned().collect::<Vec<_>>().join(", ");
    if names.len() > NAMED { t::library_keys_and_more(first, names.len() - NAMED) } else { first }
}

/// The folders of links and why each couldn't be written, for an error pill's Details.
pub(super) fn unlinked_why(bad: &[Unlinked]) -> String {
    bad.iter().map(|(dir, e)| format!("{}: {}", dir.display(), super::why::why(e))).collect::<Vec<_>>().join("\n")
}

// ---- The mark ----

/// What the table says of `item` when what shows is a link to it: where it is itself. In the
/// collection picked for one of this project's; everywhere for another project's.
pub(super) fn where_it_is(st: &State, item: &Item) -> Option<String> {
    // Most items have no link: nothing worked out for their rows.
    if item.outside {
        return Some(t::library_link_outside(item.dir.display().to_string()));
    }
    if item.links.is_empty() || !item.is_linked_in(&st.pick.parts()?) {
        return None;
    }
    Some(if item.collection.is_empty() { t::library_link_in_top().to_string() } else { t::library_link_in(shown(&item.collection)) })
}

/// The mark's size, and what it takes before a title with the gap after it.
const MARK: f32 = 14.0;
pub(super) const MARK_W: f32 = MARK + 8.0;

pub(super) fn mark(about: String, ink: rune::Color) -> El {
    icon(&ic::LINK, MARK).color(ink).help(about)
}

// ---- The details pane ----

/// Every collection `item` is in, its own first, each a press away in the sidebar; for another
/// project's, the folder it is in under them.
pub(super) fn collections(s: &App, item: &Item, k: &Kit) -> El {
    let st = &s.library;
    let trash = st.back.trash.borrow();
    let gone = |c: &[String]| st.data.as_ref().is_some_and(|d| trash.hides_collection(&d.lib.project.root, &c.join("/")));
    let mut out = col().key("library-in").w_full().items_start();
    for c in item.collections().filter(|c| !c.is_empty() && !gone(c)) {
        let path = c.join("/");
        let to = path.clone();
        let name = row()
            .role("button")
            .focusable(true)
            .min_h(28.0)
            .max_w_full()
            .px(6.0)
            .ml(-6.0)
            .py(4.0)
            .radius(k.radius.md)
            .label(shown(c))
            .child(text(shown(c)).font(k.ty.ui).color(k.c.text_base).wrap_anywhere().shrink().min_w(0.0).a11y_hidden())
            .on_press(move |s: &mut App, tx: &mut Tx| show_in(s, &to, tx));
        out = out.child(k.interactive(name).key(format!("library-in-{path}")));
    }
    let outside = item.outside.then(|| text(t::library_link_outside(item.dir.display().to_string())).font(k.ty.small).color(k.c.text_muted).wrap_anywhere().w_full().py(4.0).selectable(true));
    out.children(outside)
}

/// The collection `path` picked in the sidebar, unfolded to it, the row selected still in view.
fn show_in(s: &mut App, path: &str, tx: &mut Tx) {
    let st = &mut s.library;
    st.panes.side_open = true;
    let mut at = path;
    while let Some((up, _)) = at.rsplit_once('/') {
        st.folded.remove(up);
        at = up;
    }
    super::pick(s, Pick::Collection(path.to_string()), tx);
    if let Some(id) = s.library.selected_id().map(str::to_string) {
        s.library.table.reveal(id, tx);
    }
}

// ---- Adding a link, taking out ----

/// The row menu's "Add link to": the project's collections but those every item in `items` is
/// in already. None when there's no other.
pub(super) fn add_to(s: &App, items: &[&Item]) -> Option<MenuItem> {
    let d = s.library.data.as_ref()?;
    let trash = s.library.back.trash.borrow();
    let mut rows = Rows::new();
    for n in &d.tree {
        let parts: Vec<String> = n.path.split('/').map(str::to_string).collect();
        if trash.hides_collection(&d.lib.project.root, &n.path) || items.iter().all(|i| i.collections().any(|c| c == parts)) {
            continue;
        }
        rows = rows.item(MenuItem::new(format!("link:{}", n.path), shown(&parts)));
    }
    let rows: Vec<Row> = rows.done();
    (super::ON_DISK && !rows.is_empty()).then(|| MenuItem::new("link", t::library_add_link_to()).icon(&ic::LINK).submenu(rows))
}

/// The selected items linked in the collection `path` of their project.
pub(super) fn link_to(s: &mut App, path: &str) {
    let Some(root) = s.library.data.as_ref().map(|d| d.lib.project.root.clone()) else { return };
    let what = super::targets(s).into_iter().map(|i| What::Item(i.key.clone())).collect();
    let collection = path.split('/').map(str::to_string).collect();
    moves::run(s, Todo::Carry(Carry { mode: Mode::Link, from: root.clone(), to: root, what, out_of: None, collection, paste: false }));
}

/// The collection picked, when every one of `items` is in it (not below it): what they can be
/// taken out of.
pub(super) fn can_take_out(s: &App, items: &[&Item]) -> Option<String> {
    let parts = s.library.pick.parts()?;
    (super::ON_DISK && !items.is_empty() && items.iter().all(|i| i.collections().any(|c| c == parts))).then(|| parts.last().cloned())?
}

/// The selected items taken out of the collection picked: a link there goes, an item itself
/// there moves to its first link's place, or to the top.
pub(super) fn take_out(s: &mut App) {
    let items = super::targets(s);
    let Some(place) = can_take_out(s, &items) else { return };
    let (Some(d), Some(parts)) = (&s.library.data, s.library.pick.parts()) else { return };
    let root = d.lib.project.root.clone();
    let keys = items.iter().map(|i| i.key.clone()).collect();
    let dirs = items.iter().map(|i| i.dir.clone()).collect();
    super::trash::step_past(&mut s.library, &dirs);
    moves::run(s, Todo::TakeOut(TakeOut { root, place, what: Out::Of(keys, parts) }));
}

/// The links `items` are in the collection `within` by (all of the project's for the top): what
/// Delete takes away in place of an item that is there only by a link.
pub(super) fn links_in(st: &State, items: &[&Item], within: &[String]) -> Vec<(String, std::path::PathBuf, std::path::PathBuf)> {
    let Some(d) = &st.data else { return Vec::new() };
    items.iter().flat_map(|i| d.lib.links_to(i).filter(|l| l.collection.starts_with(within)).map(|l| (i.key.clone(), i.dir.clone(), l.dir.clone()))).collect()
}

// ---- Links that lead nowhere ----

/// Over the table: the links whose item isn't there, and Remove these links.
pub(super) fn strip(s: &App, k: &Kit) -> Option<El> {
    let lib = &s.library.data.as_ref()?.lib;
    let links: Vec<&Link> = lib.broken_links().collect();
    if links.is_empty() || !super::ON_DISK {
        return None;
    }
    let mut keys: Vec<String> = links.iter().map(|l| l.item.clone()).collect();
    keys.dedup();
    let c = &k.c;
    let words = col()
        .gap(2.0)
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .child(text(t::library_broken_links(some_of(&keys))).font(k.ty.small_medium).color(c.text_base).wrap_anywhere())
        .child(text(t::library_broken_links_about()).font(k.ty.small).color(c.text_muted).wrap());
    let remove = Button::new(t::library_remove_links()).variant(ButtonVariant::Neutral).on_press(|s: &mut App, _tx: &mut Tx| remove_broken(s)).build(k).key("library-remove-links");
    let folders = links.iter().map(|l| l.rel_dir()).collect::<Vec<_>>().join("\n");
    Some(
        row()
            .key("library-broken-links")
            .role("status")
            .w_full()
            .gap(8.0)
            .px(12.0)
            .py(6.0)
            .center_y()
            .border_sides([0.0, 0.0, 1.0, 0.0], c.border_weak)
            // Every one of them, by its folder.
            .child(icon(&ic::WARNING, 16.0).color(c.warning.icon).help(folders))
            .child(words)
            .child(remove),
    )
}

fn remove_broken(s: &mut App) {
    let Some(d) = &s.library.data else { return };
    let (root, links) = (d.lib.project.root.clone(), d.lib.broken_links().map(|l| l.dir.clone()).collect());
    moves::run(s, Todo::Clear(root, links));
}

// ---- What a copy and a link are ----

/// The dialog's: what waits for it, and "Don't show this again".
pub struct Explaining {
    carry: Carry,
    never: bool,
}

impl Explaining {
    pub(super) fn new(carry: Carry) -> Explaining {
        Explaining { carry, never: false }
    }
}

fn key_of(mode: Mode) -> Option<&'static str> {
    match mode {
        Mode::Copy => Some(EXPLAIN_COPIES),
        Mode::Link => Some(EXPLAIN_LINKS),
        Mode::Move => None,
    }
}

/// Whether what `mode` does is said before it is done.
pub(super) fn explains(mode: Mode) -> bool {
    key_of(mode).is_some_and(|key| crate::config::switch(key).unwrap_or(true))
}

pub(super) fn set_explains(mode: Mode, on: bool) {
    if let Some(key) = key_of(mode) {
        crate::config::set(key, (!on).then_some(false));
    }
}

fn answer(s: &mut App, go: bool) {
    let Some(e) = s.library.explaining.take() else { return };
    if go {
        if e.never {
            set_explains(e.carry.mode, false);
        }
        moves::start(s, Todo::Carry(e.carry));
    }
}

/// Before a copy or a link is made: what it is, as the one who asked for it will find it.
pub(super) fn explain(s: &App, k: &Kit, layer: &mut Vec<El>) -> bool {
    let Some(e) = &s.library.explaining else { return false };
    let back = &s.library.back;
    let c = &e.carry;
    let link = c.mode == Mode::Link;
    let (title, about, go) = if link { (t::library_link_title(), t::library_link_about(), t::library_add_link()) } else { (t::library_copy_title(), t::library_copy_about(), t::copy()) };
    let outside = (link && c.from != c.to).then(|| text(t::library_link_about_outside(back.name_of(&c.from), back.name_of(&c.to))).font(k.ty.ui).color(k.c.text_base).wrap().w_full());
    let never = Checkbox::new(e.never)
        .label(t::library_dont_show_again())
        .on_toggle(|s: &mut App| {
            if let Some(e) = &mut s.library.explaining {
                e.never = !e.never;
            }
        })
        .build(k)
        .key("library-explain-never");
    let buttons = row()
        .w_full()
        .padding(16.0)
        .gap(8.0)
        .center_y()
        .child(never)
        .child(el().grow(1.0))
        .child(Button::new(t::cancel()).variant(ButtonVariant::Ghost).on_press(|s: &mut App, _: &mut Tx| answer(s, false)).build(k).key("library-explain-cancel"))
        .child(Button::new(go).variant(ButtonVariant::Submit).shortcut("↩").on_press(|s: &mut App, _: &mut Tx| answer(s, true)).build(k).key("library-explain-go").default_button().autofocus());
    rune_kit::Dialog::new("library-explain", title)
        .close_button(false)
        .description(about)
        .width(480.0)
        .fit()
        .open(true)
        .on_close(|s: &mut App| answer(s, false))
        .child(col().w_full().children(outside.map(|o| col().w_full().px(16.0).child(o))).child(buttons))
        .build(k, layer);
    true
}
