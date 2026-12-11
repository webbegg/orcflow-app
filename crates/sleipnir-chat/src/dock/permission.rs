//! PermissionDock: a tool asks before it acts, in the composer's place.
//!
//! Ported from opencode-rune's session-view `dock/permission.rs` (`description`, `decide`,
//! `face`) and `dock/mod.rs` (`button`, `face`; MIT, Copyright (c) 2026 Anomaly; see `NOTICE`),
//! with its session model cut: the dock takes plain data and callbacks, and which request is
//! shown, when it is answered and what happens to the composer are the app's. Its face sits in a
//! [`DockFrame`], the composer's own box, so the swap reads as the composer's face changing. Not
//! ported: the source's morph (the frame arrives by `motion::presence`), its several-requests
//! queue (the app shows one) and its auto-accept (the app never shows a dock for it).
//!
//! ```ignore
//! PermissionDock::new(format!("ask-{}", app.request_id), "bash")
//!     .message("Run `rm -rf build`")
//!     .args(Some("rm -rf build".to_owned()))
//!     .patterns(vec!["build/**".to_owned()])
//!     .claimed(app.claimed)
//!     .on_deny(|s: &mut App, _| s.reply(Reply::Deny))
//!     .on_always(|s: &mut App, _| s.reply(Reply::Always))
//!     .on_once(|s: &mut App, _| s.reply(Reply::Once))
//!     .build(t)
//! ```
//!
//! - **The face**: a warning mark and "Permission required", then, under the title's start, the
//!   *tool* in the code face, the *message* (the request, muted), the *arguments* (a code box,
//!   labelled "Arguments") and the *patterns* the tool asks for (a code box, one per line,
//!   labelled "Asks for"); then a row with **Allow once** (the primary), **Allow always** and
//!   **Deny** (both neutral), Deny at its trailing end. Parts the app has nothing for are not
//!   drawn.
//! - **Why Deny ends the row**: the dock takes the composer's place, and the composer's Send or
//!   Stop button sits at that same trailing end. A press aimed at Stop as the request arrives (or
//!   still on its way down) lands on whatever the dock has there, so that is Deny, the one answer
//!   that fails closed. The allows are away from it, and Allow once, the primary, is never the
//!   answer at the corner a stray press reaches.
//! - **One answer per build**: a build makes one latch that the three presses and Escape share:
//!   the first of them sets it and runs its callback, and every other press or key of the same
//!   build does nothing, so two clicks queued in one frame (Allow once then Deny, or a double
//!   click) answer once, whatever the app has done in between. The next build, the app's next
//!   frame, has a latch of its own.
//! - **After an answer**: focus goes back to the dock's face (before the app's callback runs, so
//!   the app may move it elsewhere), whichever answer and however it came (a press, Enter or
//!   Escape): focus never rests on an answer once it is answered, so an Enter that follows,
//!   as the app shows the next request, allows nothing.
//! - **Caps**: the arguments and the patterns are unbounded strings from a tool, so what reaches
//!   the text shaper is cut first: the arguments through [`log::head`] (a byte cap, long lines
//!   broken, a `…` where it was cut), each pattern to one line of at most [`LINE_MAX`]
//!   characters and the list through the same byte cap, the tool and the message likewise.
//!   Each box scrolls past [`ARGS_MAX_H`] and [`PATTERNS_MAX_H`], so all that is cut is the
//!   unreasonable.
//! - **Claimed**: a press claims the request, and the app holds the claim from the press until
//!   it has the next request, or the server takes the reply
//!   ([`claimed`](PermissionDock::claimed)): the three buttons go off (dimmed, out of
//!   the Tab order, no callback) and a muted, shimmering "Waiting" takes the footer's start.
//!   [`decide`] is that rule as a pure function.
//! - **Keys**: Escape while focus is anywhere in the dock is Deny ([`key_decision`]), unless
//!   claimed. Focus goes to the dock's **face**, not to an answer, when the dock appears (the
//!   face asks for it as it mounts, through `Tx::focus_when_shown`): the dock replaces the
//!   composer, so the Enter or Space the user was typing there must not answer a request they
//!   have not read (a focused Allow once would approve it). From the face, Tab enters at Allow
//!   once and Tab and Shift+Tab walk the three buttons in reading order; Enter or Space presses the
//!   one focused. A dock that mounts claimed takes no focus. An app that moves focus away and
//!   wants it back (a claim the server refused) asks again with [`PermissionDock::focus`].
//! - **Accessibility**: [`DockFrame`] is the `dialog`, named "Permission required". Inside it a
//!   `group` is named by [`description`] (the tool, then the request), and its words are hidden
//!   from the tree so nothing is read twice; the arguments and patterns are read as they are.
//!   The buttons are named by their action. The footer's start is one polite live region that
//!   stays mounted and fills with "Waiting", so a reader hears the change, not an arrival.
//! - **Direction**: the face lays out from the line's start (the crate's `flow`), so under a
//!   right-to-left locale the mark begins the title at the right and Deny, the row's end, sits
//!   at the left ([`visual_order`]); the code reads left to right.
//! - **Reduce Motion**: the shimmer rests (rune holds its band over the middle of the label), and
//!   the frame's arrival is a crossfade in place. Nothing else moves.
//!
//! Keyed `<key>` (the dock) and `<key>-box` (the frame), `<key>-face` (the group), `-header`,
//! `-mark`, `-title`, `-tool`, `-message`, `-args` (`-args-label`, `-args-scroll`,
//! `-args-text`), `-patterns` (`-patterns-label`, `-patterns-scroll`, `-patterns-text`),
//! `-footer`, `-status` (the live region), `-waiting`, `-buttons`, `-deny`, `-always` and
//! `-once`. Stateless. Strings: `chat.dock.permission.*`.

