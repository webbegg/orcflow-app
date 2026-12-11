//! Numbers & timers.
//!
//! A number that rolls to a new value and a timer that ticks in place. The count is a
//! [`RollingNumber`] (the page formats it, as an app does): buttons add to it and its digits roll,
//! once from the left and once trailing, against the right edge, as a counter that grows. The
//! timers are [`LiveTimer`]s over `LiveText`s the page's state holds: a button sets one, and the
//! face repaints without rebuilding anything (the third counts down: the hour less the elapsed
//! time, its own `LiveText` set by the same buttons). Nothing ticks by itself, so a still of the page
//! (its golden) shows the values at rest.
//!
//! The state sits in a kernel slot (`NUMBERS`) that the first press fills: until then the page
//! draws its start values, so the page needs no feature in `lib.rs`.

use rune::{Cx, El, LiveText, Tx, col, el, row};
use sleipnir_kernel::Slot;
use sleipnir_shell::App;
use sleipnir_ui::elements::{Button, ButtonVariant};
use sleipnir_ui::foundations::{RADIUS, SPACE, TextRole, Theme, Tone};
use sleipnir_ui::palette::Pal;
use sleipnir_ui::typography::live_timer::{LiveTimer, clock_text};
use sleipnir_ui::typography::rolling_number::RollingNumber;

use crate::page::{page, section, tiles};

/// What the count starts at, and what its buttons add.
const START_COUNT: u32 = 1_284;
const ADD_ONE: u32 = 1;
const ADD_MANY: u32 = 100;

/// What the timers start at, in seconds (`12:34`, `1:02:03`), and what a press adds.
const START_ELAPSED: u64 = 12 * 60 + 34;
const START_LONG: u64 = 3600 + 2 * 60 + 3;
const ADD_SECOND: u64 = 1;
const ADD_MINUTE: u64 = 60;
/// What the countdown counts down from, in seconds: an hour, the room its face is built for.
const COUNTDOWN_FROM: u64 = 3600;

/// The countdown's text for `elapsed` seconds: the hour less them, never below zero.
fn time_left(elapsed: u64) -> String {
    clock_text(COUNTDOWN_FROM.saturating_sub(elapsed))
}

/// How many digits go between grouping separators.
const GROUP: usize = 3;

/// The width of the box the trailing count sits against the right of.
const TRAILING_W: f32 = 160.0;

/// The page's state: the count, the two clocks with the `LiveText`s that draw them, and the
/// time left (the countdown's own `LiveText`, set by the same buttons as the elapsed time).
pub struct NumbersState {
    count: u32,
    elapsed: u64,
    elapsed_text: LiveText,
    left_text: LiveText,
    long: u64,
    long_text: LiveText,
}

impl Default for NumbersState {
    fn default() -> Self {
        Self {
            count: START_COUNT,
            elapsed: START_ELAPSED,
            elapsed_text: LiveText::new(clock_text(START_ELAPSED)),
            left_text: LiveText::new(time_left(START_ELAPSED)),
            long: START_LONG,
            long_text: LiveText::new(clock_text(START_LONG)),
        }
    }
}

impl NumbersState {
    fn add_to_count(&mut self, by: u32) {
        self.count = self.count.saturating_add(by);
    }

    fn add_to_elapsed(&mut self, secs: u64) {
        self.elapsed = self.elapsed.saturating_add(secs);
        self.elapsed_text.set(clock_text(self.elapsed));
        self.left_text.set(time_left(self.elapsed));
    }

    fn reset(&mut self) {
        self.count = START_COUNT;
        self.elapsed = START_ELAPSED;
        self.elapsed_text.set(clock_text(START_ELAPSED));
        self.left_text.set(time_left(START_ELAPSED));
        self.long = START_LONG;
        self.long_text.set(clock_text(START_LONG));
    }
}

/// The page's state, put in the kernel's slots by the first press.
static NUMBERS: Slot<NumbersState> = Slot::new();

/// `n` as an app writes a count: grouped by thousands, `1,284`.
fn grouped(n: u32) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / GROUP);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(GROUP) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// Runs `f` on the page's state, creating it on the first press.
fn with_state(s: &mut App, f: impl FnOnce(&mut NumbersState)) {
    f(s.kernel.slots.get_or_default(&NUMBERS));
}

