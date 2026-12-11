use super::*;
use crate::card::plain::LINE_MAX;
use crate::tool::testing::{away, has, over, press, settle, tab};
use crate::tool::{BODY_INSET, TRIGGER_H};
use rune::{Cx, Env, Key, Runtime, col, text};
use sleipnir_ui::elements::testing::{a11y, both, click, info, inside};
use sleipnir_ui::foundations::{Theme, Tone};

/// What a test window holds: the call's phase and whether it is open, how it is built, and what
/// its toggle did.
struct Demo {
    t: Theme<'static>,
    phase: Phase,
    open: bool,
    rtl: bool,
    toggles: bool,
    shape: fn(ToolCall) -> ToolCall,
    log: Vec<&'static str>,
}

fn plain(call: ToolCall) -> ToolCall {
    call
}

/// Every optional part.
fn full(call: ToolCall) -> ToolCall {
    call.args(["limit=20".to_owned(), "offset=3".to_owned()]).count(12).tag("Beta", Tone::Accent).repeat(3)
}

fn view(s: &Demo, cx: &mut Cx<Demo>) -> El {
    let call = ToolCall::new("tc", "Read")
        .subject("src/main.rs")
        .phase(s.phase)
        .open(s.open)
        .body(text("The file's lines").key("result"))
        .reduced_motion(cx.is_reduced_motion());
    let call = (s.shape)(call);
    let call = if s.toggles {
        call.on_toggle(|s: &mut Demo, open, _: &mut Tx| {
            s.open = open;
            s.log.push(if open { "open" } else { "shut" });
        })
    } else {
        call
    };
    col().items_start().child(call.build_in(s.t, s.rtl))
}

fn mount_with(t: Theme<'static>, phase: Phase, shape: fn(ToolCall) -> ToolCall) -> Runtime<Demo> {
    let state = Demo { t, phase, open: false, rtl: false, toggles: true, shape, log: Vec::new() };
    let mut rt = Runtime::new(state, view, (480.0, 360.0), Env::new(t.dark(), 2.0));
    rt.frame(0.0);
    rt
}

fn mount(t: Theme<'static>, phase: Phase) -> Runtime<Demo> {
    mount_with(t, phase, plain)
}

fn set(rt: &mut Runtime<Demo>, f: impl FnOnce(&mut Demo)) {
    rt.update(|s, _| f(s));
    rt.frame(0.0);
}

fn right(rt: &Runtime<Demo>, key: &str) -> f32 {
    let r = info(rt, key).rect;
    r[0] + r[2]
}

#[test]
fn chat_tool_call_trigger_is_a_28_pt_button_named_by_title_and_subject() {
    for t in both() {
        let rt = mount(t, Phase::Completed);
        let trigger = info(&rt, "tc-trigger");
        assert_eq!((trigger.role, trigger.label.as_deref(), trigger.expanded), ("button", Some("Read src/main.rs"), Some(false)));
        assert!(trigger.focusable);
        assert_eq!(trigger.rect[3], TRIGGER_H);
        let name = a11y(&rt, "tc-trigger").and_then(|n| n.get("name").cloned());
        assert_eq!(name, Some("Read src/main.rs".into()), "one name, from the title and the subject");
        for hidden in ["tc-title", "tc-subject"] {
            assert!(a11y(&rt, hidden).is_none(), "{hidden} is said once, by the button");
        }
        assert!(a11y(&rt, "tc").is_none_or(|n| n.get("name").is_none()), "the row around it names nothing");
    }
}

#[test]
fn chat_tool_call_the_title_is_muted_and_the_subject_bright() {
    for t in both() {
        let rt = mount(t, Phase::Completed);
        let (title, subject) = (info(&rt, "tc-title"), info(&rt, "tc-subject"));
        assert_eq!((title.text.as_deref(), title.text_color), (Some("Read"), Some(t.muted())));
        assert_eq!((subject.text.as_deref(), subject.text_color), (Some("src/main.rs"), Some(t.text())));
        assert!(title.rect[0] < subject.rect[0], "the title leads");
    }
}

#[test]
fn chat_tool_call_pending_and_running_shimmer_the_title() {
    for t in both() {
        for phase in [Phase::Pending, Phase::Running] {
            let rt = mount(t, phase);
            let title = info(&rt, "tc-title");
            assert_eq!((title.role, title.label.as_deref()), ("status", Some("Read")), "{phase:?}");
            assert!(inside(&rt, "tc-title", "sheen").loop_phase.is_some(), "{phase:?} sweeps a band");
        }
    }
}

