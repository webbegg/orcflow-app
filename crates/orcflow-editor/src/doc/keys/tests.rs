use rune::Mods;

use super::*;

fn doc(lines: usize) -> CodeDoc {
    CodeDoc::with_text("a.txt", &(1..=lines).map(|n| format!("line {n}")).collect::<Vec<_>>().join("\n"))
}

fn ev(key: Key, mods: Mods) -> KeyEvent {
    KeyEvent { key, mods }
}

fn plain(key: Key) -> KeyEvent {
    ev(key, Mods::default())
}

fn shift() -> Mods {
    Mods { shift: true, ..Mods::default() }
}

fn primary() -> Mods {
    Mods { cmd: true, ..Mods::default() }
}

fn sel(d: &CodeDoc) -> Option<(u32, u32)> {
    d.selection().map(|s| (s.start, s.end))
}

#[test]
fn editor_doc_keys_target_the_line_a_move_goes_to_and_stop_at_the_ends() {
    for (key, at, want) in [
        (Key::Down, 5, Some(6)),
        (Key::Down, 100, Some(100)),
        (Key::Up, 5, Some(4)),
        (Key::Up, 1, Some(1)),
        (Key::Home, 50, Some(1)),
        (Key::End, 50, Some(100)),
        (Key::PageDown, 5, Some(25)),
        (Key::PageDown, 90, Some(100)),
        (Key::PageUp, 25, Some(5)),
        (Key::PageUp, 10, Some(1)),
        (Key::Left, 5, None),
        (Key::Enter, 5, None),
        (Key::Tab, 5, None),
        (Key::Text("j".into()), 5, None),
        (Key::Down, 0, Some(2)),
    ] {
        assert_eq!(target(&key, at, 100), want, "{key:?} from {at}");
    }
    assert_eq!(target(&Key::Down, 1, 1), Some(1), "one line is the only line");
}

#[test]
fn editor_doc_keys_move_the_cursor_and_say_where() {
    let mut d = doc(100);
    assert_eq!(d.cursor(), 1);
    assert_eq!(d.key(&plain(Key::Down)), Some(Outcome::Moved(2)));
    assert_eq!(d.key(&plain(Key::PageDown)), Some(Outcome::Moved(22)));
    assert_eq!(d.key(&plain(Key::Up)), Some(Outcome::Moved(21)));
    assert_eq!(d.key(&plain(Key::End)), Some(Outcome::Moved(100)));
    assert_eq!(d.key(&plain(Key::Down)), Some(Outcome::Moved(100)), "at the end it stays, and still takes the key");
    assert_eq!(d.key(&plain(Key::PageUp)), Some(Outcome::Moved(80)));
    assert_eq!(d.key(&plain(Key::Home)), Some(Outcome::Moved(1)));
    assert_eq!(d.cursor(), 1);
    assert_eq!(sel(&d), None, "a plain move selects nothing");
}

#[test]
fn editor_doc_shift_with_a_move_extends_the_selected_lines_from_where_it_began() {
    let mut d = doc(100);
    d.set_cursor(10);
    assert_eq!(d.key(&ev(Key::Down, shift())), Some(Outcome::Moved(11)));
    assert_eq!(sel(&d), Some((10, 11)), "from the cursor line it left");
    d.key(&ev(Key::Down, shift()));
    d.key(&ev(Key::PageDown, shift()));
    assert_eq!(sel(&d), Some((10, 32)));
    d.key(&ev(Key::Up, shift()));
    assert_eq!(sel(&d), Some((10, 31)), "shrinks by moving back");
    d.key(&ev(Key::Home, shift()));
    assert_eq!(sel(&d), Some((10, 1)), "and runs past its start the other way");
    assert_eq!(d.cursor(), 1);

    let mut e = doc(100);
    e.set_selection(Some(LineRange { start: 40, end: 42 }));
    e.set_cursor(42);
    e.key(&ev(Key::Down, shift()));
    assert_eq!(sel(&e), Some((40, 43)), "an existing selection extends from its start");
}

#[test]
fn editor_doc_escape_clears_the_selected_lines_and_otherwise_goes_on() {
    let mut d = doc(10);
    assert_eq!(d.key(&plain(Key::Escape)), None, "nothing to clear: the key is not ours");
    d.set_selection(Some(LineRange { start: 2, end: 4 }));
    assert_eq!(d.key(&plain(Key::Escape)), Some(Outcome::Cleared));
    assert_eq!(sel(&d), None);
    assert_eq!(d.key(&plain(Key::Escape)), None);
}

#[test]
fn editor_doc_the_primary_modifier_with_c_copies_the_selected_lines() {
    let mut d = doc(10);
    assert_eq!(d.key(&ev(Key::Command('c'), primary())), None, "no lines selected: the text's own copy goes on");
    d.set_selection(Some(LineRange { start: 3, end: 5 }));
    assert_eq!(d.key(&ev(Key::Command('c'), primary())), Some(Outcome::Copy("line 3\nline 4\nline 5".to_owned())));
    assert_eq!(sel(&d), Some((3, 5)), "copying keeps the selection");
    for mods in [Mods { cmd: true, shift: true, ..Mods::default() }, Mods { cmd: true, alt: true, ..Mods::default() }] {
        assert_eq!(d.key(&ev(Key::Command('c'), mods)), None, "{mods:?} is another chord");
    }
}

#[test]
fn editor_doc_chords_and_other_keys_are_not_the_views() {
    let mut d = doc(10);
    d.set_selection(Some(LineRange::line(2)));
    for (key, mods) in [
        (Key::Down, primary()),
        (Key::Down, Mods { alt: true, ..Mods::default() }),
        (Key::Down, Mods { ctrl: true, ..Mods::default() }),
        (Key::Escape, primary()),
        (Key::Command('a'), primary()),
        (Key::Enter, Mods::default()),
        (Key::Left, Mods::default()),
        (Key::Text("c".into()), Mods::default()),
    ] {
        assert_eq!(d.key(&ev(key.clone(), mods)), None, "{key:?} {mods:?}");
    }
    assert_eq!(sel(&d), Some((2, 2)));
    assert_eq!(d.cursor(), 1);
}

#[test]
fn editor_doc_keys_do_nothing_without_lines_or_while_a_press_is_held() {
    let mut none = CodeDoc::new("a.txt");
    assert_eq!(none.key(&plain(Key::Down)), None);
    let mut d = doc(10);
    d.press(3, false);
    assert_eq!(d.key(&plain(Key::Down)), None, "the drag has the pointer");
    d.release();
    assert_eq!(d.key(&plain(Key::Down)), Some(Outcome::Moved(4)));
}

#[test]
fn editor_doc_the_cursor_is_kept_inside_the_file() {
    let mut d = doc(10);
    d.set_cursor(500);
    assert_eq!(d.cursor(), 10);
    d.set_cursor(0);
    assert_eq!(d.cursor(), 1);
    let mut none = CodeDoc::new("a.txt");
    none.set_cursor(5);
    assert_eq!(none.cursor(), 1);
}
