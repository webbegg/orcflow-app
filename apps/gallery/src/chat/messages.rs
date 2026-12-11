//! Messages.
//!
//! The user speaks in bubbles at the end of the line; the assistant replies in prose across the column.
//!
//! The page is a short exchange: a prompt and its reply (a list and a code block), a run of two
//! prompts that tighten where they meet, a prompt that is sent but not yet delivered, and a long
//! prompt folded to eight lines whose Read more / Show less is live. The app holds `open`, as
//! `UserBubble` asks: here that is one flag in a kernel slot (`MESSAGES`) that the first press
//! fills, so until then the page draws the fold shut and needs no feature in `lib.rs`.
//!
//! The room between parts is the rhythm's: each section stacks its parts with [`stack`], which puts
//! [`gap_before`] above every part (a bubble brings no room of its own, so a run's gap is paid once).

use rune::{Cx, El, Tx, col};
use sleipnir_chat::message::{Reply, UserBubble};
use sleipnir_chat::turn::{Part, gap_before};
use sleipnir_kernel::Slot;
use sleipnir_shell::App;
use sleipnir_ui::foundations::Theme;
use sleipnir_ui::palette::Pal;

use crate::page::{page, section};

/// What the user asks, and the assistant's answer: a paragraph, a list and a code block.
const ASK: &str = "Can you make the build quieter?";
const ANSWER: &str = "Yes. Two changes get most of it:\n\n- print warnings once, at the end\n- keep the progress bar and drop the per-file lines\n\n```rust\nfn main() {\n    quiet::init(Level::Warn);\n}\n```\n\nRun it again and the output should fit one screen.";

/// A run of two prompts that tighten where they meet.
const FIRST: &str = "One more thing:";
const SECOND: &str = "keep the colours when it runs in a terminal.";

/// A prompt that is not yet delivered.
const QUEUED: &str = "Also bump the version before the release.";

/// A prompt long enough to fold: more lines than the fold shows.
const LONG_LINES: usize = 16;

/// The long prompt: a numbered checklist, one item to a line.
fn long_prompt() -> String {
    let mut out = String::from("Before you start, please read this through:");
    for i in 1..LONG_LINES {
        out.push_str(&format!("\n{i}. a requirement the change has to keep, in one line"));
    }
    out
}

/// What the page holds: whether the long prompt's fold is open.
#[derive(Default)]
pub struct MessagesState {
    open: bool,
}

/// The page's state, put in the kernel's slots by the first press.
static MESSAGES: Slot<MessagesState> = Slot::new();

/// The fold's press: the app takes the state the bubble asks for.
fn set_open(s: &mut App, open: bool, _: &mut Tx) {
    s.kernel.slots.get_or_default(&MESSAGES).open = open;
}

/// `parts` in a column keyed `key`, each spaced from the one above by the rhythm.
fn stack(key: &str, parts: Vec<(Part, El)>) -> El {
    let mut prev = None;
    let mut column = col().key(key).w_full();
    for (part, el) in parts {
        column = column.child(el.mt(gap_before(prev, part)));
        prev = Some(part);
    }
    column
}

fn exchange(t: Theme) -> El {
    stack(
        "messages-exchange",
        vec![(Part::User, UserBubble::new("messages-ask", ASK).build(t)), (Part::Reply, Reply::new("messages-answer", ANSWER).build(t))],
    )
}

fn run(t: Theme) -> El {
    stack(
        "messages-run",
        vec![
            (Part::User, UserBubble::new("messages-first", FIRST).joins(false, true).build(t)),
            (Part::User, UserBubble::new("messages-second", SECOND).joins(true, false).build(t)),
        ],
    )
}

fn queued(t: Theme) -> El {
    stack(
        "messages-queue",
        vec![
            (Part::User, UserBubble::new("messages-sent", ASK).joins(false, true).build(t)),
            (Part::User, UserBubble::new("messages-pending", QUEUED).joins(true, false).pending(true).build(t)),
        ],
    )
}

fn folded(t: Theme, open: bool) -> El {
    col().key("messages-folded").w_full().child(UserBubble::new("messages-long", long_prompt()).open(open).on_fold(set_open).build(t))
}

