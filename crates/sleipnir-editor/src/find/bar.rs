//! [`FindBar`]: the bar that finds text in what is shown, floating at its top trailing corner.
//!
//! Ported from opencode-rune's `opencode-code-view/src/find_bar.rs` (MIT, see `NOTICE`), which
//! is Pierre's `FileSearchBar`: a 32 pt panel with a hairline border and a floating shadow, a
//! magnifier, a 160 pt text field, the count in tabular digits, Previous and Next, Close. Not
//! ported: the session model (a `target` string handing the app back which view's bar this is,
//! function-pointer callbacks, `Pal`); here the app holds a [`Find`](super::Find) and a
//! `TextEdit`, the bar takes plain data and closures, and the field is rune-kit's `TextInput`
//! on our tokens (a plain one, as [`SearchField`](sleipnir_ui::forms::SearchField) builds its own).
//!
//! ```ignore
//! // The searched view and its bar, in one column so the bar floats over the view's corner.
//! let bar = FindBar::new("find", &s.query)
//!     .found(&s.find)
//!     .on_edit(|s: &mut App| &mut s.query)
//!     .on_step(|s: &mut App, forward, tx| s.step_find(forward, tx))
//!     .on_close(|s: &mut App, tx| s.close_find(tx))
//!     .build(t);
//! col().child(view).child(bar)
//! ```
//!
//! - **Placement**: the bar is pinned `top` points down (4 unless set, under a sticky header's
//!   height, say) and 8 in from the trailing edge of the element it is a child of, so it floats
//!   over the searched view; under right-to-left that is the left. Its parts run in the
//!   direction of the locale and mirror with it. Code itself is never mirrored.
//! - **The query** is the app's `TextEdit` (`on_edit` says where it lives). The app searches
//!   when it changes (`on_change` runs after each edit, in the keystroke's own frame) and tells
//!   the bar what it found with [`found`](FindBar::found) or [`counts`](FindBar::counts): "3 of
//!   12" in tabular digits, "3 of 10000+" when the search was capped, "No results" when a
//!   query finds nothing, and nothing while the query is empty.
//! - **Keys** ([`route`](super::route)): Enter is the next match and Shift+Enter the previous
//!   (held, each repeat steps), Escape closes (held, once) from the field and from any button
//!   in the bar; an input method's composition never reaches them. Previous and Next are off
//!   with nothing found.
//! - **Focus**: the field takes focus as the bar mounts (when it has a callback to run, so a
//!   still of it, as the gallery draws its states, takes none); [`FindBar::focus`] asks for it
//!   again, for Cmd+F pressed while the bar is open (select the text too: `TextEdit::select_all`).
//!   Giving focus back is the app's: Escape and Close run `on_close`, the app drops the bar and
//!   focuses what it searched (the code view's own stop), so the reader's place is not lost.
//! - **Accessibility**: a group named "Find in file" holding the field ("Find"), the count (a
//!   polite live region) and three buttons named "Previous match", "Next match" and "Close
//!   find".
//!
//! Keyed `<key>`; its parts `<key>-icon`, `<key>-field`, `<key>-count` (its text
//! `<key>-count-text`), `<key>-steps`, `<key>-previous`, `<key>-next` and `<key>-close`.

use std::any::Any;
use std::cell::RefCell;
use std::rc::Rc;

use rune::{Direction, El, KeyEvent, LiveRegion, TextEdit, Tx, el, icon, row, text};
use rune_kit::{Acts, ControlSize, IconButton, IconButtonVariant, TextInput};
use sleipnir_i18n::t;
use sleipnir_ui::foundations::{Elevation, METRICS, RADIUS, SPACE, TextRole, Theme};
use sleipnir_ui::motion::presence;

use super::keys::{Route, route};
use super::model::Find;
use super::{flow, rtl};

/// The bar's height, border included.
pub const BAR_H: f32 = 32.0;
/// The field's width.
pub const FIELD_W: f32 = 160.0;
/// The bar's border, and its corners.
const BORDER: f32 = 1.0;
const BAR_RADIUS: f32 = RADIUS.md;
/// How far down its parent's top edge the bar sits unless `top` says: the room a scroll bar's
/// end and a first row's margin leave.
const TOP: f32 = SPACE.xs;
/// How far in from its parent's trailing edge: clear of a scroll bar.
const EDGE: f32 = SPACE.sm;
/// Inside the border, before the magnifier and after the last button.
const PAD: f32 = SPACE.sm;
/// Between the magnifier, the field, the count and the buttons.
const GAP: f32 = SPACE.sm;
/// The count's least width: "No results" and "10 of 12" fit, so the buttons stay put while the
/// reader steps through ten matches or fewer.
const COUNT_W: f32 = 80.0;

