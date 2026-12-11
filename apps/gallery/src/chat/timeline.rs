//! Timeline.
//!
//! A conversation that follows its end while you are there, holds still while you read further up, and offers a way back.
//!
//! The conversation is forty placeholder rows the page's state holds, with the app's `Follow`
//! beside them: the timeline reports whether it shows its end and whether it stands a screen up,
//! and the page steps the machine with `follow::step`. Add message appends a row (the timeline
//! holds its end while it follows, and keeps the rows you read where they are when it does not);
//! the jump over the bottom edge shows only when far, and following again is a press away. At
//! rest the page shows the end of the conversation.
//!
//! The state sits in a kernel slot (`TIMELINE`) that the first report or press fills: until then
//! the page draws its start values.

use rune::{Cx, El, Tx, col, row};
use sleipnir_chat::timeline::{JumpToLatest, Timeline, follow, jump_to_end};
use sleipnir_kernel::Slot;
use sleipnir_shell::App;
use sleipnir_ui::elements::{Button, ButtonVariant};
use sleipnir_ui::foundations::{RADIUS, SPACE, TextRole, Theme};
use sleipnir_ui::palette::Pal;

use crate::page::{page, section};

use follow::Follow;

/// How many rows the conversation starts with.
const START_ROWS: usize = 40;
/// The timeline's height in the page.
const DEMO_H: f32 = 340.0;
/// A row's text: the three lines it cycles through, so heights differ.
const LINES: [&str; 3] = [
    "Short.",
    "A reply of medium length that wraps once the column is narrow enough to need a second line.",
    "A longer one: the timeline holds its end while it follows, keeps the rows above where you left them when it does not, and shows a way back once you are more than a screen up.",
];

/// The page's state: how many rows there are, and where the timeline holds.
#[derive(Default)]
pub struct TimelineState {
    /// Rows added to the start ones.
    added: usize,
    follow: Follow,
}

impl TimelineState {
    fn rows(&self) -> usize {
        START_ROWS + self.added
    }
}

/// The page's state, put in the kernel's slots by the first report or press.
static TIMELINE: Slot<TimelineState> = Slot::new();

/// Runs `f` on the page's state, creating it on first use.
fn with_state(s: &mut App, f: impl FnOnce(&mut TimelineState)) {
    f(s.kernel.slots.get_or_default(&TIMELINE));
}

/// What the status line says of where the timeline holds.
fn status(f: &Follow) -> &'static str {
    match f {
        Follow::Following => "Following the end: new messages show",
        Follow::Detached { far: false } | Follow::Anchored { far: false, .. } => "Reading above: new messages wait below",
        Follow::Detached { far: true } | Follow::Anchored { far: true, .. } => "More than a screen up: Jump to latest shows",
    }
}

/// Row `i`: who spoke over its words, the app's own element.
fn message(t: Theme, i: usize) -> El {
    let who = if i.is_multiple_of(2) { "You" } else { "Assistant" };
    col()
        .key(format!("timeline-row-{i}"))
        .w_full()
        .py(SPACE.sm)
        .gap(SPACE.xxs)
        .child(t.typeset(TextRole::Strong, format!("{who} · {}", i + 1)).key(format!("timeline-row-{i}-who")))
        .child(t.typeset(TextRole::Body, LINES[i % LINES.len()]).wrap().w_full().key(format!("timeline-row-{i}-text")))
}

fn control(t: Theme, key: &str, label: &str, f: impl Fn(&mut TimelineState) + 'static) -> El {
    Button::new(label).variant(ButtonVariant::Neutral).on_press(move |s: &mut App, _: &mut Tx| with_state(s, &f)).build(t.k).key(key.to_owned())
}

fn demo(t: Theme, state: &TimelineState) -> El {
    let rows = (0..state.rows()).map(|i| message(t, i)).collect();
    let jump = JumpToLatest::new("timeline-jump")
        .shown(state.follow.far())
        .on_press_tx(|s: &mut App, tx: &mut Tx| {
            with_state(s, |st| st.follow = Follow::Following);
            jump_to_end(tx, "timeline");
        })
        .build(t);
    let timeline = Timeline::new("timeline", rows)
        .label("Conversation")
        .following(state.follow.following())
        .over(jump)
        .on_event(|s: &mut App, ev| with_state(s, |st| st.follow = follow::step(std::mem::take(&mut st.follow), ev).0))
        .build(t);
    let frame = col()
        .key("timeline-frame")
        .w_full()
        .h(DEMO_H)
        .radius(RADIUS.lg)
        .clip_rounded(RADIUS.lg)
        .fill(t.k.c.bg_base)
        .border(t.hair, t.border_muted())
        .child(timeline);
    let controls = row()
        .key("timeline-controls")
        .gap(SPACE.sm)
        .center_y()
        .child(control(t, "timeline-add", "Add message", |st| st.added += 1))
        .child(control(t, "timeline-reset", "Reset", |st| *st = TimelineState::default()))
        .child(t.typeset(TextRole::Description, status(&state.follow)).key("timeline-status"));
    col().key("timeline-demo").w_full().gap(SPACE.md).child(frame).child(controls)
}

