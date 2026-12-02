//! Settings › Shortcuts: listing, recording, clashes, unbinding and reset.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use rune::{Key, Mods};

use super::shortcuts::Capture;
use crate::App;
use crate::test_support::*;

fn on_shortcuts() -> rune::Runtime<App> {
    let mut rt = runtime();
    press(&mut rt, Key::Command(','), primary());
    click(&mut rt, "settings-nav-shortcuts");
    rt
}

fn capture(rt: &rune::Runtime<App>) -> Capture {
    super::state(&rt.state).capture
}

#[test]
fn every_command_is_listed_with_its_shortcut() {
    let rt = on_shortcuts();
    for id in ["palette.open", "settings.open", "sidebar.toggle", "zoom.in"] {
        assert!(shown(&rt, &format!("shortcut-{id}")), "{id} listed");
    }
    let b = rune::Keybind::new("mod+b").label();
    assert!(texts(&rt).contains(&b), "{b} shown");
}

#[test]
fn recording_saves_the_next_chord_and_it_works_at_once() {
    let mut rt = on_shortcuts();
    click(&mut rt, "shortcut-sidebar.toggle-keys");
    assert_eq!(capture(&rt), Capture::Recording("sidebar.toggle"));
    press(&mut rt, Key::Command('y'), Mods { shift: true, ..primary() });
    assert_eq!(capture(&rt), Capture::Idle);
    assert_eq!(rt.state.settings.keybinds.get("sidebar.toggle").map(String::as_str), Some("mod+shift+y"));
    press(&mut rt, Key::Escape, Mods::default());
    press(&mut rt, Key::Command('y'), Mods { shift: true, ..primary() });
    assert!(!*rt.state.sidebar_open);
}

#[test]
fn a_clashing_chord_is_refused_with_a_toast_and_recording_goes_on() {
    let mut rt = on_shortcuts();
    click(&mut rt, "shortcut-zoom.in-keys");
    press(&mut rt, Key::Command('b'), primary());
    assert!(rt.state.settings.keybinds.is_empty());
    assert_eq!(capture(&rt), Capture::Recording("zoom.in"));
    assert!(shown(&rt, "toast-0"));
}

#[test]
fn escape_stops_recording_before_it_leaves_settings() {
    let mut rt = on_shortcuts();
    click(&mut rt, "shortcut-zoom.in-keys");
    press(&mut rt, Key::Escape, Mods::default());
    assert_eq!(capture(&rt), Capture::Idle);
    assert!(shown(&rt, "settings"));
    press(&mut rt, Key::Escape, Mods::default());
    assert!(!shown(&rt, "settings"));
}

#[test]
fn backspace_while_recording_unbinds() {
    let mut rt = on_shortcuts();
    click(&mut rt, "shortcut-sidebar.toggle-keys");
    press(&mut rt, Key::Backspace, Mods::default());
    assert_eq!(rt.state.settings.keybinds.get("sidebar.toggle").map(String::as_str), Some("none"));
}

#[test]
fn recording_the_default_again_drops_the_override() {
    let mut rt = on_shortcuts();
    click(&mut rt, "shortcut-sidebar.toggle-keys");
    press(&mut rt, Key::Command('y'), primary());
    assert!(!rt.state.settings.keybinds.is_empty());
    click(&mut rt, "shortcut-sidebar.toggle-keys");
    press(&mut rt, Key::Command('b'), primary());
    assert!(rt.state.settings.keybinds.is_empty());
}

#[test]
fn reset_restores_every_default() {
    let mut rt = on_shortcuts();
    click(&mut rt, "shortcut-sidebar.toggle-keys");
    press(&mut rt, Key::Backspace, Mods::default());
    click(&mut rt, "shortcuts-reset");
    assert!(rt.state.settings.keybinds.is_empty());
}

#[test]
fn the_recorder_is_a_small_state_machine() {
    use super::shortcuts::{Effect, Event};
    let mut c = Capture::Idle;
    assert!(c.step(Event::Escape).is_empty(), "keys do nothing while idle");
    c.step(Event::Toggle("a"));
    assert_eq!(c, Capture::Recording("a"));
    c.step(Event::Toggle("b"));
    assert_eq!(c, Capture::Recording("b"), "another row takes over");
    c.step(Event::Toggle("b"));
    assert_eq!(c, Capture::Idle, "its own row again stops");
    c.step(Event::Toggle("a"));
    let chord = rune::Chord::parse("mod+k").unwrap();
    assert_eq!(c.step(Event::Stroke(chord, Some("x"))), vec![Effect::Conflict("x")]);
    assert_eq!(c, Capture::Recording("a"));
    assert_eq!(c.step(Event::Stroke(chord, None)), vec![Effect::Bind("a", "mod+k".into())]);
    assert_eq!(c, Capture::Idle);
}
