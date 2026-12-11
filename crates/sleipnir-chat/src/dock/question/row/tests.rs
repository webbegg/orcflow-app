use super::*;
use crate::card::log;
use crate::dock::question::Choice;
use rune::{Cx, Env, Key, KeyEvent, Mods, Runtime, col};
use sleipnir_ui::elements::testing::{a11y, both, info};

/// What a test window holds: the questions, what was answered, whether the row is open or
/// dismissed, whether it can be pressed, and what its toggle did.
struct Demo {
    t: Theme<'static>,
    questions: Vec<Question>,
    answers: Vec<String>,
    open: bool,
    dismissed: bool,
    pressable: bool,
    log: Vec<&'static str>,
}

fn questions() -> Vec<Question> {
    vec![
        Question::new("Which database?", vec![Choice::new("Postgres"), Choice::new("SQLite")]),
        Question::new("Which extras?", vec![Choice::new("Auth")]).many(),
    ]
}

fn view(s: &Demo, cx: &mut Cx<Demo>) -> El {
    let row = QuestionRow::new("qr", &s.questions, &s.answers).open(s.open).dismissed(s.dismissed).reduced_motion(cx.is_reduced_motion());
    let row = if s.pressable {
        row.on_toggle(|s: &mut Demo, _: &mut Tx| {
            s.log.push("toggle");
            s.open = !s.open;
        })
    } else {
        row
    };
    col().items_start().w(420.0).child(row.build(s.t))
}

fn mount_with(state: Demo) -> Runtime<Demo> {
    let t = state.t;
    let mut rt = Runtime::new(state, view, (480.0, 360.0), Env::new(t.dark(), 2.0));
    rt.frame(0.0);
    rt
}

fn demo(t: Theme<'static>) -> Demo {
    Demo {
        t,
        questions: questions(),
        answers: vec!["Postgres".into(), "Auth, Mail".into()],
        open: false,
        dismissed: false,
        pressable: true,
        log: Vec::new(),
    }
}

fn has(rt: &Runtime<Demo>, key: &str) -> bool {
    rt.elements().iter().any(|e| e.key.as_deref() == Some(key) && !e.exiting)
}

fn settle(rt: &mut Runtime<Demo>) -> usize {
    (0..600).position(|_| !rt.frame(1.0 / 60.0)).expect("it comes to rest")
}

