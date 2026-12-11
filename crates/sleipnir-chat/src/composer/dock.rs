//! Composer: the raised dock around the text.
//!
//! Ported from opencode-rune's session-view `composer/mod.rs` (MIT, see `NOTICE`): the box in
//! its dock (a 10 pt radius `RADIUS.xl` box on `layer_01` in dark and `bg_base` in light, raised,
//! in a 12 pt dock), the 180 pt cap, the 44 pt toolbar. Not ported: opencode's own editor (the
//! text is rune-kit's public `TextArea` on our tokens), and the pickers, the dictation button,
//! mentions, slash commands, history, the drop zone, the plugin ghost text and the queue face.
//!
//! ```ignore
//! Composer::new("chat-composer", &s.draft)
//!     .on_edit(|s: &mut App| &mut s.draft)
//!     .on_submit(|s: &mut App, _| s.send())
//!     .busy(s.running)
//!     .on_stop(|s: &mut App, _| s.stop())
//!     .leading(vec![attach_button])
//!     .attachments(s.files.clone())
//!     .on_remove(|s: &mut App, id: &str, _| s.files.retain(|f| f.id != id))
//!     .build(t)
//! ```
//!
//! - **Text**: one line tall when empty, growing with each line up to [`COMPOSER_MAX_H`] (its
//!   padding included), then scrolling inside. Enter submits; Shift+Enter breaks the line; the
//!   Enter that ends an input method's composition never submits; a held Enter does not repeat
//!   a submit; and a blank text (only whitespace) does not submit. The app holds the
//!   `TextEdit`: pass it in, say where it lives with `on_edit`. Whether the text is blank is
//!   decided when Enter (or the Send button) is pressed, from the app's state through that
//!   `on_edit` accessor, not from what the view was built with; without `on_edit` it is the
//!   text the view was built with.
//! - **Busy**: Enter submits while a reply runs too (it is not Stop): `on_submit` is the app's
//!   to queue the message or steer the reply, as it chooses. An app that wants Enter to do
//!   nothing while busy checks its own flag in `on_submit`.
//! - **Submit**: [`SubmitButton`] at the trailing end of the toolbar: Send while idle (disabled
//!   while the text is blank), Stop while [`busy`](Composer::busy). Attachments alone do not
//!   enable Send: the app that sends files without words does so from its own button.
//! - **Escape**: while busy, Escape in the focused field runs `on_stop`, as the Stop button
//!   does. It is the field's key, so it stops nothing while focus is elsewhere, and an input
//!   method's Escape cancels its composition instead. Not busy, Escape is left alone.
//! - **Keys**: [`on_key`](Composer::on_key) is the app's own handler for the field's keys (a
//!   suggestions list steering with the arrows, say). It runs first, before Enter submits and
//!   Escape stops, and a `true` return takes the key: nothing after it sees the key and the text
//!   does not edit. The Enter and Escape of an input method's composition are the input
//!   method's and never reach it. It sees only the focused field's keys.
//! - **Toolbar**: [`leading`](Composer::leading) items at the start, [`trailing`](Composer::trailing)
//!   items and the submit button at the end; under right-to-left text the whole row mirrors
//!   ([`toolbar_order`]).
//! - **Attachments**: [`AttachmentChips`] above the text when there are any.
//! - **Accessibility**: the field is named "Message" (or `.label`); the box and the dock are
//!   layout only.
//!
//! Keyed `<key>` (the dock); `<key>-box`, `<key>-chips`, `<key>-text` (rune-kit's text area,
//! its editor `input` inside), `<key>-toolbar`, `<key>-room` and `<key>-submit`.

use std::any::Any;
use std::cell::RefCell;
use std::rc::Rc;

use rune::{El, Key, KeyEvent, TextEdit, Tx, col, el, row};
use rune_kit::{TextArea, TextAreaMetrics};
use sleipnir_i18n::t;
use sleipnir_ui::foundations::{Elevation, METRICS, RADIUS, SPACE, Theme};

use super::chips::{Attachment, AttachmentChips, in_reading_order};
use super::submit::{self, SubmitButton};

fn part(key: &str, name: &str) -> String {
    format!("{key}-{name}")
}