#[test]
fn chat_tool_call_stopped_completed_and_errored_never_shimmer() {
    for t in both() {
        for phase in [Phase::Stopped, Phase::Completed, Phase::Errored] {
            let rt = mount(t, phase);
            assert!(!has(&rt, "sheen"), "{phase:?} draws no band");
            let title = info(&rt, "tc-title");
            assert_eq!((title.text.as_deref(), title.text_color), (Some("Read"), Some(t.muted())), "{phase:?}");
        }
    }
}

#[test]
fn chat_tool_call_a_phase_says_what_it_is_to_assistive_technology() {
    let described =
        |phase| a11y(&mount(both()[0], phase), "tc-trigger").and_then(|n| n.get("description").and_then(|d| d.as_str().map(str::to_owned)));
    assert_eq!(described(Phase::Pending).as_deref(), Some("Pending"));
    assert_eq!(described(Phase::Running).as_deref(), Some("Running"));
    assert_eq!(described(Phase::Stopped).as_deref(), Some("Stopped"));
    assert_eq!(described(Phase::Errored).as_deref(), Some("Failed"));
    assert_eq!(described(Phase::Completed), None, "a finished call has nothing to add");
}

#[test]
fn chat_tool_call_an_errored_call_wears_a_danger_failed_tag_unless_the_app_gave_one() {
    for t in both() {
        let rt = mount(t, Phase::Errored);
        let tag = info(&rt, "tc-tag");
        assert_eq!((tag.role, tag.label.as_deref()), ("status", Some("Failed")));
        assert_eq!(tag.border_color, Some(t.tone(Tone::Danger).border));
        let rt = mount_with(t, Phase::Errored, |c| c.tag("Exit 1", Tone::Warning));
        assert_eq!(info(&rt, "tc-tag").label.as_deref(), Some("Exit 1"), "the app's tag wins");
        let rt = mount(t, Phase::Completed);
        assert!(!has(&rt, "tc-tag"));
    }
}

#[test]
fn chat_tool_call_draws_its_optional_parts_in_order() {
    for t in both() {
        let rt = mount_with(t, Phase::Completed, full);
        assert_eq!(info(&rt, "tc-arg-0").text.as_deref(), Some("limit=20"));
        assert_eq!(info(&rt, "tc-arg-1").text.as_deref(), Some("offset=3"));
        assert_eq!(info(&rt, "tc-arg-0").text_color, Some(t.text()));
        let count = info(&rt, "tc-count");
        assert_eq!((count.text.as_deref(), count.text_color), (Some("· 12 matches"), Some(t.muted())));
        assert_eq!(info(&rt, "tc-tag").label.as_deref(), Some("Beta"));
        assert_eq!(info(&rt, "tc-repeat").label.as_deref(), Some("Repeated 3 times"));
        let xs: Vec<f32> = ["tc-title", "tc-subject", "tc-arg-0", "tc-arg-1", "tc-count", "tc-tag", "tc-repeat", "tc-arrow"]
            .iter()
            .map(|k| info(&rt, k).rect[0])
            .collect();
        assert!(xs.windows(2).all(|w| w[0] < w[1]), "title, subject, arguments, count, tag, badge, arrow: {xs:?}");
        assert_eq!(info(&rt, "tc-trigger").rect[3], TRIGGER_H, "all of it on one line");
    }
}

#[test]
fn chat_tool_call_parts_that_were_not_given_are_not_drawn() {
    let rt = mount(both()[0], Phase::Completed);
    for gone in ["tc-arg-0", "tc-count", "tc-tag", "tc-repeat", "tc-body"] {
        assert!(!has(&rt, gone), "{gone}");
    }
    let rt = mount_with(both()[0], Phase::Completed, |c| c.repeat(1));
    assert!(!has(&rt, "tc-repeat"), "one call is not a repeat");
    let rt = mount_with(both()[0], Phase::Completed, |c| c.repeat(2));
    assert!(has(&rt, "tc-repeat"));
}

#[test]
fn chat_tool_matches_label_is_singular_for_one() {
    assert_eq!(matches_label(0), "0 matches");
    assert_eq!(matches_label(1), "1 match");
    assert_eq!(matches_label(12), "12 matches");
    let rt = mount_with(both()[0], Phase::Completed, |c| c.count(1));
    assert_eq!(info(&rt, "tc-count").text.as_deref(), Some("· 1 match"));
}

