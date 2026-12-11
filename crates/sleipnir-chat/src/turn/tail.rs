//! TurnTail: a turn's status while it runs, Copy once it is done.
//!
//! A row under a turn that says what the turn is doing, and seals in place as its footer. Ported
//! from opencode-rune's session-view `timeline/tail.rs` (MIT, Copyright (c) 2026 Anomaly; see
//! `NOTICE`), with its transcript, fades and host cut: the tail takes the turn's state as a
//! [`Tail`] and the app's callback for Copy.
//!
//! ```ignore
//! // Running: the status word (the app's own, or Working / Thinking) and its elapsed time.
//! TurnTail::new("turn-3-tail").state(Tail::thinking().elapsed(&s.clock)).build(t)
//! // Done: Copy, and the meta that shows on hover or focus.
//! TurnTail::new("turn-3-tail")
//!     .state(Tail::done().meta("Model · 1s"))
//!     .copied(s.copied)
//!     .on_copy(|s: &mut App, tx| { tx.copy(s.reply.clone()); s.copied = true; })
//!     .build(t)
//! ```
//!
//! - **Running**: a [`Drum`] status word (Working unless the app says another; [`Tail::thinking`]
//!   is Thinking), so a change rises into place, and, when the app gives its clock, a
//!   [`LiveTimer`] beside it that ticks without a rebuild.
//! - **Done**: Copy, and a faint meta line ("Model · 1s") that shows only while the pointer is
//!   over the tail or keyboard focus is in it; Copy never hides. Copy is the library's
//!   `CopiedTick`: while the app holds [`copied`](TurnTail::copied) it shows a check and reads
//!   "Copied". The app times that out (about a second and a half) and copies the text itself.
//! - **Interrupted**: says so, muted.
//! - **Accessibility**: the status row is one polite live region, mounted in every state, so
//!   assistive technology hears Working give way to what follows (the meta, or Interrupted)
//!   rather than a row appearing. Copy is a `button` named Copy or Copied; the word is named by
//!   itself and the timer reads as its time. The row around them is layout only.
//! - **Reduce Motion**: the drum's new word lands at once and the check's grow is shortened
//!   (Rune's rule for springs); the meta's fade, a tween Rune leaves be, lands at once when the
//!   view says [`reduced_motion`](TurnTail::reduced_motion).
//!
//! Keyed `<key>`; parts `<key>-status` (the live region), `<key>-word`, `<key>-elapsed`,
//! `<key>-copy`, `<key>-meta` and `<key>-interrupted`. Stateless: `copied`, the clock and the
//! words are the app's. Cut from opencode and left to P7b: the thought heading that follows the
//! word, the shimmer, a retry's countdown, the sources chip and plugin footers.

use rune::{El, LiveRegion, LiveText, Tx, row, text};
use rune_kit::Acts;
use sleipnir_i18n::t;
use sleipnir_ui::feedback::CopiedTick;
use sleipnir_ui::feedback::copied::SIZE as COPY_SIZE;
use sleipnir_ui::foundations::{SPACE, TextRole, Theme, motion};
use sleipnir_ui::style::hover_reveal;
use sleipnir_ui::typography::{Drum, LiveTimer};

/// The tail's height: Copy's square, so the row never changes height as it seals.
pub const HEIGHT: f32 = COPY_SIZE;
/// Between the tail's parts: Copy and the meta, the word and its time.
const GAP: f32 = SPACE.sm;

/// What a turn is doing, which is what its tail shows.
#[derive(Clone)]
pub enum Tail {
    /// The turn is running: `status` is the word (Working when `None`), `elapsed` the clock the
    /// app ticks, drawn beside it.
    Running { status: Option<String>, elapsed: Option<LiveText> },
    /// The turn is finished: Copy, and `meta` ("Model · 1s") shown on hover or focus.
    Done { meta: Option<String> },
    /// The turn was stopped.
    Interrupted,
}

impl Tail {
    /// Running, saying Working.
    pub fn working() -> Self {
        Tail::Running { status: None, elapsed: None }
    }

    /// Running, saying Thinking.
    pub fn thinking() -> Self {
        Tail::Running { status: Some(t!("chat.tail.thinking").into()), elapsed: None }
    }