use std::cell::Cell;
use std::rc::Rc;

use rune::{Direction, El, Key, KeyEvent, LiveRegion, Tx, col, icon, row, spacer};
use rune_kit::ButtonSkin;
use sleipnir_i18n::t;
use sleipnir_ui::elements::{Button, ButtonVariant};
use sleipnir_ui::feedback::ShimmerText;
use sleipnir_ui::foundations::{RADIUS, SPACE, TextRole, Theme, Tone};
use sleipnir_ui::icons;
use sleipnir_ui::scroller::{Bar, scroller};

use super::DockFrame;
use crate::card::log;
use crate::card::plain::{LINE_MAX, one_line_max};
use crate::{flow, rtl};

/// The warning mark's size, and the gap after it: the tool, the request and the boxes start
/// past both, under the title.
const MARK: f32 = 16.0;
const MARK_GAP: f32 = SPACE.sm;
/// The face's inset from the box's start and end, and from its top.
const FACE_PX: f32 = SPACE.md;
const FACE_PT: f32 = SPACE.md;
/// The gap between the header and what the tool asks, and between the parts of the ask.
const FACE_GAP: f32 = SPACE.md;
const ASK_GAP: f32 = SPACE.xs;
/// The gap between a box's label and the box.
const LABEL_GAP: f32 = SPACE.xs;
/// A code box's inset.
const CODE_PX: f32 = SPACE.sm;
const CODE_PY: f32 = SPACE.xs;
/// The arguments' box scrolls past this height, and the patterns' (about seven and six lines).
pub const ARGS_MAX_H: f32 = 112.0;
pub const PATTERNS_MAX_H: f32 = 96.0;
/// The footer's inset from the box's edges, and the gap between its buttons.
pub const FOOTER_PAD: f32 = SPACE.sm;
const BUTTONS_GAP: f32 = SPACE.sm;
/// The "Waiting" line's inset from the footer's start, so it sits under the body's words.
const STATUS_PL: f32 = SPACE.xs;

/// What the user answers a request with, declared in reading order (so `as usize` is the
/// answer's place in [`Decision::ALL`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    /// Allow it this once: the primary, first in reading order.
    Once,
    /// Allow it, and every like it from now on.
    Always,
    /// Refuse it: the button at the row's trailing end, where the composer's Stop was, and what
    /// Escape does.
    Deny,
}

impl Decision {
    /// In reading order, which is the Tab order: the allows first, Deny last, at the trailing end
    /// where a press aimed at the composer's Stop lands (a press aimed at Stop denies).
    pub const ALL: [Decision; 3] = [Decision::Once, Decision::Always, Decision::Deny];

    /// The part of the dock's key that is this answer's button: `<key>-deny`, `-always`, `-once`.
    pub const fn part(self) -> &'static str {
        match self {
            Decision::Deny => "deny",
            Decision::Always => "always",
            Decision::Once => "once",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Decision::Deny => t!("chat.dock.permission.deny"),
            Decision::Always => t!("chat.dock.permission.always"),
            Decision::Once => t!("chat.dock.permission.once"),
        }
    }

    fn variant(self) -> ButtonVariant {
        match self {
            Decision::Deny | Decision::Always => ButtonVariant::Neutral,
            Decision::Once => ButtonVariant::Submit,
        }
    }
}

