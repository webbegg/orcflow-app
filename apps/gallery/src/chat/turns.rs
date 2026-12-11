//! Turns.
//!
//! What sits under a turn: what it is doing while it runs, Copy once it is done, and the rhythm
//! between parts. Three [`TurnTail`]s live: one running, whose clock a button advances and whose
//! word another cycles between Working and Thinking; one done, whose Copy shows Copied (its
//! meta waits for the pointer or Tab); one interrupted. Then a column of placeholder parts
//! spaced by [`gap_before`].
//!
//! The state sits in a kernel slot (`TURNS`) that the first press fills: until then the page
//! draws its start values. Nothing ticks by itself and nothing times Copied out (an app clears
//! it after about a second and a half; here Reset does), so a still of the page, its golden,
//! shows everything at rest: the meta hidden, Copy not yet pressed.

use rune::{Cx, El, LiveText, Tx, col, el, row};
use sleipnir_chat::turn::{Part, Tail, TurnTail, gap_before};
use sleipnir_kernel::Slot;
use sleipnir_shell::App;
use sleipnir_ui::elements::{Button, ButtonVariant};
use sleipnir_ui::foundations::{RADIUS, SPACE, TextRole, Theme};
use sleipnir_ui::palette::Pal;
use sleipnir_ui::typography::clock_text;

use crate::page::{page, section};

/// What the running tail's clock starts at, in seconds, and what a press adds.
const START_ELAPSED: u64 = 42;
const ADD_SECOND: u64 = 1;
/// What Copy puts on the clipboard.
const SAMPLE_REPLY: &str = "Here is the plan: read the file, run the tests, then fix what fails.";
/// What the done tail's meta line says.
const META: &str = "Model · 1s";

/// Which word the running tail says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Word {
    Working,
    Thinking,
}

impl Word {
    fn other(self) -> Self {
        match self {
            Word::Working => Word::Thinking,
            Word::Thinking => Word::Working,
        }
    }

    fn tail(self) -> Tail {
        match self {
            Word::Working => Tail::working(),
            Word::Thinking => Tail::thinking(),
        }
    }
}

/// The page's state: the running tail's word and clock (with the `LiveText` that draws it), and
/// whether the done tail's Copy shows its check.
pub struct TurnsState {
    word: Word,
    elapsed: u64,
    clock: LiveText,
    copied: bool,
}

impl Default for TurnsState {
    fn default() -> Self {
        Self { word: Word::Working, elapsed: START_ELAPSED, clock: LiveText::new(clock_text(START_ELAPSED)), copied: false }
    }
}

impl TurnsState {
    fn add_to_elapsed(&mut self, secs: u64) {
        self.elapsed = self.elapsed.saturating_add(secs);
        self.clock.set(clock_text(self.elapsed));
    }

    fn reset(&mut self) {
        self.word = Word::Working;
        self.elapsed = START_ELAPSED;
        self.clock.set(clock_text(START_ELAPSED));
        self.copied = false;
    }
}

/// The page's state, put in the kernel's slots by the first press.
static TURNS: Slot<TurnsState> = Slot::new();

/// Runs `f` on the page's state, creating it on the first press.
fn with_state(s: &mut App, f: impl FnOnce(&mut TurnsState)) {
    f(s.kernel.slots.get_or_default(&TURNS));
}

/// A button that changes the page's state.
fn control(t: Theme, key: &str, label: &str, f: impl Fn(&mut TurnsState) + 'static) -> El {
    Button::new(label).variant(ButtonVariant::Neutral).on_press(move |s: &mut App, _: &mut Tx| with_state(s, &f)).build(t.k).key(key.to_owned())
}

/// A tail under its caption.
fn captioned(t: Theme, key: &str, caption: &str, tail: El) -> El {
    col().key(key.to_owned()).gap(SPACE.xs).child(t.typeset(TextRole::Description, caption).key(format!("{key}-caption"))).child(tail)
}

