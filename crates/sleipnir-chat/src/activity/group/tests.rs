use rune::{Cx, Env, Key, KeyEvent, Mods, Runtime, col};
use sleipnir_ui::elements::testing::{a11y, both, info, inside};
use sleipnir_ui::foundations::TextRole;

use super::*;
use crate::activity::rules::Kind;

/// What a test window holds: the group's facts, whether it is open, and what its toggle did.
struct Demo {
    t: Theme<'static>,
    steps: Vec<Step>,
    open: bool,
    rows: usize,
    log: Vec<&'static str>,
}

fn view(s: &Demo, cx: &mut Cx<Demo>) -> El {
    let rows = (0..s.rows).map(|i| text(format!("Step {i}")).key(format!("row-{i}")).h(24.0)).collect();
    let group = ActivityGroup::of("g", &s.steps)
        .rows(rows)
        .open(s.open)
        .reduced_motion(cx.is_reduced_motion())
        .on_toggle(|s: &mut Demo, _: &mut Tx| {
            s.log.push("toggle");
            s.open = !s.open;
        })
        .build_in(s.t, false);
    col().items_start().w(420.0).child(group)
}

fn mount(t: Theme<'static>, steps: Vec<Step>, open: bool) -> Runtime<Demo> {
    let state = Demo { t, steps, open, rows: 3, log: Vec::new() };
    let mut rt = Runtime::new(state, view, (480.0, 360.0), Env::new(t.dark(), 2.0));
    rt.frame(0.0);
    rt
}

fn done() -> Vec<Step> {
    vec![Step::new(Kind::Edit).files(2), Step::new(Kind::Read), Step::new(Kind::Read), Step::new(Kind::Read), Step::new(Kind::Command)]
}

fn live() -> Vec<Step> {
    vec![Step::new(Kind::Read), Step::new(Kind::Command).running(true)]
}

fn set(rt: &mut Runtime<Demo>, f: impl FnOnce(&mut Demo)) {
    rt.update(|s, _| f(s));
    rt.frame(0.0);
}

fn has(rt: &Runtime<Demo>, key: &str) -> bool {
    rt.elements().iter().any(|e| e.key.as_deref() == Some(key) && !e.exiting)
}

/// Frames of 1/60 s until nothing moves; how many it took.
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

