#![allow(clippy::unwrap_used, clippy::expect_used)]

use rune::{Key, KeyEvent, Mods};

use super::*;
use crate::test_support::*;

#[test]
fn a_pressed_key_becomes_a_portable_spec() {
    let ev = KeyEvent { key: Key::Command('k'), mods: Mods { shift: true, ..primary() } };
    assert_eq!(chord_of(&ev).unwrap().to_string(), "mod+shift+k");
    let ev = KeyEvent { key: Key::Function(5), mods: Mods::default() };
    assert_eq!(chord_of(&ev).unwrap().to_string(), "f5");
    let shift_only = KeyEvent {
        key: Key::Modifier { modifier: rune::Modifier::ShiftLeft, pressed: true },
        mods: Mods { shift: true, ..Mods::default() },
    };
    assert!(chord_of(&shift_only).is_none(), "a modifier alone is no shortcut");
}

#[test]
fn an_override_replaces_the_default_and_none_unbinds() {
    let mut app = App::default();
    let id = "sidebar.toggle";
    assert_eq!(spec(&app, id).as_deref(), Some("mod+b"));
    app.change_settings(|s| {
        s.keybinds.insert(id.into(), "mod+shift+y".into());
    });
    assert_eq!(spec(&app, id).as_deref(), Some("mod+shift+y"));
    app.change_settings(|s| {
        s.keybinds.insert(id.into(), "none".into());
    });
    assert_eq!(spec(&app, id), None);
    app.change_settings(|s| {
        s.keybinds.insert(id.into(), "mod+++nonsense".into());
    });
    assert_eq!(spec(&app, id).as_deref(), Some("mod+b"), "an unreadable override keeps the default");
}

#[test]
fn an_overridden_shortcut_runs_its_command_and_the_old_one_stops() {
    let mut app = App::default();
    app.change_settings(|s| {
        s.keybinds.insert("sidebar.toggle".into(), "mod+shift+y".into());
    });
    let mut rt = runtime_with(app, true);
    press(&mut rt, Key::Command('b'), primary());
    assert!(*rt.state.sidebar_open, "mod+b is no longer bound");
    press(&mut rt, Key::Command('y'), Mods { shift: true, ..primary() });
    assert!(!*rt.state.sidebar_open);
}

#[test]
fn an_unbound_command_has_no_shortcut() {
    let mut app = App::default();
    app.change_settings(|s| {
        s.keybinds.insert("sidebar.toggle".into(), "none".into());
    });
    let mut rt = runtime_with(app, true);
    press(&mut rt, Key::Command('b'), primary());
    assert!(*rt.state.sidebar_open);
}

fn keys(spec: &str) -> Vec<rune::Chord> {
    spec.split_whitespace().map(|c| rune::Chord::parse(c).unwrap()).collect()
}

#[test]
fn another_commands_binding_is_a_clash() {
    let app = App::default();
    assert_eq!(clash(&app, "zoom.in", &keys("mod+b")), Some("sidebar.toggle"));
    assert_eq!(clash(&app, "sidebar.toggle", &keys("mod+b")), None, "its own binding is no clash");
}

#[test]
fn keys_that_start_another_shortcut_or_that_it_starts_clash() {
    let mut app = App::default();
    app.change_settings(|s| {
        s.keybinds.insert("sidebar.toggle".into(), "mod+j mod+s".into());
    });
    assert_eq!(clash(&app, "zoom.in", &keys("mod+j")), Some("sidebar.toggle"), "it would run first");
    assert_eq!(clash(&app, "zoom.in", &keys("mod+j mod+s mod+x")), Some("sidebar.toggle"), "it could never finish");
    assert_eq!(clash(&app, "zoom.in", &keys("mod+j mod+i")), None, "a sibling");
    assert_eq!(clash(&app, "zoom.in", &keys("mod+b mod+i")), None, "mod+b is free now");
}