/// What a press on `pressed` decides: itself, unless a press has claimed the request already
/// (`claimed`), when it does nothing.
pub const fn decide(claimed: bool, pressed: Decision) -> Option<Decision> {
    if claimed { None } else { Some(pressed) }
}

/// What a key in the dock decides: Escape is Deny (unless claimed); nothing else decides.
pub fn key_decision(key: &Key, claimed: bool) -> Option<Decision> {
    match key {
        Key::Escape => decide(claimed, Decision::Deny),
        _ => None,
    }
}

/// The answers as the row draws them, left to right, in a locale that runs right to left
/// (`rtl`) or not: the row lays out from the line's start, so it is mirrored whole and Deny
/// ends it at the left. The Tab order is the reading order either way ([`Decision::ALL`]).
pub fn visual_order(rtl: bool) -> [Decision; 3] {
    let mut all = Decision::ALL;
    if rtl {
        all.reverse();
    }
    all
}

/// What a reader hears of the request: the tool, then what it asks, each trimmed and the empty
/// ones left out ("bash. Run `rm -rf build`"). The source added what the tool does in
/// Desktop's words, which sleipnir has none of: the app puts them in `message`.
pub fn description(tool: &str, message: &str) -> String {
    [tool, message].into_iter().map(str::trim).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(". ")
}

/// What one build's handlers share: the latch that lets one answer through, and the key of the
/// face that focus goes back to after it.
#[derive(Clone)]
struct Gate {
    answered: Rc<Cell<bool>>,
    face: String,
}

impl Gate {
    fn new(face: String) -> Self {
        Self { answered: Rc::new(Cell::new(false)), face }
    }

    /// Runs `answer` unless this build has answered already: the latch is set first, then focus
    /// goes back to the face (so the app's callback may still move it), then the callback runs.
    /// Whether it ran.
    fn answer<S>(&self, s: &mut S, tx: &mut Tx, answer: &dyn Fn(&mut S, &mut Tx)) -> bool {
        if self.answered.replace(true) {
            return false;
        }
        tx.focus(self.face.clone(), false);
        answer(s, tx);
        true
    }
}

/// A hook that puts one callback on an element, over the app's state type it was given with.
type Apply = Rc<dyn Fn(El, &Gate) -> El>;

/// `PermissionDock::new("ask", "bash").message("Run `ls`").on_once(..).build(t)`.
pub struct PermissionDock {
    key: String,
    tool: String,
    message: String,
    args: Option<String>,
    patterns: Vec<String>,
    claimed: bool,
    /// The callbacks, each as its element's hook: a press on Deny, Allow always and Allow once,
    /// Escape on the face (Deny's too), and the focus the face takes as the dock mounts (set
    /// with any callback, which names the app's state type).
    presses: [Option<Apply>; 3],
    escape: Option<Apply>,
    focus: Option<Apply>,
}

