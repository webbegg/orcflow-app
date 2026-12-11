#![allow(clippy::unwrap_used, clippy::expect_used)]

use rune::{Key, KeyEvent, Mods};

use super::*;
use crate::testing::*;

#[test]
fn a_pressed_key_becomes_a_portable_spec() {
    let ev = KeyEvent { key: Key::Command('k'), mods: Mods { shift: true, ..primary() } };
    assert_eq!(chord_of(&ev).unwrap().to_string(), "mod+shift+k");
    let ev = KeyEvent { key: Key::Function(5), mods: Mods::default() };
    assert_eq!(chord_of(&ev).unwrap().to_string(), "f5");
    let shift_only =
        KeyEvent { key: Key::Modifier { modifier: rune::Modifier::ShiftLeft, pressed: true }, mods: Mods { shift: true, ..Mods::default() } };
    assert!(chord_of(&shift_only).is_none(), "a modifier alone is no shortcut");
}

#[test]
fn an_override_replaces_the_default_and_none_unbinds() {
    let mut app = App::default();
    let id = "sidebar.toggle";
    assert_eq!(spec(&app, id).as_deref(), Some("mod+b, leader b"));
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
    assert_eq!(spec(&app, id).as_deref(), Some("mod+b, leader b"), "an unreadable override keeps the default");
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

fn read(spec: &str) -> Result<Shortcut, ShortcutError> {
    Shortcut::read(spec, keys("ctrl+a")[0])
}

#[test]
fn a_shortcut_is_keys_pressed_in_turn_with_commas_between_alternatives() {
    let s = read("mod+k mod+s, mod+j").unwrap();
    assert_eq!(s.combos(), [keys("mod+k mod+s"), keys("mod+j")]);
    assert_eq!(s.spec(keys("ctrl+a")[0]), "mod+k mod+s, mod+j");
    assert_eq!(read("mod + k").unwrap().combos(), [keys("mod+k")], "spaces around + are one key");
    assert!(read("none").unwrap().combos().is_empty());
    assert!(read("a b c d e").is_err(), "at most four keys in turn");
    assert!(read("mod+k nonsense!").is_err());
}

#[test]
fn leader_stands_for_the_leader_key_both_ways() {
    let s = read("leader b").unwrap();
    assert_eq!(s.combos(), [keys("ctrl+a b")]);
    assert_eq!(s.spec(keys("ctrl+a")[0]), "leader b");
    let other = Shortcut::read("leader b", keys("ctrl+space")[0]).unwrap();
    assert_eq!(other.combos(), [keys("ctrl+space b")]);
}

#[test]
fn the_leader_then_a_key_runs_a_command_and_a_new_leader_moves_them_all() {
    let mut rt = runtime();
    let ctrl = Mods { ctrl: true, ..Mods::default() };
    press(&mut rt, Key::Command('a'), ctrl);
    assert!(shown(&rt, "key-sequence"));
    type_text(&mut rt, "b");
    assert!(!*rt.state.sidebar_open, "leader b toggles the sidebar");

    rt.state.change_settings(|s| s.leader_key = "ctrl+g".into());
    press(&mut rt, Key::Command('a'), ctrl);
    type_text(&mut rt, "b");
    assert!(!*rt.state.sidebar_open, "ctrl+a is no leader now");
    press(&mut rt, Key::Command('g'), ctrl);
    type_text(&mut rt, "b");
    assert!(*rt.state.sidebar_open);
}

#[test]
fn the_leader_works_while_typing_in_a_field() {
    let mut rt = runtime();
    press(&mut rt, Key::Command('p'), Mods { shift: true, ..primary() });
    let palette = &crate::shell::palette::PALETTE;
    assert!(rt.state.kernel.slots.get(palette).open, "the palette's field has focus");
    press(&mut rt, Key::Command('a'), Mods { ctrl: true, ..Mods::default() });
    assert!(shown(&rt, "key-sequence"), "the leader, not select-all");
    type_text(&mut rt, "b");
    assert!(!*rt.state.sidebar_open, "leader b toggles the sidebar");
    assert_eq!(rt.state.kernel.slots.get(palette).query.text, "", "the b is the shortcut's, not the field's");
    type_text(&mut rt, "b");
    assert_eq!(rt.state.kernel.slots.get(palette).query.text, "b", "after it, typing is the field's again");
}

/// The card is the library's KeySequenceHint: each held chord its own keyed part, so two held
/// chords no longer share a sibling key.
#[test]
fn the_hint_is_the_librarys_key_sequence_hint() {
    let mut rt = runtime();
    press(&mut rt, Key::Command('a'), Mods { ctrl: true, ..Mods::default() });
    for key in ["key-sequence-card", "key-sequence-held", "key-sequence-held-0", "key-sequence-key-0", "key-sequence-name-0"] {
        assert!(shown(&rt, key), "{key}");
    }
}

#[test]
fn the_hint_sits_where_the_setting_puts_it() {
    use sleipnir_settings::KeyHints;
    let mut rt = runtime();
    let ctrl = Mods { ctrl: true, ..Mods::default() };
    let place = |rt: &mut rune::Runtime<App>| {
        press(rt, Key::Command('a'), ctrl);
        let card = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("key-sequence-card")).unwrap().target;
        press(rt, Key::Escape, Mods::default());
        card
    };
    let [w, h] = [crate::WINDOW_SIZE.0, crate::WINDOW_SIZE.1];
    let [x, y, cw, ch] = place(&mut rt);
    assert!(x + cw > w - 40.0 && x + cw < w - 8.0, "bottom right by default, with room to the edge: {x} {cw}");
    assert!(y + ch > h - 40.0 && y + ch < h - 8.0, "{y} {ch}");
    rt.state.change_settings(|s| s.key_hints = KeyHints::TopLeft);
    let [x, y, ..] = place(&mut rt);
    assert!(x > 8.0 && x < 40.0 && y > 8.0 && y < 80.0, "top left: {x} {y}");
    rt.state.change_settings(|s| s.key_hints = KeyHints::BottomCenter);
    let [x, _, cw, _] = place(&mut rt);
    assert!(((x + cw / 2.0) - w / 2.0).abs() < 2.0, "centred: {x} {cw}");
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

fn rect(rt: &rune::Runtime<App>, key: &str) -> [f32; 4] {
    rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key)).map(|e| e.rect).unwrap_or_else(|| panic!("{key} drawn"))
}

