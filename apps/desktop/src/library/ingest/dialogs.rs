//! What adding asks of a person: Add…'s field, and its questions.

use super::{Unsure, What};
use crate::app::App;
use crate::library::{TABLE, ask, field_editor, ingest, kit, name_of};
use lanti_library::ingest::NewVersion;
use reader_i18n::t;
use rune::{Cursor, El, Tx, col, el, row, text, text_input};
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
        .key("library-add-box")
        .w_full()
        .px(8.0)
        .py(6.0)
        .radius(k.radius.md)
        .fill(c.bg_base)
        .border(1.0, if typed.error().is_some() { c.danger.fg } else { c.border_base })
        // The rim round the text is the field's too.
        .cursor(Cursor::Text)
        .on_press(|_: &mut App, tx: &mut Tx| tx.focus(ingest::FIELD, false))
        .role("group")
        .child(viewport.scroll_bar(k));
    let field = field_editor::with_error(field, "library-add-error", typed, k).gap(8.0);
    let card = col().key("library-add-card").role("dialog").label(t::library_add()).w(380.0).padding(12.0).gap(8.0).radius(8.0).fill(c.bg_base).child(field).child(row().w_full().gap(8.0).child(el().grow(1.0)).child(cancel).child(add));
    let card = kit::floating(card, k);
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

#[cfg(test)]
#[expect(clippy::unwrap_used, reason = "a test stops where something fails")]
mod tests {
    use super::*;

    /// A press on what lies over the page stays there, and the text being typed keeps the keyboard:
    /// one beside Add…'s text went through to the title of the item underneath, which took what was
    /// typed.
    #[test]
    fn a_press_on_what_is_over_the_page_goes_no_further() {
        /// Under it all, what a press closes the field with.
        fn view(s: &App, _: &mut rune::Cx<App>) -> El {
            let k = crate::chrome::kit(false);
            let under = el().key("under").size(800.0, 400.0).on_press(|s: &mut App| s.library.ingest.field = None);
            let pills = crate::library::notice::pill(s, k).into_iter().chain(kit::failed_pill(s, k)).collect();
            col().size(800.0, 400.0).child(under).children(add_field(s, k)).children(crate::chrome::pills(&[], pills, 16.0, k))
        }
        let mut s = crate::app::init_headless();
        s.library.ingest.field = Some(field_editor::Typed::default());
        s.library.failed = Some(crate::library::Failed { title: "It couldn't be done".into(), details: None, shown: false });
        crate::library::notice::show(&mut s, "It was done".into(), None);
        let mut rt = rune::Runtime::new(s, view, (800.0, 400.0), rune::Env::new(false, 1.0));
        rt.frame(0.0);
        let mut typed = String::new();
        // The rim of the text's box, which takes the focus; then what leaves it there: the card's own
        // rim, above and beside its buttons, and a pill's words.
        for (key, x, y) in [("library-add-box", 100.0, 3.0), ("library-add-card", 100.0, 5.0), ("library-add-card", 40.0, -20.0), ("library-notice", 14.0, 14.0), ("library-error", 14.0, 14.0)] {
            let [left, top, _, h] = rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key)).map(|e| e.rect).unwrap();
            let (x, y) = (left + x, if y < 0.0 { top + h + y } else { top + y });
            rt.pointer_down(x, y);
            rt.pointer_up(x, y);
            rt.frame(0.1);
            rt.key(rune::KeyEvent { key: rune::Key::Text("a".into()), mods: rune::Mods::default() });
            rt.frame(0.2);
            typed.push('a');
            assert_eq!(rt.state.library.ingest.field.as_ref().map(|t| t.edit.text.as_str()), Some(&*typed), "a press on {key}");
        }
    }
}
