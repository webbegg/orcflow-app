//! Drip: the pace of a growing text.
//!
//! Ported from opencode-rune's session-view `line_reveal.rs` (`Drip`, `DripPhase`; MIT,
//! Copyright (c) 2026 Anomaly; see `NOTICE`), with its transcript, host and knobs cut: a `Drip`
//! is plain numbers stepped with `(now, arrived, live)`, and every number of its tuning is a
//! named const here.
//!
//! Text comes in bursts (a server's batches are 30 to 100 ms apart); the reader should see a
//! steady flow. The drip is a leaky bucket over *bytes*:
//!
//! - **Causal**: the cursor is never past what has arrived.
//! - **Following**: how fast it moves follows the backlog (what has arrived and is not yet
//!   shown) over a time that follows the gap between arrivals, smoothed (it speeds up in
//!   [`RISE`] seconds and eases off in [`FALL`]), and at least [`RATE_MIN`] bytes a second, so a
//!   trickle does not crawl.
//! - **Monotonic**: what it lets through never goes backwards while the text grows. (A text
//!   replaced by a shorter one is followed at once.)
//! - **Draining**: when the stream ends with text still held back, the rest comes out
//!   linearly over [`DRAIN`] (about 80 ms), from what showed at that moment.
//! - **Instant** under Reduce Motion: everything that has arrived is let through.
//!
//! The drip counts bytes and knows nothing of the text: [`Reveal`](super::Reveal) cuts what it
//! lets through with [`snap`](super::snap()) and tells the drip what that showed
//! ([`commit`](Drip::commit)), which is where a drain starts from.

/// How long what is left drains once the stream ends: 80 ms, linearly.
pub const DRAIN: f64 = 0.08;
/// A part that is first seen with more than this many bytes already arrived shows what it has
/// instead of starting from nothing (a message scrolled back to, a tab opened late).
pub const START_MAX: usize = 256;
/// A frame of a 60 Hz display, in seconds: what a fixed-step clock steps by.
pub const FRAME: f64 = 1.0 / 60.0;

/// Bytes a second the drip starts out at, before it has seen a burst.
const RATE_START: f64 = 120.0;
/// The slowest the drip runs while there is a backlog: a trickle still flows.
pub const RATE_MIN: f64 = 60.0;
/// The gap between arrivals the drip starts out assuming, in seconds.
const GAP_START: f64 = 0.045;
/// The gap between arrivals is clamped to this range before it is averaged: two chunks in one
/// frame are not an instant stream, and a pause is not a slow one.
const GAP_MIN: f64 = 0.012;
const GAP_MAX: f64 = 0.25;
/// How much of the average gap one new gap changes: 30%.
const GAP_NEW: f64 = 0.3;
/// The time the drip aims to work a backlog off in, as a multiple of the average gap, held to a
/// range of seconds: about a batch and a little over.
const TAU_PER_GAP: f64 = 1.15;
const TAU_MIN: f64 = 0.055;
const TAU_MAX: f64 = 0.140;
/// How fast the rate rises towards its target, and how fast it eases off, in seconds.
pub const RISE: f64 = 0.035;
pub const FALL: f64 = 0.11;
/// How much of the way to its target the rate goes on a frame that took no time.
const FIRST_ALPHA: f64 = 0.25;
/// The longest a frame counts for, in seconds: a window that was hidden does not jump.
const DT_MAX: f64 = 0.1;

/// Where the drip is in its text's life.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    /// The text is arriving.
    Streaming,
    /// It has ended with text held back: the rest drains from `from` bytes over [`DRAIN`].
    Draining { started: f64, from: usize },
    /// Everything shows.
    Done,
}

/// The pacer of one streaming text, stepped each frame. See the module docs.
#[derive(Clone, Debug, PartialEq)]
pub struct Drip {
    phase: Phase,
    /// How many bytes the drip has let through, fractionally.
    cursor: f64,
    /// Bytes a second.
    rate: f64,
    /// How many bytes had arrived at the last step.
    len: usize,
    /// When the last text arrived, and the average gap between arrivals.
    arrival: f64,
    gap: f64,
    /// When the last step was.
    tick: f64,
    /// How many bytes showed after the last step (what [`commit`](Self::commit) says).
    shown: usize,
    reduced: bool,
}

