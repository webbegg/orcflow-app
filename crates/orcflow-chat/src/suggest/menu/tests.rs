use rune::Mods;

use super::*;
use crate::suggest::{Kind, filter};

fn press(key: Key) -> KeyEvent {
    KeyEvent { key, mods: Mods::default() }
}

fn commands() -> Vec<Item> {
    ["clear", "compact", "review"].into_iter().map(|name| Item::new(name, name)).collect()
}

/// `text` with its caret at the end.
fn draft(text: &str) -> TextEdit {
    let mut edit = TextEdit::new(text);
    edit.set_caret(text.len());
    edit
}

/// The rows the open list keeps for `edit`, as an app's own filter gives them.
fn kept(menu: &Menu, edit: &TextEdit) -> Vec<Item> {
    let pool = commands();
    menu.open(edit).map(|trigger| filter(&pool, &trigger.query).into_iter().cloned().collect()).unwrap_or_default()
}

#[test]
fn chat_suggest_menu_opens_on_a_trigger_and_highlights_the_first_row() {
    let menu = Menu::default();
    assert_eq!(menu.open(&draft("hello")), None);
    let open = menu.open(&draft("/c"));
    assert_eq!(open.map(|t| t.kind), Some(Kind::Command));
    assert_eq!(menu.active(2), Some(0));
    assert_eq!(menu.active(0), None, "an empty list highlights nothing");
}

#[test]
fn chat_suggest_menu_arrows_loop_and_the_highlight_is_held_to_the_rows() {
    let (mut menu, mut edit) = (Menu::default(), draft("/"));
    let rows = kept(&menu, &edit);
    assert!(menu.key(&press(Key::Up), &mut edit, &rows));
    assert_eq!(menu.active(rows.len()), Some(2), "up from the first loops to the last");
    assert!(menu.key(&press(Key::Down), &mut edit, &rows));
    assert_eq!(menu.active(rows.len()), Some(0));
    menu.set_active(9);
    assert_eq!(menu.active(rows.len()), Some(2), "held to the last row");
}

#[test]
fn chat_suggest_menu_enter_and_tab_write_the_highlighted_row() {
    for key in [Key::Enter, Key::Tab] {
        let (mut menu, mut edit) = (Menu::default(), draft("/co"));
        let rows = kept(&menu, &edit);
        assert!(menu.key(&press(key.clone()), &mut edit, &rows), "{key:?}");
        assert_eq!(edit.text, "/compact ", "{key:?}");
    }
}

#[test]
fn chat_suggest_menu_escape_closes_until_the_text_changes() {
    let (mut menu, mut edit) = (Menu::default(), draft("/c"));
    let rows = kept(&menu, &edit);
    assert!(menu.key(&press(Key::Escape), &mut edit, &rows));
    assert_eq!(menu.open(&edit), None);
    assert!(!menu.key(&press(Key::Enter), &mut edit, &[]), "closed, Enter is the field's (it sends)");
    assert!(!menu.key(&press(Key::Text("l".into())), &mut edit, &[]), "typing is the field's");
    let edit = draft("/cl");
    assert!(menu.open(&edit).is_some(), "and opens the list again");
}

#[test]
fn chat_suggest_menu_a_shortcut_on_a_letter_is_not_typing_and_keeps_a_closed_list_closed() {
    let (mut menu, mut edit) = (Menu::default(), draft("/c"));
    let rows = kept(&menu, &edit);
    menu.key(&press(Key::Escape), &mut edit, &rows);
    // Option (Alt) with a letter types a character on a Mac, so it is typing; the others are not.
    for mods in [Mods { ctrl: true, ..Mods::default() }, Mods { cmd: true, ..Mods::default() }, Mods { logo: true, ..Mods::default() }] {
        assert!(!menu.key(&KeyEvent { key: Key::Text("l".into()), mods }, &mut edit, &[]), "{mods:?} is the field's");
        assert_eq!(menu.open(&edit), None, "{mods:?}+L is a shortcut, not an edit");
    }
    let shifted = KeyEvent { key: Key::Text("L".into()), mods: Mods { shift: true, ..Mods::default() } };
    menu.key(&shifted, &mut edit, &[]);
    assert!(menu.open(&edit).is_some(), "a shifted letter is typing");
}

#[test]
fn chat_suggest_menu_enter_on_an_empty_list_is_the_fields() {
    let (mut menu, mut edit) = (Menu::default(), draft("/zzz"));
    let rows = kept(&menu, &edit);
    assert!(rows.is_empty());
    assert!(!menu.key(&press(Key::Enter), &mut edit, &rows));
    assert!(!menu.key(&press(Key::Down), &mut edit, &rows), "nothing to move through");
    assert_eq!(edit.text, "/zzz");
}

#[test]
fn chat_suggest_menu_typing_moves_the_highlight_back_to_the_first_row() {
    let (mut menu, mut edit) = (Menu::default(), draft("/"));
    let rows = kept(&menu, &edit);
    menu.key(&press(Key::Down), &mut edit, &rows);
    assert!(!menu.key(&press(Key::Text("c".into())), &mut edit, &rows));
    assert_eq!(menu.active(rows.len()), Some(0));
}

#[test]
fn chat_suggest_menu_pick_writes_the_pressed_row_and_reset_starts_over() {
    let (mut menu, mut edit) = (Menu::default(), draft("/r"));
    let rows = kept(&menu, &edit);
    menu.pick(&mut edit, &rows, "review");
    assert_eq!(edit.text, "/review ");
    menu.pick(&mut edit, &rows, "nope");
    assert_eq!(edit.text, "/review ", "an id the list does not hold writes nothing");
    menu.close();
    menu.reset();
    assert_eq!(menu, Menu::default());
}
