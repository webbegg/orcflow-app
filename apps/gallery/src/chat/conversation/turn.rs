//! The live turn: what the gallery's answer does over time, as a pure machine.
//!
//! An answer is a few seconds of work: a read, then a search ([`READ_FOR`], [`SEARCH_FOR`]),
//! then the reply, which arrives in chunks ([`CHUNK_BYTES`] about every [`CHUNK_EVERY`] seconds,
//! as a server's batches do) and is paced by a [`Reveal`]. [`Turn::advance`] steps it to the
//! app's clock and says what to ask for next ([`Next`]); the kernel system in `conversation.rs`
//! runs it each frame while a turn lives.

use sleipnir_chat::reveal::Reveal;

/// How long the read step runs, then the search step, in seconds.
pub const READ_FOR: f64 = 0.5;
pub const SEARCH_FOR: f64 = 0.5;
/// How many bytes of the answer one chunk carries (cut forward to a char boundary), and how
/// often a chunk arrives, in seconds.
pub const CHUNK_BYTES: usize = 24;
pub const CHUNK_EVERY: f64 = 0.12;

/// What the turn is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// The read step runs.
    Reading,
    /// The read is done and the search runs.
    Searching,
    /// The steps are done and the reply arrives.
    Answering,
    /// Everything has arrived and shows.
    Done,
}

/// What the system should do after a step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Next {
    /// The reveal is catching up or draining: the next frame.
    Frame,
    /// Nothing to do until this time on the app's clock: a step ends or a chunk is due.
    At(f64),
    /// Nothing more.
    Idle,
}

/// One answer under way: the reply's index in the transcript, where it is, and what has
/// arrived of its text.
#[derive(Debug, Default)]
pub struct Turn {
    pub reply: usize,
    stage: Option<Stage>,
    /// When the first step was, on the app's clock.
    began: Option<f64>,
    /// Bytes of the answer that have arrived, and in how many chunks.
    arrived: usize,
    chunks: usize,
    reveal: Reveal,
}

impl Turn {
    /// A turn answering the message at `reply`, before its first step.
    pub fn new(reply: usize) -> Self {
        Self { reply, ..Self::default() }
    }

    pub fn stage(&self) -> Stage {
        self.stage.unwrap_or(Stage::Reading)
    }

    /// The part of `answer` that shows: what the reveal lets through of what has arrived.
    pub fn shown<'a>(&self, answer: &'a str) -> &'a str {
        self.reveal.shown(&answer[..self.arrived.min(answer.len())])
    }

    /// Whether the reply is still arriving or draining, so its open markup is drawn as what it
    /// will become.
    pub fn streaming(&self) -> bool {
        self.reveal.streaming()
    }

    /// Steps the turn to `now` (on the app's clock) over the whole `answer`, which the server
    /// has not sent yet but for what [`Self::shown`] reports.
    pub fn advance(&mut self, now: f64, answer: &str, reduced: bool) -> Next {
        let began = *self.began.get_or_insert(now);
        let read_ends = began + READ_FOR;
        let search_ends = read_ends + SEARCH_FOR;
        if now < read_ends {
            self.stage = Some(Stage::Reading);
            return Next::At(read_ends);
        }
        if now < search_ends {
            self.stage = Some(Stage::Searching);
            return Next::At(search_ends);
        }
        self.stage = Some(Stage::Answering);
        let due = ((now - search_ends) / CHUNK_EVERY).floor().max(0.0) as usize + 1;
        while self.chunks < due && self.arrived < answer.len() {
            self.arrived = chunk_end(answer, self.arrived);
            self.chunks += 1;
        }
        let live = self.arrived < answer.len();
        let more = self.reveal.step(now, &answer[..self.arrived], live, reduced);
        if !live && !more {
            self.stage = Some(Stage::Done);
            Next::Idle
        } else if more {
            Next::Frame
        } else {
            Next::At(search_ends + self.chunks as f64 * CHUNK_EVERY)
        }
    }
}

