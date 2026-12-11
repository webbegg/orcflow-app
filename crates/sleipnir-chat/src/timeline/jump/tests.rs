use super::*;
use rune::{Cx, Env, Runtime, col};
use sleipnir_ui::elements::testing::{a11y, both, click, info, inside};

const FRAME: f64 = 1.0 / 60.0;
/// More frames than the entrance takes.
const FRAMES: usize = 60;

struct Demo {
    t: Theme<'static>,
    shown: bool,
    log: Vec<&'static str>,
}

fn view(s: &Demo, _: &mut Cx<Demo>) -> El {
    let jump = JumpToLatest::new("jump").shown(s.shown).on_press(|s: &mut Demo| s.log.push("jump")).build(s.t);
    col().items_start().child(jump)
}

fn mount(t: Theme<'static>, shown: bool, reduced: bool) -> Runtime<Demo> {
    let mut rt = Runtime::new(Demo { t, shown, log: Vec::new() }, view, (480.0, 360.0), Env::new(t.dark(), 2.0));
    rt.set_system_reduced_motion(reduced);
    rt.frame(0.0);
    rt
}

fn show(rt: &mut Runtime<Demo>, shown: bool) {
    rt.update(|s, _| s.shown = shown);
}

/// The button as drawn after each frame: (opacity, top edge, gone). `None` once it is not in
/// the tree.
fn run(rt: &mut Runtime<Demo>) -> Vec<Option<(f32, f32)>> {
    (0..FRAMES)
        .map(|_| {
            rt.frame(FRAME);
            rt.elements().into_iter().find(|e| e.key.as_deref() == Some("jump-button")).map(|e| (e.opacity, e.rect[1]))
        })
        .collect()
}

#[test]
fn chat_timeline_jump_is_not_in_the_view_until_shown() {
    for t in both() {
        let rt = mount(t, false, false);
        assert!(info(&rt, "jump").rect[2] == 0.0, "the holder takes no room");
        assert!(rt.elements().iter().all(|e| e.key.as_deref() != Some("jump-button")), "no button");
        assert!(a11y(&rt, "jump-button").is_none(), "nothing for assistive technology");
    }
}

#[test]
fn chat_timeline_jump_is_a_small_button_named_by_its_words() {
    for t in both() {
        let rt = mount(t, true, false);
        let b = info(&rt, "jump-button");
        assert_eq!((b.role, b.label.as_deref(), b.focusable), ("button", Some("Jump to latest"), true));
        assert_eq!((b.rect[2], b.rect[3]), (SIZE, SIZE));
        let node = a11y(&rt, "jump-button").map(|n| n.to_string()).unwrap_or_default();
        assert!(node.contains("Jump to latest"), "{node}");
        assert!(a11y(&rt, "jump-arrow").is_none(), "the arrow is decoration");
        assert!(inside(&rt, "jump-button", "jump-arrow").rect[2] > 0.0, "an arrow inside");
    }
}

#[test]
fn chat_timeline_jump_a_press_runs_what_the_app_gave() {
    let mut rt = mount(both()[0], true, false);
    click(&mut rt, "jump-button");
    assert_eq!(rt.state.log, ["jump"]);
}

#[test]
fn chat_timeline_jump_rises_in_to_its_place() {
    let mut rt = mount(both()[1], false, false);
    show(&mut rt, true);
    let frames = run(&mut rt);
    let place = frames.last().copied().flatten().expect("it is there");
    assert_eq!(place.0, 1.0, "whole at rest");
    let first = frames.iter().flatten().next().copied().expect("it appears");
    assert!(first.0 < 1.0, "it fades in: {first:?}");
    assert!(first.1 > place.1 + RISE / 2.0, "from below its place: {first:?} then {place:?}");
    assert!(frames.iter().flatten().all(|&(_, y)| y <= first.1 && y >= place.1), "it only travels up: {frames:?}");
}

#[test]
fn chat_timeline_jump_leaves_the_way_it_came_and_is_gone() {
    let mut rt = mount(both()[0], true, false);
    show(&mut rt, false);
    let frames = run(&mut rt);
    assert!(frames.iter().flatten().any(|&(o, _)| o > 0.0 && o < 1.0), "it fades out: {frames:?}");
    assert_eq!(frames.last().copied().flatten(), None, "and is gone from the tree");
}

#[test]
fn chat_timeline_jump_reduce_motion_appears_without_travel() {
    let mut rt = mount(both()[0], false, true);
    show(&mut rt, true);
    let frames = run(&mut rt);
    let place = frames.last().copied().flatten().expect("it is there");
    assert_eq!(place.0, 1.0);
    assert!(frames.iter().flatten().all(|&(_, y)| y == place.1), "it never moves: {frames:?}");
}

#[test]
fn chat_timeline_jump_comes_back_after_leaving() {
    let mut rt = mount(both()[0], true, false);
    for shown in [false, true] {
        show(&mut rt, shown);
        let frames = run(&mut rt);
        assert_eq!(frames.last().copied().flatten().is_some(), shown);
    }
    click(&mut rt, "jump-button");
    assert_eq!(rt.state.log, ["jump"]);
}
