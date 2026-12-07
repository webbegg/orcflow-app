use super::*;
use rune::Mods;

fn with(key: Key, mods: Mods) -> KeyEvent {
    KeyEvent { key, mods }
}

fn bare(key: Key) -> KeyEvent {
    with(key, Mods::default())
}

/// The primary modifier as a platform reports it: ⌘ with the logo key on a Mac, Ctrl elsewhere.
fn primary() -> [Mods; 2] {
    [Mods { cmd: true, logo: true, ..Mods::default() }, Mods { cmd: true, ctrl: true, ..Mods::default() }]
}

#[test]
fn editor_find_opens_on_the_primary_modifier_with_f() {
    for mods in primary() {
        assert!(opens(&with(Key::Command('f'), mods)), "{mods:?}");
        assert!(!opens(&with(Key::Command('g'), mods)), "another letter");
        assert!(!opens(&with(Key::Command('f'), Mods { shift: true, ..mods })), "Shift is find in files");
        assert!(!opens(&with(Key::Command('f'), Mods { alt: true, ..mods })), "Alt is another chord");
    }
    assert!(!opens(&bare(Key::Command('f'))), "no primary modifier");
    assert!(!opens(&bare(Key::Text("f".into()))), "typing f");
    assert!(!opens(&with(Key::Command('f'), Mods { ctrl: true, ..Mods::default() })), "Control alone on a Mac is not the primary");
    assert!(!opens(&bare(Key::Enter)));
}

#[test]
fn editor_find_enter_steps_forward_and_shift_enter_back_and_a_held_one_steps_each_repeat() {
    for repeat in [false, true] {
        assert_eq!(route(&bare(Key::Enter), repeat), Route::Step(true), "repeat {repeat}");
        assert_eq!(route(&with(Key::Enter, Mods { shift: true, ..Mods::default() }), repeat), Route::Step(false), "repeat {repeat}");
    }
}

#[test]
fn editor_find_escape_closes_once_and_its_repeats_are_taken() {
    assert_eq!(route(&bare(Key::Escape), false), Route::Close);
    assert_eq!(route(&bare(Key::Escape), true), Route::Take);
}

#[test]
fn editor_find_other_keys_and_chords_go_on() {
    for key in [Key::Text("a".into()), Key::Tab, Key::Up, Key::Down, Key::Backspace, Key::Command('f'), Key::Command('g')] {
        assert_eq!(route(&bare(key.clone()), false), Route::Pass, "{key:?}");
    }
    for mods in primary().into_iter().chain([Mods { alt: true, ..Mods::default() }, Mods { ctrl: true, ..Mods::default() }]) {
        assert_eq!(route(&with(Key::Enter, mods), false), Route::Pass, "Enter with {mods:?}");
        assert_eq!(route(&with(Key::Escape, mods), false), Route::Pass, "Escape with {mods:?}");
    }
    assert_eq!(route(&with(Key::Escape, Mods { shift: true, ..Mods::default() }), false), Route::Pass);
}
