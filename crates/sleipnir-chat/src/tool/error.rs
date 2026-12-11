//! ToolError: a failed call's card.
//!
//! Ported from opencode-rune's session-view `tools/error.rs` (`card_with`, `summary`; MIT,
//! Copyright (c) 2026 Anomaly; see `NOTICE`) and `tools/codemode.rs` (the repeat badge), with
//! its session model cut: the card takes the tool's name, its subject and the error's text.
//!
//! ```ignore
//! ToolError::new("read-3", "Read")
//!     .subject("src/main.rs")
//!     .error(&failure)                       // "Error: ENOENT: no such file…"
//!     .open(app.open.contains("read-3"))
//!     .copied(app.copied)
//!     .on_toggle(|s: &mut App, open, _| s.set_open("read-3", open))
//!     .on_copy(|s: &mut App, tx| s.show_copied(tx))   // the error is on the clipboard already
//!     .build(t)
//! ```
//!
//! - **Shut**: a 24 pt trigger ([`ERROR_H`](super::ERROR_H)): the warning mark, the tool's
//!   name muted, its subject bright and fading where the row runs out, the error's first line
//!   ([`gist`]) in the danger ink, an optional `×N` [`RepeatBadge`], and the arrow, always shown.
//! - **Open**: the error, in the danger ink and selectable, [`BODY_INSET`](super::BODY_INSET)
//!   in from the start, and Copy (`feedback::CopiedTick`, "Copy error"; shown on hover or focus)
//!   at the line's end. The gist leaves the trigger: it is the error's first line now. The
//!   error is shown [`clean`](clean_error)ed: a leading "Error:" and the edges dropped. It stands
//!   in a scroll at most [`CONSOLE_MAX_H`] tall, as a console's output does, and a long one shows
//!   its tail ([`log::tail`]: within a line, a byte and a line-length cap) under a faint line that
//!   says how many earlier lines are not shown (`chat.card.cut.*`): a megabyte of stack trace
//!   never reaches the text shaper, or makes a tall row.
//! - **Cap**: the subject and the gist are one line of at most [`LINE_MAX`] characters (cut on a
//!   character with a `…`), in the row and in the trigger's name.
//! - **Copy** puts the whole cleaned error on the clipboard (not just the tail that shows), then
//!   calls [`on_copy`](ToolError::on_copy), where the app sets [`copied`](ToolError::copied) and
//!   clears it after about a second and a half (`feedback::copied::SHOW_SECS`). With no callback
//!   Copy still copies. The card puts the text on the clipboard itself (as
//!   [`CodeBlock`](sleipnir_ui::content::CodeBlock) does; the turn's tail,
//!   [`TurnTail`](crate::turn::TurnTail), leaves it to the app) and the callback only tells the
//!   app. It copies from the error the card was given, when pressed, not on every build.
//! - **Accessibility**: the trigger is one `button` named "Failed: Read src/main.rs" (the word, the name, the subject), reading
//!   expanded or collapsed and described by the gist; its words are hidden from the tree. Copy
//!   is a `button` named Copy error, then Copied. A card with no `on_toggle` is a still row (a
//!   `group`): no arrow, no body.
//! - **Direction and Reduce Motion**: as [`ToolCall`](super::ToolCall): the arrow ends the line
//!   at the left in a right-to-left locale, the body hangs from the right; the reveal of Copy
//!   lands at once under [`reduced_motion`](ToolError::reduced_motion).
//!
//! Keyed `<key>`; parts `<key>-trigger`, `<key>-words`, `<key>-mark`, `<key>-name`,
//! `<key>-subject`, `<key>-gist`, `<key>-repeat`, `<key>-arrow`, `<key>-body`, `<key>-scroll`
//! (the capped viewport), `<key>-cut` (the cut line), `<key>-error` and `<key>-copy`. Stateless: `open` and `copied` are the app's. Cut from opencode: the
//! subject moved into the body when the row cuts it, the "Failed" tag (the name says it), the
//! gist's capitalisation and tool-name trimming, per-tool names and subjects, and its plugin
//! row actions.

use std::borrow::Cow;
use std::rc::Rc;

use rune::{Direction, El, Tx, TxHandler, col, icon, row, text};
use sleipnir_i18n::t;
use sleipnir_ui::elements::DisclosureArrow;
use sleipnir_ui::feedback::CopiedTick;
use sleipnir_ui::focus::FocusExt;
use sleipnir_ui::foundations::{RADIUS, SPACE, TextRole, Theme, Tone, motion};
use sleipnir_ui::icons;
use sleipnir_ui::scroller::{Bar, scroller};
use sleipnir_ui::style::hover_reveal;