/// The words of the count: "3 of 12", "3 of 10000+", "No results", or none while nothing is
/// searched for (`searching` false). `active` is the index of the lit match.
pub fn count_label(searching: bool, active: Option<usize>, total: usize, capped: bool) -> Option<String> {
    if !searching {
        return None;
    }
    if total == 0 {
        return Some(t!("editor.find.none").to_owned());
    }
    let active = active.map_or(1, |i| i.min(total - 1) + 1);
    Some(if capped {
        t!("editor.find.count_capped", active = active, total = total)
    } else {
        t!("editor.find.count", active = active, total = total)
    })
}

/// What the app's callbacks are, once one is set: the field's and the bar's keys read them
/// when a key arrives, so they are the ones the app gave however the setters were ordered.
struct Calls<S> {
    step: Option<StepFn<S>>,
    close: Option<CloseFn<S>>,
}

type StepFn<S> = Rc<dyn Fn(&mut S, bool, &mut Tx)>;
type CloseFn<S> = Rc<dyn Fn(&mut S, &mut Tx)>;

impl<S> Default for Calls<S> {
    fn default() -> Self {
        Self { step: None, close: None }
    }
}

/// What the bar does with `ev`: [`route`], through the app's callbacks. `steps`: Enter is the
/// field's (on a button it presses that button). Whether the key was taken.
fn handle<S: 'static>(calls: &RefCell<Calls<S>>, s: &mut S, ev: &KeyEvent, tx: &mut Tx, steps: bool) -> bool {
    let (step, close) = {
        let c = calls.borrow();
        (c.step.clone(), c.close.clone())
    };
    match route(ev, tx.key_repeat()) {
        Route::Pass => false,
        Route::Step(forward) => match step {
            Some(f) if steps => {
                f(s, forward, tx);
                true
            }
            _ => false,
        },
        Route::Close => match close {
            Some(f) => {
                f(s, tx);
                true
            }
            None => false,
        },
        Route::Take => close.is_some(),
    }
}

/// What the bar does to a part before it builds: the setters are generic over the app's state,
/// so they are kept as closures until then.
type FieldHook = Box<dyn FnOnce(TextInput) -> TextInput>;
type BarHook = Box<dyn FnOnce(El, &str) -> El>;

/// `FindBar::new("find", &s.query).found(&s.find).on_edit(..).on_step(..).on_close(..).build(t)`.
pub struct FindBar {
    key: String,
    edit: TextEdit,
    top: f32,
    count: (Option<usize>, usize, bool),
    field: Vec<FieldHook>,
    bar: Vec<BarHook>,
    calls: Option<Rc<dyn Any>>,
    previous: Acts,
    next: Acts,
    close: Acts,
}

impl FindBar {
    /// A bar keyed `key` over the query in `edit`, with nothing found yet.
    pub fn new(key: impl Into<String>, edit: &TextEdit) -> Self {
        Self {
            key: key.into(),
            edit: edit.clone(),
            top: TOP,
            count: (None, 0, false),
            field: Vec::new(),
            bar: Vec::new(),
            calls: None,
            previous: Acts::new(),
            next: Acts::new(),
            close: Acts::new(),
        }
    }

    /// How far down its parent's top edge the bar floats (4 unless set).
    pub fn top(mut self, top: f32) -> Self {
        self.top = top;
        self
    }

    /// What the query found: the count the bar shows, and whether Previous and Next work.
    pub fn found(self, find: &Find) -> Self {
        self.counts(find.active(), find.total(), find.capped())
    }

    /// [`found`](Self::found) from the numbers: `total` matches, the lit one at index `active`,
    /// the search `capped` when there are more than `total`.
    pub fn counts(mut self, active: Option<usize>, total: usize, capped: bool) -> Self {
        self.count = (active, total, capped);
        self
    }

    /// Where the query's text lives in the app's state: typing, the caret and the selection
    /// edit it.
    pub fn on_edit<S: 'static>(mut self, f: impl for<'a> Fn(&'a mut S) -> &'a mut TextEdit + 'static) -> Self {
        self.field.push(Box::new(move |i| i.on_edit(f)));
        self
    }

