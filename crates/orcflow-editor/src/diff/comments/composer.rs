//! [`CommentComposer`]: the field a comment is written in, under the lines it is about.
//!
//! ```ignore
//! CommentComposer::new("composer", draft.range, &s.draft)
//!     .on_edit(|s: &mut App| &mut s.draft)
//!     .on_save(|s: &mut App, _: &mut Tx| s.save_comment())
//!     .on_cancel(|s: &mut App, _: &mut Tx| s.cancel_comment())
//!     .build(t)
//! ```
//!
//! A band on the comment wash ([`CodeLook::comment`](crate::look::CodeLook)) holding a
//! multi-line field (rune-kit's `TextArea`; the app holds its `TextEdit`) and, under it at the
//! trailing end, Cancel and Comment. The Comment button is off while the text is blank (empty
//! or only whitespace), and so is the key that saves.
//!
//! - **Keys** ([`route`]): the primary modifier with Enter saves, Escape cancels; held, each
//!   does it once. Plain Enter and Shift+Enter are line breaks. They work from the field and from the buttons;
//!   an input method's composition never reaches them.
//! - **Focus**: the field takes focus as the composer mounts (when it has a callback to run, so
//!   a still of it takes none). Giving focus back is the app's: `on_save` and `on_cancel` drop
//!   the draft, and the viewer's own stop is where focus should go.
//! - **Direction**: the band follows the locale, so Comment is at the end of the row, which is
//!   the left in a right-to-left locale. The field's text takes its direction from what is
//!   typed.
//! - **Accessibility**: a group named "New comment on line 12", the field ("Comment"), and two
//!   buttons, "Cancel" and "Comment".
//!
//! Keyed `<key>` (the group); its parts `<key>-field`, `<key>-actions`, `<key>-cancel` and
//! `<key>-save`, and the hairlines `<key>-top` and `<key>-bottom`.

use std::any::Any;
use std::cell::RefCell;
use std::rc::Rc;

use orcflow_i18n::t;
use orcflow_ui::elements::{Button, ButtonVariant};
use orcflow_ui::foundations::Theme;
use rune::{El, Key, KeyEvent, Mods, TextEdit, Tx, col, el, row};
use rune_kit::TextArea;
use rune_kit::diff::LineRange;

use super::frame::{GAP, frame};
use super::store::lines_label;
use crate::find::{flow, rtl};

/// The field's height in lines of text before it scrolls: two to start, as a short remark needs,
/// and the most it grows to.
const FIELD_MIN_ROWS: usize = 2;
const FIELD_MAX_ROWS: usize = 8;

/// What a key means to the composer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route {
    /// Not the composer's: the key goes on (to the text, say).
    Pass,
    /// Save the comment.
    Save,
    /// Cancel the draft.
    Cancel,
    /// A held Save or Cancel key's repeat: taken, and nothing is done twice.
    Held,
}

/// What the composer does with `ev`; `repeat` is whether it is a held key's repeat. Enter saves
/// with the primary modifier (and no Shift or Alt) and Escape cancels bare; anything else, plain
/// Enter included, is the text's.
pub fn route(ev: &KeyEvent, repeat: bool) -> Route {
    let m = ev.mods;
    let take = |route| if repeat { Route::Held } else { route };
    match ev.key {
        Key::Enter if m.cmd && !m.shift && !m.alt => take(Route::Save),
        Key::Escape if m == Mods::default() => take(Route::Cancel),
        _ => Route::Pass,
    }
}

/// Whether `edit` holds nothing to save: no text, or only whitespace.
pub fn is_blank(edit: &TextEdit) -> bool {
    edit.text.trim().is_empty()
}

type EditOf<S> = Rc<dyn for<'a> Fn(&'a mut S) -> &'a mut TextEdit>;
type SaveFn<S> = Rc<dyn Fn(&mut S, &mut Tx)>;

/// What the app's callbacks are, once one is set: every key and press reads them when it
/// happens, so they are the ones the app gave however the setters were ordered.
struct Calls<S> {
    /// Where the app keeps the text: what "blank" is read from when a key or press arrives.
    edit: Option<EditOf<S>>,
    save: Option<SaveFn<S>>,
    cancel: Option<SaveFn<S>>,
    /// Whether the text was blank as built: the answer when the app did not say where it lives.
    blank: bool,
}

