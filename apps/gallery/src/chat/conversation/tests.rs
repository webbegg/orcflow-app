use super::*;
use rune::{ElementInfo, Key, Mods, Runtime};
use sleipnir_chat::activity::label::label;
use sleipnir_shell::testing::{click, press, runtime_for, shown, texts, type_text};
use sleipnir_shell::views;

use crate::DEF;

/// Enough frames for the transcript to lay out and the timeline to land on its end.
const SETTLE: usize = 120;
/// Frames for a turn to end: its steps and a chunk every 0.12 s, with room.
const TURN_FRAMES: usize = 900;
const FRAME: f64 = 1.0 / 60.0;
/// The first message sent lands after the start transcript: the user's, then the reply.
const USER: usize = START.len();
const REPLY: usize = START.len() + 1;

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

fn info(rt: &Runtime<App>, key: &str) -> Option<ElementInfo> {
    rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key) && !e.exiting)
}

fn rect(rt: &Runtime<App>, key: &str) -> Option<[f32; 4]> {
    info(rt, key).map(|e| e.rect)
}

/// Whether `key` shows inside the timeline's viewport.
fn in_view(rt: &Runtime<App>, key: &str) -> bool {
    let (Some(view), Some(r)) = (rect(rt, "conversation"), rect(rt, key)) else { return false };
    r[1] < view[1] + view[3] && r[1] + r[3] > view[1]
}

fn label_of(rt: &Runtime<App>, key: &str) -> Option<String> {
    info(rt, key).and_then(|e| e.label)
}

fn st(rt: &Runtime<App>) -> &ConversationState {
    rt.state.kernel.slots.try_get(&CONVERSATION).expect("the slot is filled")
}

/// Types `text` into the composer and presses Enter, with a few frames for it to show.
fn send_text(rt: &mut Runtime<App>, text: &str) {
    click(rt, "conversation-composer-text");
    type_text(rt, text);
    press(rt, Key::Enter, Mods::default());
    for _ in 0..3 {
        rt.frame(FRAME);
    }
}

/// Frames until the turn is over; how many it took.
fn finish(rt: &mut Runtime<App>) -> usize {
    let frames = (0..TURN_FRAMES).position(|_| {
        rt.frame(FRAME);
        st(rt).turn.is_none()
    });
    let frames = frames.expect("the turn ends");
    settle(rt);
    frames
}

fn sent(rt: &mut Runtime<App>, text: &str) {
    send_text(rt, text);
    finish(rt);
}

/// Whether the group keyed `key` shimmers its label: a looping element inside its trigger.
fn shimmering(rt: &Runtime<App>, key: &str) -> bool {
    let Some(trigger) = rect(rt, &format!("{key}-trigger")) else { return false };
    rt.elements().iter().any(|e| {
        let (x, y) = (e.rect[0] + e.rect[2] / 2.0, e.rect[1] + e.rect[3] / 2.0);
        e.loop_phase.is_some() && !e.exiting && x >= trigger[0] && x <= trigger[0] + trigger[2] && y >= trigger[1] && y <= trigger[1] + trigger[3]
    })
}

/// Whether any text on screen holds literal Markdown stars.
fn stars(rt: &Runtime<App>) -> bool {
    texts(rt).iter().any(|t| t.contains("**"))
        || rt.elements().iter().any(|e| {
            !e.exiting && e.key.as_deref().is_some_and(|k| k.starts_with("conversation-")) && e.label.as_deref().is_some_and(|l| l.contains("**"))
        })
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
        assert!(rt.state.kernel.slots.try_get(&CONVERSATION).is_none_or(|st| st.messages.len() == START.len() && st.turn.is_none()));
    }
}

#[test]
fn gallery_chat_conversation_the_start_transcript_is_settled_with_one_shut_group() {
    let rt = opened(true);
    let steps = [Step::new(Kind::Read), Step::new(Kind::Search)];
    let trigger = info(&rt, "conversation-4-activity-trigger").expect("the last reply shows what it did");
    assert_eq!(trigger.label.as_deref(), Some(label(&steps).as_str()));
    assert_eq!(trigger.expanded, Some(false), "shut: the app holds it open");
    assert!(!shown(&rt, "conversation-4-activity-step-0"), "its rows are not mounted shut");
    assert!(!shimmering(&rt, "conversation-4-activity"), "settled, it is still");
    assert!(shown(&rt, "conversation-4-tail-copy") && !shown(&rt, "conversation-4-tail-word"), "its tail is settled");
    assert!(!shown(&rt, "conversation-1-activity"), "an earlier reply shows no group");
    assert!(shown(&rt, "conversation-4-row"), "the reply stands under its group");
    let (Some(group), Some(reply)) = (rect(&rt, "conversation-4-activity"), rect(&rt, "conversation-4-row")) else { panic!("both show") };
    assert!(group[1] < reply[1], "the group is over the reply");
}