#[test]
fn chat_tool_call_the_subject_is_one_line_and_fades_where_it_overflows() {
    let rt = mount_with(both()[0], Phase::Completed, |c| c.subject("cargo test\n  --lib"));
    assert_eq!(info(&rt, "tc-subject").text.as_deref(), Some("cargo test --lib"));
    assert_eq!(info(&rt, "tc-trigger").label.as_deref(), Some("Read cargo test --lib"), "the name says it on one line too");
    for t in both() {
        let rt = mount_with(t, Phase::Completed, |c| c.subject("a/very/long/path/".repeat(30)).tag("Beta", Tone::Accent));
        let subject = info(&rt, "tc-subject");
        assert!(subject.truncate && subject.text_cut, "it fades out instead of growing the row");
        assert_eq!(info(&rt, "tc-trigger").rect[3], TRIGGER_H);
        assert!(right(&rt, "tc-arrow") <= 480.0 + 0.01, "the arrow stays in the window");
        assert!(has(&rt, "tc-tag"), "and so does the tag");
    }
}

#[test]
fn chat_tool_call_one_line_collapses_runs_of_whitespace_in_the_subject_and_args() {
    let rt = mount_with(both()[0], Phase::Completed, |c| c.subject("grep  \"a  b\"\n src").args(["path=a\t\tb".to_owned()]));
    assert_eq!(info(&rt, "tc-subject").text.as_deref(), Some("grep \"a b\" src"));
    assert_eq!(info(&rt, "tc-arg-0").text.as_deref(), Some("path=a b"));
}

#[test]
fn chat_tool_call_a_huge_subject_and_args_are_capped_before_the_shaper() {
    let rt = mount_with(both()[0], Phase::Completed, |c| {
        c.subject("a/very/long/path/".repeat(100_000)).args(["k=".to_owned() + &"v".repeat(2_000_000), "x".repeat(900)])
    });
    for key in ["tc-subject", "tc-arg-0", "tc-arg-1"] {
        let text = info(&rt, key).text.unwrap_or_default();
        assert!(text.chars().count() <= LINE_MAX, "{key}: {}", text.chars().count());
        assert!(text.ends_with('…'), "{key}: says it goes on");
    }
    let name = info(&rt, "tc-trigger").label.unwrap_or_default();
    assert!(name.chars().count() <= "Read ".len() + LINE_MAX, "the name is capped too: {}", name.chars().count());
    assert_eq!(info(&rt, "tc-trigger").rect[3], TRIGGER_H);
    let rt = mount_with(both()[0], Phase::Completed, |c| c.subject("s".repeat(LINE_MAX)));
    assert_eq!(info(&rt, "tc-subject").text.map(|t| t.chars().count()), Some(LINE_MAX), "exactly the cap is kept whole");
}

#[test]
fn chat_tool_call_a_code_subject_reads_left_to_right_and_names_the_command() {
    let rt = mount_with(both()[0], Phase::Completed, |c| c.subject("ls -la ./src").code(true));
    assert_eq!(info(&rt, "tc-subject").text.as_deref(), Some("ls -la ./src"));
    assert_eq!(info(&rt, "tc-trigger").label.as_deref(), Some("Read ls -la ./src"));
}

#[test]
fn chat_tool_call_a_call_without_a_subject_is_named_by_its_title() {
    let rt = mount_with(both()[0], Phase::Completed, |_| ToolCall::new("tc", "Todos"));
    assert_eq!(info(&rt, "tc-trigger").label.as_deref(), Some("Todos"));
    assert!(!has(&rt, "tc-subject"));
}

#[test]
fn chat_tool_call_the_arrow_shows_on_hover_or_focus_and_stays_while_open() {
    for t in both() {
        let mut rt = mount(t, Phase::Completed);
        settle(&mut rt);
        assert_eq!(info(&rt, "tc-arrow").opacity, 0.0, "hidden at rest");
        over(&mut rt, "tc-trigger");
        assert_eq!(info(&rt, "tc-arrow").opacity, 1.0, "shown under the pointer");
        away(&mut rt);
        assert_eq!(info(&rt, "tc-arrow").opacity, 0.0, "hidden again when the pointer leaves");
        tab(&mut rt);
        settle(&mut rt);
        assert!(info(&rt, "tc-trigger").focused);
        assert_eq!(info(&rt, "tc-arrow").opacity, 1.0, "shown to keyboard focus");

        let mut rt = mount(t, Phase::Completed);
        set(&mut rt, |s| s.open = true);
        settle(&mut rt);
        assert_eq!(info(&rt, "tc-arrow").opacity, 1.0, "an open call keeps its arrow");
    }
}

