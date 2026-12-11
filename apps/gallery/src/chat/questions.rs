//! Questions.
//!
//! The assistant asks, the user picks an answer, in the composer's place. One live
//! [`QuestionDock`] of two questions: a single choice whose options carry descriptions, with a
//! hint line under its prompt (a suggestion; where a refused answer's reason shows too), then a
//! "Pick any" with the "Type your own answer" row and a hint beside "Pick any". It rests on the first question with no option
//! highlighted (no answer is the default: an Enter typed for the composer it replaces answers
//! nothing), and takes the keys of the table (1-9, arrows, Space, Enter, Cmd+Enter, Escape) as
//! well as presses. Submit, or Dismiss, puts a [`QuestionRow`], the line the
//! timeline keeps, above the dock ("2 questions answered", opening to each question and its
//! answer, or "Dismissed"); Reset starts the questions over.
//!
//! The state sits in a kernel slot (`QUESTIONS`) that the first press fills: until then the page
//! draws its start values. Nothing ticks by itself, so a still of the page, its golden, shows
//! everything at rest.

use rune::{Cx, El, Tx, col, row};
use sleipnir_chat::dock::question::{Answers, Choice, Question, QuestionDock, QuestionRow};
use sleipnir_kernel::Slot;
use sleipnir_shell::App;
use sleipnir_ui::elements::{Button, ButtonVariant};
use sleipnir_ui::foundations::{SPACE, TextRole, Theme};
use sleipnir_ui::palette::Pal;

use crate::page::{page, section};

/// How wide the column of demos is: the dock's box and its inset.
const COLUMN_W: f32 = 560.0;

/// What the user did with the questions.
#[derive(Clone, Debug, PartialEq)]
enum Reply {
    /// Submitted: each question's answer as a line.
    Answered(Vec<String>),
    Dismissed,
}

/// The page's state: the dock's answers, what came of them and whether the row is open.
pub struct QuestionsState {
    answers: Answers,
    reply: Option<Reply>,
    open: bool,
}

impl Default for QuestionsState {
    fn default() -> Self {
        Self { answers: Answers::new(&asked()), reply: None, open: true }
    }
}

/// The page's state, put in the kernel's slots by the first press.
static QUESTIONS: Slot<QuestionsState> = Slot::new();

/// Runs `f` on the page's state, creating it on the first press.
fn with_state(s: &mut App, f: impl FnOnce(&mut QuestionsState)) {
    f(s.kernel.slots.get_or_default(&QUESTIONS));
}

/// The two questions the dock asks.
fn asked() -> Vec<Question> {
    vec![
        Question::new(
            "Which database should the project use?",
            vec![
                Choice::described("Postgres", "A server with strong guarantees; the usual choice for production."),
                Choice::described("SQLite", "One file next to the app; nothing to run."),
                Choice::described("MySQL", "A server, widely hosted."),
            ],
        )
        .hint("Suggested: SQLite, and you can change it later"),
        Question::new("Which extras should it set up?", vec![Choice::new("Authentication"), Choice::new("Full-text search"), Choice::new("Mail")])
            .many()
            .custom()
            .hint("Full-text search needs Postgres or SQLite"),
    ]
}

/// A button that changes the page's state.
fn control(t: Theme, key: &str, label: &str, f: impl Fn(&mut QuestionsState) + 'static) -> El {
    Button::new(label).variant(ButtonVariant::Neutral).on_press(move |s: &mut App, _: &mut Tx| with_state(s, &f)).build(t.k).key(key.to_owned())
}

fn dock(t: Theme, state: &QuestionsState) -> El {
    let questions = asked();
    let dock = QuestionDock::new("questions-dock", &questions, &state.answers)
        .on_answers(|s: &mut App| &mut s.kernel.slots.get_or_default(&QUESTIONS).answers)
        .on_submit(|s: &mut App, _: &mut Tx| {
            with_state(s, |n| {
                n.reply = Some(Reply::Answered(n.answers.texts(&asked())));
                n.open = true;
            })
        })
        .on_dismiss(|s: &mut App, _: &mut Tx| with_state(s, |n| n.reply = Some(Reply::Dismissed)));
    dock.build(t)
}