    /// Finished, with no meta.
    pub fn done() -> Self {
        Tail::Done { meta: None }
    }

    /// The word of a running tail, in place of Working. Nothing changes on another state.
    pub fn status(mut self, word: impl Into<String>) -> Self {
        if let Tail::Running { status, .. } = &mut self {
            *status = Some(word.into());
        }
        self
    }

    /// The clock a running tail shows beside its word: the app's [`LiveText`], set from its
    /// ticker (`clock.set(clock_text(secs))`). Nothing changes on another state.
    pub fn elapsed(mut self, clock: &LiveText) -> Self {
        if let Tail::Running { elapsed, .. } = &mut self {
            *elapsed = Some(clock.clone());
        }
        self
    }

    /// The meta line of a finished tail ("Model · 1s"). Nothing changes on another state.
    pub fn meta(mut self, line: impl Into<String>) -> Self {
        if let Tail::Done { meta } = &mut self {
            *meta = Some(line.into());
        }
        self
    }
}

/// `TurnTail::new("turn-tail").state(Tail::working()).build(t)`.
pub struct TurnTail {
    key: String,
    tail: Tail,
    copied: bool,
    copy: Acts,
    reduced: bool,
}

impl TurnTail {
    /// A tail keyed `key`, finished with no meta until [`state`](Self::state) says otherwise.
    pub fn new(key: impl Into<String>) -> Self {
        Self { key: key.into(), tail: Tail::done(), copied: false, copy: Acts::new(), reduced: false }
    }

    /// What the turn is doing.
    pub fn state(mut self, tail: Tail) -> Self {
        self.tail = tail;
        self
    }

    /// Whether Copy shows its check now: the app sets it when the copy is made and clears it
    /// after a moment.
    pub fn copied(mut self, copied: bool) -> Self {
        self.copied = copied;
        self
    }

    /// Copy, by pointer or keyboard: the app puts the turn's text on the clipboard and sets
    /// [`copied`](Self::copied).
    pub fn on_copy<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.copy.press_tx(f);
        self
    }

    /// Under Reduce Motion the meta shows and hides at once instead of fading: a view passes
    /// `cx.is_reduced_motion()`.
    pub fn reduced_motion(mut self, reduced: bool) -> Self {
        self.reduced = reduced;
        self
    }

    pub fn build(self, t: Theme) -> El {
        let key = self.key;
        let reveal = if self.reduced { motion::INSTANT } else { motion::HOVER_REVEAL };
        let part = |name: &str| format!("{key}-{name}");
        let finished = matches!(self.tail, Tail::Done { .. });
        // The live region is built in every state, so it is there before its words change.
        let status = row().key(part("status")).role("status").live_region(LiveRegion::Polite).h(HEIGHT).center_y().gap(GAP);
        let status = match self.tail {
            Tail::Running { status: word, elapsed } => {
                let word = word.unwrap_or_else(|| t!("chat.tail.working").into());
                let timer = elapsed.map(|clock| LiveTimer::new(part("elapsed"), &clock).role(TextRole::Description).build(t));
                status.child(Drum::new(part("word"), word).role(TextRole::Description).build(t)).children(timer)
            }
            Tail::Done { meta } => {
                let meta = meta.map(|line| hover_reveal(text(line).key(part("meta")).font(t.font(TextRole::Meta)).color(t.faint())));
                status.children(meta)
            }
            Tail::Interrupted => {
                status.child(text(t!("chat.tail.interrupted")).key(part("interrupted")).font(t.font(TextRole::Description)).color(t.muted()))
            }
        };
        let copy = finished.then(|| {
            let button = CopiedTick::new(part("copy"), self.copied).labels(t!("chat.tail.copy"), t!("chat.tail.copied")).build(t);
            self.copy.apply(button, true)
        });
        // The group is the whole tail: its meta shows while the pointer or keyboard focus is in it.
        row().key(key.clone()).h(HEIGHT).center_y().gap(GAP).hover_group().hover_motion(reveal, reveal).children(copy).child(status)
    }
}

#[cfg(test)]
mod tests;