#[test]
fn chat_tool_call_a_press_asks_the_app_to_open_and_the_body_hangs_in_12_pt() {
    for t in both() {
        let mut rt = mount_with(t, Phase::Completed, plain);
        assert!(!has(&rt, "tc-body") && !has(&rt, "result"), "a shut call mounts no body");
        click(&mut rt, "tc-trigger");
        assert_eq!(rt.state.log, ["open"]);
        assert_eq!(info(&rt, "tc-trigger").expanded, Some(true));
        let (trigger, result, body) = (info(&rt, "tc-trigger"), info(&rt, "result"), info(&rt, "tc-body"));
        assert_eq!(result.text.as_deref(), Some("The file's lines"));
        assert!((result.rect[0] - trigger.rect[0] - BODY_INSET).abs() < 0.01, "inset 12: {:?} in {:?}", result.rect, trigger.rect);
        assert!(body.rect[1] >= trigger.rect[1] + trigger.rect[3], "under the trigger");
        click(&mut rt, "tc-trigger");
        assert_eq!(rt.state.log, ["open", "shut"]);
        assert!(!has(&rt, "result"), "shut, the body is gone, not folding away");
    }
}

#[test]
fn chat_tool_call_enter_and_space_on_the_trigger_toggle() {
    let mut rt = mount(both()[0], Phase::Completed);
    tab(&mut rt);
    assert!(info(&rt, "tc-trigger").focused, "the trigger is the call's one stop");
    press(&mut rt, Key::Text(" ".into()));
    assert_eq!(rt.state.log, ["open"], "space");
    press(&mut rt, Key::Enter);
    assert_eq!(rt.state.log, ["open", "shut"], "enter");
    assert!(info(&rt, "tc-trigger").focused, "focus stays on it");
}

#[test]
fn chat_tool_call_with_nothing_to_open_is_a_still_row() {
    let mut rt = mount(both()[0], Phase::Completed);
    set(&mut rt, |s| {
        s.toggles = false;
        s.open = true;
    });
    let row = info(&rt, "tc-trigger");
    assert_eq!((row.role, row.label.as_deref(), row.expanded, row.focusable), ("group", Some("Read src/main.rs"), None, false));
    assert!(!has(&rt, "tc-arrow") && !has(&rt, "tc-body"), "no arrow, and no body to show");
}

#[test]
fn chat_tool_call_every_part_is_keyed_under_the_call() {
    let mut rt = mount_with(both()[0], Phase::Completed, full);
    set(&mut rt, |s| s.open = true);
    for part in ["trigger", "words", "title", "subject", "arg-0", "arg-1", "count", "tag", "repeat", "arrow", "body"] {
        assert!(has(&rt, &format!("tc-{part}")), "tc-{part}");
    }
    assert!(has(&rt, "tc"));
}

#[test]
fn chat_tool_call_under_reduce_motion_the_arrow_shows_and_turns_at_once() {
    let reveal = |reduced: bool| {
        let mut rt = mount(both()[0], Phase::Completed);
        rt.set_system_reduced_motion(reduced);
        settle(&mut rt);
        let n = over(&mut rt, "tc-trigger");
        assert_eq!(info(&rt, "tc-arrow").opacity, 1.0);
        n
    };
    let (moving, reduced) = (reveal(false), reveal(true));
    assert!(reduced <= 3, "it settles at once: {reduced} frames");
    assert!(reduced < moving, "against {moving} frames when moving");

    let turn = |reduced: bool| {
        let mut rt = mount(both()[0], Phase::Completed);
        rt.set_system_reduced_motion(reduced);
        click(&mut rt, "tc-trigger");
        settle(&mut rt)
    };
    let (moving, reduced) = (turn(false), turn(true));
    assert!(reduced < moving, "the arrow turns in {reduced} frames against {moving} when moving");
}

#[test]
fn chat_tool_call_in_a_right_to_left_locale_the_arrow_ends_the_line_at_the_left() {
    for t in both() {
        let mut rt = mount_with(t, Phase::Completed, full);
        set(&mut rt, |s| {
            s.rtl = true;
            s.open = true;
        });
        settle(&mut rt);
        let (trigger, title, arrow) = (info(&rt, "tc-trigger"), info(&rt, "tc-title"), info(&rt, "tc-arrow"));
        assert!(arrow.rect[0] < title.rect[0], "the arrow is past the words, at the left: {:?} {:?}", arrow.rect, title.rect);
        assert!(title.rect[0] > trigger.rect[0] + trigger.rect[2] / 2.0, "the title starts at the right");
        let gap = right(&rt, "tc-trigger") - right(&rt, "result");
        assert!((gap - BODY_INSET).abs() < 0.01, "the body hangs 12 pt from the right: {gap}");
    }
}