    /// After each edit of the query: search the text again (`Find::set_query`) and show the
    /// match it lands on.
    pub fn on_change<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.field.push(Box::new(move |i| i.on_change(f)));
        self
    }

    /// Previous or Next pressed, or Enter or Shift+Enter in the field (each repeat of a held
    /// one): `forward` says which way. Never run with nothing found by a button; the app's
    /// callback decides what Enter does with no matches.
    pub fn on_step<S: 'static>(mut self, f: impl Fn(&mut S, bool, &mut Tx) + 'static) -> Self {
        let f = Rc::new(f);
        let (back, forward) = (f.clone(), f.clone());
        self.previous.press_tx(move |s: &mut S, tx: &mut Tx| back(s, false, tx));
        self.next.press_tx(move |s: &mut S, tx: &mut Tx| forward(s, true, tx));
        self.calls::<S>().borrow_mut().step = Some(f);
        self
    }

    /// Close pressed, or Escape (from the field or any button in the bar; held, once): drop the
    /// bar, and give focus back to what was searched.
    pub fn on_close<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        let f = Rc::new(f);
        let press = f.clone();
        self.close.press_tx(move |s: &mut S, tx: &mut Tx| press(s, tx));
        let calls = self.calls::<S>();
        calls.borrow_mut().close = Some(f);
        self.bar.push(Box::new(move |bar, _| bar.on_key(move |s: &mut S, ev: &KeyEvent, tx: &mut Tx| handle(&calls, s, ev, tx, false))));
        self
    }

    /// Asks for focus on the field of the bar keyed `key`, once it shows: Cmd+F pressed with the
    /// bar open. The bar asks for it itself as it mounts.
    pub fn focus(tx: &mut Tx, key: &str) {
        tx.focus_when_shown(field_key(key), false);
    }

    /// The callbacks every key reads, made by the first setter that needs them (which also has
    /// the field's keys read them and the bar ask for focus as it mounts).
    fn calls<S: 'static>(&mut self) -> Rc<RefCell<Calls<S>>> {
        if let Some(any) = self.calls.clone() {
            match any.downcast::<RefCell<Calls<S>>>() {
                Ok(calls) => return calls,
                Err(_) => debug_assert!(false, "a find bar's callbacks take one state type"),
            }
        }
        let calls: Rc<RefCell<Calls<S>>> = Rc::default();
        self.calls = Some(calls.clone());
        let keys = calls.clone();
        self.field.push(Box::new(move |i| i.on_key(move |s: &mut S, ev: &KeyEvent, tx: &mut Tx| handle(&keys, s, ev, tx, true))));
        self.bar.push(Box::new(|bar, field| {
            let field = field.to_owned();
            bar.on_mount(move |_: &mut S, tx: &mut Tx| tx.focus_when_shown(field.clone(), false))
        }));
        calls
    }

    pub fn build(self, t: Theme) -> El {
        self.build_in(t, rtl())
    }

    /// [`build`](Self::build) for a locale that runs right to left (`rtl`) or not.
    pub(crate) fn build_in(self, t: Theme, rtl: bool) -> El {
        let Self { key, edit, top, count, field, bar, previous, next, close, .. } = self;
        let part = |name: &str| format!("{key}-{name}");
        let c = &t.k.c;
        let (active, total, capped) = count;

        let glass = el().key(part("icon")).a11y_hidden().child(icon(t.k.glyph.search, METRICS.icon).color(c.icon_muted));
        let label = t!("editor.find.field");
        let mut input = TextInput::new(&edit)
            .plain()
            .width(Some(FIELD_W))
            .height(BAR_H - 2.0 * BORDER)
            .spellcheck(false)
            .dir(Direction::Auto)
            .placeholder(label)
            .label(label);
        for hook in field {
            input = hook(input);
        }
        let field_el = input.build(t.k).key(part("field"));

        let words = count_label(!edit.text.is_empty(), active, total, capped);
        let digits = t.tabular(t.font(TextRole::Meta));
        let mut slot = row().key(part("count")).min_w(COUNT_W).justify_end().center_y().live_region(LiveRegion::Polite);
        if let Some(words) = words {
            slot = slot.child(text(words).key(part("count-text")).font(digits).color(t.faint()));
        }

        let any = total > 0;
        let steps = row()
            .key(part("steps"))
            .child(button(t, part("previous"), t.k.glyph.chevron_up, t!("editor.find.previous"), previous, any))
            .child(button(t, part("next"), t.k.glyph.chevron_down, t!("editor.find.next"), next, any));
        let close = button(t, part("close"), t.k.glyph.close, t!("editor.find.close"), close, true);

        let fill = if t.dark() { c.layer_01 } else { c.bg_base };
        // The trailing corner: the right in a left-to-right locale, the left in the other.
        let (left, right) = if rtl { (Some(EDGE), None) } else { (None, Some(EDGE)) };
        let mut root = row()
            .key(key.clone())
            .role("group")
            .label(t!("editor.find.label"))
            .dir(flow(rtl))
            .pin(left, Some(top), right, None)
            .h(BAR_H)
            .px(PAD)
            .gap(GAP)
            .center_y()
            .radius(BAR_RADIUS)
            .fill(fill)
            .border(BORDER, t.border())
            .transition(presence::soft())
            .child(glass)
            .child(field_el)
            .child(slot)
            .child(steps)
            .child(close);
        let field_key = field_key(&key);
        for hook in bar {
            root = hook(root, &field_key);
        }
        t.elevate(root, Elevation::Floating)
    }
}

/// The key of the field of the bar keyed `key`.
fn field_key(key: &str) -> String {
    format!("{key}-field")
}

/// A ghost icon button named `name`, pressed through `acts` while `enabled`.
fn button(t: Theme, key: String, glyph: &'static rune::Icon, name: &'static str, acts: Acts, enabled: bool) -> El {
    let b = IconButton::new(glyph)
        .variant(IconButtonVariant::Ghost)
        .control_size(ControlSize::Regular)
        .label(name)
        .help(name)
        .disabled(!enabled)
        .build(t.k)
        .key(key)
        .press_on_return();
    acts.apply(b, enabled)
}

#[cfg(test)]
mod tests;
