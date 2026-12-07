//! Reveal: how much of a streaming reply to show each frame.
//!
//! A reply that arrives in bursts reads best when it flows: the text that has *arrived* is not
//! all shown at once, but paced so the reader sees a steady stream of words, and the end of the
//! turn drains what is left in a blink. Ported from opencode-rune's session-view `line_reveal.rs`
//! (MIT, Copyright (c) 2026 Anomaly; see `NOTICE`), with its session model cut (`Hold`, `poll`,
//! the transcript, the knobs, the display's refresh rate): the pieces are pure and the app owns
//! one [`Reveal`] for each streaming part.
//!
//! ```ignore
//! // Per frame, from the app's poll hook (the clock is the app's):
//! if part.reveal.step(now, &part.text, part.live, reduced_motion) {
//!     tx.wake_after(Duration::ZERO); // draining or catching up: ask for the next frame
//! }
//! // In the view:
//! Reply::new("reply-3", part.reveal.shown(&part.text)).streaming(part.reveal.streaming()).build(t)
//! ```
//!
//! - [`Drip`] paces the text: a leaky bucket whose shown rate follows how fast text arrives
//!   (smoothed, so one burst does not jump), never goes backwards, and drains what remains in
//!   [`DRAIN`] (about 80 ms) once the stream ends. Under Reduce Motion it is instant.
//! - [`snap()`] cuts the shown prefix where it can be drawn: on a char boundary, at a word's
//!   start, and never inside a bare block marker (`1. `, `- `, `### `, `> `), a fence line or a
//!   half table row, so a new block never mounts half empty.
//!   Inline markup a cut leaves open (`**bold`, `` `code ``, a link still arriving) is not this
//!   module's: [`Reply::streaming`](crate::message::Reply::streaming) (rune-kit's streaming
//!   Markdown) draws it as what it is about to become.
//! - [`Reveal`] is the per-part state: `step` each frame, then draw [`shown`](Reveal::shown) in a
//!   [`Reply`](crate::message::Reply) with [`streaming`](Reveal::streaming) on while the part is
//!   arriving or draining, and off once it has settled (the text is then drawn as written).
//!
//! What a part's text may do: grow (the usual), or be replaced by a shorter one (the reveal
//! follows it at once). A part first seen settled, or already long ([`START_MAX`] bytes), shows
//! whole, so a message the user scrolls back to never replays.
//!
//! Cut from opencode: the 24 pt bottom feather and the word fade. Rune has no per-glyph alpha
//! mask over a Markdown block, so they would need a custom text renderer; the pacing is what
//! this module is. The per-session `seen` set is the app's to keep: drop a part's `Reveal` when
//! it has settled.

mod drip;
mod snap;

pub use drip::{DRAIN, Drip, FRAME, START_MAX};
pub use snap::snap;

/// The per-part state: the drip and what it has let show. Hold one for each streaming text part
/// of the app's transcript; it costs nothing to keep after the stream has ended.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reveal {
    drip: Option<Drip>,
    /// Bytes of the text that show.
    shown: usize,
    /// Whether the text was still arriving at the last step.
    live: bool,
}

impl Reveal {
    pub fn new() -> Self {
        Self::default()
    }

    /// Advances the reveal to `now` (seconds, on the app's clock) over the part's whole `text`
    /// so far. `live` is whether the stream is still arriving; `reduced_motion` shows what has
    /// arrived at once. Returns whether another frame is wanted: the text is still being let
    /// through or drained. When it is false, nothing changes until the text does.
    pub fn step(&mut self, now: f64, text: &str, live: bool, reduced_motion: bool) -> bool {
        let len = text.len();
        let drip = self.drip.get_or_insert_with(|| Drip::new(now, len, live));
        drip.set_reduced(reduced_motion);
        let target = drip.step(now, len, live);
        // A finished stream shows all of it: nothing is left to hold back.
        let cut = if drip.done() { len } else { snap(text, target) };
        self.shown = cut.max(self.shown.min(len));
        drip.commit(self.shown);
        self.live = live;
        drip.busy()
    }

    /// The part of `text` that shows: a prefix, cut at a char boundary and where no block
    /// marker, fence line or table row is half there. `text` is what was last stepped (a
    /// different one is cut to fit).
    pub fn shown<'a>(&self, text: &'a str) -> &'a str {
        let mut n = self.shown.min(text.len());
        while !text.is_char_boundary(n) {
            n -= 1;
        }
        &text[..n]
    }

    /// Whether the part is still arriving or draining: what a [`Reply`](crate::message::Reply)
    /// of [`shown`](Self::shown) is given as its
    /// [`streaming`](crate::message::Reply::streaming), so the markup a cut leaves open is drawn
    /// as what it will become. False before the first step, for a part first seen settled, and
    /// once everything shows after the stream's end: the text is then drawn as written.
    pub fn streaming(&self) -> bool {
        self.live || self.draining()
    }

    /// The stream has ended but some of the text is still being let through: a turn's tail waits
    /// for this to say Working, so its Copy never shows ahead of the last word.
    pub fn draining(&self) -> bool {
        self.drip.as_ref().is_some_and(|drip| !self.live && drip.busy())
    }

    /// Forgets the part: the next step starts it afresh (for a part whose text is replaced).
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests;