#[test]
fn gallery_chat_conversation_at_rest_asks_for_no_frames() {
    let mut rt = opened(true);
    assert!(!rt.frame(FRAME) && !rt.has_pending_input() && !rt.live_pending() && rt.wake_deadline().is_none(), "no frame, input or wake left");
}

#[test]
fn gallery_chat_conversation_sending_shows_a_running_group_and_tail() {
    let mut rt = opened(true);
    send_text(&mut rt, "hello");
    let state = st(&rt);
    assert_eq!(state.messages[USER], (Who::User, "hello".to_owned()));
    assert_eq!(state.messages[REPLY].0, Who::Assistant);
    assert!(state.turn.as_ref().is_some_and(|turn| turn.reply == REPLY), "a turn answers it");
    let group = format!("conversation-{REPLY}-activity");
    assert!(shown(&rt, &group), "the reply's group stands in the timeline");
    assert!(shimmering(&rt, &group), "its label shimmers while a step runs");
    assert_eq!(info(&rt, &format!("{group}-trigger")).and_then(|e| e.expanded), Some(false), "shut by default");
    assert!(shown(&rt, &format!("conversation-{REPLY}-tail-word")), "the tail says what it is doing");
    assert!(!shown(&rt, &format!("conversation-{REPLY}-tail-copy")), "and offers no Copy yet");
    assert!(!shown(&rt, &format!("conversation-{REPLY}-row")), "no reply words before the steps are done");
    assert!(in_view(&rt, &group), "the timeline follows it");
}

#[test]
fn gallery_chat_conversation_frames_stream_the_reply_and_never_show_stars() {
    let mut rt = opened(true);
    send_text(&mut rt, "hello");
    let (mut sizes, mut drawn) = (Vec::new(), 0);
    for _ in 0..TURN_FRAMES {
        rt.frame(FRAME);
        let state = st(&rt);
        let Some(turn) = state.turn.as_ref() else { break };
        sizes.push(turn.shown(&state.messages[REPLY].1).len());
        assert!(!stars(&rt), "no literal ** while streaming, at {} bytes", sizes.last().copied().unwrap_or(0));
        drawn += usize::from(texts(&rt).iter().any(|t| t.contains("You wrote")));
    }
    let full = st(&rt).messages[REPLY].1.len();
    assert!(sizes.windows(2).all(|w| w[0] <= w[1]), "what shows never gets shorter");
    assert!(sizes.iter().filter(|n| **n > 0 && **n < full).count() > 5, "it passes through the middle over frames");
    assert!(drawn > 0, "the page draws the part that has come");
    assert!(st(&rt).turn.is_none(), "the turn ended");
    settle(&mut rt);
    assert!(texts(&rt).iter().any(|t| t.contains("every message")), "the whole reply shows at the end");
    assert!(!stars(&rt), "and its bold is bold, not starred");
}

#[test]
fn gallery_chat_conversation_the_turn_ends_settled_with_copy() {
    let mut rt = opened(true);
    send_text(&mut rt, "hello");
    finish(&mut rt);
    assert!(st(&rt).turn.is_none());
    let group = format!("conversation-{REPLY}-activity");
    assert!(!shimmering(&rt, &group), "the group is still once its steps are done");
    assert!(shown(&rt, &format!("conversation-{REPLY}-tail-copy")), "Copy is there");
    assert!(!shown(&rt, &format!("conversation-{REPLY}-tail-word")), "the status word is gone");
    assert!(shown(&rt, &format!("conversation-{REPLY}-row")));
    assert!(in_view(&rt, &format!("conversation-{REPLY}-tail")));
    click(&mut rt, &format!("conversation-{REPLY}-tail-copy"));
    assert_eq!(st(&rt).copied, Some(REPLY));
    let rests = (0..TURN_FRAMES).any(|_| !rt.frame(FRAME) && !rt.has_pending_input() && !rt.live_pending() && rt.wake_deadline().is_none());
    assert!(rests, "the page comes to rest, with nothing left to wake it");
}

