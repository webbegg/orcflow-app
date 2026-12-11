use super::*;
use crate::DEF;
use rune::{ElementInfo, Key, KeyEvent, Mods, Runtime};
use sleipnir_shell::testing::{click, press, primary, runtime_for, shown, type_text};
use sleipnir_shell::views;

/// Frames for the page to open and the bar's presence to rest.
const SETTLE: usize = 90;
const FRAME: f64 = 1.0 / 60.0;

fn settle(rt: &mut Runtime<App>) {
    for _ in 0..SETTLE {
        rt.frame(FRAME);
    }
}

fn opened() -> Runtime<App> {
    let mut rt = runtime_for(App::new(&DEF), true);
    rt.update(|s, _| views::open(s, "editor-find"));
    settle(&mut rt);
    rt
}

fn of(rt: &Runtime<App>, key: &str) -> ElementInfo {
    rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key) && !e.exiting).unwrap_or_else(|| panic!("no element keyed {key}"))
}

fn key(rt: &mut Runtime<App>, key: Key, mods: Mods) {
    press(rt, key, mods);
    settle(rt);
}

fn bare(rt: &mut Runtime<App>, k: Key) {
    key(rt, k, Mods::default());
}

fn typed(rt: &mut Runtime<App>, text: &str) {
    for ch in text.chars() {
        type_text(rt, &ch.to_string());
    }
    settle(rt);
}

fn state_of(rt: &Runtime<App>) -> &FindPage {
    rt.state.kernel.slots.try_get(&FIND).expect("the first keystroke or press filled the slot")
}

/// What the bar `bar` says of its matches, or none.
fn count(rt: &Runtime<App>, bar: &str) -> Option<String> {
    rt.elements().into_iter().find(|e| e.key.as_deref() == Some(&format!("{bar}-count-text")) && !e.exiting).and_then(|e| e.text)
}

/// The text fields holding focus: the live bar's, or none.
fn focused_fields(rt: &Runtime<App>) -> Vec<String> {
    rt.elements().into_iter().filter(|e| e.key.as_deref() == Some("input") && e.focused).map(|e| e.path).collect()
}

/// Whether the live bar's field has focus.
fn field_focused(rt: &Runtime<App>) -> bool {
    let bar = of(rt, LIVE_BAR).path;
    focused_fields(rt).iter().any(|p| p.starts_with(&bar))
}

/// What the live bar says when the query has found `active` (0-based) of the text's matches.
fn says(query: &str, active: usize) -> String {
    let mut find = Find::default();
    find.set_query(query, TEXT);
    format!("{} of {}", active + 1, find.total())
}

fn total(query: &str) -> usize {
    let mut find = Find::default();
    find.set_query(query, TEXT);
    find.total()
}

#[test]
fn gallery_editor_find_the_text_has_several_matches_for_the_start_query() {
    assert!(total(START) >= 4, "enough to step through and to wrap: {}", total(START));
    assert!(total("cafe") == 2 && total("strasse") == 2, "case and accents fold: Café and cafe, Straße and STRASSE");
    assert_eq!(total("zebra"), 0);
}

#[test]
fn gallery_editor_find_shows_the_bar_in_four_states_at_rest() {
    let rt = opened();
    for (bar, words) in
        [("find-empty", None), ("find-some", Some("3 of 12")), ("find-none", Some("No results")), ("find-capped", Some("3 of 10000+"))]
    {
        assert_eq!(of(&rt, bar).label.as_deref(), Some("Find in file"), "{bar} is named");
        assert_eq!(count(&rt, bar).as_deref(), words, "{bar}");
        for part in ["previous", "next", "close"] {
            assert_eq!(of(&rt, &format!("{bar}-{part}")).role, "button", "{bar}-{part}");
        }
        assert!(shown(&rt, &format!("{bar}-caption")) && shown(&rt, &format!("{bar}-host")), "{bar} has its caption and host");
    }
    for (bar, on) in [("find-empty", false), ("find-some", true), ("find-none", false), ("find-capped", true)] {
        for part in ["previous", "next"] {
            assert_eq!(of(&rt, &format!("{bar}-{part}")).focusable, on, "{bar}-{part} is off with nothing found");
        }
    }
}

#[test]
fn gallery_editor_find_the_states_take_no_focus_and_the_live_bar_takes_it() {
    let rt = opened();
    assert!(field_focused(&rt), "the live bar's field has focus as it opens");
    assert_eq!(focused_fields(&rt).len(), 1, "and no still's: {:?}", focused_fields(&rt));
}

#[test]
fn gallery_editor_find_the_live_bar_starts_open_on_its_query_at_the_first_match() {
    let rt = opened();
    for part in ["field", "count", "previous", "next", "close", "icon"] {
        assert!(shown(&rt, &format!("{LIVE_BAR}-{part}")), "{part}");
    }
    assert_eq!(count(&rt, LIVE_BAR), Some(says(START, 0)));
    assert!(shown(&rt, "find-body") && shown(&rt, READER) && shown(&rt, "find-toggle"));
    assert_eq!(of(&rt, READER).label.as_deref(), Some("Text to search"));
}