fn running(t: Theme, state: &TurnsState) -> El {
    let tail = TurnTail::new("turns-running").state(state.word.tail().elapsed(&state.clock)).build(t);
    let controls = row()
        .key("turns-running-controls")
        .gap(SPACE.sm)
        .child(control(t, "turns-add-second", "Add 1 second", |n| n.add_to_elapsed(ADD_SECOND)))
        .child(control(t, "turns-cycle", "Cycle status", |n| n.word = n.word.other()))
        .child(control(t, "turns-reset", "Reset", TurnsState::reset));
    col()
        .key("turns-running-demo")
        .gap(SPACE.lg)
        .child(captioned(t, "turns-running-box", "Running: a status word and its elapsed time", tail))
        .child(controls)
}

fn settled(t: Theme, state: &TurnsState, reduced: bool) -> El {
    let done = TurnTail::new("turns-done")
        .state(Tail::done().meta(META))
        .copied(state.copied)
        .reduced_motion(reduced)
        .on_copy(|s: &mut App, tx: &mut Tx| {
            tx.copy(SAMPLE_REPLY.to_owned());
            with_state(s, |n| n.copied = true);
        })
        .build(t);
    let interrupted = TurnTail::new("turns-interrupted").state(Tail::Interrupted).build(t);
    col()
        .key("turns-settled")
        .gap(SPACE.lg)
        .child(captioned(t, "turns-done-box", "Done: Copy, and the meta on hover or focus", done))
        .child(captioned(t, "turns-interrupted-box", "Stopped before its end: it says so, muted", interrupted))
}

/// The parts the rhythm demo spaces, in the order a conversation reads them.
const RHYTHM: [Part; 10] =
    [Part::User, Part::Reply, Part::Tool, Part::Reply, Part::Tail, Part::User, Part::User, Part::Reply, Part::Tail, Part::Notice];
/// The demo's column, and how wide a user's placeholder is of it.
const DEMO_W: f32 = 360.0;
const USER_W: f32 = 220.0;

/// What a placeholder says and how tall it stands, by part.
fn placeholder_of(part: Part) -> (&'static str, f32) {
    match part {
        Part::User => ("User", 36.0),
        Part::Reply => ("Reply", 48.0),
        Part::Tool => ("Tool call", 28.0),
        Part::Notice => ("Notice", 20.0),
        Part::Tail => ("Tail", 24.0),
    }
}

fn rhythm(t: Theme) -> El {
    let mut demo = col().key("turns-rhythm").w(DEMO_W);
    let mut prev = None;
    for (i, part) in RHYTHM.into_iter().enumerate() {
        let gap = gap_before(prev, part);
        let (name, height) = placeholder_of(part);
        let said = if prev.is_some() { format!("{name} · {gap} pt above") } else { name.to_owned() };
        let width = if part == Part::User { USER_W } else { DEMO_W };
        let block = el()
            .key(format!("turns-rhythm-{i}"))
            .w(width)
            .h(height)
            .px(SPACE.md)
            .radius(RADIUS.md)
            .fill(t.k.c.bg_base)
            .border(t.hair, t.border_muted())
            .child(row().w_full().h_full().center_y().child(t.typeset(TextRole::Meta, said)));
        let line = row().key(format!("turns-rhythm-row-{i}")).w_full().mt(gap);
        demo = demo.child(if part == Part::User { line.justify_end().child(block) } else { line.child(block) });
        prev = Some(part);
    }
    demo
}