fn click(rt: &mut Runtime<Demo>, key: &str) {
    let r = info(rt, key).rect;
    let (x, y) = (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    settle(rt);
}

fn press(rt: &mut Runtime<Demo>, key: Key) {
    rt.key(KeyEvent { key, mods: Mods::default() });
    settle(rt);
}

fn name(rt: &Runtime<Demo>, key: &str) -> Option<String> {
    a11y(rt, key).and_then(|n| n.get("name").and_then(|v| v.as_str()).map(str::to_owned))
}

#[test]
fn chat_dock_question_row_says_how_many_questions_were_answered() {
    for t in both() {
        let rt = mount_with(demo(t));
        assert_eq!(info(&rt, "qr-trigger").label.as_deref(), Some("2 questions answered"));
        assert_eq!(name(&rt, "qr-trigger").as_deref(), Some("2 questions answered"));
        let one = mount_with(Demo { questions: questions()[..1].to_vec(), answers: vec!["Postgres".into()], ..demo(t) });
        assert_eq!(info(&one, "qr-trigger").label.as_deref(), Some("1 question answered"));
    }
}

#[test]
fn chat_dock_question_row_is_a_shut_button_that_opens_to_each_prompt_and_its_answer() {
    for t in both() {
        let mut rt = mount_with(demo(t));
        assert_eq!(info(&rt, "qr-trigger").role, "button");
        assert_eq!(info(&rt, "qr-trigger").expanded, Some(false));
        assert!(!has(&rt, "qr-qa-0"), "shut: no answers");
        click(&mut rt, "qr-trigger");
        assert_eq!(rt.state.log, ["toggle"]);
        assert_eq!(info(&rt, "qr-trigger").expanded, Some(true));
        for (i, (q, a)) in [("Which database?", "Postgres"), ("Which extras?", "Auth, Mail")].into_iter().enumerate() {
            assert_eq!(info(&rt, &format!("qr-qa-{i}-q")).text.as_deref(), Some(q));
            assert_eq!(info(&rt, &format!("qr-qa-{i}-a")).text.as_deref(), Some(a));
        }
        let (q, a) = (info(&rt, "qr-qa-0-q").rect, info(&rt, "qr-qa-0-a").rect);
        assert!(q[1] < a[1], "the answer is under its question");
        click(&mut rt, "qr-trigger");
        assert!(!has(&rt, "qr-qa-0"), "pressed again, shut");
    }
}

#[test]
fn chat_dock_question_row_a_question_left_unanswered_says_no_answer() {
    let t = both()[0];
    let rt = mount_with(Demo { open: true, answers: vec!["Postgres".into(), String::new()], ..demo(t) });
    assert_eq!(info(&rt, "qr-qa-1-a").text.as_deref(), Some("No answer"));
    let missing = mount_with(Demo { open: true, answers: vec!["Postgres".into()], ..demo(t) });
    assert_eq!(info(&missing, "qr-qa-1-a").text.as_deref(), Some("No answer"), "fewer answers than questions");
    assert_eq!(info(&missing, "qr-trigger").label.as_deref(), Some("2 questions answered"));
}

#[test]
fn chat_dock_question_row_opens_from_the_keyboard() {
    let mut rt = mount_with(demo(both()[0]));
    press(&mut rt, Key::Tab);
    assert!(info(&rt, "qr-trigger").focused, "the trigger is a Tab stop");
    press(&mut rt, Key::Enter);
    assert_eq!(info(&rt, "qr-trigger").expanded, Some(true));
    press(&mut rt, Key::Text(" ".into()));
    assert_eq!(info(&rt, "qr-trigger").expanded, Some(false));
    assert_eq!(rt.state.log, ["toggle", "toggle"]);
}

#[test]
fn chat_dock_question_row_without_a_toggle_is_a_still_line() {
    let rt = mount_with(Demo { pressable: false, open: true, ..demo(both()[0]) });
    let trigger = info(&rt, "qr-trigger");
    assert_eq!(trigger.role, "group");
    assert_eq!(trigger.label.as_deref(), Some("2 questions answered"));
    assert!(!trigger.focusable);
    assert!(!has(&rt, "qr-arrow") && !has(&rt, "qr-qa-0"), "nothing to open");
}

#[test]
fn chat_dock_question_row_dismissed_says_so_and_has_nothing_to_open() {
    for t in both() {
        let rt = mount_with(Demo { dismissed: true, open: true, ..demo(t) });
        assert_eq!(info(&rt, "qr-dismissed").text.as_deref(), Some("Dismissed"));
        assert!(!has(&rt, "qr-trigger") && !has(&rt, "qr-qa-0"));
        assert_eq!(info(&rt, "qr").role, "group");
        assert_eq!(info(&rt, "qr").label.as_deref(), Some("Dismissed"));
        assert!(!info(&rt, "qr").focusable);
    }
}

#[test]
fn chat_dock_question_row_under_reduce_motion_the_arrow_hides_at_once() {
    let frames = |reduced: bool| {
        let mut rt = mount_with(demo(both()[0]));
        rt.set_system_reduced_motion(reduced);
        settle(&mut rt);
        let r = info(&rt, "qr-label").rect;
        rt.pointer_move(r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
        settle(&mut rt);
        assert_eq!(info(&rt, "qr-arrow").opacity, 1.0);
        rt.pointer_move(460.0, 340.0);
        settle(&mut rt)
    };
    let (moving, reduced) = (frames(false), frames(true));
    assert!(reduced <= 3, "{reduced} frames");
    assert!(reduced < moving, "against {moving} frames when moving");
}

#[test]
fn chat_dock_question_row_a_huge_prompt_and_answer_reach_the_shaper_capped() {
    let big = "x".repeat(4 * 1024 * 1024);
    let long = vec![Question::new(big.clone(), vec![Choice::new("A")]), Question::new("Which?", vec![Choice::new("B")])];
    let rt = mount_with(Demo { questions: long, answers: vec![big.clone(), format!("  {big}")], open: true, ..demo(both()[0]) });
    let cap = 2 * log::CAPS.bytes;
    for key in ["qr-qa-0-q", "qr-qa-0-a", "qr-qa-1-a"] {
        let text = info(&rt, key).text.unwrap_or_default();
        assert!(text.len() <= cap && text.ends_with('…'), "{key} keeps its start: {} bytes", text.len());
    }
    assert_eq!(info(&rt, "qr-qa-1-q").text.as_deref(), Some("Which?"), "a short one is as it was");
    assert_eq!(info(&rt, "qr-qa-1-a").text.map(|t| t.starts_with('x')), Some(true), "an answer is trimmed first");
}