/// The text's height cap, its padding included: past it the text scrolls inside.
pub const COMPOSER_MAX_H: f32 = 180.0;
/// The dock's inset from the sides and the bottom of what it sits in.
pub const DOCK_INSET: f32 = SPACE.md;
/// The toolbar's height: its buttons with [`SPACE.sm`](SPACE) above and below.
pub const TOOLBAR_H: f32 = submit::SIDE + 2.0 * SPACE.sm;
/// The toolbar's inset from its ends, and the gap between its items.
const TOOLBAR_PX: f32 = SPACE.sm;
const TOOLBAR_GAP: f32 = SPACE.xxs;
/// The room above and below the chips, and at their sides.
const CHIPS_PAD: f32 = SPACE.sm;
/// Lines the field starts at, and the most it asks to grow to before its height cap holds it.
const MIN_ROWS: usize = 1;
const MAX_ROWS: usize = 24;

const _: () = assert!(RADIUS.xl == 10.0 && METRICS.control_h == submit::SIDE);

/// The toolbar's children, left to right: `leading`, then `room` (the empty stretch that pushes
/// the rest to the end), then `trailing`. Under right-to-left text (`rtl`) the row runs the
/// other way: the same order read from the right, so the start is still where it begins.
pub fn toolbar_order<T>(rtl: bool, leading: Vec<T>, room: T, trailing: Vec<T>) -> Vec<T> {
    let mut all = leading;
    all.push(room);
    all.extend(trailing);
    in_reading_order(rtl, all)
}

/// Whether `edit` holds nothing to send: no text, or only whitespace.
pub fn is_blank(edit: &TextEdit) -> bool {
    edit.text.trim().is_empty()
}

/// Where the app keeps the text, as `on_edit` was given it.
type EditOf<S> = Rc<dyn for<'a> Fn(&'a mut S) -> &'a mut TextEdit>;

/// What the hooks know when they are applied: whether the text is blank as built, whether a
/// reply is running, and where the app keeps the text (an [`EditOf`] of the app's state type,
/// erased because the builder is not generic over it).
#[derive(Clone)]
struct Context {
    blank: bool,
    busy: bool,
    edit_of: Option<Rc<dyn Any>>,
    /// The field's key handlers once a hook has set them (a [`KeyChain`] of the app's state type,
    /// erased): the field has one key slot, so the hooks that want it share one chain.
    keys: Rc<RefCell<Option<Rc<dyn Any>>>>,
}

/// Where a key handler stands in the chain: the app's own first, then the composer's Escape.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Rank {
    App,
    Stop,
}

type KeyFn<S> = Rc<dyn Fn(&mut S, &KeyEvent, &mut Tx) -> bool>;

/// The handlers a field's keys go to, in rank order: the first to return `true` takes the key.
struct KeyChain<S>(RefCell<Vec<(Rank, KeyFn<S>)>>);

impl<S: 'static> KeyChain<S> {
    fn run(&self, s: &mut S, ev: &KeyEvent, tx: &mut Tx) -> bool {
        self.0.borrow().iter().any(|(_, f)| f(s, ev, tx))
    }
}

/// `f` among `area`'s key handlers at `rank`: the first one makes the chain and sets it as the
/// field's handler, the rest join it (equal ranks in the order they were added).
fn add_key<S: 'static>(area: TextArea, cx: &Context, rank: Rank, f: KeyFn<S>) -> TextArea {
    let mut slot = cx.keys.borrow_mut();
    if let Some(chain) = slot.clone() {
        let chain = chain.downcast::<KeyChain<S>>().ok();
        debug_assert!(chain.is_some(), "on_key, on_stop and on_edit take one state type");
        if let Some(chain) = chain {
            let mut all = chain.0.borrow_mut();
            all.push((rank, f));
            all.sort_by_key(|(r, _)| *r);
        }
        return area;
    }
    let chain = Rc::new(KeyChain(RefCell::new(vec![(rank, f)])));
    *slot = Some(chain.clone());
    area.on_key(move |s: &mut S, ev: &KeyEvent, tx: &mut Tx| chain.run(s, ev, tx))
}

impl Context {
    /// Whether the text is blank *now*, read from the app's state when asked: through `on_edit`
    /// when it was set for this state type, else the text as built (also when `on_edit` was
    /// given a different state type than the submit hook, which a debug build asserts).
    fn blank_now<S: 'static>(&self) -> Rc<dyn Fn(&mut S) -> bool> {
        let built = self.blank;
        let edit_of = self.edit_of.clone().map(|any| any.downcast::<EditOf<S>>());
        debug_assert!(!matches!(edit_of, Some(Err(_))), "on_edit and on_submit/on_stop take one state type");
        match edit_of.and_then(Result::ok) {
            Some(edit_of) => Rc::new(move |s: &mut S| is_blank((*edit_of)(s))),
            None => Rc::new(move |_| built),
        }
    }
}