fn over(rt: &mut Runtime<Demo>, key: &str) {
    let r = info(rt, key).rect;
    rt.pointer_move(r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
    settle(rt);
}

#[test]
fn chat_activity_group_the_trigger_is_one_button_named_by_the_label() {
    for t in both() {
        let rt = mount(t, done(), false);
        let trigger = info(&rt, "g-trigger");
        assert_eq!(trigger.role, "button");
        assert_eq!(trigger.label.as_deref(), Some("Edited 2 files · 3 reads, 1 command"));
        assert_eq!(trigger.expanded, Some(false));
        assert!(trigger.focusable);
        assert_eq!(trigger.rect[3], TRIGGER_H, "a compact row");
        assert_eq!(inside(&rt, "g-trigger", "g-label").text_color, Some(t.muted()));
        assert_eq!(info(&rt, "g").rect[3], TRIGGER_H, "shut, the group is its trigger");
    }
}

#[test]
fn chat_activity_group_has_one_accessible_name_and_hides_its_parts() {
    let rt = mount(both()[0], done(), true);
    assert_eq!(a11y(&rt, "g-trigger").and_then(|n| n.get("name").cloned()), Some("Edited 2 files · 3 reads, 1 command".into()));
    for hidden in ["g-label", "g-arrow", "g-rail"] {
        assert!(a11y(&rt, hidden).is_none(), "{hidden} is not in the tree");
    }
    let group = a11y(&rt, "g");
    assert!(group.is_none_or(|n| n.get("name").is_none()), "the column around it names nothing");
}

#[test]
fn chat_activity_group_shut_shows_no_rows_and_open_shows_them_in_order() {
    let mut rt = mount(both()[0], done(), false);
    for i in 0..3 {
        assert!(!has(&rt, &format!("row-{i}")), "row {i} waits for the group to open");
    }
    assert!(!has(&rt, "g-body") && !has(&rt, "g-rail"));
    set(&mut rt, |s| s.open = true);
    settle(&mut rt);
    assert_eq!(info(&rt, "g-trigger").expanded, Some(true));
    let tops: Vec<f32> = (0..3).map(|i| info(&rt, &format!("row-{i}")).rect[1]).collect();
    assert!(tops.windows(2).all(|w| w[0] < w[1]), "in order: {tops:?}");
    assert!(tops[0] >= info(&rt, "g-trigger").rect[1] + TRIGGER_H, "under the trigger");
}

#[test]
fn chat_activity_group_open_rows_stand_fourteen_in_from_the_rail() {
    for t in both() {
        let rt = mount(t, done(), true);
        let (group, row) = (info(&rt, "g"), info(&rt, "row-0"));
        assert_eq!(row.rect[0] - group.rect[0], INSET, "14 in from the group's edge");
        let (strip, line) = (info(&rt, "g-rail"), info(&rt, "g-rail-line"));
        assert_eq!(strip.rect[0], group.rect[0], "the rail's strip is on the edge");
        assert_eq!(strip.rect[2], INSET);
        assert_eq!(line.rect[0] - group.rect[0], RAIL_AT, "its line is 2 in");
        assert!(line.rect[0] + line.rect[2] <= row.rect[0], "the line stays clear of the rows");
        assert_eq!(inside(&rt, "g-rail", "g-rail-line").rect, line.rect);
        let body = info(&rt, "g-body");
        assert_eq!((strip.rect[1], strip.rect[3]), (body.rect[1], body.rect[3]), "the rail runs the body's height");
    }
}

#[test]
fn chat_activity_group_the_start_side_is_pure_and_mirrors_in_a_right_to_left_locale() {
    assert_eq!(inset_sides(false), [INSET, 0.0]);
    assert_eq!(inset_sides(true), [0.0, INSET]);
    assert_eq!(rail_sides(false), [Some(0.0), None]);
    assert_eq!(rail_sides(true), [None, Some(0.0)]);
    assert_eq!(line_sides(false), [Some(RAIL_AT), None]);
    assert_eq!(line_sides(true), [None, Some(RAIL_AT)]);
}

#[test]
fn chat_activity_group_rtl_puts_the_inset_and_the_rail_on_the_right() {
    fn rtl_view(s: &Demo, _: &mut Cx<Demo>) -> El {
        let rows = (0..s.rows).map(|i| text(format!("Step {i}")).key(format!("row-{i}")).h(24.0)).collect();
        let group = ActivityGroup::of("g", &s.steps).rows(rows).open(true).on_toggle(|_: &mut Demo, _: &mut Tx| {});
        col().items_start().w(420.0).child(group.build_in(s.t, true))
    }
    let t = both()[0];
    let state = Demo { t, steps: done(), open: true, rows: 2, log: Vec::new() };
    let mut rt = Runtime::new(state, rtl_view, (480.0, 360.0), Env::new(t.dark(), 2.0));
    rt.frame(0.0);
    let (group, row) = (info(&rt, "g"), info(&rt, "row-0"));
    let (strip, line) = (info(&rt, "g-rail"), info(&rt, "g-rail-line"));
    assert!(row.rect[0] + row.rect[2] <= group.rect[0] + group.rect[2] - INSET + 0.5, "the rows stand in from the right: {:?}", row.rect);
    assert_eq!(strip.rect[0] + strip.rect[2], group.rect[0] + group.rect[2], "the strip is on the right edge");
    assert_eq!(group.rect[0] + group.rect[2] - (line.rect[0] + line.rect[2]), RAIL_AT);
    let (label, arrow) = (info(&rt, "g-label"), info(&rt, "g-arrow"));
    assert!(arrow.rect[0] < label.rect[0], "the arrow follows the label to its left");
}

#[test]
fn chat_activity_group_presses_and_the_rail_ask_the_app_to_flip_it() {
    let mut rt = mount(both()[0], done(), false);
    click(&mut rt, "g-trigger");
    assert_eq!(rt.state.log, ["toggle"]);
    assert!(rt.state.open, "the app flipped it");
    assert_eq!(info(&rt, "g-trigger").expanded, Some(true));
    click(&mut rt, "g-rail");
    assert_eq!(rt.state.log, ["toggle", "toggle"], "a press on the rail shuts it too");
    assert!(!rt.state.open && !has(&rt, "g-body"));
}

#[test]
fn chat_activity_group_the_rail_is_not_a_tab_stop() {
    let mut rt = mount(both()[0], done(), true);
    press(&mut rt, Key::Tab);
    assert!(info(&rt, "g-trigger").focused, "the trigger is the first stop");
    press(&mut rt, Key::Tab);
    assert!(!info(&rt, "g-rail").focused, "and the rail never is");
}

#[test]
fn chat_activity_group_works_from_the_keyboard_with_enter_and_space() {
    for key in [Key::Enter, Key::Text(" ".into())] {
        let mut rt = mount(both()[0], done(), false);
        press(&mut rt, Key::Tab);
        assert!(info(&rt, "g-trigger").focused, "the trigger is the group's one stop");
        press(&mut rt, key.clone());
        assert_eq!(rt.state.log, ["toggle"], "{key:?}");
        assert!(rt.state.open);
    }
}

#[test]
fn chat_activity_group_the_arrow_shows_on_hover_or_focus_and_always_while_open() {
    for t in both() {
        let mut rt = mount(t, done(), false);
        settle(&mut rt);
        assert_eq!(info(&rt, "g-arrow").opacity, 0.0, "hidden at rest");
        over(&mut rt, "g-label");
        assert_eq!(info(&rt, "g-arrow").opacity, 1.0, "shown under the pointer");
        rt.pointer_move(460.0, 340.0);
        settle(&mut rt);
        assert_eq!(info(&rt, "g-arrow").opacity, 0.0);
        press(&mut rt, Key::Tab);
        settle(&mut rt);
        assert_eq!(info(&rt, "g-arrow").opacity, 1.0, "shown to keyboard focus");
        let mut open = mount(t, done(), true);
        settle(&mut open);
        assert_eq!(info(&open, "g-arrow").opacity, 1.0, "open, it stays");
    }
}

#[test]
fn chat_activity_group_the_arrow_is_the_same_element_shut_or_open_so_it_turns_instead_of_swapping() {
    let mut rt = mount(both()[0], done(), false);
    let shut = info(&rt, "g-arrow");
    set(&mut rt, |s| s.open = true);
    settle(&mut rt);
    let open = info(&rt, "g-arrow");
    assert_eq!(shut.path, open.path);
    assert_eq!((open.rect[2], open.rect[3]), (sleipnir_ui::elements::disclosure::ARROW, sleipnir_ui::elements::disclosure::ARROW));
}

#[test]
fn chat_activity_group_shimmers_only_while_a_step_runs() {
    for t in both() {
        let rt = mount(t, live(), false);
        let sheen = inside(&rt, "g-trigger", "sheen");
        assert!(sheen.loop_phase.is_some(), "a running group's label sweeps a band");
        assert_eq!(info(&rt, "g-trigger").label.as_deref(), Some("Ran 1 command · 1 read"), "the words are the same running or not");
        assert!(a11y(&rt, "g-label").is_none() && a11y(&rt, "sheen").is_none(), "the shimmer's copies are hidden");
        let still = mount(t, done(), false);
        assert!(!has(&still, "sheen") && !has(&still, "lit"), "a settled group's label is still");
        assert_eq!(info(&still, "g-label").text.as_deref(), Some("Edited 2 files · 3 reads, 1 command"));
        assert!(info(&still, "g-label").loop_phase.is_none());
    }
}

#[test]
fn chat_activity_group_a_step_finishing_stops_the_shimmer_in_place() {
    let mut rt = mount(both()[0], live(), false);
    let before = info(&rt, "g-trigger").path;
    set(&mut rt, |s| s.steps = vec![Step::new(Kind::Read), Step::new(Kind::Command)]);
    settle(&mut rt);
    assert!(!has(&rt, "sheen"));
    assert_eq!(info(&rt, "g-trigger").path, before, "the same trigger, so a screen reader hears no new control");
}

#[test]
fn chat_activity_group_under_reduce_motion_the_arrow_shows_and_hides_at_once() {
    let frames = |reduced: bool| {
        let mut rt = mount(both()[0], done(), false);
        rt.set_system_reduced_motion(reduced);
        settle(&mut rt);
        over(&mut rt, "g-label");
        assert_eq!(info(&rt, "g-arrow").opacity, 1.0);
        rt.pointer_move(460.0, 340.0);
        let n = settle(&mut rt);
        (n, info(&rt, "g-arrow").opacity)
    };
    let (moving, reduced) = (frames(false), frames(true));
    assert_eq!(reduced.1, 0.0);
    assert!(reduced.0 <= 3, "the arrow hides at once: {} frames", reduced.0);
    assert!(reduced.0 < moving.0, "against {} frames when moving", moving.0);
}

#[test]
fn chat_activity_group_under_reduce_motion_it_comes_to_rest_while_running() {
    let mut rt = mount(both()[0], live(), true);
    rt.set_system_reduced_motion(true);
    assert!(settle(&mut rt) < 600, "a running group at rest under Reduce Motion draws no further frames");
}

#[test]
fn chat_activity_group_a_long_label_is_cut_inside_the_row() {
    let t = both()[0];
    let state = Demo { t, steps: Vec::new(), open: false, rows: 0, log: Vec::new() };
    fn long(s: &Demo, _: &mut Cx<Demo>) -> El {
        col().items_start().w(200.0).child(ActivityGroup::new("g", "word ".repeat(40)).build_in(s.t, false))
    }
    let mut rt = Runtime::new(state, long, (480.0, 360.0), Env::new(t.dark(), 2.0));
    rt.frame(0.0);
    let (group, label) = (info(&rt, "g"), info(&rt, "g-label"));
    assert_eq!(group.rect[3], TRIGGER_H, "one line");
    assert!(label.rect[0] + label.rect[2] <= group.rect[0] + group.rect[2] + 0.5, "inside the row: {:?}", label.rect);
}

#[test]
fn chat_activity_group_uses_the_row_type_and_tokens() {
    let t = both()[0];
    let rt = mount(t, done(), false);
    let label = info(&rt, "g-label");
    assert_eq!(label.text_style.map(|s| s.size), Some(t.font(TextRole::Row).size));
    assert_eq!(TRIGGER_H, 28.0);
    assert_eq!((INSET, RAIL_AT), (14.0, 2.0));
}

#[test]
fn chat_activity_group_an_empty_group_open_has_a_body_and_no_rows() {
    let t = both()[0];
    let state = Demo { t, steps: Vec::new(), open: true, rows: 0, log: Vec::new() };
    let mut rt = Runtime::new(state, view, (480.0, 360.0), Env::new(t.dark(), 2.0));
    rt.frame(0.0);
    assert!(has(&rt, "g-steps"));
}

#[test]
fn chat_activity_group_with_no_steps_or_words_still_has_a_name() {
    type View = fn(&Demo, &mut Cx<Demo>) -> El;
    fn group_in(s: &Demo, group: ActivityGroup) -> El {
        col().items_start().w(420.0).child(group.on_toggle(|_: &mut Demo, _: &mut Tx| {}).build_in(s.t, false))
    }
    let views: [(&str, View); 3] = [
        ("no steps", |s, _| group_in(s, ActivityGroup::of("g", &s.steps))),
        ("empty label", |s, _| group_in(s, ActivityGroup::new("g", ""))),
        ("blank label", |s, _| group_in(s, ActivityGroup::new("g", "  "))),
    ];
    for t in both() {
        for (what, view) in views {
            let state = Demo { t, steps: Vec::new(), open: false, rows: 0, log: Vec::new() };
            let mut rt = Runtime::new(state, view, (480.0, 360.0), Env::new(t.dark(), 2.0));
            rt.frame(0.0);
            assert_eq!(info(&rt, "g-trigger").label.as_deref(), Some("0 steps"), "{what}");
            let name = a11y(&rt, "g-trigger").and_then(|n| n.get("name").cloned());
            assert_eq!(name, Some("0 steps".into()), "{what}: a button is never nameless");
        }
    }
}

/// A group built without `on_toggle`.
fn still_view(s: &Demo, _: &mut Cx<Demo>) -> El {
    let rows = (0..s.rows).map(|i| text(format!("Step {i}")).key(format!("row-{i}")).h(24.0)).collect();
    col().items_start().w(420.0).child(ActivityGroup::of("g", &s.steps).rows(rows).open(s.open).build_in(s.t, false))
}

#[test]
fn chat_activity_group_without_on_toggle_is_a_still_group_row_with_no_arrow() {
    for open in [false, true] {
        let t = both()[0];
        let state = Demo { t, steps: done(), open, rows: 3, log: Vec::new() };
        let mut rt = Runtime::new(state, still_view, (480.0, 360.0), Env::new(t.dark(), 2.0));
        rt.frame(0.0);
        let row = info(&rt, "g-trigger");
        assert_eq!((row.role, row.expanded, row.focusable), ("group", None, false), "open {open}");
        assert_eq!(row.label.as_deref(), Some("Edited 2 files · 3 reads, 1 command"), "it is still named");
        assert!(!has(&rt, "g-arrow") && !has(&rt, "g-body") && !has(&rt, "g-rail"), "no arrow, no body, no rail: nothing to open");
        press(&mut rt, Key::Tab);
        assert!(!info(&rt, "g-trigger").focused, "no focus stop");
    }
}