impl<S> Default for Calls<S> {
    fn default() -> Self {
        Self { edit: None, save: None, cancel: None, blank: true }
    }
}

impl<S: 'static> Calls<S> {
    /// Saves, unless the text is blank now. Whether a save was asked for.
    fn save(this: &RefCell<Self>, s: &mut S, tx: &mut Tx) -> bool {
        let (save, blank) = {
            let c = this.borrow();
            (c.save.clone(), c.edit.as_ref().map_or(c.blank, |edit| is_blank(edit(s))))
        };
        match save {
            Some(f) => {
                if !blank {
                    f(s, tx);
                }
                true
            }
            None => false,
        }
    }

    fn cancel(this: &RefCell<Self>, s: &mut S, tx: &mut Tx) -> bool {
        let cancel = this.borrow().cancel.clone();
        match cancel {
            Some(f) => {
                f(s, tx);
                true
            }
            None => false,
        }
    }
}

/// What the composer does with `ev`: [`route`], through the app's callbacks. Whether the key was
/// taken.
fn handle<S: 'static>(calls: &RefCell<Calls<S>>, s: &mut S, ev: &KeyEvent, tx: &mut Tx) -> bool {
    match route(ev, tx.key_repeat()) {
        Route::Pass => false,
        Route::Save => Calls::save(calls, s, tx),
        Route::Cancel => Calls::cancel(calls, s, tx),
        // A held key's repeats are the composer's whenever it has callbacks: none reaches whoever
        // handles Escape or Enter next.
        Route::Held => {
            let c = calls.borrow();
            c.save.is_some() || c.cancel.is_some()
        }
    }
}

/// What the composer does to a part before it builds: the setters are generic over the app's
/// state, so they are kept as closures until then.
type FieldHook = Box<dyn FnOnce(TextArea) -> TextArea>;
type GroupHook = Box<dyn FnOnce(El, &str) -> El>;
type ButtonHook = Box<dyn FnOnce(El) -> El>;

/// `CommentComposer::new("composer", range, &s.draft).on_edit(..).on_save(..).on_cancel(..).build(t)`.
pub struct CommentComposer {
    key: String,
    lines: String,
    edit: TextEdit,
    field: Vec<FieldHook>,
    group: Vec<GroupHook>,
    save: Vec<ButtonHook>,
    cancel: Vec<ButtonHook>,
    calls: Option<Rc<dyn Any>>,
}

impl CommentComposer {
    /// A composer keyed `key` for a comment on `range`, writing in `edit`.
    pub fn new(key: impl Into<String>, range: LineRange, edit: &TextEdit) -> Self {
        Self {
            key: key.into(),
            lines: lines_label(range),
            edit: edit.clone(),
            field: Vec::new(),
            group: Vec::new(),
            save: Vec::new(),
            cancel: Vec::new(),
            calls: None,
        }
    }

    /// Where the comment's text lives in the app's state: typing, the caret and the selection
    /// edit it.
    pub fn on_edit<S: 'static>(mut self, f: impl for<'a> Fn(&'a mut S) -> &'a mut TextEdit + 'static) -> Self {
        let f: EditOf<S> = Rc::new(f);
        self.calls::<S>().borrow_mut().edit = Some(f.clone());
        let line_break = f.clone();
        // A text field of rune's submits on a plain Enter: here that is a line break (Shift+Enter
        // already is one), and saving is the primary modifier's.
        self.field.push(Box::new(move |area| {
            area.on_edit(rune::edit_access(move |s: &mut S| (*f)(s))).on_submit(move |s: &mut S, _: &mut Tx| line_break(s).insert("\n"))
        }));
        self
    }

