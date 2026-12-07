//! Conversation.
//!
//! All of it together: write a message and the gallery answers.
//!
//! A [`Timeline`] of the transcript (the user's [`UserBubble`]s, the assistant's [`Reply`]s each
//! with a [`TurnTail`] under it, spaced by [`gap_before`]) over a [`Composer`]. Sending puts the
//! message at the end and the gallery answers it with an echo at once, so the timeline follows
//! its end; scroll up and [`JumpToLatest`] leads back. Copy under a reply marks it copied (an
//! app would put the text on the clipboard too). The mark stays until the next message is sent
//! (or another reply is copied), not the 1.5 s `TurnTail` suggests: Rune's `Tx` has no delayed
//! callback, only `wake_after`/`wake_at`, which wake the app's poll hook, so timing it out takes
//! a kernel system registered by a feature in `lib.rs`; a page that fills its state lazily has
//! none. An app with that hook clears `copied` after [`SHOW_SECS`](orcflow_ui::feedback::copied::SHOW_SECS).
//! The state sits in a kernel slot
//! (`CONVERSATION`) the first keystroke, press or scroll report fills: until then the page
//! draws its start transcript, so it needs no feature in `lib.rs`. At rest (its golden) the
//! timeline shows the end of the start transcript over an empty composer.
//!
//! Keys: the timeline `conversation` (its parts `conversation-<i>`, a reply's tail
//! `conversation-<i>-tail`), the jump `conversation-jump`, the composer `conversation-composer`.

use orcflow_chat::composer::Composer;
use orcflow_chat::message::{Reply, UserBubble};
use orcflow_chat::timeline::{Follow, JumpToLatest, Timeline, jump_to_end, step};
use orcflow_chat::turn::{Part, Tail, TurnTail, gap_before};
use orcflow_kernel::Slot;
use orcflow_shell::App;
use orcflow_ui::foundations::{RADIUS, Theme};
use orcflow_ui::palette::Pal;
use rune::{Cx, El, TextEdit, Tx, col};

use crate::page::{page, section};

/// The conversation's height in the page: the timeline takes what the composer leaves.
const DEMO_H: f32 = 520.0;
/// The faint line under every reply: who answered and how long it took.
const META: &str = "Gallery echo · instant";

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

/// Who wrote a message.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Who {
    User,
    Assistant,
}

/// The page's state: the transcript, the composer's text, where the timeline holds and which
/// reply was copied.
pub struct ConversationState {
    messages: Vec<(Who, String)>,
    edit: TextEdit,
    follow: Follow,
    copied: Option<usize>,
}

impl Default for ConversationState {
    fn default() -> Self {
        Self {
            messages: START.iter().map(|(who, text)| (*who, (*text).to_owned())).collect(),
            edit: TextEdit::new(""),
            follow: Follow::default(),
            copied: None,
        }
    }
}

/// The page's state, put in the kernel's slots by the first keystroke, press or report.
static CONVERSATION: Slot<ConversationState> = Slot::new();

fn state(s: &mut App) -> &mut ConversationState {
    s.kernel.slots.get_or_default(&CONVERSATION)
}

/// The gallery's answer to `text`: it quotes it back.
fn echo(text: &str) -> String {
    let quoted: Vec<String> = text.lines().map(|line| format!("> {line}")).collect();
    format!("You wrote:\n\n{}\n\nThe gallery answers every message with an echo.", quoted.join("\n"))
}

/// Send: the trimmed text and its echo go to the end, the field empties and the timeline
/// follows again.
fn send(s: &mut App, tx: &mut Tx) {
    let st = state(s);
    let text = st.edit.text.trim().to_owned();
    if text.is_empty() {
        return;
    }
    st.edit.clear();
    st.copied = None;
    st.messages.push((Who::Assistant, echo(&text)));
    let reply = st.messages.len() - 1;
    st.messages.insert(reply, (Who::User, text));
    st.follow = Follow::Following;
    jump_to_end(tx, "conversation");
}

/// The rhythm's part for a message.
fn part(who: Who) -> Part {
    match who {
        Who::User => Part::User,
        Who::Assistant => Part::Reply,
    }
}

