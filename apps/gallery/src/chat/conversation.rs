//! Conversation.
//!
//! All of it together: write a message and the gallery answers.
//!
//! A [`VirtualTimeline`] of the transcript (the user's [`UserBubble`]s, the assistant's turns spaced by
//! [`gap_before`]) over a [`Composer`]. A turn is an [`ActivityGroup`] of what it did (its step
//! rows are [`ToolCall`]s: a read that opens to a few lines, and a search), then the [`Reply`]
//! and a [`TurnTail`] under it. Sending puts the message at the end and the gallery answers it:
//! the group runs (its label shimmers, shut: the app holds it open, so press it to see the
//! rows), the steps finish one after another, and the echo streams in through a [`Reveal`](sleipnir_chat::reveal::Reveal) with
//! [`Reply::streaming`] on, so an open `**bold` never shows its stars, while the tail says
//! Working. When the last word is down the tail seals into Copy and its meta, and the group
//! stops shimmering. The timeline follows its end all the while; scroll up and [`JumpToLatest`]
//! leads back. Copy under a reply marks it copied (an app would put the text on the clipboard
//! too). The mark stays until the next message is sent (or another reply is copied), not the
//! 1.5 s `TurnTail` suggests: Rune's `Tx` has no delayed callback, only `wake_after`/`wake_at`,
//! which wake the app's poll hook.
//!
//! **Commands and mentions**: a `/` at the start of the draft opens the Suggestions page's
//! commands and an `@` its files ([`Suggestions`] over the composer, steered from the field by a
//! [`Menu`]); sending `/clear` empties the transcript instead of answering it.
//!
//! **Time**: the steps and the chunks run on the app's frame clock, from a kernel system
//! (`conversation-pace`, registered by [`Conversation`], one of the app's `features`) that the
//! shell's poll hook runs each frame, as the Streaming page's does (`streaming-pace`). That one
//! is bound to its page's fixed answer and state, so this page has its own: the machine they
//! share in kind is [`turn::Turn`]. The system asks for the next frame while the reveal is
//! catching up or draining, wakes at the next step's end or chunk's time otherwise, and asks
//! for nothing once the turn is done. The reveal's Reduce Motion is the view's: the page
//! records it each time it draws (the system has no `Cx`).
//!
//! The state sits in a kernel slot (`CONVERSATION`) the feature registers (or the first
//! keystroke, press or scroll report fills): until then the page draws its start transcript.
//! At rest (its golden) the timeline shows the end of the start transcript over an empty
//! composer; the last reply there wears a shut group of what it did.
//!
//! Keys: the timeline `conversation` (its parts `conversation-<i>`, a turn's group
//! `conversation-<i>-activity` over its steps `conversation-<i>-activity-step-<j>`, its tail
//! `conversation-<i>-tail`), the jump `conversation-jump`, the composer `conversation-composer`,
//! its list `conversation-suggest` (rows `conversation-suggest-option-<id>`).

use std::borrow::Cow;
use std::cell::Cell;
use std::collections::BTreeSet;
use std::rc::Rc;
use std::time::Duration;

use rune::{Cx, El, KeyEvent, TextEdit, Tx, col};
use sleipnir_chat::activity::{ActivityGroup, Kind, Step};
use sleipnir_chat::composer::Composer;
use sleipnir_chat::message::{Reply, UserBubble};
use sleipnir_chat::suggest::{Menu, Suggestions, parse_slash};
use sleipnir_chat::timeline::{Follow, JumpToLatest, VirtualTimeline, jump_to_end, step};
use sleipnir_chat::tool::{Phase, ToolCall};
use sleipnir_chat::turn::{Part, Tail, TurnTail, gap_before};
use sleipnir_kernel::{Feature, KernelBuilder, Slot};
use sleipnir_shell::App;
use sleipnir_shell::tick::{stage, wake_in};
use sleipnir_ui::foundations::{RADIUS, SPACE, TextRole, Theme};
use sleipnir_ui::palette::Pal;

