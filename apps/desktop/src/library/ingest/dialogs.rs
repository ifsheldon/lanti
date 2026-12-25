//! What adding asks of a person: Add…'s field, and its questions.

use super::{Unsure, What};
use crate::app::App;
use crate::library::{TABLE, ask, field_editor, ingest, name_of};
use lanti_library::ingest::NewVersion;
use reader_i18n::t;
use rune::{El, Tx, col, el, row, text, text_input};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit, ScrollBar};

/// Add…'s field: under the bar at its end, a raised card with a box for a DOI, an arXiv id, a
/// URL or BibTeX (several lines), Add and Cancel; why what was typed can't be added under it.
pub fn add_field(s: &App, k: &Kit) -> Option<El> {
    let typed = s.library.ingest.field.as_ref()?;
    let c = &k.c;
    let input = field_editor::typing(text_input(&typed.edit, k.ty.ui), |s| s.library.ingest.field.as_mut())
        .key(ingest::FIELD)
        .label(t::library_add())
        .placeholder(t::library_add_placeholder().to_string(), c.text_faint)
        .w_full()
        // As tall as the empty field's inside, so a press anywhere in it lands in the text.
        .min_h(56.0 - 12.0)
        // A URL or DOI pasted whole has no spaces to wrap at.
        .wrap_anywhere()
        .color(c.text_base)
        .caret(c.text_base, k.selection())
        // Return adds (Shift+Return starts a line, for BibTeX typed by hand); Esc closes.
        .on_input_key(|s: &mut App, ev: &rune::KeyEvent, tx: &mut Tx| match ev.key {
            rune::Key::Escape => {
                s.library.ingest.field = None;
                tx.focus(TABLE, false);
                true
            }
            rune::Key::Enter if !ev.mods.shift => {
                ingest::submit_field(s, tx);
                true
            }
            _ => false,
        });
    let add = Button::new(t::library_add_button()).variant(ButtonVariant::Submit).control_size(ControlSize::Small).on_press(ingest::submit_field).build(k).key("library-add-submit");
    let cancel = Button::new(t::cancel())
        .variant(ButtonVariant::Ghost)
        .control_size(ControlSize::Small)
        .on_press(|s: &mut App, tx: &mut Tx| {
            s.library.ingest.field = None;
            tx.focus(TABLE, false);
        })
        .build(k)
        .key("library-add-cancel");
    // The text scrolls inside a viewport capped at the field's height (the shell's 160 points less
    // its padding), as Rune's own text area does: a text input grows with its text, and a
    // max height on the input itself let a long paste draw past it, over the buttons.
    let viewport = col().key("library-add-scroll").w_full().shrink().min_h(56.0 - 12.0).max_h(160.0 - 12.0).scroll(rune::ScrollSpec::default()).child(input);
    let field = col()
        .key("library-add-field")
        .w_full()
        .px(8.0)
        .py(6.0)
        .radius(k.radius.md)
        .fill(c.bg_base)
        .border(1.0, if typed.error().is_some() { c.danger.fg } else { c.border_base })
        .child(viewport.scroll_bar(k));
    let field = field_editor::with_error(field, "library-add-error", typed, k).gap(8.0);
    let card = col().key("library-add-card").role("dialog").label(t::library_add()).w(380.0).padding(12.0).gap(8.0).radius(8.0).fill(c.bg_base).child(field).child(row().w_full().gap(8.0).child(el().grow(1.0)).child(cancel).child(add));
    let card = k.elevate(card, &k.elevation.floating);
    Some(row().key("library-add-pop").pin(None, Some(crate::chrome::TOOLBAR_H + 4.0), Some(8.0), None).child(card))
}

