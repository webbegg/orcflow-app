use super::*;
use rune::{Cx, Env, Key, KeyEvent, Mods, Runtime, col};
use sleipnir_ui::elements::testing::{a11y, both, click, info, inside};

/// The searched view's size, and the window it sits in.
const HOST: (f32, f32) = (560.0, 200.0);
const WIN: (f32, f32) = (640.0, 320.0);
/// Frames of 1/60 s the rest checks allow.
const FRAME: f64 = 1.0 / 60.0;
const SETTLE: usize = 120;

/// The window's state: the theme, the query and what was found, how the bar is built, and what
/// its callbacks did.
struct Demo {
    t: Theme<'static>,
    edit: TextEdit,
    active: Option<usize>,
    total: usize,
    capped: bool,
    rtl: bool,
    wired: bool,
    top: Option<f32>,
    changes: usize,
    log: Vec<String>,
}

fn demo(t: Theme<'static>) -> Demo {
    Demo { t, edit: TextEdit::new("fn"), active: Some(2), total: 12, capped: false, rtl: false, wired: true, top: None, changes: 0, log: Vec::new() }
}

fn view(s: &Demo, _: &mut Cx<Demo>) -> El {
    let mut bar = FindBar::new("f", &s.edit).counts(s.active, s.total, s.capped);
    if let Some(top) = s.top {
        bar = bar.top(top);
    }
    if s.wired {
        bar = bar
            .on_edit(|s: &mut Demo| &mut s.edit)
            .on_change(|s: &mut Demo, _: &mut Tx| s.changes += 1)
            .on_step(|s: &mut Demo, forward: bool, _: &mut Tx| s.log.push(format!("step {forward}")))
            .on_close(|s: &mut Demo, _: &mut Tx| s.log.push("close".to_owned()));
    }
    col().key("window").w_full().h_full().child(col().key("host").w(HOST.0).h(HOST.1).child(bar.build_in(s.t, s.rtl)))
}

fn mount_with(state: Demo) -> Runtime<Demo> {
    let t = state.t;
    let mut rt = Runtime::new(state, view, WIN, Env::new(t.dark(), 2.0));
    rt.frame(0.0);
    rt.frame(0.0);
    rt
}

fn mount(t: Theme<'static>) -> Runtime<Demo> {
    mount_with(demo(t))
}

fn has<S>(rt: &Runtime<S>, key: &str) -> bool {
    rt.elements().iter().any(|e| e.key.as_deref() == Some(key) && !e.exiting)
}

fn key_with(rt: &mut Runtime<Demo>, key: Key, mods: Mods) {
    rt.key(KeyEvent { key, mods });
    rt.frame(0.0);
}

fn press(rt: &mut Runtime<Demo>, key: Key) {
    key_with(rt, key, Mods::default());
}

fn held(rt: &mut Runtime<Demo>, key: Key) {
    rt.repeat_key(KeyEvent { key, mods: Mods::default() });
    rt.frame(0.0);
}

fn field_focused(rt: &Runtime<Demo>) -> bool {
    inside(rt, "f-field", "input").focused
}

fn count_text(rt: &Runtime<Demo>) -> Option<String> {
    has(rt, "f-count-text").then(|| info(rt, "f-count-text").text.unwrap_or_default())
}

#[test]
fn editor_find_count_words_say_where_the_reader_is() {
    let cases = [
        (false, None, 0, false, None),
        (false, Some(2), 12, false, None),
        (true, None, 0, false, Some("No results")),
        (true, Some(0), 0, false, Some("No results")),
        (true, Some(2), 12, false, Some("3 of 12")),
        (true, Some(0), 1, false, Some("1 of 1")),
        (true, Some(9_999), 10_000, true, Some("10000 of 10000+")),
        (true, None, 5, false, Some("1 of 5")),
    ];
    for (searching, active, total, capped, want) in cases {
        assert_eq!(count_label(searching, active, total, capped).as_deref(), want, "{searching} {active:?} {total} {capped}");
    }
}

#[test]
fn editor_find_bar_is_a_named_group_of_a_field_and_three_named_buttons() {
    for t in both() {
        let rt = mount(t);
        let bar = info(&rt, "f");
        assert_eq!((bar.role, bar.label.as_deref()), ("group", Some("Find in file")));
        assert!(a11y(&rt, "f").is_some());
        let field = inside(&rt, "f-field", "input");
        assert_eq!(field.label.as_deref(), Some("Find"), "the field is named, not left to its placeholder");
        for (key, name) in [("f-previous", "Previous match"), ("f-next", "Next match"), ("f-close", "Close find")] {
            let b = info(&rt, key);
            assert_eq!((b.role, b.label.as_deref(), b.focusable), ("button", Some(name), true), "{key}");
            assert!(a11y(&rt, key).is_some(), "{key} is in the accessibility tree");
        }
        for key in ["f-icon", "f-count", "f-count-text", "f-steps"] {
            assert!(has(&rt, key), "{key}");
        }
        assert!(a11y(&rt, "f-icon").is_none(), "the magnifier is decoration");
    }
}