use super::suggestions::kept;

use crate::page::{page, section};
use turn::{Next, Stage, Turn};

mod turn;

/// The conversation's height in the page: the timeline takes what the composer leaves.
const DEMO_H: f32 = 520.0;
/// The faint line under every reply: who answered and how long it took.
const META: &str = "Gallery echo · instant";
/// What every turn's steps did: the file read, the lines it opens to, the pattern searched for
/// and how many places it was found.
const READ_SUBJECT: &str = "crates/sleipnir-chat/src/timeline/follow.rs";
const LISTING: [&str; 3] = ["pub enum Follow {", "    Following,", "    Detached { far: bool },"];
const SEARCH_SUBJECT: &str = "Follow";
const MATCHES: usize = 3;

/// The start transcript: a question, its answer, a run of two follow-ups and their answer.
const START: [(Who, &str); 5] = [
    (Who::User, "How does the timeline decide to follow its end?"),
    (
        Who::Assistant,
        "It steps a small machine with what the scroll reports:\n\n- **At the end**: it follows, and new messages show.\n- **Above it**: it holds still, and new ones wait below.\n- **A screen up**: *Jump to latest* shows.\n\n```rust\nlet follow = step(follow, event).0;\n```",
    ),
    (Who::User, "And if I scroll up while you answer?"),
    (Who::User, "Say, two screens up."),
    (Who::Assistant, "Then what you read stays where it is while the answer grows below, and the button at the bottom takes you back to it."),
];
/// The start transcript's replies that show what they did, shut.
const START_ACTIVITY: [usize; 1] = [4];

/// Who wrote a message.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Who {
    User,
    Assistant,
}

/// The page's state: the transcript, the composer's text, where the timeline holds, which reply
/// was copied, the turn being answered, and which folds are open.
pub struct ConversationState {
    messages: Vec<(Who, String)>,
    edit: TextEdit,
    /// The composer's suggestion list: its highlight, closed by hand.
    menu: Menu,
    follow: Follow,
    copied: Option<usize>,
    /// The turn under way, if one is: its reply's text is streaming in.
    turn: Option<Turn>,
    /// The replies that show what they did, and which of those hold their group open and their
    /// read step open.
    activity: BTreeSet<usize>,
    group_open: BTreeSet<usize>,
    read_open: BTreeSet<usize>,
    /// The view's Reduce Motion, as of its last draw.
    reduced: Cell<bool>,
}

impl Default for ConversationState {
    fn default() -> Self {
        Self {
            messages: START.iter().map(|(who, text)| (*who, (*text).to_owned())).collect(),
            edit: TextEdit::new(""),
            menu: Menu::default(),
            follow: Follow::default(),
            copied: None,
            turn: None,
            activity: START_ACTIVITY.into_iter().collect(),
            group_open: BTreeSet::new(),
            read_open: BTreeSet::new(),
            reduced: Cell::new(false),
        }
    }
}

/// The page's state, put in the kernel's slots by the feature (or the first keystroke, press or
/// report).
static CONVERSATION: Slot<ConversationState> = Slot::new();

/// The page's feature: its state's slot, and the system that steps the turn on the frame clock.
/// Listed in the gallery's `features`.
pub struct Conversation;

impl Feature<App> for Conversation {
    fn id(&self) -> &'static str {
        "gallery.conversation"
    }

    fn register(&self, b: &mut KernelBuilder<App>) {
        b.register_slot(&CONVERSATION);
        b.schedule(stage::REACT, "conversation-pace", poll);
    }
}