type FieldHook = Box<dyn FnOnce(TextArea, &Context) -> TextArea>;
type ButtonHook = Box<dyn FnOnce(SubmitButton, &Context) -> SubmitButton>;
type ChipsHook = Box<dyn FnOnce(AttachmentChips) -> AttachmentChips>;

/// `Composer::new("chat", &s.draft).on_edit(..).on_submit(..).busy(s.running).on_stop(..).build(t)`.
pub struct Composer {
    key: String,
    edit: TextEdit,
    placeholder: Option<String>,
    label: Option<String>,
    busy: bool,
    reduced: bool,
    leading: Vec<El>,
    trailing: Vec<El>,
    attachments: Vec<Attachment>,
    edit_of: Option<Rc<dyn Any>>,
    field: Vec<FieldHook>,
    button: Vec<ButtonHook>,
    chips: Vec<ChipsHook>,
}

impl Composer {
    pub fn new(key: impl Into<String>, edit: &TextEdit) -> Self {
        Self {
            key: key.into(),
            edit: edit.clone(),
            placeholder: None,
            label: None,
            busy: false,
            reduced: false,
            leading: Vec::new(),
            trailing: Vec::new(),
            attachments: Vec::new(),
            edit_of: None,
            field: Vec::new(),
            button: Vec::new(),
            chips: Vec::new(),
        }
    }

    /// The faint line shown while the text is empty ("Write a message" unless set).
    pub fn placeholder(mut self, p: impl Into<String>) -> Self {
        self.placeholder = Some(p.into());
        self
    }

    /// The field's accessible name ("Message" unless set).
    pub fn label(mut self, l: impl Into<String>) -> Self {
        self.label = Some(l.into());
        self
    }

    /// Whether a reply is running: Stop takes Send's place, and Escape in the field stops. Enter
    /// still calls `on_submit` (a message to queue or to steer the reply with); Stop is the
    /// button and Escape.
    pub fn busy(mut self, on: bool) -> Self {
        self.busy = on;
        self
    }

    /// Under Reduce motion Send and Stop swap at once: a view passes `cx.is_reduced_motion()`.
    pub fn reduced_motion(mut self, on: bool) -> Self {
        self.reduced = on;
        self
    }

    /// Toolbar items at its start (an attach button, a mode picker).
    pub fn leading(mut self, items: Vec<El>) -> Self {
        self.leading = items;
        self
    }

    /// Toolbar items at its end, before the submit button.
    pub fn trailing(mut self, items: Vec<El>) -> Self {
        self.trailing = items;
        self
    }

    /// What the message carries, as chips above the text.
    pub fn attachments(mut self, items: Vec<Attachment>) -> Self {
        self.attachments = items;
        self
    }

    /// Where the text lives in the app's state: typing, the caret and the selection edit it.
    pub fn on_edit<S: 'static>(mut self, f: impl for<'a> Fn(&'a mut S) -> &'a mut TextEdit + 'static) -> Self {
        let f: EditOf<S> = Rc::new(f);
        self.edit_of = Some(Rc::new(f.clone()));
        self.field.push(Box::new(move |area, _| area.on_edit(rune::edit_access(move |s: &mut S| (*f)(s)))));
        self
    }

