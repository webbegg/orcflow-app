use rune::{Cx, Env, Key, KeyEvent, Mods, Runtime, col};
use sleipnir_ui::elements::testing::{a11y, both, info, inside};

use super::super::group::{INSET, TRIGGER_H};
use super::*;

const REASONING: &str = "**Reading the config**\n\nThe build reads `app.toml` first.\n\n**Checking the tests**\n\nThen the tests run.";

/// What a test window holds: the reasoning and how it is shown, and what the toggle did.
struct Demo {
    t: Theme<'static>,
    reasoning: String,
    running: bool,
    took: Option<String>,
    open: bool,
    log: Vec<&'static str>,
}

fn view(s: &Demo, cx: &mut Cx<Demo>) -> El {
    let mut thoughts = Thoughts::new("th", s.reasoning.clone()).running(s.running).open(s.open).width(360.0).reduced_motion(cx.is_reduced_motion());
    if let Some(time) = &s.took {
        thoughts = thoughts.took(time.clone());
    }
    let thoughts = thoughts.on_toggle(|s: &mut Demo, _: &mut Tx| {
        s.log.push("toggle");
        s.open = !s.open;
    });
    col().items_start().w(420.0).child(thoughts.build_in(s.t, false))
}

fn mount(t: Theme<'static>, f: impl FnOnce(&mut Demo)) -> Runtime<Demo> {
    let mut state = Demo { t, reasoning: REASONING.into(), running: false, took: Some(duration(4)), open: false, log: Vec::new() };
    f(&mut state);
    let mut rt = Runtime::new(state, view, (480.0, 360.0), Env::new(t.dark(), 2.0));
    rt.frame(0.0);
    rt
}

fn set(rt: &mut Runtime<Demo>, f: impl FnOnce(&mut Demo)) {
    rt.update(|s, _| f(s));
    rt.frame(0.0);
}

fn has(rt: &Runtime<Demo>, key: &str) -> bool {
    rt.elements().iter().any(|e| e.key.as_deref() == Some(key) && !e.exiting)
}

fn settle(rt: &mut Runtime<Demo>) -> usize {
    (0..600).position(|_| !rt.frame(1.0 / 60.0)).expect("it comes to rest")
}

fn press(rt: &mut Runtime<Demo>, key: Key) {
    rt.key(KeyEvent { key, mods: Mods::default() });
    rt.frame(0.0);
}