impl Drip {
    /// A drip for a text first seen at `now` with `arrived` bytes. A live short one starts from
    /// nothing; a settled one, or one already past [`START_MAX`], starts whole.
    pub fn new(now: f64, arrived: usize, live: bool) -> Self {
        // A clock that is not a number yet starts at zero, so the steps after it pace from there.
        let now = if now.is_finite() { now } else { 0.0 };
        let start = if live && arrived <= START_MAX { 0 } else { arrived };
        Self {
            phase: if live { Phase::Streaming } else { Phase::Done },
            cursor: start as f64,
            rate: RATE_START,
            len: arrived,
            arrival: now,
            gap: GAP_START,
            tick: now,
            shown: start,
            reduced: false,
        }
    }

    /// Under Reduce Motion the drip lets everything that has arrived through at once.
    pub fn set_reduced(&mut self, on: bool) {
        self.reduced = on;
    }

    /// Advances to `now` (seconds, any steady clock) with `arrived` bytes of the text so far and
    /// whether the stream is still `live`. Returns how many bytes may show: never more than
    /// `arrived`, and never fewer than before while the text grows. It is a count of bytes, not
    /// a cut: [`snap`](super::snap()) it before slicing.
    pub fn step(&mut self, now: f64, arrived: usize, live: bool) -> usize {
        let now = if now.is_finite() { now } else { self.tick };
        let len = arrived;
        if self.reduced || len < self.len {
            self.cursor = len as f64;
            self.len = len;
            self.arrival = now;
            self.tick = now;
            self.shown = len;
            self.phase = if live { Phase::Streaming } else { Phase::Done };
            return len;
        }
        if len > self.len {
            let gap = (now - self.arrival).clamp(GAP_MIN, GAP_MAX);
            self.gap = self.gap * (1.0 - GAP_NEW) + gap * GAP_NEW;
            self.arrival = now;
            self.len = len;
        }
        self.phase = match (self.phase, live) {
            (_, true) => Phase::Streaming,
            (Phase::Streaming, false) if self.shown < len => Phase::Draining { started: now, from: self.shown },
            (Phase::Draining { started, from }, false) if self.shown < len => Phase::Draining { started, from },
            _ => Phase::Done,
        };
        let dt = (now - self.tick).clamp(0.0, DT_MAX);
        self.tick = now;
        let end = len as f64;
        let target = match self.phase {
            Phase::Streaming => {
                let backlog = (end - self.cursor).max(0.0);
                if backlog > 0.0 {
                    let tau = (self.gap * TAU_PER_GAP).clamp(TAU_MIN, TAU_MAX);
                    let wanted = (backlog / tau).max(RATE_MIN);
                    let ease = if wanted > self.rate { RISE } else { FALL };
                    let alpha = if dt > 0.0 { 1.0 - (-dt / ease).exp() } else { FIRST_ALPHA };
                    self.rate += (wanted - self.rate) * alpha;
                    self.cursor = (self.cursor + self.rate * dt).min(end);
                }
                self.cursor.floor() as usize
            }
            Phase::Draining { started, from } => {
                // A clock that went back (or a drain begun on a bad reading) does not make the
                // drain wait for the clock to catch up with `started`.
                let started = started.min(now);
                self.phase = Phase::Draining { started, from };
                let done = ((now - started) / DRAIN).clamp(0.0, 1.0);
                let at = from as f64 + (len.saturating_sub(from) as f64) * done;
                self.cursor = at.max(self.cursor).min(end);
                if done >= 1.0 { len } else { self.cursor.floor() as usize }
            }
            Phase::Done => {
                self.cursor = end;
                len
            }
        };
        let at = if target >= len && self.phase != Phase::Streaming {
            self.phase = Phase::Done;
            len
        } else {
            target.max(self.shown.min(len))
        };
        self.shown = at;
        at
    }

    /// Tells the drip how many bytes showed after the cut: a drain starts from there.
    pub fn commit(&mut self, shown: usize) {
        self.shown = shown;
    }

    /// Whether the drip wants another frame: it is still letting a backlog through, or draining.
    /// Waiting for more text asks for none.
    pub fn busy(&self) -> bool {
        match self.phase {
            Phase::Streaming => self.cursor < self.len as f64,
            Phase::Draining { .. } => true,
            Phase::Done => false,
        }
    }

    /// The stream has ended and everything shows.
    pub fn done(&self) -> bool {
        self.phase == Phase::Done
    }

    /// How many bytes a second the drip is running at.
    pub fn rate(&self) -> f64 {
        self.rate
    }
}

#[cfg(test)]
mod tests;