use super::{BODY_TOP, ERROR_H, RepeatBadge, WORDS_GAP, inset};
use crate::card::plain::{LINE_MAX, ellipsize, one_line_max};
use crate::card::{CONSOLE_MAX_H, log};
use crate::{flow, rtl};

/// The warning mark's size.
const MARK: f32 = SPACE.lg;
/// The arrow's size: smaller than a call's, and in the faint ink.
const ARROW: f32 = 14.0;
/// The line of the open error's text.
const ERROR_LINE: f32 = 20.0;
/// Between the cut line and the error.
const CUT_GAP: f32 = SPACE.xs;
/// What a leading error carries that the card does not repeat.
const PREFIX: &str = "Error:";

/// What pressing the trigger does, given whether the card is open now.
type OnToggle = Box<dyn FnOnce(El, bool) -> El>;
/// Wires Copy to the app's callback; gets the error the card was given, of which a press puts
/// the [cleaned](clean_error) text on the clipboard.
type OnCopy = Box<dyn FnOnce(CopiedTick, Rc<String>) -> CopiedTick>;

/// The error as the card shows it and copies it: a leading "Error:" dropped, and the blank
/// edges. Lines inside it stay as they are (a stack trace keeps its indent).
pub fn clean_error(raw: &str) -> &str {
    let raw = raw.trim();
    raw.strip_prefix(PREFIX).unwrap_or(raw).trim()
}

/// The first line of `cleaned` that has words, trimmed: what the shut trigger says. Empty when
/// there are none.
pub fn gist(cleaned: &str) -> &str {
    cleaned.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or("")
}

/// `ToolError::new("read-3", "Read").error(text).build(t)`.
pub struct ToolError {
    key: String,
    name: String,
    subject: Option<String>,
    error: String,
    repeat: u32,
    open: bool,
    copied: bool,
    on_toggle: Option<OnToggle>,
    on_copy: Option<OnCopy>,
    reduced: bool,
}