impl PermissionDock {
    /// A dock keyed `key` for a request by the tool called `tool`.
    ///
    /// **Key a dock per request** (`format!("ask-{id}")`): a new request is then a new dock, which
    /// mounts with focus on its face, and nothing of the last answer (focus, the one-answer latch)
    /// carries over. An app that reuses one key for the next request must hold
    /// [`claimed`](Self::claimed) from the press until it has the next request, so the buttons
    /// are off in between; a dock shown under the same key without a claim takes focus back to
    /// its face as an answer fires, but does not ask for it as the request changes.
    pub fn new(key: impl Into<String>, tool: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            tool: tool.into(),
            message: String::new(),
            args: None,
            patterns: Vec::new(),
            claimed: false,
            presses: [None, None, None],
            escape: None,
            focus: None,
        }
    }

    /// Has the face ask for focus as it mounts, for an app whose state is `S`.
    fn focus_on_mount<S: 'static>(&mut self) {
        let at = Self::face_key(&self.key);
        self.focus = Some(Rc::new(move |face: El, _: &Gate| {
            let at = at.clone();
            face.on_mount(move |_: &mut S, tx: &mut Tx| tx.focus_when_shown(at.clone(), false))
        }));
    }

    /// The key of the face of the dock keyed `key`: what focus goes to as it appears.
    pub fn face_key(key: &str) -> String {
        format!("{key}-face")
    }

    /// Asks for focus on the face of the dock keyed `key`, once it shows: for an app that took
    /// focus away (a claim the server refused). The dock asks for it itself as it mounts.
    pub fn focus(tx: &mut Tx, key: &str) {
        tx.focus_when_shown(Self::face_key(key), false);
    }

    /// What the request is, as the tool says it ("Run `rm -rf build`"): muted, under the tool.
    pub fn message(mut self, message: impl Into<String>) -> Self {
        self.message = message.into();
        self
    }

    /// The tool's arguments, in a code box under the request (none when `None` or blank). Cut
    /// before they reach the text shaper (see the module doc).
    pub fn args(mut self, args: Option<String>) -> Self {
        self.args = args.filter(|a| !a.trim().is_empty());
        self
    }

    /// What the request asks for ("build/**"): a list under "Asks for", one pattern a line.
    pub fn patterns(mut self, patterns: Vec<String>) -> Self {
        self.patterns = patterns;
        self
    }

    /// A press has claimed the request and the app waits on the server: the three buttons are
    /// off and "Waiting" shows.
    pub fn claimed(mut self, claimed: bool) -> Self {
        self.claimed = claimed;
        self
    }

    /// Deny: its button, and Escape in the dock.
    pub fn on_deny<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        let f = Rc::new(f);
        let key = Rc::clone(&f);
        self.presses[Decision::Deny as usize] = Some(pressing(f));
        self.focus_on_mount::<S>();
        self.escape = Some(Rc::new(move |face: El, gate: &Gate| {
            let (f, gate) = (Rc::clone(&key), gate.clone());
            // Unclaimed, as the face is built only so: `key_decision` is the rule. An Escape is
            // always the dock's: its repeats, and one in a build that has answered, are taken
            // and do nothing, so none reaches the app's own Escape (a Stop, a close).
            face.on_key(move |s: &mut S, ev: &KeyEvent, tx: &mut Tx| match key_decision(&ev.key, false) {
                Some(_) => {
                    if !tx.key_repeat() {
                        gate.answer(s, tx, &*f);
                    }
                    true
                }
                None => false,
            })
        }));
        self
    }

    /// Allow always: its button.
    pub fn on_always<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.presses[Decision::Always as usize] = Some(pressing(Rc::new(f)));
        self.focus_on_mount::<S>();
        self
    }

    /// Allow once: its button.
    pub fn on_once<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.presses[Decision::Once as usize] = Some(pressing(Rc::new(f)));
        self.focus_on_mount::<S>();
        self
    }

    /// What a reader hears of the request: [`description`] of the tool and the message, each
    /// held to one line of at most [`LINE_MAX`] characters.
    pub fn said(&self) -> String {
        description(&one_line_max(&self.tool, LINE_MAX), &one_line_max(&self.message, LINE_MAX))
    }

    pub fn build(self, t: Theme) -> El {
        self.build_in(t, rtl())
    }

    /// [`build`](Self::build) for a locale that runs right to left (`rtl`) or not.
    fn build_in(self, t: Theme, rtl: bool) -> El {
        let said = self.said();
        let Self { key, tool, message, args, patterns, claimed, presses, escape, focus } = self;
        let part = |name: &str| format!("{key}-{name}");
        let title = t!("chat.dock.permission.title");
        let gate = Gate::new(part("face"));

        let mark = icon(&icons::WARNING, MARK).key(part("mark")).color(t.tone(Tone::Warning).icon).a11y_hidden();
        let header = row()
            .key(part("header"))
            .w_full()
            .gap(MARK_GAP)
            .center_y()
            .child(mark)
            .child(t.typeset(TextRole::Strong, title).key(part("title")).shrink().min_w(0.0).a11y_hidden());

        // What the tool asks, under the title's start.
        let mut ask = col().key(part("ask")).w_full().gap(ASK_GAP).pl(MARK + MARK_GAP);
        let tool = one_line_max(&tool, LINE_MAX);
        if !tool.is_empty() {
            ask = ask.child(t.typeset(TextRole::Code, tool).key(part("tool")).dir(Direction::Ltr).color(t.text()).wrap_anywhere().a11y_hidden());
        }
        if !message.trim().is_empty() {
            ask = ask.child(t.typeset(TextRole::Row, log::head(&message).into_owned()).key(part("message")).color(t.muted()).wrap().a11y_hidden());
        }
        if let Some(args) = args {
            ask = ask.child(code_box(t, &part("args"), t!("chat.dock.permission.args"), log::head(&args).into_owned(), ARGS_MAX_H));
        }
        let lines: Vec<String> = patterns.iter().map(|p| one_line_max(p, LINE_MAX)).filter(|p| !p.is_empty()).collect();
        if !lines.is_empty() {
            let words = log::head(&lines.join("\n")).into_owned();
            ask = ask.child(code_box(t, &part("patterns"), t!("chat.dock.permission.patterns"), words, PATTERNS_MAX_H));
        }

        // The footer: the claim's line at its start, the answers at its end.
        let waiting = claimed.then(|| ShimmerText::new(part("waiting"), t!("chat.dock.permission.waiting")).build(t));
        let status = row()
            .key(part("status"))
            .role("status")
            .live_region(LiveRegion::Polite)
            .h(t.metrics().control_h)
            .pl(STATUS_PL)
            .center_y()
            .shrink()
            .min_w(0.0)
            .children(waiting);
        let mut buttons = row().key(part("buttons")).gap(BUTTONS_GAP).center_y();
        for (i, decision) in Decision::ALL.into_iter().enumerate() {
            buttons = buttons.child(answer(t, part(decision.part()), decision, claimed, presses[i].as_ref().map(|hook| (hook, &gate))));
        }
        let footer = row().key(part("footer")).w_full().padding(FOOTER_PAD).center_y().child(status).child(spacer()).child(buttons);

        let mut face = col()
            .key(part("face"))
            .role("group")
            .label(said)
            .dir(flow(rtl))
            .w_full()
            .child(col().w_full().px(FACE_PX).pt(FACE_PT).gap(FACE_GAP).child(header).child(ask))
            .child(footer);
        // A dock that waits has nothing to answer: no Escape, no focus.
        if !claimed {
            face = face.focusable(true).tab_index(-1).no_focus_ring();
            for hook in escape.iter().chain(focus.iter()) {
                face = hook(face, &gate);
            }
        }
        DockFrame::new(key, title).child(face).build(t)
    }
}