/// The transcript's rows: each message spaced from the part before it, a reply's tail under it.
fn rows(t: Theme, st: &ConversationState, reduced: bool) -> Vec<El> {
    let mut rows = Vec::new();
    let mut prev = None;
    for (i, (who, text)) in st.messages.iter().enumerate() {
        let gap = gap_before(prev, part(*who));
        let key = format!("conversation-{i}");
        match who {
            Who::User => {
                let above = i > 0 && st.messages[i - 1].0 == Who::User;
                let below = st.messages.get(i + 1).is_some_and(|(next, _)| *next == Who::User);
                rows.push(col().key(format!("{key}-row")).w_full().mt(gap).child(UserBubble::new(key, text.clone()).joins(above, below).build(t)));
                prev = Some(Part::User);
            }
            Who::Assistant => {
                rows.push(col().key(format!("{key}-row")).w_full().mt(gap).child(Reply::new(key.clone(), text.clone()).build(t)));
                let tail = TurnTail::new(format!("{key}-tail"))
                    .state(Tail::done().meta(META))
                    .copied(st.copied == Some(i))
                    .reduced_motion(reduced)
                    .on_copy(move |s: &mut App, _: &mut Tx| state(s).copied = Some(i))
                    .build(t);
                rows.push(col().key(format!("{key}-tail-row")).w_full().mt(gap_before(Some(Part::Reply), Part::Tail)).child(tail));
                prev = Some(Part::Tail);
            }
        }
    }
    rows
}

