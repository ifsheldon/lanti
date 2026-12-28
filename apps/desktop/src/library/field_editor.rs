//! A field that edits in place, in the details pane of the library and in a reference file's: its
//! label and its value side by side, the editor a press turns the value into, and why what was
//! typed can't be had. What is typed is a [`Typed`], here as wherever words wait to be written
//! (a comment, a collection's name, Add…'s field); what is done with it is the field's ([`Field`]).

use super::details::shown_fields::KEY;
use crate::app::App;
use crate::tokens;
use lanti_library::bibtex::Value;
use lanti_library::{Entry, names};
use reader_i18n::t;
use rune::{Align, Color, Direction, El, Key, KeyEvent, TextEdit, TextStyle, Tx, col, icon, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit};
use rune_theme_opencode::icons as ic;
use std::rc::Rc;

/// The labels' column: wide enough for the longest label in most languages, which wrap past it.
const LABEL_W: f32 = 96.0;
/// How many authors show before the rest is asked for: a paper of a large collaboration has
/// thousands, and the fields below them were pages away.
const AUTHORS: usize = 20;

/// Words being typed, until they are written.
#[derive(Default)]
pub struct Typed {
    pub edit: TextEdit,
    /// The text it opened with: left as it was, nothing is written, or a change made on disk
    /// since would be undone.
    was: String,
    /// The words the last try to write failed on, and why.
    failed: Option<(String, String)>,
    /// The words a closing already waited for.
    held: Option<String>,
}

impl Typed {
    pub fn new(was: String) -> Typed {
        Typed { edit: TextEdit::new(&was), was, ..Typed::default() }
    }

    /// All of it selected, so that typing replaces it.
    pub fn selected(was: String) -> Typed {
        let mut t = Typed::new(was);
        t.edit.set_selection(0, t.was.len());
        t
    }

    /// What was typed, without the blanks around it.
    pub fn words(&self) -> &str {
        self.edit.text.trim()
    }

    pub fn changed(&self) -> bool {
        self.words() != self.was.trim()
    }

    /// These words can't be written.
    pub fn fail(&mut self, why: String) {
        self.failed = Some((self.edit.text.clone(), why));
    }

    /// Why what is typed can't be written, once tried: nothing any more when it was changed since.
    pub fn error(&self) -> Option<&str> {
        self.failed.as_ref().filter(|(words, _)| *words == self.edit.text).map(|(_, why)| why.as_str())
    }

    /// Whether closing may let go of words that can't be written: the first time it waits, for the
    /// person to see why; asked again with the same words, it goes.
    pub fn may_go(&mut self) -> bool {
        self.held.replace(self.edit.text.clone()).as_ref() == Some(&self.edit.text)
    }
}

/// `input`, typing in what `of` finds. Nothing once that is gone: a key on its way to a field that
/// has closed goes into no other.
pub fn typing<F>(input: El, of: F) -> El
where
    F: for<'a> Fn(&'a mut App) -> Option<&'a mut Typed> + 'static,
{
    input.on_edit_opt(rune::edit_access_opt(move |s: &mut App| of(s).map(|t| &mut t.edit)))
}

/// A field open in a pane: where its words are, and what each way out of it does with them.
pub trait Field: 'static {
    /// The table the pane is of: the keys go back there.
    const TABLE: &'static str;

    fn typed<'a>(&self, s: &'a mut App) -> Option<&'a mut Typed>;

    /// Return.
    fn submit(&self, s: &mut App, tx: &mut Tx);

    /// Esc: closed, what was there stays.
    fn close(&self, s: &mut App);

    /// The keyboard went elsewhere.
    fn left(&self, s: &mut App);

    /// Tab (`back`: Shift+Tab): written, and the one after it opened. False where Tab goes on to
    /// whatever control is next.
    fn next(&self, _s: &mut App, _back: bool, _tx: &mut Tx) -> bool {
        false
    }
}

/// The editor of `field`, whose words are `typed`: `input`, with the look and the keys all have.
pub fn editor<F: Field>(input: El, typed: &Typed, field: F, k: &Kit) -> El {
    let c = &k.c;
    let field = Rc::new(field);
    let (words, submit, keys) = (Rc::clone(&field), Rc::clone(&field), Rc::clone(&field));
    typing(input, move |s| words.typed(s))
        .wrap_anywhere()
        // A paper's longest abstract is some thousands; a file pasted by mistake stops the window.
        .max_len(100_000)
        .w_full()
        .px(6.0)
        .py(3.0)
        .radius(k.radius.md)
        .fill(c.bg_base)
        .border(1.0, if typed.error().is_some() { c.danger.fg } else { c.border_focus })
        .color(c.text_base)
        .caret(c.text_base, k.selection())
        .on_submit(move |s: &mut App, tx: &mut Tx| submit.submit(s, tx))
        .on_input_key(move |s: &mut App, ev: &KeyEvent, tx: &mut Tx| match ev.key {
            Key::Escape => {
                keys.close(s);
                tx.focus(F::TABLE, false);
                true
            }
            Key::Tab if !ev.mods.cmd && !ev.mods.alt && !ev.mods.ctrl => keys.next(s, ev.mods.shift, tx),
            _ => false,
        })
        .on_focus_change(move |s: &mut App, on: bool, _tx: &mut Tx| {
            if !on {
                field.left(s);
            }
        })
}

