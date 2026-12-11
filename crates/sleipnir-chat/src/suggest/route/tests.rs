use super::*;

fn bare(key: Key) -> KeyEvent {
    KeyEvent { key, mods: Mods::default() }
}

fn with(key: Key, mods: Mods) -> KeyEvent {
    KeyEvent { key, mods }
}

fn ctrl() -> Mods {
    Mods { ctrl: true, ..Mods::default() }
}

#[test]
fn chat_suggest_route_arrows_move_enter_and_tab_pick_escape_closes() {
    let cases = [
        (Key::Up, Some(Nav::Move(-1))),
        (Key::Down, Some(Nav::Move(1))),
        (Key::Enter, Some(Nav::Pick)),
        (Key::Tab, Some(Nav::Pick)),
        (Key::Escape, Some(Nav::Close)),
    ];
    for (key, want) in cases {
        assert_eq!(route(&bare(key.clone()), false), want, "{key:?}");
    }
}

#[test]
fn chat_suggest_route_anything_else_goes_to_the_text() {
    let others = [
        Key::Text("a".into()),
        Key::Text(" ".into()),
        Key::Backspace,
        Key::Delete,
        Key::Left,
        Key::Right,
        Key::Home,
        Key::End,
        Key::PageUp,
        Key::PageDown,
        Key::Command('a'),
    ];
    for key in others {
        assert_eq!(route(&bare(key.clone()), false), None, "{key:?}");
    }
}

#[test]
fn chat_suggest_route_a_modifier_sends_the_key_to_the_text() {
    let mods = [
        Mods { shift: true, ..Mods::default() },
        Mods { alt: true, ..Mods::default() },
        Mods { cmd: true, logo: true, ..Mods::default() },
        Mods { ctrl: true, ..Mods::default() },
    ];
    for m in mods {
        for key in [Key::Up, Key::Down, Key::Enter, Key::Tab, Key::Escape] {
            assert_eq!(route(&with(key.clone(), m), false), None, "{key:?} with {m:?}");
        }
    }
}

#[test]
fn chat_suggest_route_control_n_and_p_move_like_the_arrows_however_they_arrive() {
    let on_mac = [Key::Text("n".into()), Key::Text("N".into())];
    for key in on_mac {
        assert_eq!(route(&with(key.clone(), ctrl()), false), Some(Nav::Move(1)), "{key:?}");
    }
    assert_eq!(route(&with(Key::Text("p".into()), ctrl()), false), Some(Nav::Move(-1)));
    let elsewhere = Mods { cmd: true, ctrl: true, ..Mods::default() };
    assert_eq!(route(&with(Key::Command('n'), elsewhere), false), Some(Nav::Move(1)));
    assert_eq!(route(&with(Key::Command('p'), elsewhere), false), Some(Nav::Move(-1)));
    // Not Ctrl, or Ctrl with more, or another letter: the text's.
    assert_eq!(route(&bare(Key::Text("n".into())), false), None, "a plain n is typed");
    assert_eq!(route(&with(Key::Command('n'), Mods { cmd: true, logo: true, ..Mods::default() }), false), None, "Cmd+N on a Mac");
    assert_eq!(route(&with(Key::Text("n".into()), Mods { ctrl: true, shift: true, ..Mods::default() }), false), None);
    assert_eq!(route(&with(Key::Text("n".into()), Mods { ctrl: true, alt: true, ..Mods::default() }), false), None);
    assert_eq!(route(&with(Key::Text("j".into()), ctrl()), false), None);
    assert_eq!(route(&with(Key::Text("nn".into()), ctrl()), false), None);
}

#[test]
fn chat_suggest_route_a_composition_keys_never_route() {
    for key in [Key::Up, Key::Down, Key::Enter, Key::Tab, Key::Escape] {
        assert_eq!(route(&bare(key.clone()), true), None, "{key:?}");
    }
    assert_eq!(route(&with(Key::Text("n".into()), ctrl()), true), None);
}

#[test]
fn chat_suggest_step_loops_past_both_ends() {
    let cases: [(Option<usize>, usize, isize, Option<usize>); 12] = [
        (Some(0), 3, 1, Some(1)),
        (Some(1), 3, 1, Some(2)),
        (Some(2), 3, 1, Some(0)),
        (Some(0), 3, -1, Some(2)),
        (Some(2), 3, -1, Some(1)),
        (Some(0), 1, 1, Some(0)),
        (Some(0), 1, -1, Some(0)),
        (Some(1), 3, 4, Some(2)),
        (Some(1), 3, -5, Some(2)),
        (Some(1), 3, 0, Some(1)),
        (Some(0), 3, isize::MAX, Some(1)),
        (Some(0), 3, isize::MIN, Some(1)),
    ];
    for (active, len, delta, want) in cases {
        assert_eq!(step(active, len, delta), want, "{active:?} of {len} by {delta}");
    }
}

#[test]
fn chat_suggest_step_without_a_highlight_down_is_first_and_up_is_last() {
    assert_eq!(step(None, 4, 1), Some(0));
    assert_eq!(step(None, 4, -1), Some(3));
    assert_eq!(step(None, 4, 0), Some(0));
    assert_eq!(step(Some(9), 4, 1), Some(0), "a highlight past the end counts as none");
    assert_eq!(step(Some(9), 4, -1), Some(3));
}

#[test]
fn chat_suggest_step_an_empty_list_has_no_row() {
    for active in [None, Some(0), Some(3)] {
        for delta in [-1, 0, 1] {
            assert_eq!(step(active, 0, delta), None);
        }
    }
}