/// The hook that runs `f` when its element is pressed, if its build has not answered yet.
fn pressing<S: 'static>(f: Rc<impl Fn(&mut S, &mut Tx) + 'static>) -> Apply {
    Rc::new(move |button: El, gate: &Gate| {
        let (f, gate) = (Rc::clone(&f), gate.clone());
        button.on_press(move |s: &mut S, tx: &mut Tx| {
            gate.answer(s, tx, &*f);
        })
    })
}

/// One answer's button: live with its callback (and the build's gate), or, while claimed,
/// dimmed and off.
fn answer(t: Theme, key: String, decision: Decision, claimed: bool, on_press: Option<(&Apply, &Gate)>) -> El {
    let button = Button::new(decision.label()).variant(decision.variant()).build(t.k).key(key);
    if claimed {
        let dim = ButtonSkin::for_variant(t.k, decision.variant()).disabled_opacity;
        return t.k.disabled_dim_alpha(button, true, dim).disabled(true);
    }
    // Return presses the focused answer, as Space does (rune sends Return to the window's default button).
    let button = button.press_on_return();
    match on_press {
        Some((hook, gate)) => hook(button, gate),
        None => button,
    }
}

/// A labelled code box: `words` in the code face on the neutral fill, scrolling past `max_h`.
/// Keyed `<key>` (the box), `<key>-label`, `<key>-scroll` and `<key>-text`.
fn code_box(t: Theme, key: &str, label: &str, words: String, max_h: f32) -> El {
    let part = |name: &str| format!("{key}-{name}");
    let words = t.typeset(TextRole::Code, words).key(part("text")).dir(Direction::Ltr).color(t.text()).wrap_anywhere().selectable(true);
    let viewport = col().w_full().max_h(max_h).shrink().min_h(0.0).focusable(true).tab_index(-1).no_focus_ring();
    let scroll = scroller(part("scroll")).bar(Bar::ScrollView).build::<()>(t.p, viewport, col().w_full().px(CODE_PX).py(CODE_PY).child(words));
    let boxed = col().w_full().radius(RADIUS.md).fill(t.tone(Tone::Neutral).bg).clip_rounded(RADIUS.md).child(scroll);
    col().key(key.to_owned()).w_full().gap(LABEL_GAP).child(t.typeset(TextRole::Group, label).key(part("label")).color(t.muted())).child(boxed)
}

#[cfg(test)]
mod tests;
