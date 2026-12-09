//! Long conversation.
//!
//! Two thousand messages on a `VirtualTimeline`: only the rows near the view are built, so the
//! page costs what a short one does, and it follows, holds still and jumps back as the
//! `Timeline` page does. Add 100 lands a hundred messages at the end at once; Reset puts the
//! two thousand back.
//!
//! The rows are built from the page's state by index (`row(s, i, t)`), not handed over built;
//! the count and where the timeline holds sit in a kernel slot (`LONG`) that the first report or
//! press fills: until then the page draws its start values.

use std::borrow::Cow;

use orcflow_chat::timeline::{JumpToLatest, VirtualTimeline, follow, jump_to_end};
use orcflow_kernel::Slot;
use orcflow_shell::App;
use orcflow_ui::elements::{Button, ButtonVariant};
use orcflow_ui::foundations::{RADIUS, SPACE, TextRole, Theme};
use orcflow_ui::palette::Pal;
use rune::{Cx, El, Tx, col, row};

use crate::page::{page, section};

use follow::Follow;

/// How many messages the conversation starts with.
const START_ROWS: usize = 2000;
/// How many Add lands at once.
const BATCH: usize = 100;
/// The timeline's height in the page.
const DEMO_H: f32 = 340.0;
/// What a message not yet drawn counts as: a name line over one or two lines of text.
const ESTIMATE: f32 = 72.0;
/// A message's text: the lines it cycles through, so heights differ.
const LINES: [&str; 4] = [
    "Short.",
    "A reply of medium length that wraps once the column is narrow enough to need a second line.",
    "Only the messages near the view are built; the rest are counted, not drawn.",
    "A longer one: the timeline holds its end while it follows, keeps the rows above where you left them when it does not, and shows a way back once you are more than a screen up.",
];

/// The page's state: how many messages there are, and where the timeline holds.
#[derive(Default)]
pub struct LongState {
    /// Messages added to the start ones.
    added: usize,
    follow: Follow,
    /// How many times Reset removed messages: the timeline's `version`, as removing rows asks.
    resets: u64,
}

impl LongState {
    fn rows(&self) -> usize {
        START_ROWS + self.added
    }
}

/// The page's state, put in the kernel's slots by the first report or press.
static LONG: Slot<LongState> = Slot::new();

/// Runs `f` on the page's state, creating it on first use.
fn with_state(s: &mut App, f: impl FnOnce(&mut LongState)) {
    f(s.kernel.slots.get_or_default(&LONG));
}

/// What the status line says of where the timeline holds.
fn status(f: &Follow) -> &'static str {
    match f {
        Follow::Following => "Following the end: new messages show",
        Follow::Detached { far: false } | Follow::Anchored { far: false, .. } => "Reading above: new messages wait below",
        Follow::Detached { far: true } | Follow::Anchored { far: true, .. } => "More than a screen up: Jump to latest shows",
    }
}

fn row_key(i: usize) -> String {
    format!("long-row-{i}")
}

/// Message `i`: who spoke over its words.
fn message(t: Theme, i: usize) -> El {
    let who = if i.is_multiple_of(2) { "You" } else { "Assistant" };
    let key = row_key(i);
    col()
        .w_full()
        .py(SPACE.sm)
        .gap(SPACE.xxs)
        .child(t.typeset(TextRole::Strong, format!("{who} · {}", i + 1)).key(format!("{key}-who")))
        .child(t.typeset(TextRole::Body, LINES[i % LINES.len()]).wrap().w_full().key(format!("{key}-text")))
}

fn control(t: Theme, key: &str, label: &str, f: impl Fn(&mut LongState, &mut Tx) + 'static) -> El {
    Button::new(label)
        .variant(ButtonVariant::Neutral)
        .on_press(move |s: &mut App, tx: &mut Tx| with_state(s, |st| f(st, tx)))
        .build(t.k)
        .key(key.to_owned())
}

fn demo(t: Theme, state: &LongState) -> El {
    let jump = JumpToLatest::new("long-jump")
        .shown(state.follow.far())
        .on_press_tx(|s: &mut App, tx: &mut Tx| {
            with_state(s, |st| st.follow = Follow::Following);
            jump_to_end(tx, "long");
        })
        .build(t);
    let timeline = VirtualTimeline::new("long", state.rows(), |_: &App, i| Cow::Owned(row_key(i)), |_: &App, i, t| message(t, i))
        .estimate(ESTIMATE)
        .append_only()
        .version(state.resets)
        .label("Long conversation")
        .following(state.follow.following())
        .over(jump)
        .on_event(|s: &mut App, ev| with_state(s, |st| st.follow = follow::step(std::mem::take(&mut st.follow), ev).0))
        .build(t);
    let frame = col()
        .key("long-frame")
        .w_full()
        .h(DEMO_H)
        .radius(RADIUS.lg)
        .clip_rounded(RADIUS.lg)
        .fill(t.k.c.bg_base)
        .border(t.hair, t.border_muted())
        .child(timeline);
    let controls = row()
        .key("long-controls")
        .gap(SPACE.sm)
        .center_y()
        .child(control(t, "long-add", "Add 100", |st, _| st.added += BATCH))
        .child(control(t, "long-reset", "Reset", |st, tx| {
            // A new conversation, not an edit of this one: it lands at once. (Animated, the
            // rows a long shrink brings back grow in under the pinned end and leave the view
            // short of it; not reduced outside this page yet, so not reported upstream.)
            tx.instant();
            *st = LongState { resets: st.resets + 1, ..LongState::default() };
        }))
        .child(t.typeset(TextRole::Description, status(&state.follow)).key("long-status"));
    col().key("long-demo").w_full().gap(SPACE.md).child(frame).child(controls)
}

pub fn page_view(s: &App, p: &Pal, cx: &mut Cx<App>, _layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    let start;
    let state = match s.kernel.slots.try_get(&LONG) {
        Some(state) => state,
        None => {
            start = LongState::default();
            &start
        }
    };
    page(
        t,
        "chat-long",
        "Long conversation",
        "Two thousand messages, built only near the view: it follows, holds still and jumps back as a short one does.",
        vec![section(t, "section-long", "Scroll far up, add a hundred, then jump back", demo(t, state))],
    )
}

#[cfg(test)]
mod tests;