/// Steps the turn to the frame clock while one runs; a done turn is forgotten, its reply
/// settled as the transcript holds it.
fn poll(s: &mut App, now: f64, tx: &mut Tx) -> bool {
    if s.kernel.slots.try_untracked(&CONVERSATION).is_none_or(|st| st.turn.is_none()) {
        return false;
    }
    let st = s.kernel.slots.get_mut(&CONVERSATION);
    let ConversationState { messages, turn, reduced, .. } = st;
    let Some(live) = turn.as_mut() else { return false };
    let next = live.advance(now, messages.get(live.reply).map_or("", |(_, text)| text), reduced.get());
    if live.stage() == Stage::Done {
        *turn = None;
    }
    match next {
        Next::Frame => tx.wake_after(Duration::ZERO),
        Next::At(due) => wake_in(tx, now, due),
        Next::Idle => {}
    }
    true
}

fn state(s: &mut App) -> &mut ConversationState {
    s.kernel.slots.get_or_default(&CONVERSATION)
}

/// Puts `n` in `set` or takes it out.
fn hold(set: &mut BTreeSet<usize>, n: usize, on: bool) {
    if on {
        set.insert(n);
    } else {
        set.remove(&n);
    }
}

/// The gallery's answer to `text`: it quotes it back.
fn echo(text: &str) -> String {
    let quoted: Vec<String> = text.lines().map(|line| format!("> {line}")).collect();
    format!("You wrote:\n\n{}\n\nThe gallery answers **every message** with an echo, read from what it *looked at*.", quoted.join("\n"))
}

/// Send: the trimmed text goes to the end and the turn that answers it starts (its echo streams
/// in on the frame clock), the field empties and the timeline follows again.
fn send(s: &mut App, tx: &mut Tx) {
    let st = state(s);
    let text = st.edit.text.trim().to_owned();
    if text.is_empty() {
        return;
    }
    st.edit.clear();
    st.menu.reset();
    st.copied = None;
    if parse_slash(&text).is_some_and(|(name, _)| name == CLEAR) {
        st.messages.clear();
        st.activity.clear();
        st.group_open.clear();
        st.read_open.clear();
        st.turn = None;
        st.follow = Follow::Following;
        return;
    }
    st.messages.push((Who::Assistant, echo(&text)));
    st.messages.insert(st.messages.len() - 1, (Who::User, text));
    let reply = st.messages.len() - 1;
    st.activity.insert(reply);
    st.turn = Some(Turn::new(reply));
    st.follow = Follow::Following;
    jump_to_end(tx, "conversation");
    tx.wake_after(Duration::ZERO);
}

/// The command that empties the transcript.
const CLEAR: &str = "clear";

/// The composer's keys: while a list is open they steer it; the rest are the field's.
fn keys(s: &mut App, ev: &KeyEvent, _: &mut Tx) -> bool {
    let st = state(s);
    let rows = st.menu.open(&st.edit).map(|trigger| kept(&trigger)).unwrap_or_default();
    st.menu.key(ev, &mut st.edit, &rows)
}

/// What the turn that answered the reply at `i` has done: its stage, `Done` for a settled one.
fn stage_of(st: &ConversationState, i: usize) -> Stage {
    st.turn.as_ref().filter(|turn| turn.reply == i).map_or(Stage::Done, Turn::stage)
}

/// The lines the read step opens to.
fn listing(t: Theme, key: &str) -> El {
    col().key(format!("{key}-listing")).gap(SPACE.xxs).children(LISTING.map(|line| t.typeset(TextRole::Code, line)))
}

