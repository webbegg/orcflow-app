//! Streaming.
//!
//! A reply that grows as it arrives, paced by [`Reveal`]. Press Play and a fixed Markdown answer
//! comes in chunks ([`CHUNK_BYTES`] about every [`CHUNK_EVERY`] seconds), the way a server's
//! batches do; the reply draws what [`Reveal::shown`] lets through each frame (with
//! [`Reply::streaming`] on while it arrives, so an open `**bold` never shows its stars), so it
//! flows instead of jumping by a chunk, never shows a bare `1. ` or half a table row, and drains
//! the rest in a blink once the stream ends. Reset puts the page back at rest, mid-stream or not.
//!
//! At rest (before Play, and after Reset) the page shows the finished answer: every block it
//! draws (a list, a quote, a table, a code frame) is there, and the status line says it is
//! settled with the answer's size. That is what its golden shows. Play starts it over from
//! nothing.
//!
//! **Time**: the chunks and the pacing run on the app's frame clock, from a kernel system
//! (`streaming-pace`, registered by [`Streaming`], one of the app's `features`) that the shell's
//! poll hook runs each frame, like the gallery's zoom glide in `content::media`. A press cannot
//! do it: Rune's `Tx` has only `wake_after`/`wake_at`, which wake that poll hook and nothing
//! else. The system asks for the next frame while the reveal is catching up or draining
//! (`wake_after(ZERO)`), wakes at the next chunk's time while it waits for one, and asks for
//! nothing once the stream is over. The reveal's Reduce Motion is the view's: the page records
//! it each time it draws (the system has no `Cx`).
//!
//! The state sits in the kernel slot `STREAMING`; until the first press the page draws its rest.
//!
//! Keys: `streaming-play`, `streaming-reset`, `streaming-status`, and the reply `streaming-reply`
//! (its prose `streaming-reply-prose`).

use std::cell::Cell;
use std::time::Duration;

use rune::{Cx, El, Tx, col, row};
use sleipnir_chat::message::Reply;
use sleipnir_chat::reveal::Reveal;
use sleipnir_kernel::{Feature, KernelBuilder, Slot};
use sleipnir_shell::App;
use sleipnir_shell::tick::{stage, wake_in};
use sleipnir_ui::elements::{Button, ButtonVariant};
use sleipnir_ui::foundations::{SPACE, TextRole, Theme};
use sleipnir_ui::palette::Pal;

use crate::page::{page, section};

/// The answer that streams: a paragraph with inline markup, a numbered list, a list, a quote, a
/// table and a code frame, then a line with a multi-byte character, so each cut the reveal guards
/// is met.
const ANSWER: &str = "Here is how a **streaming reply** reads, in three steps.\n\n\
1. Take the text that has *arrived*\n\
2. Let the `Drip` pace it, a frame at a time\n\
3. Draw what it lets through, as a [reply](https://example.com)\n\n\
A few things to watch:\n\n\
- A burst flows in over a few frames, not in one jump\n\
- A bare marker waits for its words\n\
- A table appears with its first whole row\n\n\
> The end of the stream drains what is left in a blink.\n\n\
| Part | What it does |\n\
|------|--------------|\n\
| Drip | Paces the bytes |\n\
| Snap | Cuts at a safe place |\n\n\
```rust\n\
let shown = reveal.shown(&text);\n\
```\n\n\
That is all there is to it, café au lait included. 😀";
/// How many bytes of the answer one chunk carries (cut forward to a char boundary), and how often
/// a chunk arrives, in seconds: about a server's batches.
const CHUNK_BYTES: usize = 56;
const CHUNK_EVERY: f64 = 0.12;

/// Where the stream is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Phase {
    /// Before Play, or after Reset: the finished answer.
    #[default]
    Rest,
    /// Chunks are arriving, or the last of them is draining.
    Streaming,
    /// Everything has arrived and shows.
    Ended,
}

/// What the system should do after a step.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Next {
    /// The reveal is catching up or draining: the next frame.
    Frame,
    /// It waits for a chunk due at this time on the app's clock.
    At(f64),
    /// Nothing more until a press.
    Idle,
}

/// The page's state: what has arrived of the answer, and the reveal over it.
#[derive(Default)]
pub struct StreamingState {
    phase: Phase,
    /// The answer as it has arrived, and how many bytes of it, and chunks.
    arrived: String,
    sent: usize,
    chunks: usize,
    /// When the first frame of the stream was, on the app's clock.
    began: Option<f64>,
    reveal: Reveal,
    /// The view's Reduce Motion, as of its last draw.
    reduced: Cell<bool>,
}