#[test]
fn gallery_chat_conversation_opening_the_group_shows_its_tool_rows() {
    let mut rt = opened(true);
    sent(&mut rt, "hello");
    let group = format!("conversation-{REPLY}-activity");
    let (read, search) = (format!("{group}-step-0"), format!("{group}-step-1"));
    assert!(!shown(&rt, &read), "shut, its rows are not there");
    click(&mut rt, &format!("{group}-trigger"));
    settle(&mut rt);
    assert_eq!(info(&rt, &format!("{group}-trigger")).and_then(|e| e.expanded), Some(true));
    assert!(shown(&rt, &read) && shown(&rt, &search), "open, a read and a search");
    assert_eq!(label_of(&rt, &format!("{read}-trigger")).as_deref(), Some("Read crates/sleipnir-chat/src/timeline/follow.rs"));
    assert!(texts(&rt).iter().any(|t| t.contains("3 matches")), "the search says what it found");
    assert!(!shown(&rt, &format!("{read}-body")), "the read is shut");
    click(&mut rt, &format!("{read}-trigger"));
    settle(&mut rt);
    assert!(shown(&rt, &format!("{read}-body")) && shown(&rt, &format!("{group}-listing")), "one of them opens to a small body");
    assert!(!shown(&rt, &format!("{search}-body")), "the other has none");
    click(&mut rt, &format!("{group}-trigger"));
    settle(&mut rt);
    assert!(!shown(&rt, &read), "pressing the group again shuts it");
}

#[test]
fn gallery_chat_conversation_a_group_opened_while_it_runs_shows_its_steps_as_they_begin() {
    let mut rt = opened(true);
    send_text(&mut rt, "hello");
    let group = format!("conversation-{REPLY}-activity");
    landed(&mut rt, &format!("{group}-trigger"));
    click(&mut rt, &format!("{group}-trigger"));
    assert!(shown(&rt, &format!("{group}-step-0")) && !shown(&rt, &format!("{group}-step-1")), "only the read has begun");
    assert!(shimmering(&rt, &group));
    for _ in 0..40 {
        rt.frame(FRAME);
        if shown(&rt, &format!("{group}-step-1")) {
            break;
        }
    }
    assert!(shown(&rt, &format!("{group}-step-1")), "the search joins once it starts");
    assert!(shimmering(&rt, &group), "and the group still runs");
    finish(&mut rt);
    assert!(shown(&rt, &format!("{group}-step-1")) && !shimmering(&rt, &group), "both rows stay once it ends");
}

#[test]
fn gallery_chat_conversation_the_timeline_follows_the_end_while_streaming() {
    let mut rt = opened(true);
    send_text(&mut rt, "hello");
    let tail = format!("conversation-{REPLY}-tail");
    let mut grew = std::collections::BTreeSet::new();
    for n in 0..TURN_FRAMES {
        rt.frame(FRAME);
        if st(&rt).turn.is_none() {
            break;
        }
        if n > 30 {
            assert!(in_view(&rt, &tail), "the tail holds the end at frame {n}");
            assert!(st(&rt).follow.following(), "still following");
            grew.insert(rect(&rt, &format!("conversation-{REPLY}-row")).map_or(0, |r| r[3] as u32));
        }
    }
    assert!(grew.len() > 1, "the reply grew while the end held: {grew:?}");
    assert!(in_view(&rt, &tail), "and at the end of the turn");
}

#[test]
fn gallery_chat_conversation_a_message_sent_mid_turn_settles_the_one_before() {
    let mut rt = opened(true);
    send_text(&mut rt, "one");
    for _ in 0..40 {
        rt.frame(FRAME);
    }
    send_text(&mut rt, "two");
    let state = st(&rt);
    assert_eq!(state.messages.len(), START.len() + 4);
    assert_eq!(state.turn.as_ref().map(|turn| turn.reply), Some(REPLY + 2), "the new message is the one answered");
    finish(&mut rt);
    for reply in [REPLY, REPLY + 2] {
        assert!(shown(&rt, &format!("conversation-{reply}-tail-copy")), "reply {reply} is settled with Copy");
    }
}