/// The questions ingest has, one at a time: only the person can choose, so a dialog
/// (interaction.md: errors), the question as its title, verbs on its buttons. The other
/// version's (spec 7.2) first, then what wasn't recognised.
pub fn questions(s: &App, k: &Kit, layer: &mut Vec<El>) {
    let Some(q) = s.library.ingest.questions.front() else {
        if let Some(u) = s.library.ingest.unsure.front() {
            unsure(u, k, layer);
        }
        return;
    };
    let buttons = ask::buttons()
        .child(ask::cancel("library-version-cancel", |s| ingest::answer(s, None), k))
        .child(el().grow(1.0))
        .child(Button::new(t::library_keep_both()).variant(ButtonVariant::Neutral).on_press(|s: &mut App, _: &mut Tx| ingest::answer(s, Some(NewVersion::Attach))).build(k).key("library-version-attach"))
        .child(ask::submit("library-version-replace", t::library_replace_pdf(), |s: &mut App| ingest::answer(s, Some(NewVersion::Replace)), k));
    ask::dialog("library-version", t::library_other_version_title(&q.key), |s| ingest::answer(s, None))
        .description(t::library_other_version_about(u64::from(q.have), u64::from(q.new)))
        .child(buttons)
        .build(k, layer);
}

/// Whether to add what nothing recognised (spec 11.2): what it is and why it wasn't, what adding
/// it would make.
fn unsure(u: &Unsure, k: &Kit, layer: &mut Vec<El>) {
    let c = &k.c;
    let quoted = |s: &str| {
        let start = s.get(..s.floor_char_boundary(600)).unwrap_or(s);
        text(start.to_string()).font(k.ty.ui).color(c.text_base).wrap_anywhere().max_lines(5)
    };
    let (why, what, adds) = match &u.what {
        What::Text(words, why) => ((*why).to_string(), Some(quoted(words)), t::library_unsure_text_adds()),
        What::Files(files) => {
            let names: Vec<String> = files.iter().map(|f| name_of(f)).collect();
            match names.as_slice() {
                [one] => (t::library_unsure_file(one), None, t::library_unsure_file_adds()),
                _ => (t::library_unsure_files().to_string(), Some(quoted(&names.join("\n"))), t::library_unsure_file_adds()),
            }
        }
        What::Picture(_) => (t::library_unsure_picture().to_string(), None, t::library_unsure_file_adds()),
    };
    let what = what.map(|w| col().w_full().px(16.0).child(col().w_full().px(10.0).py(8.0).radius(k.radius.md).fill(c.bg_deep).child(w)));
    let buttons = ask::buttons()
        .child(el().grow(1.0))
        .child(ask::cancel("library-unsure-cancel", |s| ingest::answer_unsure(s, false), k))
        .child(ask::submit("library-unsure-add", t::library_add_anyway(), |s: &mut App| ingest::answer_unsure(s, true), k));
    ask::dialog("library-unsure", t::library_unsure_title(), |s| ingest::answer_unsure(s, false))
        .description(why)
        .child(col().w_full().children(what).child(text(adds).font(k.ty.ui).color(c.text_muted).wrap().w_full().px(16.0).pt(8.0)).child(buttons))
        .build(k, layer);
}

/// Quit while things are still being added, moved or deleted: it waits for them, or doesn't.
pub fn quitting(s: &App, k: &Kit, layer: &mut Vec<El>) {
    let buttons = ask::buttons()
        .child(ask::cancel("library-quit-cancel", ingest::stay, k))
        .child(el().grow(1.0))
        .child(Button::new(t::library_quit_now()).variant(ButtonVariant::Neutral).on_press(ingest::quit_now).build(k).key("library-quit-now"));
    let app = crate::i18n::display_name();
    let (title, about) = match ingest::left(&s.library.backend) {
        0 => (t::library_quit_changing_title().to_string(), t::library_quit_changing_about(app)),
        n => (t::library_quit_adding_title(n as u64), t::library_quit_adding_about(app)),
    };
    ask::dialog("library-quit", title, ingest::stay).description(about).child(buttons).build(k, layer);
}