pub fn page_view(s: &App, p: &Pal, cx: &mut Cx<App>, _layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    let start;
    let state = match s.kernel.slots.try_get(&TIMELINE) {
        Some(state) => state,
        None => {
            start = TimelineState::default();
            &start
        }
    };
    page(
        t,
        "chat-timeline",
        "Timeline",
        "A conversation that follows its end while you are there, holds still while you read further up, and offers a way back.",
        vec![section(t, "section-timeline", "Add messages at the end, then scroll up and add more", demo(t, state))],
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::Runtime;
    use sleipnir_shell::testing::{click, runtime_for, shown};
    use sleipnir_shell::views;

    const FRAME: f64 = 1.0 / 60.0;
    /// A wheel turn that takes the view more than a screen up, and short of the top.
    const FAR_UP: f32 = 600.0;
    /// A wheel turn that leaves the end but stays within a screen.
    const A_LITTLE: f32 = 60.0;

    fn settle(rt: &mut Runtime<App>) {
        rt.frame(0.0);
        for _ in 0..600 {
            if !rt.frame(FRAME) {
                return;
            }
        }
        panic!("the page does not come to rest");
    }

    fn opened(dark: bool) -> Runtime<App> {
        let mut rt = runtime_for(App::new(&crate::DEF), dark);
        rt.update(|s, _| views::open(s, "chat-timeline"));
        settle(&mut rt);
        rt
    }

    fn rect(rt: &Runtime<App>, key: &str) -> [f32; 4] {
        rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key) && !e.exiting).unwrap_or_else(|| panic!("no {key}")).rect
    }

    fn wheel(rt: &mut Runtime<App>, dy: f32) {
        let r = rect(rt, "timeline-scroll");
        rt.wheel(r[0] + r[2] / 2.0, r[1] + r[3] / 4.0, dy);
        settle(rt);
    }

    fn status_is(rt: &Runtime<App>, words: &str) -> bool {
        sleipnir_shell::testing::has_text(rt, words)
    }

    /// Whether row `i`'s bottom sits at the bottom of the timeline's viewport (within its padding).
    fn row_at_end(rt: &Runtime<App>, i: usize) -> bool {
        let (view, row) = (rect(rt, "timeline-scroll"), rect(rt, &format!("timeline-row-{i}")));
        let gap = view[1] + view[3] - (row[1] + row[3]);
        (0.0..=2.0 * SPACE.lg).contains(&gap)
    }

    #[test]
    fn gallery_chat_timeline_at_rest_shows_the_end_of_the_conversation() {
        for dark in [false, true] {
            let rt = opened(dark);
            assert!(row_at_end(&rt, START_ROWS - 1), "the last row is at the bottom");
            assert!(rect(&rt, "timeline-row-0")[1] < rect(&rt, "timeline-scroll")[1], "the first is scrolled away");
            assert!(!shown(&rt, "timeline-jump-button"), "at the end there is no jump");
            assert!(status_is(&rt, "Following the end"));
        }
    }

    #[test]
    fn gallery_chat_timeline_adding_a_message_follows_the_end() {
        let mut rt = opened(false);
        for n in 1..=3 {
            click(&mut rt, "timeline-add");
            settle(&mut rt);
            assert_eq!(rt.state.kernel.slots.get_or_default(&TIMELINE).rows(), START_ROWS + n);
            assert!(row_at_end(&rt, START_ROWS + n - 1), "the new row shows at the bottom");
        }
    }

    #[test]
    fn gallery_chat_timeline_reading_above_holds_still_while_messages_land() {
        let mut rt = opened(false);
        wheel(&mut rt, A_LITTLE);
        assert!(status_is(&rt, "Reading above"), "{:?}", sleipnir_shell::testing::texts(&rt));
        let place = rect(&rt, "timeline-row-30")[1];
        click(&mut rt, "timeline-add");
        settle(&mut rt);
        assert_eq!(rect(&rt, "timeline-row-30")[1], place, "the rows you read have not moved");
        assert!(!row_at_end(&rt, START_ROWS), "and the new row waits below");
    }

    #[test]
    fn gallery_chat_timeline_the_jump_shows_only_when_far_and_leads_back() {
        let mut rt = opened(true);
        wheel(&mut rt, A_LITTLE);
        assert!(!shown(&rt, "timeline-jump-button"), "within a screen");
        wheel(&mut rt, FAR_UP);
        assert!(shown(&rt, "timeline-jump-button") && status_is(&rt, "Jump to latest shows"));
        click(&mut rt, "timeline-jump-button");
        settle(&mut rt);
        assert!(row_at_end(&rt, START_ROWS - 1), "it glided to the end");
        assert!(!shown(&rt, "timeline-jump-button") && status_is(&rt, "Following the end"));
        click(&mut rt, "timeline-add");
        settle(&mut rt);
        assert!(row_at_end(&rt, START_ROWS), "and follows again");
    }

    #[test]
    fn gallery_chat_timeline_reset_puts_the_conversation_back() {
        let mut rt = opened(false);
        click(&mut rt, "timeline-add");
        click(&mut rt, "timeline-reset");
        settle(&mut rt);
        assert_eq!(rt.state.kernel.slots.get_or_default(&TIMELINE).rows(), START_ROWS);
        assert!(row_at_end(&rt, START_ROWS - 1));
    }
}