impl StreamingState {
    /// Starts the stream over from nothing.
    fn play(&mut self) {
        let reduced = self.reduced.get();
        *self = Self { phase: Phase::Streaming, ..Self::default() };
        self.reduced.set(reduced);
    }

    /// Back to the finished answer.
    fn reset(&mut self) {
        let reduced = self.reduced.get();
        *self = Self::default();
        self.reduced.set(reduced);
    }

    /// Delivers the chunks due by `now` and steps the reveal over them.
    fn advance(&mut self, now: f64) -> Next {
        let began = *self.began.get_or_insert(now);
        let due = ((now - began) / CHUNK_EVERY).floor().max(0.0) as usize + 1;
        while self.chunks < due && self.sent < ANSWER.len() {
            let end = chunk_end(self.sent);
            self.arrived.push_str(&ANSWER[self.sent..end]);
            self.sent = end;
            self.chunks += 1;
        }
        let live = self.sent < ANSWER.len();
        let more = self.reveal.step(now, &self.arrived, live, self.reduced.get());
        if !live && !more {
            self.phase = Phase::Ended;
            Next::Idle
        } else if more {
            Next::Frame
        } else {
            Next::At(began + self.chunks as f64 * CHUNK_EVERY)
        }
    }

    /// What the reply draws, and whether it is still arriving (so its open markup is closed).
    fn drawn(&self) -> (&str, bool) {
        match self.phase {
            Phase::Rest => (ANSWER, false),
            _ => (self.reveal.shown(&self.arrived), self.reveal.streaming()),
        }
    }

    /// The status line: what is settled, or how much has arrived and shows.
    fn status(&self) -> String {
        match self.phase {
            Phase::Rest => format!("Settled · {} bytes", ANSWER.len()),
            Phase::Ended => format!("Done · {} bytes", self.arrived.len()),
            Phase::Streaming => {
                format!("Streaming · {} of {} bytes arrived, {} shown", self.arrived.len(), ANSWER.len(), self.reveal.shown(&self.arrived).len())
            }
        }
    }
}

/// Where the chunk that starts at `from` ends: [`CHUNK_BYTES`] on, at a char boundary.
fn chunk_end(from: usize) -> usize {
    let mut end = (from + CHUNK_BYTES).min(ANSWER.len());
    while !ANSWER.is_char_boundary(end) {
        end += 1;
    }
    end
}

/// The page's state, put in the kernel's slots by the feature (or the first press).
static STREAMING: Slot<StreamingState> = Slot::new();

/// The page's feature: its state's slot, and the system that delivers the chunks and steps the
/// reveal on the frame clock. Listed in the gallery's `features`.
pub struct Streaming;

impl Feature<App> for Streaming {
    fn id(&self) -> &'static str {
        "gallery.streaming"
    }

    fn register(&self, b: &mut KernelBuilder<App>) {
        b.register_slot(&STREAMING);
        b.schedule(stage::REACT, "streaming-pace", poll);
    }
}

/// Steps the stream to the frame clock while one runs.
fn poll(s: &mut App, now: f64, tx: &mut Tx) -> bool {
    if s.kernel.slots.try_untracked(&STREAMING).is_none_or(|st| st.phase != Phase::Streaming) {
        return false;
    }
    match s.kernel.slots.get_mut(&STREAMING).advance(now) {
        Next::Frame => tx.wake_after(Duration::ZERO),
        Next::At(due) => wake_in(tx, now, due),
        Next::Idle => {}
    }
    true
}

/// Runs `f` on the page's state, creating it on the first press.
fn with_state(s: &mut App, f: impl FnOnce(&mut StreamingState)) {
    f(s.kernel.slots.get_or_default(&STREAMING));
}

fn controls(t: Theme, state: &StreamingState) -> El {
    let play = Button::new("Play")
        .variant(ButtonVariant::Contrast)
        .on_press(|s: &mut App, tx: &mut Tx| {
            with_state(s, StreamingState::play);
            tx.wake_after(Duration::ZERO);
        })
        .build(t.k)
        .key("streaming-play");
    let reset = Button::new("Reset")
        .variant(ButtonVariant::Neutral)
        .on_press(|s: &mut App, _: &mut Tx| with_state(s, StreamingState::reset))
        .build(t.k)
        .key("streaming-reset");
    let status = t.typeset(TextRole::Description, state.status()).key("streaming-status");
    col().key("streaming-controls").gap(SPACE.md).child(row().gap(SPACE.sm).child(play).child(reset)).child(status)
}