    /// Send: Enter pressed with something typed, or the Send button. Enter never submits blank
    /// text (read from the app's state when pressed, through [`on_edit`](Self::on_edit)), a
    /// held key's repeats or the end of an input method's composition.
    pub fn on_submit<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        let f = Rc::new(f);
        let send = f.clone();
        self.button.push(Box::new(move |b, cx| {
            let blank = cx.blank_now::<S>();
            b.on_send(move |s: &mut S, tx: &mut Tx| {
                if !blank(s) {
                    send(s, tx);
                }
            })
        }));
        self.field.push(Box::new(move |area, cx| {
            let blank = cx.blank_now::<S>();
            area.on_submit(move |s: &mut S, tx: &mut Tx| {
                if !tx.key_repeat() && !blank(s) {
                    f(s, tx);
                }
            })
        }));
        self
    }

    /// Stop: the Stop button's press and, while [`busy`](Self::busy), Escape in the field.
    pub fn on_stop<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        let f = Rc::new(f);
        let button = f.clone();
        self.button.push(Box::new(move |b, _| b.on_stop(move |s: &mut S, tx: &mut Tx| button(s, tx))));
        self.field.push(Box::new(move |area, cx| {
            if !cx.busy {
                return area;
            }
            let stop = move |s: &mut S, ev: &KeyEvent, tx: &mut Tx| {
                let bare = ev.mods == rune::Mods::default();
                let escape = bare && ev.key == Key::Escape;
                // A held Escape is one Stop: its repeats are taken and do nothing, so the repeats
                // of an Escape that closed a suggestion list (`on_key`) do not stop the reply.
                if escape && !tx.key_repeat() {
                    f(s, tx);
                }
                escape
            };
            add_key(area, cx, Rank::Stop, Rc::new(stop))
        }));
        self
    }

    /// The app's handler for the field's keys, run before Enter submits and Escape stops: return
    /// `true` to take a key (the text does not see it, nothing submits or stops), `false` to let
    /// it go on. A suggestions list steers with it: see `suggest::route`. An input method's
    /// composition never reaches it for Enter and Escape.
    pub fn on_key<S: 'static>(mut self, f: impl Fn(&mut S, &KeyEvent, &mut Tx) -> bool + 'static) -> Self {
        let f: KeyFn<S> = Rc::new(f);
        self.field.push(Box::new(move |area, cx| add_key(area, cx, Rank::App, f)));
        self
    }

    /// A chip's remove button pressed: the attachment's id.
    pub fn on_remove<S: 'static>(mut self, f: impl Fn(&mut S, &str, &mut Tx) + 'static) -> Self {
        self.chips.push(Box::new(move |c| c.on_remove(f)));
        self
    }

    pub fn build(self, t: Theme) -> El {
        let rtl = sleipnir_i18n::direction() == sleipnir_i18n::Direction::Rtl;
        let key = self.key;
        let blank = is_blank(&self.edit);
        let cx = Context { blank, busy: self.busy, edit_of: self.edit_of, keys: Rc::default() };

        // The text: borderless, one line to the cap, the cap counting its padding.
        let pad = t.k.metrics.text_area.unwrap_or_else(|| TextAreaMetrics::kit(t.k)).padding;
        let mut field = TextArea::new(&self.edit)
            .plain()
            .width(None)
            .auto_grow(MIN_ROWS, MAX_ROWS)
            .max_height(COMPOSER_MAX_H - 2.0 * pad)
            .scroll_bar(true)
            .placeholder(self.placeholder.unwrap_or_else(|| t!("chat.composer.placeholder").to_owned()))
            .label(self.label.unwrap_or_else(|| t!("chat.composer.label").to_owned()));
        for hook in self.field {
            field = hook(field, &cx);
        }
        let field = field.build(t.k).key(part(&key, "text"));

        let mut submit = SubmitButton::new(part(&key, "submit")).busy(self.busy).enabled(!blank).reduced_motion(self.reduced);
        for hook in self.button {
            submit = hook(submit, &cx);
        }
        let mut trailing = self.trailing;
        trailing.push(submit.build(t));
        let room = el().key(part(&key, "room")).grow(1.0).h(submit::SIDE).min_w(0.0);
        let toolbar = row().key(part(&key, "toolbar")).h(TOOLBAR_H).px(TOOLBAR_PX).gap(TOOLBAR_GAP).center_y().children(toolbar_order(
            rtl,
            self.leading,
            room,
            trailing,
        ));

        let c = &t.k.c;
        let fill = if t.dark() { c.layer_01 } else { c.bg_base };
        let mut boxed = col().key(part(&key, "box")).w_full().radius(RADIUS.xl).fill(fill);
        if !self.attachments.is_empty() {
            let mut chips = AttachmentChips::new(part(&key, "chips"), self.attachments);
            for hook in self.chips {
                chips = hook(chips);
            }
            boxed = boxed.child(col().w_full().px(CHIPS_PAD).pt(CHIPS_PAD).child(chips.build(t)));
        }
        let boxed = t.elevate(boxed.child(field).child(toolbar), Elevation::Raised);
        col().key(key).w_full().px(DOCK_INSET).pb(DOCK_INSET).child(boxed)
    }
}

#[cfg(test)]
mod tests;
