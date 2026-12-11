use super::*;
use rune::{Cx, Env, Key, KeyEvent, Mods, Runtime, col};
use sleipnir_ui::elements::testing::{a11y, both, click, info, inside};
use sleipnir_ui::typography::clock_text;

/// What a test window holds: the tail's state, whether it shows `copied`, the app's clock, and
/// what Copy did.
struct Demo {
    t: Theme<'static>,
    tail: Tail,
    copied: bool,
    clock: LiveText,
    log: Vec<&'static str>,
}

fn view(s: &Demo, cx: &mut Cx<Demo>) -> El {
    let tail = TurnTail::new("tail")
        .state(s.tail.clone())
        .copied(s.copied)
        .reduced_motion(cx.is_reduced_motion())
        .on_copy(|s: &mut Demo, _: &mut Tx| {
            s.log.push("copy");
            s.copied = true;
        })
        .build(s.t);
    col().items_start().child(tail)
}

fn mount(t: Theme<'static>, tail: Tail) -> Runtime<Demo> {
    let state = Demo { t, tail, copied: false, clock: LiveText::new(clock_text(5)), log: Vec::new() };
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

/// Frames of 1/60 s until nothing moves; how many it took.
fn settle(rt: &mut Runtime<Demo>) -> usize {
    (0..600).position(|_| !rt.frame(1.0 / 60.0)).expect("it comes to rest")
}

fn tab(rt: &mut Runtime<Demo>) {
    rt.key(KeyEvent { key: Key::Tab, mods: Mods::default() });
    rt.frame(0.0);
}

fn over(rt: &mut Runtime<Demo>, key: &str) {
    let r = info(rt, key).rect;
    rt.pointer_move(r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
    settle(rt);
}

#[test]
fn chat_turn_tail_running_shows_working_and_the_elapsed_time() {
    for t in both() {
        let probe = mount(t, Tail::working());
        let rt = mount(t, Tail::working().elapsed(&probe.state.clock));
        assert_eq!(info(&rt, "tail-word").label.as_deref(), Some("Working"));
        let timer = info(&rt, "tail-elapsed");
        assert_eq!((timer.role, timer.text.as_deref()), ("timer", Some("0:05")));
        for gone in ["tail-copy", "tail-meta", "tail-interrupted"] {
            assert!(!has(&rt, gone), "{gone} waits for the turn to end");
        }
        let (status, word) = (info(&rt, "tail-status"), info(&rt, "tail-word"));
        assert!(word.rect[0] < timer.rect[0] && timer.rect[0] >= status.rect[0], "the word, then its time");
    }
}

#[test]
fn chat_turn_tail_without_a_clock_shows_only_the_word() {
    let rt = mount(both()[0], Tail::working());
    assert!(has(&rt, "tail-word") && !has(&rt, "tail-elapsed"));
}

#[test]
fn chat_turn_tail_thinking_and_the_apps_own_word() {
    let mut rt = mount(both()[0], Tail::thinking());
    assert_eq!(info(&rt, "tail-word").label.as_deref(), Some("Thinking"));
    set(&mut rt, |s| s.tail = Tail::working().status("Reading files"));
    settle(&mut rt);
    assert_eq!(info(&rt, "tail-word").label.as_deref(), Some("Reading files"));
}

#[test]
fn chat_turn_tail_a_tick_repaints_the_clock_without_rebuilding() {
    let mut rt = mount(both()[0], Tail::working());
    let clock = rt.state.clock.clone();
    set(&mut rt, |s| s.tail = Tail::working().elapsed(&clock));
    clock.set(clock_text(65));
    rt.frame(0.0);
    assert_eq!(info(&rt, "tail-elapsed").text.as_deref(), Some("1:05"));
}

#[test]
fn chat_turn_tail_done_shows_copy_and_the_meta() {
    for t in both() {
        let rt = mount(t, Tail::done().meta("Model · 1s"));
        let copy = info(&rt, "tail-copy");
        assert_eq!((copy.role, copy.label.as_deref()), ("button", Some("Copy")));
        assert!(copy.focusable);
        assert!(copy.rect[2] >= COPY_SIZE && copy.rect[3] >= COPY_SIZE, "at least the library's smallest hit: {:?}", copy.rect);
        assert_eq!(info(&rt, "tail-meta").text.as_deref(), Some("Model · 1s"));
        for gone in ["tail-word", "tail-elapsed", "tail-interrupted"] {
            assert!(!has(&rt, gone), "{gone} belongs to another state");
        }
        assert!(info(&rt, "tail-copy").rect[0] < info(&rt, "tail-meta").rect[0], "Copy first, then the meta");
        assert_eq!(info(&rt, "tail").rect[3], HEIGHT, "the row is as tall as Copy");
    }
}

#[test]
fn chat_turn_tail_done_without_meta_has_copy_alone() {
    let rt = mount(both()[0], Tail::done());
    assert!(has(&rt, "tail-copy") && !has(&rt, "tail-meta"));
}

#[test]
fn chat_turn_tail_copy_press_calls_back_and_the_check_reads_copied() {
    for t in both() {
        let mut rt = mount(t, Tail::done().meta("Model · 1s"));
        click(&mut rt, "tail-copy");
        assert_eq!(rt.state.log, ["copy"]);
        assert!(rt.state.copied);
        let done = info(&rt, "tail-copy");
        assert_eq!((done.role, done.label.as_deref(), done.help.as_deref()), ("button", Some("Copied"), Some("Copied")));
        assert!(has(&rt, "tick"), "the check shows");
    }
}

#[test]
fn chat_turn_tail_copy_by_keyboard() {
    let mut rt = mount(both()[0], Tail::done());
    tab(&mut rt);
    assert!(info(&rt, "tail-copy").focused, "Copy is the tail's one stop");
    rt.key(KeyEvent { key: Key::Text(" ".into()), mods: Mods::default() });
    rt.frame(0.0);
    assert_eq!(rt.state.log, ["copy"]);
}

#[test]
fn chat_turn_tail_interrupted_says_so_muted_and_keeps_no_copy() {
    for t in both() {
        let rt = mount(t, Tail::Interrupted);
        let word = info(&rt, "tail-interrupted");
        assert_eq!(word.text.as_deref(), Some("Interrupted"));
        assert_eq!(word.text_color, Some(t.muted()));
        for gone in ["tail-word", "tail-elapsed", "tail-copy", "tail-meta"] {
            assert!(!has(&rt, gone), "{gone} belongs to another state");
        }
    }
}

#[test]
fn chat_turn_tail_meta_is_hidden_at_rest_and_shows_on_hover_or_focus() {
    for t in both() {
        let mut rt = mount(t, Tail::done().meta("Model · 1s"));
        settle(&mut rt);
        assert_eq!(info(&rt, "tail-meta").opacity, 0.0, "hidden at rest");
        assert_eq!(info(&rt, "tail-copy").opacity, 1.0, "Copy never hides");
        over(&mut rt, "tail-meta");
        assert_eq!(info(&rt, "tail-meta").opacity, 1.0, "shown under the pointer");
        assert_eq!(info(&rt, "tail-copy").opacity, 1.0);
        rt.pointer_move(400.0, 300.0);
        settle(&mut rt);
        assert_eq!(info(&rt, "tail-meta").opacity, 0.0, "hidden again when the pointer leaves");

        tab(&mut rt);
        settle(&mut rt);
        assert!(info(&rt, "tail-copy").focused);
        assert_eq!(info(&rt, "tail-meta").opacity, 1.0, "shown to keyboard focus");
    }
}

#[test]
fn chat_turn_tail_status_row_is_one_polite_live_region_in_every_state() {
    let mut rt = mount(both()[0], Tail::working());
    for tail in [Tail::working(), Tail::done().meta("Model · 1s"), Tail::Interrupted] {
        set(&mut rt, |s| s.tail = tail);
        settle(&mut rt);
        let node = a11y(&rt, "tail-status").unwrap_or_else(|| panic!("the live region stays mounted"));
        assert!(node.to_string().to_lowercase().contains("polite"), "{node}");
    }
}

#[test]
fn chat_turn_tail_the_status_row_survives_working_giving_way_to_done() {
    let mut rt = mount(both()[0], Tail::working());
    let before = info(&rt, "tail-status");
    set(&mut rt, |s| s.tail = Tail::done().meta("Model · 1s"));
    settle(&mut rt);
    let after = info(&rt, "tail-status");
    assert_eq!(before.path, after.path, "the same element: assistive technology hears a change, not an arrival");
    assert_eq!(inside(&rt, "tail-status", "tail-meta").text.as_deref(), Some("Model · 1s"));
    assert!(!has(&rt, "tail-word"));
}

#[test]
fn chat_turn_tail_every_part_has_one_name_and_the_row_is_layout_only() {
    let rt = mount(both()[0], Tail::done().meta("Model · 1s"));
    assert_eq!(a11y(&rt, "tail-copy").and_then(|n| n.get("name").cloned()), Some("Copy".into()));
    let tail = a11y(&rt, "tail");
    assert!(tail.is_none_or(|n| n.get("name").is_none()), "the row names nothing");
    let rt = mount(both()[0], Tail::thinking());
    assert_eq!(a11y(&rt, "tail-word").and_then(|n| n.get("name").cloned()), Some("Thinking".into()));
}

#[test]
fn chat_turn_tail_under_reduce_motion_the_meta_shows_at_once() {
    let frames = |reduced: bool| {
        let mut rt = mount(both()[0], Tail::done().meta("Model · 1s"));
        rt.set_system_reduced_motion(reduced);
        settle(&mut rt);
        let r = info(&rt, "tail-copy").rect;
        rt.pointer_move(r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
        let n = settle(&mut rt);
        assert_eq!(info(&rt, "tail-meta").opacity, 1.0);
        n
    };
    let (moving, reduced) = (frames(false), frames(true));
    assert!(reduced <= 3, "it settles at once: {reduced} frames");
    assert!(reduced < moving, "against {moving} frames when moving");
}

#[test]
fn chat_turn_tail_under_reduce_motion_the_word_changes_at_once() {
    let frames = |reduced: bool| {
        let mut rt = mount(both()[0], Tail::working());
        rt.set_system_reduced_motion(reduced);
        set(&mut rt, |s| s.tail = Tail::thinking());
        settle(&mut rt)
    };
    let (moving, reduced) = (frames(false), frames(true));
    assert!(reduced <= 3, "it settles at once: {reduced} frames");
    assert!(reduced < moving, "against {moving} frames when moving");
}

#[test]
fn chat_turn_tail_under_reduce_motion_the_check_grows_in_less_time() {
    let frames = |reduced: bool| {
        let mut rt = mount(both()[0], Tail::done());
        rt.set_system_reduced_motion(reduced);
        click(&mut rt, "tail-copy");
        let n = settle(&mut rt);
        assert_eq!(inside(&rt, "tail-copy", "tick").scale, 1.0, "the check rests at full size");
        n
    };
    let (moving, reduced) = (frames(false), frames(true));
    assert!(reduced < moving, "{reduced} frames against {moving} when moving");
}
