use rune::El;
use sleipnir_ui::elements::testing::{both, mount};
use sleipnir_ui::foundations::Theme;

use super::*;
use crate::message::Reply;

const DT: f64 = FRAME;

/// An answer with every kind of block the cut guards, and multi-byte text.
const ANSWER: &str = "Here is **the plan** for `café`, see [the docs](https://example.com/a).\n\n1. Read the file\n2. Run the tests\n\n- 日本語のリスト\n- another *item*\n\n> a quote\n\n### Steps\n\n| name | kind |\n|------|------|\n| ✓ one | a |\n| two | b |\n\n```rust\nfn main() { println!(\"héllo\"); }\n```\n\nDone. 😀";

/// `text` cut in pieces of about `size` bytes, on char boundaries.
fn pieces(text: &str, size: usize) -> Vec<&str> {
    let mut out = Vec::new();
    let mut from = 0;
    while from < text.len() {
        let mut to = (from + size).min(text.len());
        while !text.is_char_boundary(to) {
            to += 1;
        }
        out.push(&text[from..to]);
        from = to;
    }
    out
}

/// One streamed turn: a piece arrives every `every` frames, then the stream ends. What each frame
/// showed, and whether it asked for another.
struct Run {
    reveal: Reveal,
    text: String,
    t: f64,
}

impl Run {
    /// A stream that has just begun: the part is first seen with nothing in it.
    fn new() -> Self {
        let mut run = Self { reveal: Reveal::new(), text: String::new(), t: 0.0 };
        run.frame(true, false);
        run
    }

    fn frame(&mut self, live: bool, reduced: bool) -> bool {
        let more = self.reveal.step(self.t, &self.text, live, reduced);
        self.t += DT;
        more
    }
}

fn stream(answer: &str, size: usize, every: usize, reduced: bool) -> (Run, Vec<String>) {
    let mut run = Run::new();
    let mut shown = Vec::new();
    for piece in pieces(answer, size) {
        run.text.push_str(piece);
        for _ in 0..every {
            run.frame(true, reduced);
            shown.push(run.reveal.shown(&run.text).to_owned());
        }
    }
    (run, shown)
}

#[test]
fn chat_reveal_reveal_grows_a_streamed_text_and_ends_with_all_of_it() {
    let (mut run, shown) = stream(ANSWER, 40, 3, false);
    assert!(shown.first().is_some_and(|s| s.len() < 40), "it starts from nothing, not from the first piece: {shown:?}");
    assert!(shown.iter().any(|s| !s.is_empty() && s.len() < ANSWER.len()), "and passes through the middle");
    let mut frames = 0;
    while run.frame(false, false) {
        frames += 1;
        assert!(frames < 60, "draining ends in a few frames");
    }
    assert_eq!(run.reveal.shown(&run.text), ANSWER, "all of it, exactly");
    assert!(!run.reveal.draining());
}

#[test]
fn chat_reveal_reveal_shows_a_prefix_that_never_shrinks() {
    let (mut run, shown) = stream(ANSWER, 17, 2, false);
    let mut all = shown;
    while run.frame(false, false) {
        all.push(run.reveal.shown(&run.text).to_owned());
    }
    all.push(run.reveal.shown(&run.text).to_owned());
    for pair in all.windows(2) {
        assert!(pair[1].starts_with(&pair[0]), "{:?} then {:?}", pair[0], pair[1]);
    }
    assert!(all.iter().all(|s| ANSWER.starts_with(s.as_str())), "always the start of the text");
}

#[test]
fn chat_reveal_reveal_never_shows_a_bare_marker_a_fence_or_half_a_row() {
    let (_, shown) = stream(ANSWER, 5, 1, false);
    for s in &shown {
        let last = s.trim_end().lines().last().unwrap_or("").trim();
        assert!(!matches!(last, "-" | "1." | "2." | ">" | "###" | "```" | "|"), "{last:?} shows alone");
    }
}

#[test]
fn chat_reveal_reveal_asks_for_frames_only_while_there_is_something_to_let_through() {
    let mut run = Run::new();
    run.text.push_str(&"word ".repeat(400));
    assert!(run.frame(true, false), "a long burst needs more frames");
    let mut frames = 0;
    while run.frame(true, false) {
        frames += 1;
        assert!(frames < 400, "it catches up");
    }
    assert!(!run.frame(true, false), "caught up and live: it waits for text, asks for nothing");
    assert!(!run.reveal.draining());
}

#[test]
fn chat_reveal_reveal_drains_in_the_drain_time_after_the_stream_ends() {
    let mut run = Run::new();
    run.text.push_str(&"word ".repeat(4000));
    for _ in 0..2 {
        run.frame(true, false);
    }
    let held = run.reveal.shown(&run.text).len();
    assert!(held < run.text.len(), "text is held back: {held}");
    let start = run.t;
    run.frame(false, false);
    assert!(run.reveal.draining(), "the stream has ended with text still held back");
    while run.frame(false, false) {}
    assert!(run.t - start <= DRAIN + 2.0 * DT, "drained in {} s", run.t - start);
    assert_eq!(run.reveal.shown(&run.text).len(), run.text.len());
    assert!(!run.reveal.draining());
}

#[test]
fn chat_reveal_reveal_shows_a_settled_part_whole_without_asking_for_frames() {
    let mut reveal = Reveal::new();
    assert!(!reveal.step(0.0, ANSWER, false, false), "a part first seen settled never replays");
    assert_eq!(reveal.shown(ANSWER), ANSWER);
    assert!(!reveal.draining());
    assert!(!reveal.streaming(), "drawn as written");
}