pub fn page_view(s: &App, p: &Pal, cx: &mut Cx<App>, _layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    let open = s.kernel.slots.try_get(&MESSAGES).is_some_and(|m| m.open);
    page(
        t,
        "chat-messages",
        "Messages",
        "The user speaks in bubbles at the end of the line; the assistant replies in prose across the column.",
        vec![
            section(t, "section-exchange", "A prompt and its reply", exchange(t)),
            section(t, "section-run", "A run of prompts: the corners that meet tighten", run(t)),
            section(t, "section-pending", "Pending: sent, not yet delivered", queued(t)),
            section(t, "section-fold", "A long prompt folds to eight lines: Read more shows the rest", folded(t, open)),
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::Runtime;
    use sleipnir_chat::message::FOLD_OVER;
    use sleipnir_chat::turn::rhythm::RUN;
    use sleipnir_shell::testing::{click, runtime_for, shown};
    use sleipnir_shell::views;

    /// Frames for the page's rows to lay out, the bubbles to read their width and a fold's height to come to rest.
    const SETTLE: usize = 120;
    const FRAME: f64 = 1.0 / 60.0;

    fn opened() -> Runtime<App> {
        let mut rt = runtime_for(App::new(&crate::DEF), true);
        rt.update(|s, _| views::open(s, "chat-messages"));
        settle(&mut rt);
        rt
    }

    fn settle(rt: &mut Runtime<App>) {
        for _ in 0..SETTLE {
            rt.frame(FRAME);
        }
    }

    /// The wheel's turns at most to bring a control into the window, and what each is.
    const REACH_TURNS: usize = 40;
    const WHEEL: f32 = -120.0;

    /// Scrolls the page until `key` is inside the window, then presses it.
    fn press_it(rt: &mut Runtime<App>, key: &str) {
        let window = crate::DEF.window().size().1;
        for _ in 0..REACH_TURNS {
            let r = rect(rt, key);
            if r[1] + r[3] <= window {
                break;
            }
            rt.wheel(r[0] + r[2] / 2.0, window / 2.0, WHEEL);
            settle(rt);
        }
        click(rt, key);
    }

    fn rect(rt: &Runtime<App>, key: &str) -> [f32; 4] {
        rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key) && !e.exiting).map(|e| e.rect).unwrap_or_default()
    }

    fn label(rt: &Runtime<App>, key: &str) -> Option<String> {
        rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key) && !e.exiting).and_then(|e| e.label)
    }

    #[test]
    fn gallery_chat_messages_long_prompt_is_over_the_fold_limit() {
        assert!(long_prompt().split('\n').count() > FOLD_OVER);
    }

    #[test]
    fn gallery_chat_messages_page_shows_an_exchange_a_run_a_pending_prompt_and_a_fold() {
        let rt = opened();
        for key in [
            "messages-ask",
            "messages-answer",
            "messages-first",
            "messages-second",
            "messages-pending",
            "messages-long",
            "messages-long-fold",
            "messages-long-toggle",
        ] {
            assert!(shown(&rt, key), "{key} on the page");
        }
        let (ask, answer) = (rect(&rt, "messages-ask-bubble"), rect(&rt, "messages-answer"));
        assert!(ask[1] + ask[3] <= answer[1], "the reply comes under the prompt");
        assert_eq!(label(&rt, "messages-pending-bubble").as_deref(), Some(&*format!("You, not yet sent: {QUEUED}")));
        assert!(rt.state.kernel.slots.try_get(&MESSAGES).is_none(), "no slot until the first press");
    }

    /// The room between two bubbles, from the one above's bottom to the next one's top.
    fn between(rt: &Runtime<App>, above: &str, below: &str) -> f32 {
        let (a, b) = (rect(rt, &format!("{above}-bubble")), rect(rt, &format!("{below}-bubble")));
        b[1] - (a[1] + a[3])
    }

    #[test]
    fn gallery_chat_messages_spaces_its_parts_by_the_rhythm_once() {
        let rt = opened();
        assert_eq!(between(&rt, "messages-first", "messages-second"), RUN, "a run's gap is the rhythm's, paid once");
        assert_eq!(between(&rt, "messages-sent", "messages-pending"), RUN);
        let (ask, answer) = (rect(&rt, "messages-ask-bubble"), rect(&rt, "messages-answer"));
        assert_eq!(answer[1] - (ask[1] + ask[3]), gap_before(Some(Part::User), Part::Reply), "a reply stands off from a prompt by a block");
    }

    #[test]
    fn gallery_chat_messages_read_more_opens_the_fold_and_show_less_shuts_it() {
        let mut rt = opened();
        let shut = rect(&rt, "messages-long-bubble")[3];
        assert_eq!(label(&rt, "messages-long-toggle").as_deref(), Some("Read more"));
        press_it(&mut rt, "messages-long-toggle");
        settle(&mut rt);
        assert!(rt.state.kernel.slots.get_or_default(&MESSAGES).open, "the press fills the slot");
        assert!(!shown(&rt, "messages-long-fold"), "no clip once open");
        assert_eq!(label(&rt, "messages-long-toggle").as_deref(), Some("Show less"));
        assert!(rect(&rt, "messages-long-bubble")[3] > shut, "every line shows: the bubble grows");
        press_it(&mut rt, "messages-long-toggle");
        settle(&mut rt);
        assert!(!rt.state.kernel.slots.get_or_default(&MESSAGES).open);
        assert!(shown(&rt, "messages-long-fold"), "shut again");
        assert_eq!(rect(&rt, "messages-long-bubble")[3], shut);
    }
}