/// What the reply at `i` did: a read that opens to a few lines, then (once it starts) a search,
/// under one group. The steps show as they begin.
fn activity(t: Theme, st: &ConversationState, i: usize, reduced: bool) -> El {
    let key = format!("conversation-{i}-activity");
    let stage = stage_of(st, i);
    let phase = |running: bool| if running { Phase::Running } else { Phase::Completed };
    let (reading, searching) = (stage == Stage::Reading, stage == Stage::Searching);
    let read = ToolCall::new(format!("{key}-step-0"), "Read")
        .subject(READ_SUBJECT)
        .phase(phase(reading))
        .open(st.read_open.contains(&i))
        .body(listing(t, &key))
        .reduced_motion(reduced)
        .on_toggle(move |s: &mut App, open, _: &mut Tx| hold(&mut state(s).read_open, i, open));
    let mut steps = vec![Step::new(Kind::Read).running(reading)];
    let mut rows = vec![read.build(t)];
    if !reading {
        let search = ToolCall::new(format!("{key}-step-1"), "Search").subject(SEARCH_SUBJECT).phase(phase(searching)).reduced_motion(reduced);
        let search = if searching { search } else { search.count(MATCHES) };
        steps.push(Step::new(Kind::Search).running(searching));
        rows.push(search.build(t));
    }
    ActivityGroup::of(key, &steps)
        .rows(rows)
        .open(st.group_open.contains(&i))
        .reduced_motion(reduced)
        .on_toggle(move |s: &mut App, _: &mut Tx| {
            let st = state(s);
            let open = !st.group_open.contains(&i);
            hold(&mut st.group_open, i, open);
        })
        .build(t)
}

/// The parts of a message the transcript draws (it draws no notices).
#[derive(Clone, Copy)]
enum Drawn {
    User,
    Activity,
    Reply,
    Tail,
}

impl Drawn {
    fn part(self) -> Part {
        match self {
            Drawn::User => Part::User,
            Drawn::Activity => Part::Tool,
            Drawn::Reply => Part::Reply,
            Drawn::Tail => Part::Tail,
        }
    }
}

/// One row of the transcript: which part of message `i` it is, keyed `key`, and the room above
/// it.
struct Row {
    key: String,
    i: usize,
    part: Drawn,
    gap: f32,
}

/// A turn under way shows what the reveal lets through of what has arrived of reply `i`, and
/// whether more is arriving.
fn shown(st: &ConversationState, i: usize) -> (&str, bool) {
    let text = st.messages[i].1.as_str();
    let live = st.turn.as_ref().filter(|turn| turn.reply == i);
    live.map_or((text, false), |turn| (turn.shown(text), turn.streaming()))
}

/// The transcript's rows: each message spaced from the part before it, a reply's group over it
/// and its tail under it, a reply only once a word of it shows.
fn rows(st: &ConversationState) -> Vec<Row> {
    let mut rows = Vec::new();
    let mut prev = None;
    let mut push = |rows: &mut Vec<Row>, i: usize, part: Drawn, suffix: &str| {
        rows.push(Row { key: format!("conversation-{i}-{suffix}"), i, part, gap: gap_before(prev, part.part()) });
        prev = Some(part.part());
    };
    for (i, (who, _)) in st.messages.iter().enumerate() {
        match who {
            Who::User => push(&mut rows, i, Drawn::User, "row"),
            Who::Assistant => {
                if st.activity.contains(&i) {
                    push(&mut rows, i, Drawn::Activity, "activity-row");
                }
                if !shown(st, i).0.is_empty() {
                    push(&mut rows, i, Drawn::Reply, "row");
                }
                push(&mut rows, i, Drawn::Tail, "tail-row");
            }
        }
    }
    rows
}

/// Row `row`'s element, from the state it was projected from.
fn row_view(t: Theme, st: &ConversationState, row: &Row, reduced: bool) -> El {
    let i = row.i;
    let key = format!("conversation-{i}");
    let body = match row.part {
        Drawn::User => {
            let above = i > 0 && st.messages[i - 1].0 == Who::User;
            let below = st.messages.get(i + 1).is_some_and(|(next, _)| *next == Who::User);
            UserBubble::new(key, st.messages[i].1.clone()).joins(above, below).build(t)
        }
        Drawn::Activity => activity(t, st, i, reduced),
        Drawn::Reply => {
            let (words, arriving) = shown(st, i);
            Reply::new(key, words).streaming(arriving).build(t)
        }
        Drawn::Tail => {
            let tail = if st.turn.as_ref().is_some_and(|turn| turn.reply == i) {
                TurnTail::new(format!("{key}-tail")).state(Tail::working())
            } else {
                TurnTail::new(format!("{key}-tail"))
                    .state(Tail::done().meta(META))
                    .copied(st.copied == Some(i))
                    .on_copy(move |s: &mut App, _: &mut Tx| state(s).copied = Some(i))
            };
            tail.reduced_motion(reduced).build(t)
        }
    };
    // Padding, not a margin: the timeline stacks rows by their heights.
    col().w_full().pt(row.gap).child(body)
}