pub fn page_view(s: &App, p: &Pal, cx: &mut Cx<App>, _layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    let rest;
    let state = match s.kernel.slots.try_get(&STREAMING) {
        Some(state) => state,
        None => {
            rest = StreamingState::default();
            &rest
        }
    };
    state.reduced.set(cx.is_reduced_motion());
    let (text, arriving) = state.drawn();
    let reply = Reply::new("streaming-reply", text).streaming(arriving).build(t);
    page(
        t,
        "chat-streaming",
        "Streaming",
        "A reply that grows as it arrives, paced so it reads smoothly.",
        vec![
            section(t, "section-controls", "Play streams the answer in chunks; Reset puts it back at rest", controls(t, state)),
            section(t, "section-reply", "The reply: paced, cut at safe places, drained at the end", reply),
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::DEF;
    use rune::Runtime;
    use sleipnir_chat::reveal::snap;
    use sleipnir_shell::testing::{click, runtime_for, shown};
    use sleipnir_shell::views;

    const FRAME: f64 = 1.0 / 60.0;
    /// Frames for the page to lay out; and for a stream to end: a chunk every 0.12 s.
    const SETTLE: usize = 60;
    const STREAM_FRAMES: usize = 600;

    fn opened() -> Runtime<App> {
        let mut rt = runtime_for(App::new(&DEF), true);
        rt.update(|s, _| views::open(s, "chat-streaming"));
        for _ in 0..SETTLE {
            rt.frame(FRAME);
        }
        rt
    }

    fn state(rt: &Runtime<App>) -> &StreamingState {
        rt.state.kernel.slots.get(&STREAMING)
    }

    fn of(rt: &Runtime<App>, key: &str) -> rune::ElementInfo {
        rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key) && !e.exiting).unwrap_or_else(|| panic!("no element keyed {key}"))
    }

    fn roles(rt: &Runtime<App>) -> Vec<&'static str> {
        rt.elements().into_iter().filter(|e| !e.exiting).map(|e| e.role).collect()
    }

    /// How much of the answer shows now.
    fn shown_len(rt: &Runtime<App>) -> usize {
        let st = state(rt);
        st.reveal.shown(&st.arrived).len()
    }

    /// Frames until the page asks for none, up to `STREAM_FRAMES`: whether it came to rest.
    fn rests(rt: &mut Runtime<App>) -> bool {
        (0..STREAM_FRAMES).any(|_| !rt.frame(FRAME) && !rt.has_pending_input() && !rt.live_pending() && rt.wake_deadline().is_none())
    }

    #[test]
    fn gallery_chat_streaming_rests_on_the_finished_answer() {
        let rt = opened();
        for key in ["streaming-play", "streaming-reset", "streaming-status", "streaming-reply", "streaming-reply-prose"] {
            assert!(shown(&rt, key), "{key} on the page");
        }
        assert_eq!(state(&rt).phase, Phase::Rest);
        assert_eq!(of(&rt, "streaming-status").text.as_deref(), Some(format!("Settled · {} bytes", ANSWER.len()).as_str()));
        let roles = roles(&rt);
        for role in ["list", "blockquote", "table", "code"] {
            assert!(roles.contains(&role), "a {role} in the finished answer: {roles:?}");
        }
    }

    #[test]
    fn gallery_chat_streaming_at_rest_asks_for_no_frames() {
        let mut rt = opened();
        assert!(rests(&mut rt), "no frame, input or wake left");
    }

    #[test]
    fn gallery_chat_streaming_play_streams_the_answer_frame_by_frame() {
        let mut rt = opened();
        click(&mut rt, "streaming-play");
        assert_eq!(state(&rt).phase, Phase::Streaming);
        let mut sizes = Vec::new();
        for _ in 0..STREAM_FRAMES {
            rt.frame(FRAME);
            sizes.push(shown_len(&rt));
            if state(&rt).phase == Phase::Ended {
                break;
            }
        }
        assert!(sizes.first().is_some_and(|n| *n < ANSWER.len() / 2), "it starts small: {:?}", &sizes[..sizes.len().min(6)]);
        assert!(sizes.windows(2).all(|w| w[0] <= w[1]), "it never goes back");
        assert!(sizes.iter().filter(|n| **n > 0 && **n < ANSWER.len()).count() > 20, "it passes through the middle over many frames");
        assert_eq!(state(&rt).phase, Phase::Ended);
        assert_eq!(shown_len(&rt), ANSWER.len(), "all of it at the end");
        assert_eq!(state(&rt).arrived, ANSWER);
    }

    #[test]
    fn gallery_chat_streaming_a_chunk_is_spread_over_frames_not_shown_at_once() {
        let mut rt = opened();
        click(&mut rt, "streaming-play");
        let mut jumps = Vec::new();
        let mut before = 0;
        for _ in 0..90 {
            rt.frame(FRAME);
            let now = shown_len(&rt);
            jumps.push(now - before.min(now));
            before = now;
        }
        let biggest = jumps.iter().copied().max().unwrap_or(0);
        assert!(biggest < CHUNK_BYTES * 2, "no frame shows more than a couple of chunks: {biggest} in {jumps:?}");
    }

    #[test]
    fn gallery_chat_streaming_the_page_draws_what_has_been_let_through() {
        let mut rt = opened();
        click(&mut rt, "streaming-play");
        for _ in 0..12 {
            rt.frame(FRAME);
        }
        assert!(of(&rt, "streaming-status").text.is_some_and(|t| t.starts_with("Streaming")));
        assert!(!roles(&rt).contains(&"table"), "the table has not come yet");
        assert!(rests(&mut rt), "the stream ends and the page comes to rest");
        assert!(roles(&rt).contains(&"table") && roles(&rt).contains(&"code"), "all of it drawn");
        assert_eq!(of(&rt, "streaming-status").text.as_deref(), Some(format!("Done · {} bytes", ANSWER.len()).as_str()));
    }

    #[test]
    fn gallery_chat_streaming_reset_puts_the_page_back_at_rest_mid_stream() {
        let mut rt = opened();
        click(&mut rt, "streaming-play");
        for _ in 0..12 {
            rt.frame(FRAME);
        }
        assert_eq!(state(&rt).phase, Phase::Streaming);
        click(&mut rt, "streaming-reset");
        assert_eq!(state(&rt).phase, Phase::Rest);
        assert!(state(&rt).arrived.is_empty());
        assert!(rests(&mut rt), "and nothing runs on");
        assert!(roles(&rt).contains(&"table"), "the finished answer shows again");
        assert_eq!(of(&rt, "streaming-status").text.as_deref(), Some(format!("Settled · {} bytes", ANSWER.len()).as_str()));
    }

    #[test]
    fn gallery_chat_streaming_play_again_starts_from_nothing() {
        let mut rt = opened();
        click(&mut rt, "streaming-play");
        assert!(rests(&mut rt));
        click(&mut rt, "streaming-play");
        assert_eq!(state(&rt).phase, Phase::Streaming);
        assert!(state(&rt).arrived.len() <= CHUNK_BYTES * 2, "only the first chunk has arrived");
        rt.frame(FRAME);
        assert!(shown_len(&rt) < ANSWER.len() / 2);
        assert!(rests(&mut rt));
        assert_eq!(shown_len(&rt), ANSWER.len());
    }

    #[test]
    fn gallery_chat_streaming_under_reduced_motion_shows_each_chunk_as_it_arrives() {
        // The page records Reduce Motion from its `Cx` each time it draws; the system reads it.
        let mut st = StreamingState::default();
        st.reduced.set(true);
        st.play();
        let mut now = 0.0;
        for _ in 0..STREAM_FRAMES {
            let next = st.advance(now);
            // What shows is all that has arrived, but for a bare marker or half a row waiting.
            let shown = st.reveal.shown(&st.arrived).len();
            assert_eq!(shown, snap(&st.arrived, st.arrived.len()), "no pacing at {} bytes", st.arrived.len());
            assert_ne!(next, Next::Frame, "no frames asked for to catch up");
            if st.phase == Phase::Ended {
                break;
            }
            now += FRAME;
        }
        assert_eq!(st.phase, Phase::Ended);
        assert_eq!(st.reveal.shown(&st.arrived), ANSWER);
        // Played again, the setting is kept.
        st.play();
        assert!(st.reduced.get());
    }

    #[test]
    fn gallery_chat_streaming_chunks_cut_at_char_boundaries_and_make_the_answer() {
        let mut from = 0;
        let mut all = String::new();
        while from < ANSWER.len() {
            let end = chunk_end(from);
            assert!(ANSWER.is_char_boundary(end), "{end}");
            assert!(end > from);
            all.push_str(&ANSWER[from..end]);
            from = end;
        }
        assert_eq!(all, ANSWER);
    }

    #[test]
    fn gallery_chat_streaming_the_system_waits_for_a_chunk_without_asking_for_frames() {
        let mut st = StreamingState { phase: Phase::Streaming, ..Default::default() };
        // The first chunk lands, the reveal catches up, and the next one is not due for a while.
        let mut now = 0.0;
        let mut next = st.advance(now);
        let mut guard = 0;
        while next == Next::Frame {
            now += FRAME;
            next = st.advance(now);
            guard += 1;
            assert!(guard < 120, "it catches up in a few frames");
        }
        assert!(matches!(next, Next::At(due) if due > now), "{next:?} at {now}");
        assert_eq!(st.phase, Phase::Streaming);
    }
}