/// A piece under its caption.
fn captioned(t: Theme, key: &str, caption: &str, piece: El) -> El {
    col().key(key.to_owned()).gap(SPACE.xs).child(t.typeset(TextRole::Description, caption).key(format!("{key}-caption"))).child(piece)
}

/// A button that changes the page's state.
fn control(t: Theme, key: &str, label: &str, f: impl Fn(&mut NumbersState) + 'static) -> El {
    Button::new(label).variant(ButtonVariant::Neutral).on_press(move |s: &mut App, _: &mut Tx| with_state(s, &f)).build(t.k).key(key.to_owned())
}

fn count_controls(t: Theme) -> El {
    row()
        .key("numbers-count-controls")
        .gap(SPACE.sm)
        .child(control(t, "numbers-add-one", "Add 1", |n| n.add_to_count(ADD_ONE)))
        .child(control(t, "numbers-add-many", "Add 100", |n| n.add_to_count(ADD_MANY)))
        .child(control(t, "numbers-count-reset", "Reset", NumbersState::reset))
}

fn counts(t: Theme, state: &NumbersState, reduced: bool) -> El {
    let text = grouped(state.count);
    let number = |key: &str, role: TextRole| RollingNumber::new(key.to_owned(), text.clone()).role(role).reduced_motion(reduced);
    let edge = el()
        .key("numbers-trailing-box")
        .w(TRAILING_W)
        .px(SPACE.md)
        .py(SPACE.sm)
        .radius(RADIUS.md)
        .fill(t.k.c.bg_base)
        .border(t.hair, t.border_muted())
        .child(row().w_full().justify_end().child(number("numbers-trailing", TextRole::Clock).trailing().build(t)));
    let pieces = tiles(
        "numbers-counts",
        vec![
            captioned(t, "numbers-clock", "Clock, the default", number("numbers-count", TextRole::Clock).build(t)),
            captioned(t, "numbers-display", "Display", number("numbers-display-count", TextRole::Display).build(t)),
            captioned(t, "numbers-edge", "Trailing: it widens to the left", edge),
        ],
    );
    col().key("numbers-count-demo").gap(SPACE.lg).child(pieces).child(count_controls(t))
}

fn timers(t: Theme, state: &NumbersState) -> El {
    let face = |key: &str, live: &LiveText| LiveTimer::new(key.to_owned(), live).label("Elapsed time").build(t);
    let pieces = tiles(
        "numbers-timers",
        vec![
            captioned(t, "numbers-short", "m:ss and mm:ss", face("numbers-elapsed", &state.elapsed_text)),
            captioned(t, "numbers-hours", "h:mm:ss", face("numbers-long", &state.long_text)),
            captioned(
                t,
                "numbers-danger",
                "In a tone, with room for an hour",
                LiveTimer::new("numbers-warning", &state.left_text).tone(Tone::Danger).max_secs(COUNTDOWN_FROM).label("Time left").build(t),
            ),
        ],
    );
    let controls = row()
        .key("numbers-timer-controls")
        .gap(SPACE.sm)
        .child(control(t, "numbers-add-second", "Add 1 second", |n| n.add_to_elapsed(ADD_SECOND)))
        .child(control(t, "numbers-add-minute", "Add 1 minute", |n| n.add_to_elapsed(ADD_MINUTE)));
    col().key("numbers-timer-demo").gap(SPACE.lg).child(pieces).child(controls)
}