/// The composer's list, onto `layer`, while a trigger at the caret holds it open.
fn suggestions(t: Theme, st: &ConversationState, layer: &mut Vec<El>) {
    let Some(trigger) = st.menu.open(&st.edit) else { return };
    let rows = kept(&trigger);
    Suggestions::new("conversation-suggest", "conversation-composer")
        .kind(trigger.kind)
        .items(&rows)
        .active(st.menu.active(rows.len()))
        .on_pick(|s: &mut App, id: &str, tx: &mut Tx| {
            let st = state(s);
            let rows = st.menu.open(&st.edit).map(|trigger| kept(&trigger)).unwrap_or_default();
            st.menu.pick(&mut st.edit, &rows, id);
            tx.focus("conversation-composer-text", true);
        })
        .on_active(|s: &mut App, i| state(s).menu.set_active(i))
        .on_close(|s: &mut App| state(s).menu.close())
        .build(t, layer);
}

fn demo(t: Theme, st: &ConversationState, reduced: bool, layer: &mut Vec<El>) -> El {
    let jump = JumpToLatest::new("conversation-jump")
        .shown(st.follow.far())
        .on_press_tx(|s: &mut App, tx: &mut Tx| {
            state(s).follow = Follow::Following;
            jump_to_end(tx, "conversation");
        })
        .build(t);
    let projection = Rc::new(rows(st));
    let keyed = projection.clone();
    let timeline = VirtualTimeline::new(
        "conversation",
        projection.len(),
        move |_: &App, j| Cow::Owned(keyed[j].key.clone()),
        move |s: &App, j, t| {
            let start;
            let st = match s.kernel.slots.try_get(&CONVERSATION) {
                Some(st) => st,
                None => {
                    start = ConversationState::default();
                    &start
                }
            };
            row_view(t, st, &projection[j], reduced)
        },
    )
    .label("Conversation")
    .following(st.follow.following())
    .over(jump)
    .on_event(|s: &mut App, ev| {
        let st = state(s);
        st.follow = step(std::mem::take(&mut st.follow), ev).0;
    })
    .build(t);
    let composer = Composer::new("conversation-composer", &st.edit)
        .on_edit(|s: &mut App| &mut state(s).edit)
        .on_submit(send)
        .on_key(keys)
        .reduced_motion(reduced)
        .build(t);
    suggestions(t, st, layer);
    col()
        .key("conversation-frame")
        .w_full()
        .h(DEMO_H)
        .radius(RADIUS.lg)
        .clip_rounded(RADIUS.lg)
        .fill(t.k.c.bg_base)
        .border(t.hair, t.border_muted())
        .child(timeline)
        .child(composer)
}

pub fn page_view(s: &App, p: &Pal, cx: &mut Cx<App>, layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    let start;
    let st = match s.kernel.slots.try_get(&CONVERSATION) {
        Some(st) => st,
        None => {
            start = ConversationState::default();
            &start
        }
    };
    st.reduced.set(cx.is_reduced_motion());
    page(
        t,
        "chat-conversation",
        "Conversation",
        "All of it together: write a message and the gallery answers.",
        vec![section(
            t,
            "section-conversation",
            "Write below and press Enter; scroll up to read and the way back shows",
            demo(t, st, cx.is_reduced_motion(), layer),
        )],
    )
}

#[cfg(test)]
mod tests;