/// Where the chunk that starts at `from` ends: [`CHUNK_BYTES`] on, at a char boundary.
pub fn chunk_end(text: &str, from: usize) -> usize {
    let mut end = (from + CHUNK_BYTES).min(text.len());
    while !text.is_char_boundary(end) {
        end += 1;
    }
    end
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: f64 = 1.0 / 60.0;
    const ANSWER: &str = "You wrote:\n\n> café ☕\n\nThe gallery answers **every message** with an echo, a few words at a time. 😀";

    /// Steps frame by frame until the turn is done: the clock it took and what it showed.
    fn run(reduced: bool) -> (f64, Vec<usize>, Vec<Stage>) {
        let mut turn = Turn::new(0);
        let (mut now, mut sizes, mut stages) = (0.0, Vec::new(), Vec::new());
        for _ in 0..1200 {
            turn.advance(now, ANSWER, reduced);
            sizes.push(turn.shown(ANSWER).len());
            if stages.last() != Some(&turn.stage()) {
                stages.push(turn.stage());
            }
            if turn.stage() == Stage::Done {
                break;
            }
            now += FRAME;
        }
        (now, sizes, stages)
    }

    #[test]
    fn gallery_chat_conversation_turn_goes_through_its_steps_to_the_answer_and_ends() {
        let (took, sizes, stages) = run(false);
        assert_eq!(stages, [Stage::Reading, Stage::Searching, Stage::Answering, Stage::Done]);
        assert!(took > READ_FOR + SEARCH_FOR, "the answer waits for the steps: {took}");
        assert!(sizes.windows(2).all(|w| w[0] <= w[1]), "what shows never gets shorter");
        assert!(sizes.iter().take_while(|n| **n == 0).count() as f64 * FRAME >= READ_FOR + SEARCH_FOR - FRAME, "nothing shows during the steps");
        assert_eq!(sizes.last(), Some(&ANSWER.len()), "all of it at the end");
        assert!(sizes.iter().filter(|n| **n > 0 && **n < ANSWER.len()).count() > 5, "it passes through the middle over frames");
    }

    #[test]
    fn gallery_chat_conversation_turn_under_reduced_motion_still_waits_for_its_chunks() {
        let (_, sizes, stages) = run(true);
        assert_eq!(stages.last(), Some(&Stage::Done));
        assert!(sizes.windows(2).all(|w| w[0] <= w[1]));
        let jumps: Vec<usize> = sizes.windows(2).map(|w| w[1] - w[0]).filter(|n| *n > 0).collect();
        assert!(jumps.iter().all(|n| *n <= CHUNK_BYTES * 2), "each chunk shows as it arrives, no more: {jumps:?}");
    }

    #[test]
    fn gallery_chat_conversation_turn_waits_without_asking_for_frames() {
        let mut turn = Turn::new(0);
        assert_eq!(turn.advance(10.0, ANSWER, false), Next::At(10.0 + READ_FOR), "a step waits for its end");
        assert_eq!(turn.advance(10.0 + READ_FOR, ANSWER, false), Next::At(10.0 + READ_FOR + SEARCH_FOR));
        // The first chunk lands; once the reveal has caught up, the next one is waited for.
        let mut now = 10.0 + READ_FOR + SEARCH_FOR;
        let mut next = turn.advance(now, ANSWER, false);
        let mut guard = 0;
        while next == Next::Frame {
            now += FRAME;
            next = turn.advance(now, ANSWER, false);
            guard += 1;
            assert!(guard < 120, "it catches up in a few frames");
        }
        assert!(matches!(next, Next::At(due) if due > now), "{next:?} at {now}");
        assert_eq!(turn.stage(), Stage::Answering);
    }

    #[test]
    fn gallery_chat_conversation_turn_chunks_cut_at_char_boundaries_and_make_the_answer() {
        let (mut from, mut all) = (0, String::new());
        while from < ANSWER.len() {
            let end = chunk_end(ANSWER, from);
            assert!(ANSWER.is_char_boundary(end) && end > from, "{end}");
            all.push_str(&ANSWER[from..end]);
            from = end;
        }
        assert_eq!(all, ANSWER);
    }
}
