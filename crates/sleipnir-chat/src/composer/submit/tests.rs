use super::*;
use rune::{Cx, Env, Key, KeyEvent, Mods, Runtime, col};
use sleipnir_ui::elements::testing::{a11y, both, click, info, states};

/// The window's state: the theme, whether a reply runs, whether there is anything to send, and
/// what the button's callbacks did.
struct Demo {
    t: Theme<'static>,
    busy: bool,
    enabled: bool,
    reduced: bool,
    log: Vec<&'static str>,
}

fn view(s: &Demo, _: &mut Cx<Demo>) -> El {
    let button = SubmitButton::new("send")
        .busy(s.busy)
        .enabled(s.enabled)
        .reduced_motion(s.reduced)
        .on_send(|s: &mut Demo, _: &mut Tx| s.log.push("send"))
        .on_stop(|s: &mut Demo, _: &mut Tx| s.log.push("stop"))
        .build(s.t);
    col().items_start().child(button)
}

fn mount(t: Theme<'static>, busy: bool, enabled: bool) -> Runtime<Demo> {
    let mut rt = Runtime::new(Demo { t, busy, enabled, reduced: false, log: Vec::new() }, view, (200.0, 100.0), Env::new(t.dark(), 2.0));
    rt.frame(0.0);
    rt
}

fn has(rt: &Runtime<Demo>, key: &str) -> bool {
    rt.elements().iter().any(|e| e.key.as_deref() == Some(key))
}

fn leaving(rt: &Runtime<Demo>, key: &str) -> bool {
    rt.elements().iter().any(|e| e.key.as_deref() == Some(key) && e.exiting)
}

fn name_of(rt: &Runtime<Demo>) -> Option<String> {
    a11y(rt, "send").and_then(|n| n.get("name").and_then(|v| v.as_str()).map(str::to_owned))
}

#[test]
fn chat_composer_submit_is_named_send_while_idle_and_stop_while_busy() {
    for t in both() {
        for (busy, word) in [(false, "Send"), (true, "Stop")] {
            let rt = mount(t, busy, true);
            let b = info(&rt, "send");
            assert_eq!((b.role, b.label.as_deref(), b.help.as_deref()), ("button", Some(word), Some(word)));
            assert_eq!(name_of(&rt).as_deref(), Some(word));
            assert!(b.focusable && !states(&rt, "send").contains("disabled"), "{word} is a Tab stop");
        }
    }
}

#[test]
fn chat_composer_submit_is_one_round_28_pt_button_that_keeps_its_place() {
    let mut rt = mount(both()[0], false, true);
    let idle = info(&rt, "send").rect;
    assert_eq!((idle[2], idle[3]), (SIDE, SIDE));
    rt.update(|s, _| s.busy = true);
    rt.frame(0.0);
    assert_eq!(info(&rt, "send").rect, idle, "Stop stands where Send did");
}

#[test]
fn chat_composer_submit_shows_the_arrow_idle_and_the_square_busy_each_hidden_from_assistive_technology() {
    for t in both() {
        let (idle, busy) = (mount(t, false, true), mount(t, true, true));
        assert!(has(&idle, "send-send-glyph") && !has(&idle, "send-stop-glyph"));
        assert!(has(&busy, "send-stop-glyph") && !has(&busy, "send-send-glyph"));
        assert_eq!(info(&idle, "send-send-glyph").rect[2], GLYPH);
        assert!(a11y(&idle, "send-send-glyph").is_none() && a11y(&busy, "send-stop-glyph").is_none(), "the button's name says it");
    }
}

#[test]
fn chat_composer_submit_send_is_disabled_with_nothing_to_send_and_does_nothing() {
    for t in both() {
        let mut rt = mount(t, false, false);
        let b = info(&rt, "send");
        assert!(states(&rt, "send").contains("disabled") && !b.focusable, "disabled and out of the Tab order: {b:?}");
        click(&mut rt, "send");
        rt.key(KeyEvent { key: Key::Text(" ".into()), mods: Mods::default() });
        rt.frame(0.0);
        assert!(rt.state.log.is_empty(), "{:?}", rt.state.log);
    }
}

#[test]
fn chat_composer_submit_stop_is_live_whether_or_not_there_is_anything_to_send() {
    let mut rt = mount(both()[0], true, false);
    let b = info(&rt, "send");
    assert!(!states(&rt, "send").contains("disabled") && b.focusable);
    click(&mut rt, "send");
    assert_eq!(rt.state.log, ["stop"]);
}

#[test]
fn chat_composer_submit_a_press_runs_send_when_idle_and_stop_when_busy_never_the_other() {
    let mut rt = mount(both()[0], false, true);
    click(&mut rt, "send");
    assert_eq!(rt.state.log, ["send"]);
    rt.update(|s, _| s.busy = true);
    rt.frame(0.0);
    click(&mut rt, "send");
    assert_eq!(rt.state.log, ["send", "stop"]);
}

#[test]
fn chat_composer_submit_the_keyboard_reaches_it_and_presses_it() {
    let mut rt = mount(both()[0], false, true);
    for key in [Key::Tab, Key::Text(" ".into())] {
        rt.key(KeyEvent { key, mods: Mods::default() });
        rt.frame(0.0);
    }
    assert!(info(&rt, "send").focused, "Tab lands on it");
    assert_eq!(rt.state.log, ["send"], "Space presses it, as any button's");
}

#[test]
fn chat_composer_submit_glyphs_trade_places_by_scale_and_rest() {
    let mut rt = mount(both()[0], false, true);
    rt.update(|s, _| s.busy = true);
    rt.frame(1.0 / 60.0);
    assert!(leaving(&rt, "send-send-glyph"), "the arrow is still shrinking away");
    assert!(has(&rt, "send-stop-glyph"), "as the square grows in");
    let settled = (0..120).position(|_| !rt.frame(1.0 / 60.0));
    assert!(settled.is_some_and(|n| n >= 1), "it plays over frames and comes to rest: {settled:?}");
    assert!(!has(&rt, "send-send-glyph"), "the arrow is gone");
}

#[test]
fn chat_composer_submit_reduce_motion_swaps_at_once() {
    let mut rt = mount(both()[0], false, true);
    rt.set_system_reduced_motion(true);
    rt.update(|s, _| s.reduced = true);
    rt.frame(0.0);
    rt.update(|s, _| s.busy = true);
    rt.frame(0.0);
    assert!(!has(&rt, "send-send-glyph") && has(&rt, "send-stop-glyph"), "the arrow is gone and the square in, in one frame");
    assert_eq!(info(&rt, "send-stop-glyph").scale, 1.0, "no scale on the way");
    assert!(!rt.frame(1.0 / 60.0), "and nothing is left moving");
}