pub fn page_view(s: &App, p: &Pal, cx: &mut Cx<App>, _layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    let start;
    let state = match s.kernel.slots.try_get(&NUMBERS) {
        Some(state) => state,
        None => {
            start = NumbersState::default();
            &start
        }
    };
    let reduced = cx.is_reduced_motion();
    page(
        t,
        "numbers",
        "Numbers & timers",
        "Digits that change without a jump: a count rolls to its new value, a timer ticks without a rebuild.",
        vec![
            section(t, "section-counts", "Rolling numbers: add to the count and its digits roll", counts(t, state, reduced)),
            section(t, "section-timers", "Live timers: a tick repaints the face and rebuilds nothing", timers(t, state)),
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::Runtime;
    use sleipnir_shell::testing::{click, runtime_for, shown};
    use sleipnir_shell::views;

    /// Frames for the page's rows to lay out, and for a roll to rest.
    const SETTLE: usize = 120;
    const FRAME: f64 = 1.0 / 60.0;

    fn opened() -> Runtime<App> {
        let mut rt = runtime_for(App::new(&crate::DEF), true);
        rt.update(|s, _| views::open(s, "numbers"));
        settle(&mut rt);
        rt
    }

    fn settle(rt: &mut Runtime<App>) {
        for _ in 0..SETTLE {
            rt.frame(FRAME);
        }
    }

    fn text_of(rt: &Runtime<App>, key: &str) -> Option<String> {
        rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key) && !e.exiting).and_then(|e| e.text)
    }

    #[test]
    fn gallery_numbers_groups_a_count_by_thousands() {
        for (n, shown) in [(0, "0"), (999, "999"), (1_000, "1,000"), (1_284, "1,284"), (12_345, "12,345"), (1_234_567, "1,234,567")] {
            assert_eq!(grouped(n), shown);
        }
    }

    #[test]
    fn gallery_numbers_page_shows_counts_and_timers_at_rest() {
        let rt = opened();
        for key in
            ["numbers-count", "numbers-display-count", "numbers-trailing", "numbers-elapsed", "numbers-long", "numbers-add-one", "numbers-add-second"]
        {
            assert!(shown(&rt, key), "{key} on the page");
        }
        assert_eq!(text_of(&rt, "numbers-count").as_deref(), Some("1,284"));
        assert_eq!(text_of(&rt, "numbers-elapsed").as_deref(), Some("12:34"));
        assert_eq!(text_of(&rt, "numbers-long").as_deref(), Some("1:02:03"));
        assert_eq!(text_of(&rt, "numbers-warning").as_deref(), Some("47:26"), "the countdown is the hour less the elapsed time");
    }

    #[test]
    fn gallery_numbers_time_left_is_the_hour_less_the_elapsed_time_and_stops_at_zero() {
        for (elapsed, left) in
            [(0, "1:00:00"), (START_ELAPSED, "47:26"), (COUNTDOWN_FROM - 1, "0:01"), (COUNTDOWN_FROM, "0:00"), (COUNTDOWN_FROM + 90, "0:00")]
        {
            assert_eq!(time_left(elapsed), left, "{elapsed} s elapsed");
        }
    }

    #[test]
    fn gallery_numbers_adding_rolls_the_count_to_its_new_value() {
        let mut rt = opened();
        click(&mut rt, "numbers-add-many");
        settle(&mut rt);
        assert_eq!(text_of(&rt, "numbers-count").as_deref(), Some("1,384"));
        assert_eq!(text_of(&rt, "numbers-trailing").as_deref(), Some("1,384"));
        assert_eq!(rt.state.kernel.slots.get_or_default(&NUMBERS).count, START_COUNT + ADD_MANY);
        click(&mut rt, "numbers-count-reset");
        settle(&mut rt);
        assert_eq!(text_of(&rt, "numbers-count").as_deref(), Some("1,284"), "reset puts it back");
    }

    #[test]
    fn gallery_numbers_a_press_ticks_the_timer_through_its_live_text() {
        let mut rt = opened();
        click(&mut rt, "numbers-add-minute");
        rt.frame(0.0);
        assert_eq!(text_of(&rt, "numbers-elapsed").as_deref(), Some("13:34"));
        assert_eq!(rt.state.kernel.slots.get_or_default(&NUMBERS).elapsed_text.get().as_ref(), "13:34");
        assert_eq!(text_of(&rt, "numbers-long").as_deref(), Some("1:02:03"), "the other clock is its own");
        assert_eq!(text_of(&rt, "numbers-warning").as_deref(), Some("46:26"), "the time left counts down as the elapsed time counts up");
        click(&mut rt, "numbers-count-reset");
        rt.frame(0.0);
        assert_eq!(text_of(&rt, "numbers-elapsed").as_deref(), Some("12:34"));
        assert_eq!(text_of(&rt, "numbers-warning").as_deref(), Some("47:26"), "reset puts it back");
    }

    #[test]
    fn gallery_numbers_before_a_press_the_page_draws_its_start_values_without_state() {
        let mut rt = opened();
        assert!(rt.state.kernel.slots.try_get(&NUMBERS).is_none(), "no slot until the first press");
        assert_eq!(text_of(&rt, "numbers-count").as_deref(), Some("1,284"));
        click(&mut rt, "numbers-add-one");
        settle(&mut rt);
        assert_eq!(text_of(&rt, "numbers-count").as_deref(), Some("1,285"), "the press fills the slot");
    }
}
