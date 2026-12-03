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
    super::state(&rt.state).capture.clone()
}

fn recording(id: &'static str) -> Capture {
    Capture::Recording { id, prefix: Vec::new() }
}

fn ctrl() -> Mods {
    Mods { ctrl: true, ..Mods::default() }
}

fn chord(spec: &str) -> rune::Chord {
    rune::Chord::parse(spec).unwrap()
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
    assert_eq!(capture(&rt), recording("sidebar.toggle"));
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
    assert_eq!(capture(&rt), recording("zoom.in"));
    assert!(shown(&rt, "toast-0"));
}

#[test]
fn recording_the_leader_waits_for_the_key_after_it() {
    let mut rt = on_shortcuts();
    click(&mut rt, "shortcut-zoom.reset-keys");
    press(&mut rt, Key::Command('a'), ctrl());
    assert!(rt.state.settings.keybinds.is_empty(), "nothing saved yet");
    let ctrl_a = rune::Keybind::new("ctrl+a").label();
    assert!(texts(&rt).contains(&format!("{ctrl_a} …")), "the button shows the leader held: {:?}", texts(&rt));
    press(&mut rt, Key::Backspace, Mods::default());
    assert_eq!(capture(&rt), recording("zoom.reset"), "Backspace takes the leader back");
    press(&mut rt, Key::Command('a'), ctrl());
    type_text(&mut rt, "r");
    assert_eq!(rt.state.settings.keybinds.get("zoom.reset").map(String::as_str), Some("leader r"));
    assert_eq!(capture(&rt), Capture::Idle);
}

#[test]
fn a_leader_shortcut_another_command_has_is_refused() {
    let mut rt = on_shortcuts();
    click(&mut rt, "shortcut-zoom.reset-keys");
    press(&mut rt, Key::Command('a'), ctrl());
    type_text(&mut rt, "b");
    assert!(rt.state.settings.keybinds.is_empty(), "leader b toggles the sidebar");
    assert!(shown(&rt, "toast-0"));
}

#[test]
fn the_key_hints_spot_is_picked_from_a_list() {
    let mut rt = on_shortcuts();
    click(&mut rt, "settings-key-hints-trigger");
    let at = orcflow_settings::KeyHints::ALL.iter().position(|h| *h == orcflow_settings::KeyHints::TopLeft).unwrap();
    click(&mut rt, &format!("option{at}"));
    assert_eq!(rt.state.settings.key_hints, orcflow_settings::KeyHints::TopLeft);
}

#[test]
fn the_leader_key_is_recorded_on_its_own_row() {
    let mut rt = on_shortcuts();
    click(&mut rt, "setting-leader-key-keys");
    press(&mut rt, Key::Command('g'), ctrl());
    let ctrl_g = rune::Keybind::new("ctrl+g").label();
    assert_eq!(crate::keymap::leader(&rt.state).label(), ctrl_g);
    assert_eq!(capture(&rt), Capture::Idle);
    click(&mut rt, "setting-leader-key-keys");
    press(&mut rt, Key::Command('b'), primary());
    assert_eq!(crate::keymap::leader(&rt.state).label(), ctrl_g, "mod+b is the sidebar's");
    assert!(shown(&rt, "toast-0"));
}

#[test]
fn a_leader_without_a_modifier_isnt_recorded() {
    let mut rt = on_shortcuts();
    click(&mut rt, "setting-leader-key-keys");
    press(&mut rt, Key::Function(2), Mods::default());
    type_text(&mut rt, "q");
    assert_eq!(rt.state.settings.leader_key, "ctrl+a", "F2 or q alone would never lead in a field");
    assert!(capture(&rt) != Capture::Idle, "still listening");
    press(&mut rt, Key::Command('x'), Mods { alt: true, ..Mods::default() });
    assert_eq!(rt.state.settings.leader_key, "alt+x");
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
    assert_eq!(c, recording("a"));
    c.step(Event::Toggle("b"));
    assert_eq!(c, recording("b"), "another row takes over");
    c.step(Event::Toggle("b"));
    assert_eq!(c, Capture::Idle, "its own row again stops");
    c.step(Event::Toggle("a"));
    let k = chord("mod+k");
    assert_eq!(c.step(Event::Stroke { chord: k, leader: false, owner: Some("x") }), vec![Effect::Conflict("x")]);
    assert_eq!(c, recording("a"));
    assert_eq!(c.step(Event::Stroke { chord: k, leader: false, owner: None }), vec![Effect::Bind("a", vec![k])]);
    assert_eq!(c, Capture::Idle);

    c.step(Event::Toggle("a"));
    let lead = chord("ctrl+a");
    assert!(c.step(Event::Stroke { chord: lead, leader: true, owner: None }).is_empty(), "the leader waits");
    assert_eq!(c, Capture::Recording { id: "a", prefix: vec![lead] });
    assert_eq!(c.step(Event::Stroke { chord: k, leader: false, owner: None }), vec![Effect::Bind("a", vec![lead, k])]);

    c.step(Event::Toggle(super::shortcuts::LEADER_ROW));
    let step = c.step(Event::Stroke { chord: lead, leader: true, owner: None });
    assert_eq!(step, vec![Effect::Bind(super::shortcuts::LEADER_ROW, vec![lead])], "the leader's own row takes it as it is");
}

fn with_plugin_keybind(keybind: &str) -> rune::Runtime<App> {
    let init = format!(
        r#"return {{ activate = function(ctx)
            ctx:AddCommand({{ id = "hello.greet", title = "Say hello", keybind = {keybind:?}, run = function() end }})
        end }}"#
    );
    let files = [("plugin.json", r#"{"id":"hello","name":"Hello","version":"1.0.0"}"#), ("init.luau", init.as_str())];
    let plugin = orcflow_plugin::Plugin::from_files(orcflow_plugin::Tier::Bundled, files).unwrap();
    // Light, where the warning yellow is too faint for words.
    let mut rt = runtime_with(App::with_plugins(vec![plugin], None), false);
    press(&mut rt, Key::Command(','), primary());
    click(&mut rt, "settings-nav-shortcuts");
    rt
}

#[test]
fn a_plugin_shortcut_that_gives_way_says_which_command_has_it() {
    let rt = with_plugin_keybind("mod+b");
    assert!(shown(&rt, "shortcut-hello.greet-clash"), "marked");
    let colour = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("shortcut-hello.greet-clash")).and_then(|e| e.text_color);
    assert_eq!(colour, Some(orcflow_ui::palette::pal(false).warning_text), "in the warning tone made for words");
    let note = texts(&rt).into_iter().find(|t| t.contains("Toggle sidebar")).unwrap_or_default();
    assert!(note.contains("Toggle sidebar"), "names the command that has the keys: {:?}", texts(&rt));

    let rt = with_plugin_keybind("mod+shift+h");
    assert!(!shown(&rt, "shortcut-hello.greet-clash"), "a shortcut that works isn't marked");
}

#[test]
fn recording_another_shortcut_clears_the_mark() {
    let mut rt = with_plugin_keybind("mod+b");
    click(&mut rt, "shortcut-hello.greet-keys");
    press(&mut rt, Key::Command('h'), Mods { shift: true, ..primary() });
    assert!(!shown(&rt, "shortcut-hello.greet-clash"));
}