pub fn page_view(s: &App, p: &Pal, cx: &mut Cx<App>, _layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    let start;
    let state = match s.kernel.slots.try_get(&TURNS) {
        Some(state) => state,
        None => {
            start = TurnsState::default();
            &start
        }
    };
    page(
        t,
        "chat-turns",
        "Turns",
        "What sits under a turn: what it is doing while it runs, Copy once it is done, and the rhythm between parts.",
        vec![
            section(t, "section-running", "Running: advance the clock, cycle the word", running(t, state)),
            section(t, "section-settled", "Settled: Copy shows Copied, the meta shows on hover or focus", settled(t, state, cx.is_reduced_motion())),
            section(t, "section-rhythm", "Rhythm: a user turn stands apart, a reply reads as one stretch, notices group", rhythm(t)),
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::Runtime;
    use sleipnir_shell::testing::{click, runtime_for, shown};
    use sleipnir_shell::views;

    /// Frames for the page's rows to lay out, and for a roll or a fade to rest.
    const SETTLE: usize = 120;
    const FRAME: f64 = 1.0 / 60.0;

    fn opened() -> Runtime<App> {
        let mut rt = runtime_for(App::new(&crate::DEF), true);
        rt.update(|s, _| views::open(s, "chat-turns"));
        settle(&mut rt);
        rt
    }

    fn settle(rt: &mut Runtime<App>) {
        for _ in 0..SETTLE {
            rt.frame(FRAME);
        }
    }

    fn of(rt: &Runtime<App>, key: &str) -> rune::ElementInfo {
        rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key) && !e.exiting).unwrap_or_else(|| panic!("no element keyed {key}"))
    }

    #[test]
    fn gallery_chat_turns_shows_three_tails_at_rest() {
        let rt = opened();
        for key in [
            "turns-running-word",
            "turns-running-elapsed",
            "turns-done-copy",
            "turns-done-meta",
            "turns-interrupted-interrupted",
            "turns-add-second",
            "turns-cycle",
            "turns-rhythm-0",
        ] {
            assert!(shown(&rt, key), "{key} on the page");
        }
        assert_eq!(of(&rt, "turns-running-word").label.as_deref(), Some("Working"));
        assert_eq!(of(&rt, "turns-running-elapsed").text.as_deref(), Some("0:42"));
        assert_eq!(of(&rt, "turns-done-copy").label.as_deref(), Some("Copy"));
        assert_eq!(of(&rt, "turns-done-meta").opacity, 0.0, "the meta is hidden at rest");
        assert!(rt.state.kernel.slots.try_get(&TURNS).is_none(), "no slot until the first press");
    }

    #[test]
    fn gallery_chat_turns_cycling_the_status_changes_the_word() {
        let mut rt = opened();
        click(&mut rt, "turns-cycle");
        settle(&mut rt);
        assert_eq!(of(&rt, "turns-running-word").label.as_deref(), Some("Thinking"));
        click(&mut rt, "turns-cycle");
        settle(&mut rt);
        assert_eq!(of(&rt, "turns-running-word").label.as_deref(), Some("Working"));
    }

    #[test]
    fn gallery_chat_turns_a_press_ticks_the_clock_through_its_live_text() {
        let mut rt = opened();
        click(&mut rt, "turns-add-second");
        rt.frame(0.0);
        assert_eq!(of(&rt, "turns-running-elapsed").text.as_deref(), Some("0:43"));
        assert_eq!(rt.state.kernel.slots.get_or_default(&TURNS).clock.get().as_ref(), "0:43");
        click(&mut rt, "turns-reset");
        rt.frame(0.0);
        assert_eq!(of(&rt, "turns-running-elapsed").text.as_deref(), Some("0:42"), "reset puts it back");
    }

    #[test]
    fn gallery_chat_turns_copy_shows_copied_until_reset() {
        let mut rt = opened();
        click(&mut rt, "turns-done-copy");
        settle(&mut rt);
        assert!(rt.state.kernel.slots.get_or_default(&TURNS).copied);
        assert_eq!(of(&rt, "turns-done-copy").label.as_deref(), Some("Copied"));
        click(&mut rt, "turns-reset");
        settle(&mut rt);
        assert_eq!(of(&rt, "turns-done-copy").label.as_deref(), Some("Copy"));
    }

    #[test]
    fn gallery_chat_turns_rhythm_demo_spaces_each_part_by_its_gap() {
        let rt = opened();
        for i in 1..RHYTHM.len() {
            let (above, below) = (of(&rt, &format!("turns-rhythm-{}", i - 1)).rect, of(&rt, &format!("turns-rhythm-{i}")).rect);
            let gap = below[1] - (above[1] + above[3]);
            let want = gap_before(Some(RHYTHM[i - 1]), RHYTHM[i]);
            assert!((gap - want).abs() < 0.01, "part {i} ({:?} after {:?}): {gap} against {want}", RHYTHM[i], RHYTHM[i - 1]);
        }
        let user = of(&rt, "turns-rhythm-0").rect;
        let reply = of(&rt, "turns-rhythm-1").rect;
        assert!(user[2] < reply[2] && user[0] > reply[0], "the user's turn sits at the end");
    }
}