#[test]
fn editor_find_bar_is_a_32_pt_floating_panel_with_a_160_pt_field_in_the_top_trailing_corner() {
    for t in both() {
        let rt = mount(t);
        let (host, bar, field) = (info(&rt, "host").rect, info(&rt, "f"), info(&rt, "f-field"));
        assert_eq!(bar.rect[3], BAR_H, "32 pt tall");
        assert_eq!(field.rect[2], FIELD_W, "the field is 160 pt");
        assert_eq!(bar.radius, BAR_RADIUS);
        assert_eq!(bar.border_color, Some(t.border()), "a hairline border");
        assert_eq!(bar.fill, if t.dark() { t.k.c.layer_01 } else { t.k.c.bg_base });
        assert_eq!(bar.rect[1] - host[1], TOP, "{:?} in {host:?}", bar.rect);
        assert_eq!(host[0] + host[2] - (bar.rect[0] + bar.rect[2]), EDGE, "in from the trailing edge");
        let shadows = rt.presented_pose("f").map(|p| p.shadows().len());
        assert!(shadows.is_some_and(|n| n > 0), "a floating shadow: {shadows:?}");
    }
}

#[test]
fn editor_find_top_moves_the_bar_down_under_a_sticky_header() {
    let rt = mount_with(Demo { top: Some(40.0), ..demo(both()[0]) });
    assert_eq!(info(&rt, "f").rect[1] - info(&rt, "host").rect[1], 40.0);
}

#[test]
fn editor_find_the_count_shows_the_matches_and_nothing_for_an_empty_query() {
    let states = [
        ("fn", Some(2), 12, false, Some("3 of 12")),
        ("zzz", None, 0, false, Some("No results")),
        ("a", Some(9_999), 10_000, true, Some("10000 of 10000+")),
        ("", None, 0, false, None),
        ("", Some(1), 5, false, None),
    ];
    for t in both() {
        for (query, active, total, capped, want) in states {
            let rt = mount_with(Demo { edit: TextEdit::new(query), active, total, capped, ..demo(t) });
            assert_eq!(count_text(&rt).as_deref(), want, "{query:?} {active:?} {total} {capped}");
        }
    }
}

#[test]
fn editor_find_the_buttons_keep_their_places_as_the_count_changes_words() {
    let at = |state: Demo| {
        let rt = mount_with(state);
        (info(&rt, "f-count").rect[2], info(&rt, "f-previous").rect[0], info(&rt, "f-close").rect[0])
    };
    let t = both()[0];
    let none = at(Demo { edit: TextEdit::new(""), ..demo(t) });
    let nothing = at(Demo { total: 0, active: None, ..demo(t) });
    let some = at(demo(t));
    assert_eq!(none, nothing);
    assert_eq!(none, some, "the count's slot holds its width");
    assert!(none.0 >= COUNT_W);
}

#[test]
fn editor_find_previous_and_next_are_off_with_no_matches_and_close_still_works() {
    let mut rt = mount_with(Demo { total: 0, active: None, ..demo(both()[0]) });
    for key in ["f-previous", "f-next"] {
        assert!(!info(&rt, key).focusable, "{key} is not a Tab stop");
        click(&mut rt, key);
    }
    assert!(rt.state.log.is_empty(), "off buttons do nothing: {:?}", rt.state.log);
    click(&mut rt, "f-close");
    assert_eq!(rt.state.log, ["close"]);
}

#[test]
fn editor_find_the_buttons_press_their_callbacks() {
    for t in both() {
        let mut rt = mount(t);
        click(&mut rt, "f-next");
        click(&mut rt, "f-previous");
        click(&mut rt, "f-close");
        assert_eq!(rt.state.log, ["step true", "step false", "close"]);
    }
}

#[test]
fn editor_find_the_field_takes_focus_as_the_bar_mounts_when_it_has_callbacks_to_run() {
    for t in both() {
        let rt = mount(t);
        assert!(field_focused(&rt), "the field holds focus");
        let still = mount_with(Demo { wired: false, ..demo(t) });
        assert!(!field_focused(&still), "a bar with nothing wired (a still) takes none");
    }
}

#[test]
fn editor_find_focus_asks_for_the_field_again() {
    let mut rt = mount(both()[0]);
    press(&mut rt, Key::Tab);
    assert!(info(&rt, "f-previous").focused && !field_focused(&rt), "Tab left the field for Previous");
    rt.update(|_, tx| FindBar::focus(tx, "f"));
    rt.frame(0.0);
    assert!(field_focused(&rt));
}

#[test]
fn editor_find_typing_edits_the_apps_query() {
    let mut rt = mount_with(Demo { edit: TextEdit::new(""), ..demo(both()[0]) });
    for ch in "abc".chars() {
        press(&mut rt, Key::Text(ch.to_string()));
    }
    assert_eq!(rt.state.edit.text, "abc");
    assert_eq!(rt.state.changes, 3, "on_change ran after each keystroke");
    assert!(rt.state.log.is_empty(), "typing steps nothing: {:?}", rt.state.log);
    assert_eq!(count_text(&rt).as_deref(), Some("3 of 12"), "the count shows once there is a query");
}