#[test]
fn gallery_chat_conversation_a_blank_message_sends_nothing() {
    let mut rt = opened(true);
    send_text(&mut rt, "   ");
    assert!(rt.state.kernel.slots.try_get(&CONVERSATION).is_none_or(|st| st.messages.len() == START.len() && st.turn.is_none()));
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
    assert!(echo("a\nb").starts_with("You wrote:\n\n> a\n> b\n\n"));
    assert!(echo("a").contains("**every message**"), "the echo has inline markup to stream");
    let rt = opened(true);
    let (Some(first), Some(second)) = (rect(&rt, "conversation-2-bubble"), rect(&rt, "conversation-3-bubble")) else {
        panic!("both bubbles of the run show")
    };
    let gap = second[1] - (first[1] + first[3]);
    assert_eq!(gap, gap_before(Some(Part::User), Part::User), "a run's gap is the rhythm's, paid once");
    assert_eq!(gap, sleipnir_chat::turn::rhythm::RUN);
}

/// Frames until `key` is there and has held still for two frames: a row new to the timeline
/// grows in over its first frames, and a press lands where it is once it's there.
fn landed(rt: &mut Runtime<App>, key: &str) {
    let mut was = None;
    let mut still = 0;
    for _ in 0..120 {
        rt.frame(FRAME);
        let now = rect(rt, key);
        still = if now.is_some() && now == was { still + 1 } else { 0 };
        if still == 2 {
            return;
        }
        was = now;
    }
    panic!("{key} does not come to rest");
}

/// Clicks the field and types `text`, without sending.
fn typed(rt: &mut Runtime<App>, text: &str) {
    click(rt, "conversation-composer-text");
    for ch in text.chars() {
        type_text(rt, &ch.to_string());
    }
    settle(rt);
}

#[test]
fn gallery_chat_conversation_a_slash_opens_the_commands_and_enter_picks_without_sending() {
    let mut rt = opened(true);
    let before = st(&rt).messages.len();
    typed(&mut rt, "/cl");
    assert!(shown(&rt, "conversation-suggest-option-clear"), "the commands open over the composer");
    press(&mut rt, Key::Enter, Mods::default());
    settle(&mut rt);
    assert_eq!(st(&rt).edit.text, "/clear ", "Enter wrote the command");
    assert_eq!(st(&rt).messages.len(), before, "and sent nothing");
    assert!(!shown(&rt, "conversation-suggest-option-clear"), "a space after the name closes the list");
}

#[test]
fn gallery_chat_conversation_sending_clear_empties_the_transcript_and_answers_nothing() {
    let mut rt = opened(false);
    typed(&mut rt, "/clear");
    press(&mut rt, Key::Escape, Mods::default());
    press(&mut rt, Key::Enter, Mods::default());
    settle(&mut rt);
    assert!(st(&rt).messages.is_empty() && st(&rt).turn.is_none(), "{:?}", st(&rt).messages.len());
    assert_eq!(st(&rt).edit.text, "");
}

#[test]
fn gallery_chat_conversation_an_at_sign_opens_files_to_mention() {
    let mut rt = opened(true);
    typed(&mut rt, "see @do");
    assert!(shown(&rt, "conversation-suggest-option-crates/sleipnir-chat/src/composer/dock.rs"));
    press(&mut rt, Key::Tab, Mods::default());
    settle(&mut rt);
    assert_eq!(st(&rt).edit.text, "see @dock.rs ");
}

#[test]
fn gallery_chat_conversation_copied_stays_until_the_next_message_is_sent() {
    let mut rt = opened(true);
    click(&mut rt, "conversation-4-tail-copy");
    settle(&mut rt);
    assert_eq!(label_of(&rt, "conversation-4-tail-copy").as_deref(), Some("Copied"));
    click(&mut rt, "conversation-1-tail-copy");
    settle(&mut rt);
    assert_eq!(label_of(&rt, "conversation-4-tail-copy").as_deref(), Some("Copy"), "copying another moves the mark");
    assert_eq!(label_of(&rt, "conversation-1-tail-copy").as_deref(), Some("Copied"));
    sent(&mut rt, "hello");
    assert_eq!(rt.state.kernel.slots.try_get(&CONVERSATION).and_then(|st| st.copied), None, "sending clears it");
    assert_eq!(label_of(&rt, "conversation-1-tail-copy").as_deref(), Some("Copy"));
}