    /// Comment pressed, or the primary modifier with Enter, with something typed: the app adds
    /// the comment and closes the draft. Never run for blank text.
    pub fn on_save<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        let calls = self.calls::<S>();
        calls.borrow_mut().save = Some(Rc::new(f));
        self.save.push(Box::new(move |button| {
            button.on_press_tx(move |s: &mut S, tx: &mut Tx| {
                Calls::save(&calls, s, tx);
            })
        }));
        self
    }

    /// Cancel pressed, or Escape: the app closes the draft.
    pub fn on_cancel<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        let calls = self.calls::<S>();
        calls.borrow_mut().cancel = Some(Rc::new(f));
        self.cancel.push(Box::new(move |button| {
            button.on_press_tx(move |s: &mut S, tx: &mut Tx| {
                Calls::cancel(&calls, s, tx);
            })
        }));
        self
    }

    /// Asks for focus on the field of the composer keyed `key`, once it shows: the composer asks
    /// for it itself as it mounts.
    pub fn focus(tx: &mut Tx, key: &str) {
        tx.focus_when_shown(field_key(key), false);
    }

    /// The callbacks every key and press reads, made by the first setter that needs them (which
    /// also has the field and the buttons' group read the keys and the group ask for focus as it
    /// mounts).
    fn calls<S: 'static>(&mut self) -> Rc<RefCell<Calls<S>>> {
        if let Some(any) = self.calls.clone() {
            match any.downcast::<RefCell<Calls<S>>>() {
                Ok(calls) => return calls,
                Err(_) => debug_assert!(false, "a comment composer's callbacks take one state type"),
            }
        }
        let calls: Rc<RefCell<Calls<S>>> = Rc::new(RefCell::new(Calls { blank: is_blank(&self.edit), ..Calls::default() }));
        self.calls = Some(calls.clone());
        let (field_keys, group_keys) = (calls.clone(), calls.clone());
        self.field.push(Box::new(move |area| area.on_key(move |s: &mut S, ev: &KeyEvent, tx: &mut Tx| handle(&field_keys, s, ev, tx))));
        self.group.push(Box::new(move |group, field| {
            let field = field.to_owned();
            group
                .on_key(move |s: &mut S, ev: &KeyEvent, tx: &mut Tx| handle(&group_keys, s, ev, tx))
                .on_mount(move |_: &mut S, tx: &mut Tx| tx.focus_when_shown(field.clone(), false))
        }));
        calls
    }

    pub fn build(self, t: Theme) -> El {
        self.build_in(t, rtl())
    }

    /// [`build`](Self::build) for a locale that runs right to left (`rtl`) or not.
    pub(crate) fn build_in(self, t: Theme, rtl: bool) -> El {
        let Self { key, lines, edit, field, group, save, cancel, .. } = self;
        let part = |name: &str| format!("{key}-{name}");
        let blank = is_blank(&edit);

        let name = t!("editor.diff.comment.field");
        let mut area = TextArea::new(&edit).width(None).auto_grow(FIELD_MIN_ROWS, FIELD_MAX_ROWS).spellcheck(true).placeholder(name).label(name);
        for hook in field {
            area = hook(area);
        }
        let field_el = area.build(t.k).key(part("field")).w_full();

        let mut cancel_el = Button::new(t!("editor.diff.comment.cancel")).build(t.k).key(part("cancel")).press_on_return();
        for hook in cancel {
            cancel_el = hook(cancel_el);
        }
        let mut save_el = Button::new(t!("editor.diff.comment.save")).variant(ButtonVariant::Submit).disabled(blank).build(t.k).key(part("save"));
        if !blank {
            save_el = save_el.press_on_return();
            for hook in save {
                save_el = hook(save_el);
            }
        }
        let room = el().grow(1.0).min_w(0.0);
        let actions = row().key(part("actions")).w_full().gap(GAP).center_y().dir(flow(rtl)).child(room).child(cancel_el).child(save_el);

        let body = col().gap(GAP).child(field_el).child(actions);
        let mut root = frame(t, &key, t!("editor.diff.comment.composer", lines = lines), flow(rtl), body);
        let field_key = field_key(&key);
        for hook in group {
            root = hook(root, &field_key);
        }
        root
    }
}

/// The key of the field of the composer keyed `key`.
fn field_key(key: &str) -> String {
    format!("{key}-field")
}
