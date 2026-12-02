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

#[test]
fn another_commands_binding_is_a_clash() {
    let app = App::default();
    let chord = rune::Chord::parse("mod+b").unwrap();
    assert_eq!(clash(&app, "zoom.in", chord), Some("sidebar.toggle"));
    assert_eq!(clash(&app, "sidebar.toggle", chord), None, "its own binding is no clash");
}