/// An editor, and under it why what was typed can't be had.
pub fn with_error(input: El, key: &str, typed: &Typed, k: &Kit) -> El {
    col().w_full().gap(4.0).child(input).children(typed.error().map(|e| crate::chrome::inline_error(key, e.to_string(), k)))
}

/// The same in a value's place, its words where the value's were.
pub fn in_place(input: El, key: &str, typed: &Typed, k: &Kit) -> El {
    with_error(input, key, typed, k).ml(-6.0)
}

/// The field after `now` in `all`, or before it (`back`): none at either end.
pub fn beside<'a>(all: &[&'a str], now: &str, back: bool) -> Option<&'a str> {
    let at = all.iter().position(|n| *n == now)?;
    all.get(if back { at.checked_sub(1)? } else { at + 1 }).copied()
}

/// A field's label (visual.md 7.1: muted, the value in the text ink).
pub fn label(words: &str, k: &Kit) -> El {
    // A field's own name is one word however long (`Numberofvolumes`): it breaks where it has to,
    // and never runs into the value.
    text(words.to_string()).font(k.ty.ui).color(k.c.text_muted).wrap_anywhere().w(LABEL_W).py(4.0)
}

/// A field's label and its value side by side.
pub fn pair(label: El, value: El) -> El {
    row().w_full().gap(12.0).items_start().child(label).child(col().grow(1.0).shrink().min_w(0.0).child(value))
}

/// A value that reads from the left in Arabic too, as its parts would change places: a DOI, pages.
pub fn code(field: &str, words: El) -> El {
    let code = matches!(field, KEY | "doi" | "url" | "eprint" | "pages" | "number" | "volume" | "date" | "isbn" | "issn" | "crossref" | "xref" | "file");
    match crate::i18n::direction() {
        Direction::Rtl if code => words.dir(Direction::Ltr).align(Align::End),
        _ => words,
    }
}

/// A value that edits in place: `value`, in `font`, which a screen reader hears as `spoken`. What
/// says so is the same on every editable field, empty or not: under the pointer, a hairline outline
/// in a field's own outline colour (`border-strong`), so the cell reads as the field it turns into;
/// under keyboard focus, the kit's focus ring in its place, as every control here has. Either way a
/// pencil shows at the cell's right end. No hover fill with the outline: the two together read as a
/// greyed-out field. The pencil's room is kept at rest too, so a long DOI or title never reflows
/// when it shows (an overlay would cover the value's last characters instead). All of it lands at
/// once (interaction.md: hover). Dragged over, the words are selected, to be copied.
pub fn value_cell(key: impl Into<String>, label: &str, spoken: String, value: El, font: TextStyle, k: &Kit) -> El {
    let tk = tokens::tokens(k.dark);
    let lh = if font.line_height > 0.0 { font.line_height } else { font.size * 1.25 };
    // On the first line, centred on it, however many lines the value wraps to.
    let pencil = icon(&ic::PENCIL_LINE, 14.0).color(tk.text_faint).mt((lh - 14.0) / 2.0).group_opacity(0.0, 1.0);
    row()
        .key(key.into())
        .role("button")
        .label(label.to_string())
        .description(if spoken.is_empty() { t::library_field_empty().to_string() } else { spoken })
        .focusable(true)
        .w_full()
        .min_h(28.0)
        .px(6.0)
        .ml(-6.0)
        .py(4.0)
        .radius(k.radius.md)
        .items_start()
        .gap(4.0)
        .border(1.0, Color::TRANSPARENT)
        .hover_border(tk.border_strong)
        .hover_group()
        .child(value.selectable(true).selection_color(k.selection()).grow(1.0).shrink().min_w(0.0))
        .child(pencil)
}

/// The authors of `e` as they show at first, and how many there are in all where those are more.
pub fn first_authors(e: &Entry) -> (String, Option<usize>) {
    let tex = e.get("author").map(Value::latex).unwrap_or_default();
    let names = names::split(&tex);
    match names.get(..AUTHORS).filter(|_| names.len() > AUTHORS) {
        Some(first) => (names::shown(&first.join(" and ")), Some(names.len())),
        None => (names::shown(&tex), None),
    }
}

/// The button that shows the rest of `n` authors.
pub fn all_authors(n: usize, k: &Kit) -> El {
    Button::new(t::library_all_authors(n as u64)).variant(ButtonVariant::Ghost).control_size(ControlSize::Small).build(k).key("library-all-authors")
}

/// A value, and under it the button that shows the rest of it.
pub fn with_more(value: El, more: Option<El>) -> El {
    match more {
        Some(more) => col().w_full().gap(4.0).child(value).child(row().child(more)),
        None => value,
    }
}