#[test]
fn gallery_editor_find_typing_searches_as_you_go_and_keeps_the_place() {
    let mut rt = opened();
    bare(&mut rt, Key::Enter);
    bare(&mut rt, Key::Backspace);
    assert_eq!(state_of(&rt).edit.text, "matc");
    assert_eq!(count(&rt, LIVE_BAR), Some(says("matc", 1)), "a shorter query stays on the match it was on");
    typed(&mut rt, "x");
    assert_eq!(state_of(&rt).edit.text, "matcx");
    assert_eq!(count(&rt, LIVE_BAR).as_deref(), Some("No results"), "matcx is nowhere");
    bare(&mut rt, Key::Backspace);
    assert_eq!(count(&rt, LIVE_BAR), Some(says("matc", 0)), "found again from the first, as nothing was active");
}

#[test]
fn gallery_editor_find_enter_and_shift_enter_step_and_wrap_both_ways() {
    let mut rt = opened();
    let n = total(START);
    bare(&mut rt, Key::Enter);
    assert_eq!(count(&rt, LIVE_BAR), Some(says(START, 1)));
    key(&mut rt, Key::Enter, Mods { shift: true, ..Mods::default() });
    assert_eq!(count(&rt, LIVE_BAR), Some(says(START, 0)));
    key(&mut rt, Key::Enter, Mods { shift: true, ..Mods::default() });
    assert_eq!(count(&rt, LIVE_BAR), Some(says(START, n - 1)), "back from the first wraps to the last");
    bare(&mut rt, Key::Enter);
    assert_eq!(count(&rt, LIVE_BAR), Some(says(START, 0)), "forward from the last wraps to the first");
    assert_eq!(state_of(&rt).edit.text, START, "Enter writes nothing");
}

#[test]
fn gallery_editor_find_a_held_enter_steps_on_every_repeat() {
    let mut rt = opened();
    for _ in 0..3 {
        rt.repeat_key(KeyEvent { key: Key::Enter, mods: Mods::default() });
        rt.frame(0.0);
    }
    settle(&mut rt);
    assert_eq!(count(&rt, LIVE_BAR), Some(says(START, 3 % total(START))));
}

#[test]
fn gallery_editor_find_the_buttons_step_and_close() {
    let mut rt = opened();
    click(&mut rt, "find-live-bar-next");
    settle(&mut rt);
    assert_eq!(count(&rt, LIVE_BAR), Some(says(START, 1)));
    click(&mut rt, "find-live-bar-previous");
    settle(&mut rt);
    assert_eq!(count(&rt, LIVE_BAR), Some(says(START, 0)));
    click(&mut rt, "find-live-bar-close");
    settle(&mut rt);
    assert!(!shown(&rt, LIVE_BAR), "Close drops the bar");
    assert!(of(&rt, READER).focused, "and the text has focus");
}

#[test]
fn gallery_editor_find_escape_closes_the_bar_and_gives_the_text_its_focus() {
    let mut rt = opened();
    bare(&mut rt, Key::Escape);
    assert!(!shown(&rt, LIVE_BAR), "the bar is gone");
    assert!(of(&rt, READER).focused, "the text has focus");
    assert!(focused_fields(&rt).is_empty(), "no field does");
    assert!(!state_of(&rt).open);
}

#[test]
fn gallery_editor_find_the_primary_modifier_with_f_opens_the_bar_over_the_text() {
    let mut rt = opened();
    bare(&mut rt, Key::Escape);
    key(&mut rt, Key::Command('f'), primary());
    assert!(shown(&rt, LIVE_BAR), "the bar is open again");
    assert!(field_focused(&rt), "with its field focused");
    assert_eq!(count(&rt, LIVE_BAR), Some(says(START, 0)), "on the query it had");
}

#[test]
fn gallery_editor_find_the_primary_modifier_with_f_over_an_open_bar_selects_its_query() {
    let mut rt = opened();
    click(&mut rt, READER);
    settle(&mut rt);
    assert!(!field_focused(&rt), "focus moved to the text");
    key(&mut rt, Key::Command('f'), primary());
    assert!(field_focused(&rt), "the field has it again");
    assert_eq!(state_of(&rt).edit.selected(), START, "its text is selected");
}

#[test]
fn gallery_editor_find_the_find_button_opens_and_closes_the_bar() {
    let mut rt = opened();
    click(&mut rt, "find-toggle");
    settle(&mut rt);
    assert!(!shown(&rt, LIVE_BAR), "pressed while open it closes");
    click(&mut rt, "find-toggle");
    settle(&mut rt);
    assert!(shown(&rt, LIVE_BAR) && field_focused(&rt), "pressed again it opens, field focused");
}

#[test]
fn gallery_editor_find_comes_to_rest_under_reduce_motion() {
    for open in [true, false] {
        let mut rt = opened();
        if !open {
            bare(&mut rt, Key::Escape);
        }
        rt.set_system_reduced_motion(true);
        let moving = (0..SETTLE).map(|_| rt.frame(FRAME)).filter(|&drew| drew).count();
        assert!(moving < 30, "open {open}: {moving} of {SETTLE} frames moved");
    }
}