#[test]
fn editor_find_enter_steps_forward_and_shift_enter_back_without_touching_the_text() {
    for t in both() {
        let mut rt = mount(t);
        press(&mut rt, Key::Enter);
        key_with(&mut rt, Key::Enter, Mods { shift: true, ..Mods::default() });
        assert_eq!(rt.state.log, ["step true", "step false"]);
        assert_eq!(rt.state.edit.text, "fn", "Enter writes no line break");
    }
}

#[test]
fn editor_find_a_held_enter_steps_on_each_repeat() {
    let mut rt = mount(both()[0]);
    press(&mut rt, Key::Enter);
    for _ in 0..3 {
        held(&mut rt, Key::Enter);
    }
    assert_eq!(rt.state.log, ["step true"; 4]);
}

#[test]
fn editor_find_escape_closes_from_the_field() {
    let mut rt = mount(both()[0]);
    press(&mut rt, Key::Escape);
    assert_eq!(rt.state.log, ["close"]);
}

#[test]
fn editor_find_a_held_escape_closes_once() {
    let mut rt = mount(both()[0]);
    press(&mut rt, Key::Escape);
    for _ in 0..4 {
        held(&mut rt, Key::Escape);
    }
    assert_eq!(rt.state.log, ["close"], "the repeats are taken and do nothing");
    let mut late = mount(both()[0]);
    held(&mut late, Key::Escape);
    assert!(late.state.log.is_empty(), "a repeat is not a press of its own: {:?}", late.state.log);
}

#[test]
fn editor_find_escape_closes_from_a_button_too_and_enter_there_presses_that_button_once() {
    let mut rt = mount(both()[0]);
    press(&mut rt, Key::Tab);
    assert!(info(&rt, "f-previous").focused, "Tab went to Previous");
    press(&mut rt, Key::Enter);
    assert_eq!(rt.state.log, ["step false"], "Enter on a button is its press, not the field's step");
    rt.state.log.clear();
    press(&mut rt, Key::Escape);
    assert_eq!(rt.state.log, ["close"], "Escape from anywhere in the bar closes");
    held(&mut rt, Key::Escape);
    assert_eq!(rt.state.log, ["close"], "and a held one once");
}

#[test]
fn editor_find_other_keys_and_chords_are_the_fields() {
    let mut rt = mount(both()[0]);
    key_with(&mut rt, Key::Enter, Mods { cmd: true, logo: true, ..Mods::default() });
    key_with(&mut rt, Key::Escape, Mods { cmd: true, logo: true, ..Mods::default() });
    assert!(rt.state.log.is_empty(), "{:?}", rt.state.log);
}

#[test]
fn editor_find_an_input_methods_enter_and_escape_never_reach_the_bar() {
    let mut rt = mount_with(Demo { edit: TextEdit::new(""), ..demo(both()[0]) });
    rt.ime(rune::Ime::Preedit("か".into(), Some((0, 3)), Vec::new()));
    rt.frame(0.0);
    assert!(rt.state.edit.is_composing(), "the field is composing");
    press(&mut rt, Key::Enter);
    press(&mut rt, Key::Escape);
    assert!(rt.state.log.is_empty(), "{:?}", rt.state.log);
}

#[test]
fn editor_find_a_right_to_left_locale_mirrors_the_row_and_the_corner() {
    let order = ["f-icon", "f-field", "f-count", "f-previous", "f-next", "f-close"];
    for t in both() {
        let ltr = mount_with(Demo { rtl: false, ..demo(t) });
        let rtl = mount_with(Demo { rtl: true, ..demo(t) });
        let xs = |rt: &Runtime<Demo>| order.map(|k| info(rt, k).rect[0]);
        let (a, b) = (xs(&ltr), xs(&rtl));
        assert!(a.windows(2).all(|w| w[0] < w[1]), "left to right: {a:?}");
        assert!(b.windows(2).all(|w| w[0] > w[1]), "right to left: {b:?}");
        let (host, bar) = (info(&rtl, "host").rect, info(&rtl, "f").rect);
        assert_eq!(bar[0] - host[0], EDGE, "the trailing corner is the left");
        assert_eq!(bar[1] - host[1], TOP);
        assert_eq!(info(&ltr, "f").rect[2], bar[2], "the same bar, mirrored");
    }
}

#[test]
fn editor_find_the_bar_builds_for_the_locale_it_is_in() {
    assert!(!rtl());
    let rt = mount_with(demo(both()[0]));
    assert!(info(&rt, "f-icon").rect[0] < info(&rt, "f-close").rect[0]);
}

#[test]
fn editor_find_under_reduce_motion_the_bar_comes_to_rest_at_once() {
    for wired in [false, true] {
        let mut rt = mount_with(Demo { wired, ..demo(both()[1]) });
        rt.set_system_reduced_motion(true);
        let moving = (0..SETTLE).map(|_| rt.frame(FRAME)).filter(|&drew| drew).count();
        assert!(moving < 30, "wired {wired}: {moving} of {SETTLE} frames moved");
        assert_eq!(info(&rt, "f").opacity, 1.0, "fully in");
    }
}