fn overlap(a: [f32; 4], b: [f32; 4]) -> bool {
    a[0] < b[0] + b[2] && b[0] < a[0] + a[2] && a[1] < b[1] + b[3] && b[1] < a[1] + a[3]
}

#[test]
fn the_hint_and_toasts_in_one_corner_sit_one_past_the_other() {
    use crate::shell::toast::{self, Notice};
    use sleipnir_settings::Corner;
    for corner in [Corner::BottomRight, Corner::TopLeft] {
        let mut rt = with_sequence("mod+j mod+s");
        rt.state.change_settings(|s| {
            s.key_hints = corner;
            s.toast_spot = corner;
        });
        toast::show(&mut rt.state, Notice::new("Saved").body("Your settings were saved to disk."));
        rt.frame(0.0);
        press(&mut rt, Key::Command('j'), primary());
        let (hint, toasts) = (rect(&rt, "key-sequence-card"), rect(&rt, "toast-stack"));
        assert!(!overlap(hint, toasts), "{corner:?}: hint {hint:?} over toasts {toasts:?}");
        press(&mut rt, Key::Escape, Mods::default());
        assert!(!shown(&rt, "key-sequence-card"));
        assert!(shown(&rt, "toast-stack"), "{corner:?}: the toast stays once the hint goes");
    }
}

#[test]
fn a_shortcut_bound_while_its_keys_are_held_does_not_break_the_next_key() {
    let mut rt = with_sequence("mod+j mod+k mod+s");
    press(&mut rt, Key::Command('j'), primary());
    press(&mut rt, Key::Command('k'), primary());
    assert_eq!(held(&rt), 2);
    // Exactly the keys held, bound after they were pressed (a plugin loading, say).
    rt.state.change_settings(|s| {
        s.keybinds.insert("zoom.in".into(), "mod+j mod+k".into());
    });
    press(&mut rt, Key::Command('s'), primary());
    assert!(!*rt.state.sidebar_open, "the longer shortcut still finishes");
    assert_eq!(rt.state.zoom(), 1.0);
}

fn held(rt: &rune::Runtime<App>) -> usize {
    rt.state.kernel.slots.untracked(&crate::shell::sequence::HELD).0.len()
}

#[test]
fn a_leader_needs_a_modifier_or_it_falls_back() {
    let mut rt = runtime();
    let ctrl_a = rune::Chord::parse("ctrl+a").unwrap();
    for bare in ["f2", "q", "shift+q", "banana"] {
        rt.state.change_settings(|s| s.leader_key = bare.into());
        assert_eq!(leader(&rt.state), ctrl_a, "{bare} can't lead: a field would type it");
    }
    for ok in ["alt+x", "ctrl+space", "mod+shift+k"] {
        rt.state.change_settings(|s| s.leader_key = ok.into());
        assert_eq!(leader(&rt.state), rune::Chord::parse(ok).unwrap(), "{ok} leads");
    }
}

#[test]
fn a_stored_leader_that_cant_lead_is_dropped_on_open() {
    let dir = std::env::temp_dir().join(format!("sleipnir-leader-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("settings.json");
    std::fs::write(&path, r#"{"leaderKey":"f2"}"#).unwrap();
    let app = App::open(&TEST_DEF, &path);
    assert_eq!(app.settings.leader_key, "ctrl+a");
    let why = app.store.load_issue();
    assert!(why.is_some_and(|w| w.contains("leaderKey")), "told, and kept before the first save: {why:?}");
    let rt = runtime_with(app, true);
    assert!(has_text(&rt, "Some settings couldn't be read"), "{:?}", texts(&rt));
    std::fs::write(&path, r#"{"leaderKey":"alt+x"}"#).unwrap();
    let app = App::open(&TEST_DEF, &path);
    assert_eq!(app.settings.leader_key, "alt+x");
    assert_eq!(app.store.load_issue(), None);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_click_ends_the_keys_so_far() {
    let mut rt = runtime();
    press(&mut rt, Key::Command('a'), Mods { ctrl: true, ..Mods::default() });
    assert_eq!(held(&rt), 1);
    click(&mut rt, "sidebar-toggle");
    assert!(!*rt.state.sidebar_open, "the click toggled it");
    assert_eq!(held(&rt), 0, "the click ended the leader");
    assert!(!shown(&rt, "key-sequence"));
    type_text(&mut rt, "b");
    assert!(!*rt.state.sidebar_open, "b is only b now");

    // A click that closes the palette ends it too.
    press(&mut rt, Key::Command('p'), Mods { shift: true, ..primary() });
    press(&mut rt, Key::Command('a'), Mods { ctrl: true, ..Mods::default() });
    let (w, h) = crate::WINDOW_SIZE;
    rt.pointer_down(w - 5.0, h - 5.0);
    rt.pointer_up(w - 5.0, h - 5.0);
    rt.frame(0.0);
    assert!(!rt.state.kernel.slots.get(&crate::shell::palette::PALETTE).open);
    assert_eq!(held(&rt), 0);
}