fn click(rt: &mut Runtime<Demo>, key: &str) {
    let r = info(rt, key).rect;
    let (x, y) = (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
}

#[test]
fn chat_activity_thoughts_duration_is_a_short_span() {
    let table =
        [(0, "0s"), (4, "4s"), (59, "59s"), (60, "1m 0s"), (65, "1m 5s"), (3599, "59m 59s"), (3600, "1h 0m"), (3720, "1h 2m"), (7325, "2h 2m")];
    for (secs, want) in table {
        assert_eq!(duration(secs), want, "{secs} s");
    }
}

#[test]
fn chat_activity_thoughts_words_by_state() {
    assert_eq!(words(false, None, Some("4s")), "Thought for 4s");
    assert_eq!(words(false, Some("Plan"), Some("4s")), "Thought for 4s", "done, the heading is not shown");
    assert_eq!(words(false, None, None), "Thought");
    assert_eq!(words(true, Some("Checking the tests"), None), "Checking the tests");
    assert_eq!(words(true, None, None), "Thinking");
    assert_eq!(words(true, None, Some("4s")), "Thinking", "running, the time is not known yet");
}

#[test]
fn chat_activity_thoughts_done_says_how_long_and_is_one_button() {
    for t in both() {
        let rt = mount(t, |_| {});
        let trigger = info(&rt, "th-trigger");
        assert_eq!((trigger.role, trigger.label.as_deref(), trigger.expanded), ("button", Some("Thought for 4s"), Some(false)));
        assert_eq!(trigger.rect[3], TRIGGER_H);
        assert_eq!(a11y(&rt, "th-trigger").and_then(|n| n.get("name").cloned()), Some("Thought for 4s".into()));
        assert!(a11y(&rt, "th-label").is_none(), "the words are named once, by the button");
        assert_eq!(inside(&rt, "th-trigger", "th-label").text_color, Some(t.muted()));
        assert!(!has(&rt, "sheen"), "a finished thought is still");
        assert!(!has(&rt, "th-text") && !has(&rt, "th-body"), "shut, no reasoning");
    }
}

#[test]
fn chat_activity_thoughts_without_a_time_says_thought() {
    let rt = mount(both()[0], |s| s.took = None);
    assert_eq!(info(&rt, "th-trigger").label.as_deref(), Some("Thought"));
}

#[test]
fn chat_activity_thoughts_running_shows_the_live_heading_and_shimmers() {
    for t in both() {
        let rt = mount(t, |s| s.running = true);
        let trigger = info(&rt, "th-trigger");
        assert_eq!(trigger.label.as_deref(), Some("Checking the tests"), "the last heading of the reasoning");
        assert!(inside(&rt, "th-trigger", "sheen").loop_phase.is_some(), "it shimmers");
    }
}

#[test]
fn chat_activity_thoughts_running_with_no_heading_yet_says_thinking() {
    let rt = mount(both()[0], |s| {
        s.running = true;
        s.reasoning = "Let me look at the files first.".into();
    });
    assert_eq!(info(&rt, "th-trigger").label.as_deref(), Some("Thinking"));
}

#[test]
fn chat_activity_thoughts_the_heading_follows_the_stream_and_the_line_stays_one_control() {
    let mut rt = mount(both()[0], |s| {
        s.running = true;
        s.reasoning = "**Reading the config**\n\nlooking".into();
    });
    let before = info(&rt, "th-trigger");
    assert_eq!(before.label.as_deref(), Some("Reading the config"));
    set(&mut rt, |s| s.reasoning.push_str("\n\n**Checking"));
    assert_eq!(info(&rt, "th-trigger").label.as_deref(), Some("Reading the config"), "a heading still streaming is not shown yet");
    set(&mut rt, |s| s.reasoning.push_str(" the tests**\n\nmore"));
    let after = info(&rt, "th-trigger");
    assert_eq!(after.label.as_deref(), Some("Checking the tests"));
    assert_eq!(before.path, after.path, "the same button throughout");
    set(&mut rt, |s| {
        s.running = false;
        s.took = Some(duration(9));
    });
    settle(&mut rt);
    assert_eq!(info(&rt, "th-trigger").label.as_deref(), Some("Thought for 9s"));
    assert_eq!(info(&rt, "th-trigger").path, before.path);
    assert!(!has(&rt, "sheen"));
}

#[test]
fn chat_activity_thoughts_open_shows_the_reasoning_as_prose_hung_from_the_rail() {
    for t in both() {
        let rt = mount(t, |s| s.open = true);
        assert_eq!(info(&rt, "th-trigger").expanded, Some(true));
        let (th, text) = (info(&rt, "th"), info(&rt, "th-text"));
        assert!(text.rect[0] - th.rect[0] >= INSET, "the reasoning stands in past the rail: {:?}", text.rect);
        assert!(text.rect[1] >= info(&rt, "th-trigger").rect[1] + TRIGGER_H, "under the line");
        assert_eq!(info(&rt, "th-rail").rect[0], th.rect[0], "the rail is on the start edge");
        assert!(rt.elements().iter().any(|e| e.role == "heading" || e.text.as_deref() == Some("Reading the config")), "the markdown is rendered");
    }
}

#[test]
fn chat_activity_thoughts_a_press_and_the_keyboard_ask_the_app_to_flip_it() {
    let mut rt = mount(both()[0], |_| {});
    click(&mut rt, "th-trigger");
    assert_eq!(rt.state.log, ["toggle"]);
    assert!(has(&rt, "th-text"));
    click(&mut rt, "th-rail");
    assert_eq!(rt.state.log.len(), 2, "the rail shuts it");
    for key in [Key::Enter, Key::Text(" ".into())] {
        let mut rt = mount(both()[0], |_| {});
        press(&mut rt, Key::Tab);
        assert!(info(&rt, "th-trigger").focused);
        press(&mut rt, key.clone());
        assert_eq!(rt.state.log, ["toggle"], "{key:?}");
    }
}

#[test]
fn chat_activity_thoughts_with_nothing_written_there_is_nothing_to_open() {
    for reasoning in ["", "  \n "] {
        let mut rt = mount(both()[0], |s| {
            s.reasoning = reasoning.into();
            s.open = true;
        });
        let trigger = info(&rt, "th-trigger");
        assert_eq!((trigger.role, trigger.expanded, trigger.focusable), ("group", None, false));
        assert_eq!(trigger.label.as_deref(), Some("Thought for 4s"));
        assert!(!has(&rt, "th-arrow") && !has(&rt, "th-body"), "no arrow and no body");
        click(&mut rt, "th-trigger");
        assert!(rt.state.log.is_empty(), "a press does nothing");
    }
}

#[test]
fn chat_activity_thoughts_under_reduce_motion_the_arrow_shows_at_once() {
    let frames = |reduced: bool| {
        let mut rt = mount(both()[0], |_| {});
        rt.set_system_reduced_motion(reduced);
        settle(&mut rt);
        let r = info(&rt, "th-label").rect;
        rt.pointer_move(r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
        let n = settle(&mut rt);
        assert_eq!(info(&rt, "th-arrow").opacity, 1.0);
        n
    };
    let (moving, reduced) = (frames(false), frames(true));
    assert!(reduced <= 3, "it settles at once: {reduced} frames");
    assert!(reduced < moving, "against {moving} frames when moving");
}

#[test]
fn chat_activity_thoughts_a_running_thought_rests_under_reduce_motion() {
    let mut rt = mount(both()[0], |s| {
        s.running = true;
        s.open = true;
    });
    rt.set_system_reduced_motion(true);
    assert!(settle(&mut rt) < 600);
}

#[test]
fn chat_activity_thoughts_without_on_toggle_is_a_still_line_with_no_arrow() {
    fn still(s: &Demo, _: &mut Cx<Demo>) -> El {
        col().items_start().w(420.0).child(Thoughts::new("th", s.reasoning.clone()).took(duration(4)).open(true).build_in(s.t, false))
    }
    let t = both()[0];
    let state = Demo { t, reasoning: REASONING.into(), running: false, took: None, open: true, log: Vec::new() };
    let mut rt = Runtime::new(state, still, (480.0, 360.0), Env::new(t.dark(), 2.0));
    rt.frame(0.0);
    let trigger = info(&rt, "th-trigger");
    assert_eq!((trigger.role, trigger.expanded, trigger.focusable), ("group", None, false));
    assert_eq!(trigger.label.as_deref(), Some("Thought for 4s"));
    assert!(!has(&rt, "th-arrow") && !has(&rt, "th-body"), "nothing to open it with");
}