#[test]
fn a_shortcut_is_keys_pressed_in_turn_with_commas_between_alternatives() {
    let s: Shortcut = "mod+k mod+s, mod+j".parse().unwrap();
    assert_eq!(s.combos(), [keys("mod+k mod+s"), keys("mod+j")]);
    assert_eq!(s.to_string(), "mod+k mod+s, mod+j");
    assert_eq!("mod + k".parse::<Shortcut>().unwrap().combos(), [keys("mod+k")], "spaces around + are one key");
    assert!("none".parse::<Shortcut>().unwrap().combos().is_empty());
    assert!("a b c d e".parse::<Shortcut>().is_err(), "at most four keys in turn");
    assert!("mod+k nonsense!".parse::<Shortcut>().is_err());
}

fn with_sequence(spec: &str) -> rune::Runtime<App> {
    let mut app = App::default();
    app.change_settings(|s| {
        s.keybinds.insert("sidebar.toggle".into(), spec.into());
    });
    runtime_with(app, true)
}

#[test]
fn keys_in_turn_run_their_command_at_the_last_one() {
    let mut rt = with_sequence("mod+j mod+s");
    press(&mut rt, Key::Command('j'), primary());
    assert!(*rt.state.sidebar_open, "not yet");
    assert!(shown(&rt, "key-sequence"), "a hint shows the keys so far");
    press(&mut rt, Key::Command('s'), primary());
    assert!(!*rt.state.sidebar_open);
    assert!(!shown(&rt, "key-sequence"));
}

#[test]
fn letting_the_modifier_go_between_keys_is_fine() {
    let mut rt = with_sequence("mod+j s");
    press(&mut rt, Key::Command('j'), primary());
    let ctrl_up = Key::Modifier { modifier: rune::Modifier::ControlLeft, pressed: false };
    press(&mut rt, ctrl_up, Mods::default());
    press(&mut rt, Key::Text("s".into()), Mods::default());
    assert!(!*rt.state.sidebar_open);
}

#[test]
fn the_hint_lists_each_key_that_goes_on_and_what_it_runs() {
    let mut app = App::default();
    app.change_settings(|s| {
        s.keybinds.insert("sidebar.toggle".into(), "mod+j mod+s".into());
        s.keybinds.insert("zoom.in".into(), "mod+j mod+i".into());
    });
    let mut rt = runtime_with(app, true);
    press(&mut rt, Key::Command('j'), primary());
    let texts = texts(&rt);
    for want in ["Toggle sidebar", "Zoom in"] {
        assert!(texts.iter().any(|t| t == want), "{want} in {texts:?}");
    }
}

#[test]
fn escape_clears_the_keys_so_far_and_backspace_takes_the_last_back() {
    let mut rt = with_sequence("mod+j mod+k mod+s");
    press(&mut rt, Key::Command('j'), primary());
    press(&mut rt, Key::Command('k'), primary());
    press(&mut rt, Key::Backspace, Mods::default());
    assert!(shown(&rt, "key-sequence"), "mod+j is still held");
    press(&mut rt, Key::Command('k'), primary());
    press(&mut rt, Key::Escape, Mods::default());
    assert!(!shown(&rt, "key-sequence"));
    press(&mut rt, Key::Command('s'), primary());
    assert!(*rt.state.sidebar_open, "the sequence was gone");
}

#[test]
fn a_key_that_goes_on_with_nothing_ends_the_keys_so_far_and_counts_on_its_own() {
    let mut rt = with_sequence("mod+j mod+s");
    press(&mut rt, Key::Command('j'), primary());
    press(&mut rt, Key::Command('='), primary());
    assert!(!shown(&rt, "key-sequence"));
    assert!(rt.state.zoom() > 1.0, "mod+= zoomed in");
    press(&mut rt, Key::Command('s'), primary());
    assert!(*rt.state.sidebar_open, "mod+s alone is nothing");
}