/// What the timeline keeps of the reply: the row, above the dock.
fn kept(t: Theme, state: &QuestionsState, reduced: bool) -> Option<El> {
    let questions = asked();
    let row = match state.reply.as_ref()? {
        Reply::Dismissed => QuestionRow::new("questions-row", &questions, &[]).dismissed(true),
        Reply::Answered(lines) => QuestionRow::new("questions-row", &questions, lines)
            .open(state.open)
            .reduced_motion(reduced)
            .on_toggle(|s: &mut App, _: &mut Tx| with_state(s, |n| n.open = !n.open)),
    };
    Some(col().key("questions-kept").w_full().px(SPACE.md).child(row.build(t)))
}

fn demo(t: Theme, state: &QuestionsState, reduced: bool) -> El {
    let caption = t.typeset(TextRole::Description, "The timeline's line once answered, then the dock that asks").key("questions-caption");
    let controls = row().key("questions-controls").gap(SPACE.sm).child(control(t, "questions-reset", "Reset", |n| *n = QuestionsState::default()));
    col().key("questions-demo").w(COLUMN_W).gap(SPACE.md).child(caption).children(kept(t, state, reduced)).child(dock(t, state)).child(controls)
}

pub fn page_view(s: &App, p: &Pal, cx: &mut Cx<App>, _layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    let start;
    let state = match s.kernel.slots.try_get(&QUESTIONS) {
        Some(state) => state,
        None => {
            start = QuestionsState::default();
            &start
        }
    };
    let reduced = cx.is_reduced_motion();
    page(
        t,
        "chat-questions",
        "Questions",
        "The assistant asks, the user picks an answer, in the composer's place.",
        vec![section(t, "section-dock", "Press an answer, or use the keys: 1-9, arrows, Space, Enter, Escape", demo(t, state, reduced))],
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Key, KeyEvent, Mods, Runtime};
    use sleipnir_shell::testing::{click, runtime_for, shown};
    use sleipnir_shell::views;

    /// Frames for the page to lay out, and for the frame's arrival to rest.
    const SETTLE: usize = 120;
    const FRAME: f64 = 1.0 / 60.0;

    fn opened() -> Runtime<App> {
        let mut rt = runtime_for(App::new(&crate::DEF), true);
        rt.update(|s, _| views::open(s, "chat-questions"));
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

    fn press(rt: &mut Runtime<App>, key: Key) {
        rt.key(KeyEvent { key, mods: Mods::default() });
        settle(rt);
    }

    fn pressed(rt: &mut Runtime<App>, key: &str) {
        click(rt, key);
        settle(rt);
    }

    fn state(rt: &mut Runtime<App>) -> &mut QuestionsState {
        rt.state.kernel.slots.get_or_default(&QUESTIONS)
    }

    #[test]
    fn gallery_chat_questions_rests_on_the_first_question_with_no_option_highlighted() {
        let rt = opened();
        for key in
            ["questions-dock", "questions-dock-prompt", "questions-dock-option-0", "questions-dock-next", "questions-dock-dismiss", "questions-reset"]
        {
            assert!(shown(&rt, key), "{key} on the page");
        }
        assert_eq!(of(&rt, "questions-dock-prompt").text.as_deref(), Some("Which database should the project use?"));
        assert_eq!(of(&rt, "questions-dock-position").text.as_deref(), Some("1 of 2"));
        for i in 0..3 {
            assert_eq!(of(&rt, &format!("questions-dock-option-{i}-cursor")).opacity, 0.0, "option {i} is not the default");
        }
        assert!(shown(&rt, "questions-dock-option-0-description"), "its options carry descriptions");
        assert!(!shown(&rt, "questions-row") && !shown(&rt, "questions-dock-custom"), "nothing answered, no custom row on the first");
        assert!(rt.state.kernel.slots.try_get(&QUESTIONS).is_none(), "no slot until the first press");
    }

    #[test]
    fn gallery_chat_questions_a_hint_shows_under_the_prompt_and_beside_pick_any() {
        let mut rt = opened();
        assert_eq!(of(&rt, "questions-dock-hint").text.as_deref(), Some("Suggested: SQLite, and you can change it later"));
        pressed(&mut rt, "questions-dock-option-1");
        pressed(&mut rt, "questions-dock-next");
        assert_eq!(of(&rt, "questions-dock-hint").text.as_deref(), Some("Pick any · Full-text search needs Postgres or SQLite"));
    }

    #[test]
    fn gallery_chat_questions_presses_answer_both_and_submit_puts_the_row_above_the_dock() {
        let mut rt = opened();
        pressed(&mut rt, "questions-dock-option-1");
        pressed(&mut rt, "questions-dock-next");
        assert!(shown(&rt, "questions-dock-custom") && shown(&rt, "questions-dock-hint"), "the second takes any and has its own row");
        assert_eq!(of(&rt, "questions-dock-position").text.as_deref(), Some("2 of 2"));
        pressed(&mut rt, "questions-dock-option-0");
        pressed(&mut rt, "questions-dock-option-2");
        pressed(&mut rt, "questions-dock-submit");
        assert_eq!(state(&mut rt).reply, Some(Reply::Answered(vec!["SQLite".into(), "Authentication, Mail".into()])));
        assert_eq!(of(&rt, "questions-row-trigger").label.as_deref(), Some("2 questions answered"));
        assert!(of(&rt, "questions-row").rect[1] < of(&rt, "questions-dock").rect[1], "the row is above the dock");
        assert_eq!(of(&rt, "questions-row-qa-1-a").text.as_deref(), Some("Authentication, Mail"), "it starts open");
        pressed(&mut rt, "questions-row-trigger");
        assert!(!shown(&rt, "questions-row-qa-0"), "a press shuts it");
    }

    #[test]
    fn gallery_chat_questions_the_keys_answer_and_a_typed_answer_counts() {
        let mut rt = opened();
        press(&mut rt, Key::Text("3".into()));
        press(&mut rt, Key::Enter);
        assert_eq!(of(&rt, "questions-dock-position").text.as_deref(), Some("2 of 2"), "Enter picks and goes on");
        press(&mut rt, Key::End);
        for ch in ["f", "o", "o"] {
            press(&mut rt, Key::Text(ch.into()));
        }
        press(&mut rt, Key::Enter);
        assert_eq!(
            state(&mut rt).reply,
            Some(Reply::Answered(vec!["MySQL".into(), "foo".into()])),
            "Enter in the field submits on the last question"
        );
    }

    #[test]
    fn gallery_chat_questions_a_stray_enter_answers_nothing_until_a_row_is_chosen() {
        let mut rt = opened();
        press(&mut rt, Key::Enter);
        assert!(rt.state.kernel.slots.try_get(&QUESTIONS).is_none_or(|n| n.reply.is_none() && n.answers.at() == 0), "an Enter as the dock appears");
        assert_eq!(of(&rt, "questions-dock-position").text.as_deref(), Some("1 of 2"), "it did not go on");
        press(&mut rt, Key::Down);
        press(&mut rt, Key::Enter);
        assert_eq!(of(&rt, "questions-dock-position").text.as_deref(), Some("2 of 2"), "the row the user moved to is chosen");
        press(&mut rt, Key::Enter);
        assert!(state(&mut rt).reply.is_none(), "and an Enter on the next question answers nothing");
    }

    #[test]
    fn gallery_chat_questions_dismiss_says_so_and_reset_starts_over() {
        let mut rt = opened();
        press(&mut rt, Key::Text("1".into()));
        press(&mut rt, Key::Escape);
        assert_eq!(state(&mut rt).reply, Some(Reply::Dismissed));
        assert_eq!(of(&rt, "questions-row-dismissed").text.as_deref(), Some("Dismissed"));
        pressed(&mut rt, "questions-reset");
        assert!(!shown(&rt, "questions-row") && !shown(&rt, "questions-row-dismissed"), "the row is gone");
        assert_eq!(of(&rt, "questions-dock-position").text.as_deref(), Some("1 of 2"));
        assert_eq!(of(&rt, "questions-dock-option-0-wash").opacity, 0.0, "nothing is picked");
    }

    #[test]
    fn gallery_chat_questions_the_keyboard_walks_to_the_footer_and_presses_dismiss() {
        let mut rt = opened();
        // The options are one Tab stop; the footer's Dismiss is the next.
        press(&mut rt, Key::Tab);
        assert!(of(&rt, "questions-dock-dismiss").focused, "Tab leaves the options for Dismiss");
        press(&mut rt, Key::Enter);
        assert_eq!(state(&mut rt).reply, Some(Reply::Dismissed), "Enter presses it");
    }
}