impl ToolError {
    /// A card keyed `key` for a failed call of the tool `name` ("Read").
    pub fn new(key: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            name: name.into(),
            subject: None,
            error: String::new(),
            repeat: 0,
            open: false,
            copied: false,
            on_toggle: None,
            on_copy: None,
            reduced: false,
        }
    }

    /// What the call worked on, shown bright after the name, on one line: its lines are joined
    /// and its runs of whitespace are one space each (`grep "a  b"` reads `grep "a b"`, in the
    /// row and in the button's name), and it keeps at most [`LINE_MAX`] characters, the cut
    /// marked by a `…`.
    pub fn subject(mut self, subject: impl Into<String>) -> Self {
        self.subject = Some(subject.into());
        self
    }

    /// The error's text, as the tool returned it.
    pub fn error(mut self, error: impl Into<String>) -> Self {
        self.error = error.into();
        self
    }

    /// The call failed `n` times in a row: a `×N` badge when `n` is over one.
    pub fn repeat(mut self, n: u32) -> Self {
        self.repeat = n;
        self
    }

    /// Whether the app holds this card open: the whole error shows.
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// Whether Copy shows its check now: the app sets it when the copy happens and clears it
    /// after about [`SHOW_SECS`](sleipnir_ui::feedback::copied::SHOW_SECS).
    pub fn copied(mut self, copied: bool) -> Self {
        self.copied = copied;
        self
    }

    /// Lets the card open, and what pressing its trigger (or Enter or Space on it) does: `f`
    /// gets the state the card should take (`open`), which the app holds and passes back with
    /// [`open`](Self::open). Without it the card has nothing to open.
    pub fn on_toggle<S: 'static>(mut self, f: impl Fn(&mut S, bool, &mut Tx) + 'static) -> Self {
        self.on_toggle = Some(Box::new(move |trigger, open| trigger.on_press(move |s: &mut S, tx: &mut Tx| f(s, !open, tx))));
        self
    }

    /// Copy was pressed: the error is on the clipboard already; set [`copied`](Self::copied) here.
    pub fn on_copy<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.on_copy = Some(Box::new(move |tick, text| {
            tick.on_copy(move |s: &mut S, tx: &mut Tx| {
                tx.copy(clean_error(&text));
                f(s, tx);
            })
        }));
        self
    }

    /// Under Reduce Motion Copy shows and hides at once instead of fading: a view passes
    /// `cx.is_reduced_motion()`.
    pub fn reduced_motion(mut self, reduced: bool) -> Self {
        self.reduced = reduced;
        self
    }

    pub fn build(self, t: Theme) -> El {
        self.build_in(t, rtl())
    }

    /// [`build`](Self::build) for a locale that runs right to left (`rtl`) or not.
    fn build_in(self, t: Theme, rtl: bool) -> El {
        let Self { key, name, subject, error, repeat, open, copied, on_toggle, on_copy, reduced } = self;
        let part = |name: &str| format!("{key}-{name}");
        // A card with nothing to open stays shut, whatever the app holds.
        let opens = open && on_toggle.is_some();
        let reveal = if reduced { motion::INSTANT } else { motion::HOVER_REVEAL };
        let font = t.font(TextRole::Row);
        let danger = t.tone(Tone::Danger);
        let failed = t!("chat.tool.failed");
        let error = Rc::new(error);
        let cleaned = clean_error(&error);
        let first: Cow<str> = match gist(cleaned) {
            "" => Cow::Borrowed(failed),
            line => ellipsize(line, LINE_MAX),
        };
        let subject = subject.map(|s| one_line_max(&s, LINE_MAX)).filter(|s| !s.is_empty());
        let label = match &subject {
            Some(subject) => format!("{failed}: {name} {subject}"),
            None => format!("{failed}: {name}"),
        };

        let mut words = row()
            .key(part("words"))
            .gap(WORDS_GAP)
            .center_y()
            .shrink()
            .min_w(0.0)
            .child(icon(&icons::WARNING, MARK).key(part("mark")).color(danger.icon).a11y_hidden())
            .child(text(name).key(part("name")).font(font).color(t.muted()).a11y_hidden());
        if let Some(subject) = subject {
            let face = t.tabular(font);
            words = words.child(
                text(subject).key(part("subject")).dir(Direction::Auto).font(face).color(t.text()).truncate_fade().shrink().min_w(0.0).a11y_hidden(),
            );
        }
        if !opens {
            words = words.child(
                text(&*first).key(part("gist")).dir(Direction::Auto).font(font).color(danger.fg).truncate_fade().shrink().min_w(0.0).a11y_hidden(),
            );
        }
        if repeat > 1 {
            words = words.child(RepeatBadge::new(part("repeat"), repeat).build(t));
        }

        let trigger =
            row().key(part("trigger")).w_full().h(ERROR_H).gap(WORDS_GAP).center_y().radius(RADIUS.sm).label(label).description(&*first).child(words);
        let trigger = match on_toggle {
            Some(on_toggle) => {
                let arrow = DisclosureArrow::new(open).size(ARROW).color(t.faint()).build(t).key(part("arrow"));
                let trigger = trigger.role("button").expanded(open).focusable(true).press_on_return().focus_default(t.p).child(arrow);
                on_toggle(trigger, open)
            }
            None => trigger.role("group"),
        };

        let body = opens.then(|| {
            let shown = if cleaned.is_empty() { failed } else { cleaned };
            // Only the tail of a long error is drawn, in a scroll capped as a console's is.
            let tail = log::tail(shown);
            let message = text(tail.text.into_owned()).key(part("error")).font(font.lh(ERROR_LINE)).color(danger.fg).wrap_anywhere().selectable(true);
            let cut = log::cut_text(tail.cut).map(|line| t.typeset(TextRole::Meta, line).key(part("cut")).color(t.faint()));
            let viewport = col().w_full().max_h(CONSOLE_MAX_H).shrink().min_h(0.0).focusable(true).tab_index(-1).no_focus_ring();
            let words = col().w_full().gap(CUT_GAP).children(cut).child(message);
            let scroll = scroller(part("scroll")).bar(Bar::ScrollView).build::<()>(t.p, viewport, words);
            let tick = CopiedTick::new(part("copy"), copied).labels(t!("chat.tool.copy_error"), t!("chat.tool.copied"));
            // Copy has the whole error, from the one the card holds, when it is pressed.
            let copy = match on_copy {
                Some(wire) => wire(tick, Rc::clone(&error)).build(t),
                None => {
                    let text = Rc::clone(&error);
                    tick.build(t).on_press(TxHandler::any(move |tx| tx.copy(clean_error(&text))))
                }
            };
            let line = row()
                .key(part("body"))
                .w_full()
                .pt(BODY_TOP)
                .gap(SPACE.sm)
                .child(col().grow(1.0).shrink().min_w(0.0).child(scroll))
                .child(hover_reveal(copy).self_start());
            inset(line)
        });
        // The group is the whole card: Copy shows while the pointer or focus is in it.
        col().key(key).w_full().dir(flow(rtl)).hover_group().hover_motion(reveal, reveal).child(trigger).children(body)
    }
}

#[cfg(test)]
mod tests;