#[test]
fn chat_reveal_reveal_shows_a_part_that_joins_a_long_way_in_whole() {
    let long = "x ".repeat(START_MAX);
    let mut reveal = Reveal::new();
    assert!(!reveal.step(0.0, &long, true, false));
    assert_eq!(reveal.shown(&long).len(), long.len());
}

#[test]
fn chat_reveal_reveal_is_instant_under_reduced_motion() {
    let mut run = Run::new();
    run.text.push_str("Hello there, this is **it**.");
    assert!(!run.frame(true, true), "no frames asked for");
    assert_eq!(run.reveal.shown(&run.text), run.text, "what has arrived shows at once");
    run.text.push_str("\n\n- ");
    assert!(!run.frame(true, true));
    assert_eq!(run.reveal.shown(&run.text), "Hello there, this is **it**.", "a bare marker still waits");
    run.text.push_str("item");
    assert!(!run.frame(true, true));
    assert_eq!(run.reveal.shown(&run.text), run.text);
    assert!(!run.frame(false, true));
    assert_eq!(run.reveal.shown(&run.text), run.text);
    assert!(!run.reveal.draining());
}

#[test]
fn chat_reveal_reveal_under_reduced_motion_ends_with_all_of_it_in_one_frame() {
    let (mut run, _) = stream(ANSWER, 33, 1, true);
    assert!(!run.frame(false, true));
    assert_eq!(run.reveal.shown(&run.text), ANSWER);
}

#[test]
fn chat_reveal_reveal_turning_reduced_motion_on_mid_stream_catches_up_at_once() {
    let mut run = Run::new();
    run.text.push_str(&"word ".repeat(2000));
    run.frame(true, false);
    run.frame(true, false);
    assert!(run.reveal.shown(&run.text).len() < run.text.len());
    assert!(!run.frame(true, true));
    assert_eq!(run.reveal.shown(&run.text).len(), run.text.len());
}

/// What a [`Reply`] of the part draws, as the app would build it, with the kit's bidi marks left out.
fn drawn(run: &Run) -> String {
    thread_local!(static PART: std::cell::RefCell<(String, bool)> = const { std::cell::RefCell::new((String::new(), false)) });
    fn build(t: Theme<'static>) -> El {
        let (text, streaming) = PART.with_borrow(Clone::clone);
        Reply::new("r", text).streaming(streaming).build(t)
    }
    PART.set((run.reveal.shown(&run.text).to_owned(), run.reveal.streaming()));
    let rt = mount(both()[0], build);
    rt.elements().into_iter().filter_map(|e| e.text).collect::<Vec<_>>().join("|").replace(['\u{2066}', '\u{2067}', '\u{2068}', '\u{2069}'], "")
}

#[test]
fn chat_reveal_reveal_draws_no_literal_markers_while_it_arrives_and_the_text_as_written_after() {
    let mut run = Run::new();
    run.text.push_str("Here is **the pla");
    run.frame(true, true);
    assert_eq!(run.reveal.shown(&run.text), "Here is **the pla");
    assert!(run.reveal.streaming());
    let open = drawn(&run);
    assert!(open.contains("the pla") && !open.contains('*'), "{open:?}");
    run.frame(false, true);
    assert!(!run.reveal.streaming(), "the stream is over and all of it shows");
    assert!(drawn(&run).contains("**the pla"), "the finished text is as written: {:?}", drawn(&run));
}

#[test]
fn chat_reveal_reveal_streams_while_live_and_while_draining_only() {
    let mut run = Run::new();
    assert!(run.reveal.streaming(), "live from the first step");
    run.text.push_str(&"word ".repeat(4000));
    for _ in 0..2 {
        run.frame(true, false);
    }
    assert!(run.reveal.streaming());
    run.frame(false, false);
    assert!(run.reveal.draining() && run.reveal.streaming(), "draining still streams");
    while run.frame(false, false) {}
    assert!(!run.reveal.streaming());
    assert!(!Reveal::new().streaming(), "nothing before the first step");
}

#[test]
fn chat_reveal_reveal_follows_a_text_replaced_by_a_shorter_one() {
    let mut run = Run::new();
    run.text.push_str(&"word ".repeat(300));
    while run.frame(true, false) {}
    run.text = "short".to_owned();
    run.frame(true, false);
    assert_eq!(run.reveal.shown(&run.text), "short");
}

#[test]
fn chat_reveal_reveal_shown_is_cut_to_fit_a_text_it_was_not_stepped_with() {
    let mut reveal = Reveal::new();
    reveal.step(0.0, "日本語のテキストです", false, false);
    assert_eq!(reveal.shown("日本"), "日本");
    assert_eq!(reveal.shown("a"), "a");
    assert_eq!(reveal.shown(""), "");
    let mut inside = Reveal::new();
    inside.step(0.0, "abcdef", false, false);
    assert_eq!(inside.shown("日本"), "日本", "6 bytes is a boundary of this text");
    assert_eq!(inside.shown("éé日"), "éé", "a cut inside a char goes back to its start");
    assert_eq!(Reveal::new().shown("abc"), "", "before its first step nothing shows");
}

#[test]
fn chat_reveal_reveal_reset_starts_the_part_afresh() {
    let mut reveal = Reveal::new();
    reveal.step(0.0, "done", false, false);
    reveal.reset();
    assert_eq!(reveal.shown("done"), "");
    assert!(reveal.step(0.0, "next one", true, false), "a short live text grows from nothing");
    assert_eq!(reveal.shown("next one"), "");
}