fn demo(t: Theme, st: &ConversationState, reduced: bool) -> El {
    let jump = JumpToLatest::new("conversation-jump")
        .shown(st.follow.far())
        .on_press_tx(|s: &mut App, tx: &mut Tx| {
            state(s).follow = Follow::Following;
            jump_to_end(tx, "conversation");
        })
        .build(t);
    let timeline = Timeline::new("conversation", rows(t, st, reduced))
        .label("Conversation")
        .following(st.follow.following())
        .over(jump)
        .on_event(|s: &mut App, ev| {
            let st = state(s);
            st.follow = step(std::mem::take(&mut st.follow), ev).0;
        })
        .build(t);
    let composer =
        Composer::new("conversation-composer", &st.edit).on_edit(|s: &mut App| &mut state(s).edit).on_submit(send).reduced_motion(reduced).build(t);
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

pub fn page_view(s: &App, p: &Pal, cx: &mut Cx<App>, _layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    let start;
    let st = match s.kernel.slots.try_get(&CONVERSATION) {
        Some(st) => st,
        None => {
            start = ConversationState::default();
            &start
        }
    };
    page(
        t,
        "chat-conversation",
        "Conversation",
        "All of it together: write a message and the gallery answers.",
        vec![section(
            t,
            "section-conversation",
            "Write below and press Enter; scroll up to read and the way back shows",
            demo(t, st, cx.is_reduced_motion()),
        )],
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::DEF;
    use orcflow_shell::testing::{click, press, runtime_for, shown, type_text};
    use orcflow_shell::views;
    use rune::{Key, Mods, Runtime};

    /// Enough frames for the transcript to lay out and the timeline to land on its end.
    const SETTLE: usize = 120;
    const FRAME: f64 = 1.0 / 60.0;

    fn settle(rt: &mut Runtime<App>) {
        for _ in 0..SETTLE {
            rt.frame(FRAME);
        }
    }

    fn opened(dark: bool) -> Runtime<App> {
        let mut rt = runtime_for(App::new(&DEF), dark);
        rt.update(|s, _| views::open(s, "chat-conversation"));
        settle(&mut rt);
        rt
    }

    fn rect(rt: &Runtime<App>, key: &str) -> Option<[f32; 4]> {
        rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key) && !e.exiting).map(|e| e.rect)
    }

    /// Whether `key` shows inside the timeline's viewport.
    fn in_view(rt: &Runtime<App>, key: &str) -> bool {
        let (Some(view), Some(r)) = (rect(rt, "conversation"), rect(rt, key)) else { return false };
        r[1] < view[1] + view[3] && r[1] + r[3] > view[1]
    }

    fn label(rt: &Runtime<App>, key: &str) -> Option<String> {
        rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key) && !e.exiting).and_then(|e| e.label)
    }

    fn sent(rt: &mut Runtime<App>, text: &str) {
        click(rt, "conversation-composer-text");
        type_text(rt, text);
        press(rt, Key::Enter, Mods::default());
        settle(rt);
    }

    #[test]
    fn gallery_chat_conversation_rests_on_the_end_of_its_transcript() {
        for dark in [true, false] {
            let rt = opened(dark);
            for key in ["conversation", "conversation-0", "conversation-1-tail", "conversation-composer", "conversation-composer-submit"] {
                assert!(shown(&rt, key), "{key} on the page");
            }
            assert!(in_view(&rt, "conversation-4-tail"), "the last reply's tail shows: the timeline holds its end");
            assert!(!shown(&rt, "conversation-jump-button"), "no way back while at the end");
            assert!(rt.state.kernel.slots.try_get(&CONVERSATION).is_none_or(|st| st.messages.len() == START.len()));
        }
    }

    #[test]
    fn gallery_chat_conversation_sending_answers_at_the_end_and_follows_it() {
        let mut rt = opened(true);
        sent(&mut rt, "hello");
        let st = rt.state.kernel.slots.try_get(&CONVERSATION).expect("sending filled the slot");
        assert_eq!(st.messages.len(), START.len() + 2);
        assert_eq!(st.messages[START.len()], (Who::User, "hello".to_owned()));
        assert_eq!(st.messages[START.len() + 1].0, Who::Assistant);
        assert!(st.edit.text.is_empty(), "the field emptied");
        assert!(in_view(&rt, &format!("conversation-{}-tail", START.len() + 1)), "the echo's tail shows at the end");
    }

    #[test]
    fn gallery_chat_conversation_a_blank_message_sends_nothing() {
        let mut rt = opened(true);
        sent(&mut rt, "   ");
        assert!(rt.state.kernel.slots.try_get(&CONVERSATION).is_none_or(|st| st.messages.len() == START.len()));
    }

    #[test]
    fn gallery_chat_conversation_copy_marks_its_reply_copied() {
        let mut rt = opened(true);
        click(&mut rt, "conversation-4-tail-copy");
        settle(&mut rt);
        assert_eq!(rt.state.kernel.slots.try_get(&CONVERSATION).and_then(|st| st.copied), Some(4));
    }

    #[test]
    fn gallery_chat_conversation_a_run_of_bubbles_joins_and_the_echo_quotes_every_line() {
        assert_eq!(echo("a\nb"), "You wrote:\n\n> a\n> b\n\nThe gallery answers every message with an echo.");
        let rt = opened(true);
        let (Some(first), Some(second)) = (rect(&rt, "conversation-2-bubble"), rect(&rt, "conversation-3-bubble")) else {
            panic!("both bubbles of the run show")
        };
        let gap = second[1] - (first[1] + first[3]);
        assert_eq!(gap, gap_before(Some(Part::User), Part::User), "a run's gap is the rhythm's, paid once");
        assert_eq!(gap, orcflow_chat::turn::rhythm::RUN);
    }

    #[test]
    fn gallery_chat_conversation_copied_stays_until_the_next_message_is_sent() {
        let mut rt = opened(true);
        click(&mut rt, "conversation-4-tail-copy");
        settle(&mut rt);
        assert_eq!(label(&rt, "conversation-4-tail-copy").as_deref(), Some("Copied"));
        click(&mut rt, "conversation-1-tail-copy");
        settle(&mut rt);
        assert_eq!(label(&rt, "conversation-4-tail-copy").as_deref(), Some("Copy"), "copying another moves the mark");
        assert_eq!(label(&rt, "conversation-1-tail-copy").as_deref(), Some("Copied"));
        sent(&mut rt, "hello");
        assert_eq!(rt.state.kernel.slots.try_get(&CONVERSATION).and_then(|st| st.copied), None, "sending clears it");
        assert_eq!(label(&rt, "conversation-1-tail-copy").as_deref(), Some("Copy"));
    }
}
