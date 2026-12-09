use super::*;
use crate::dock::question::{Choice, Outcome, Question};
use rune::{Ime, Key, KeyEvent, Mods};

/// Three options and a custom row; a "Pick any" with two options and none; and one with no
/// options, which has the custom row alone.
fn questions() -> Vec<Question> {
    vec![
        Question::new("Database?", vec![Choice::new("Postgres"), Choice::described("SQLite", "A file"), Choice::new("MySQL")]).custom(),
        Question::new("Extras?", vec![Choice::new("Auth"), Choice::new("Search")]).many(),
        Question::new("Anything else?", Vec::new()),
    ]
}

fn press(key: Key) -> KeyEvent {
    KeyEvent { key, mods: Mods::default() }
}

fn with(key: Key, mods: Mods) -> KeyEvent {
    KeyEvent { key, mods }
}

fn text(s: &str) -> KeyEvent {
    press(Key::Text(s.to_owned()))
}

fn primary() -> Mods {
    Mods { cmd: true, ..Mods::default() }
}

/// The answers on question `q` with no row highlighted.
fn blank(qs: &[Question], q: usize) -> Answers {
    let mut a = Answers::new(qs);
    a.apply(qs, Action::Go(q));
    a
}

/// The answers on question `q` with row `focus` highlighted.
fn at(qs: &[Question], q: usize, focus: usize) -> Answers {
    let mut a = Answers::new(qs);
    a.apply(qs, Action::Go(q));
    a.apply(qs, Action::Move(focus));
    a
}

fn go(a: &Answers, qs: &[Question], ev: &KeyEvent) -> Option<Action> {
    route_in(a, qs, ev, false)
}

#[test]
fn chat_dock_question_keys_rows_are_the_options_and_the_custom_row() {
    let qs = questions();
    assert_eq!([rows(&qs[0]), rows(&qs[1]), rows(&qs[2])], [4, 2, 1]);
    assert_eq!([has_custom(&qs[0]), has_custom(&qs[1]), has_custom(&qs[2])], [true, false, true]);
    assert_eq!(rows(&Question::new("?", Vec::new()).custom()), 1, "asking for the custom row of a question with none adds nothing");
}

#[test]
fn chat_dock_question_keys_a_question_opens_on_its_custom_row_its_first_pick_or_the_first() {
    let qs = questions();
    let mut a = Answers::new(&qs);
    assert_eq!(initial_focus(&a, &qs, 0), None, "nothing picked: no default row");
    a.apply(&qs, Action::Pick(2));
    assert_eq!(initial_focus(&a, &qs, 0), Some(2), "the pick");
    a.apply(&qs, Action::Go(1));
    a.apply(&qs, Action::Pick(1));
    a.apply(&qs, Action::Pick(0));
    assert_eq!(initial_focus(&a, &qs, 1), Some(0), "the first of several picks");
    a.apply(&qs, Action::Go(0));
    a.apply(&qs, Action::Pick(3));
    assert_eq!(initial_focus(&a, &qs, 0), Some(3), "the custom row once it counts");
    assert_eq!(initial_focus(&a, &qs, 2), None, "a question with only the custom row has no default either");
    assert_eq!(initial_focus(&a, &qs, 9), None, "a question that is not there");
}

#[test]
fn chat_dock_question_keys_can_submit_once_the_question_on_show_has_a_pick_or_text() {
    let qs = questions();
    let mut a = Answers::new(&qs);
    assert!(!can_submit(&a, &qs));
    a.apply(&qs, Action::Pick(1));
    assert!(can_submit(&a, &qs));
    a.apply(&qs, Action::Go(1));
    assert!(!can_submit(&a, &qs), "the other question has no pick");
    a.apply(&qs, Action::Go(2));
    a.apply(&qs, Action::Pick(0));
    assert!(!can_submit(&a, &qs), "the custom row alone counts only with text in it");
    a.draft_mut(2).insert("  ");
    a.typed(&qs, 2);
    assert!(!can_submit(&a, &qs), "blanks are no answer");
    a.draft_mut(2).insert("yes");
    assert!(can_submit(&a, &qs));
    assert!(!can_submit(&Answers::default(), &[]), "no questions, nothing to submit");
}

#[test]
fn chat_dock_question_keys_an_optional_question_can_go_on_with_no_answer() {
    let qs = vec![
        Question::new("Database?", vec![Choice::new("Postgres"), Choice::new("SQLite")]).optional(),
        Question::new("Extras?", vec![Choice::new("Auth")]).many(),
    ];
    let mut a = Answers::new(&qs);
    assert!(can_submit(&a, &qs), "optional: nothing picked, and it can go on");
    assert_eq!(route(&a, &qs, &press(Key::Enter)), None, "a stray Enter answers nothing, even on an optional question");
    assert_eq!(route(&a, &qs, &with(Key::Enter, primary())), Some(Action::Next), "the primary modifier with Enter goes on");
    assert_eq!(a.apply(&qs, Action::Next), Outcome::Stay);
    assert_eq!(a.at(), 1, "it went on");
    assert!(!can_submit(&a, &qs), "a question that is not optional still needs its answer");
    assert_eq!(a.apply(&qs, Action::Next), Outcome::Stay, "and does not submit");
    assert!(!Question::new("Q", vec![Choice::new("A")]).optional, "required unless asked");
    assert_eq!(a.answer(&qs, 0), Vec::<String>::new(), "an optional question left alone has no answer");
}

#[test]
fn chat_dock_question_keys_up_and_down_move_the_highlight_and_stop_at_the_ends() {
    let qs = questions();
    for (focus, key, to) in [
        (0, Key::Down, Some(1)),
        (2, Key::Down, Some(3)),
        (3, Key::Down, Some(3)),
        (3, Key::Up, Some(2)),
        (1, Key::Up, Some(0)),
        (0, Key::Up, Some(0)),
        (2, Key::Home, Some(0)),
        (0, Key::End, Some(3)),
    ] {
        let a = at(&qs, 0, focus);
        assert_eq!(go(&a, &qs, &press(key.clone())), to.map(Action::Move), "{key:?} from {focus}");
    }
}

#[test]
fn chat_dock_question_keys_with_no_row_highlighted_up_and_down_enter_the_list_at_its_ends() {
    let qs = questions();
    for (q, key, to) in [
        (0, Key::Down, 0),
        (0, Key::Up, 3),
        (0, Key::Home, 0),
        (0, Key::End, 3),
        (1, Key::Down, 0),
        (1, Key::Up, 1),
        (2, Key::Down, 0),
        (2, Key::Up, 0),
    ] {
        let a = blank(&qs, q);
        assert_eq!(a.focus(), None);
        assert_eq!(go(&a, &qs, &press(key.clone())), Some(Action::Move(to)), "{key:?} on q{q}");
    }
}

#[test]
fn chat_dock_question_keys_with_no_row_highlighted_space_and_enter_choose_nothing() {
    let qs = questions();
    for q in 0..qs.len() {
        let a = blank(&qs, q);
        assert_eq!(go(&a, &qs, &text(" ")), None, "Space on q{q}");
        assert_eq!(go(&a, &qs, &press(Key::Enter)), None, "Enter on q{q}");
        assert_eq!(go(&a, &qs, &with(Key::Enter, primary())), None, "Cmd+Enter on q{q}");
        assert_eq!(go(&a, &qs, &text("h")), None, "a letter is no answer and starts no typing on q{q}");
    }
}

#[test]
fn chat_dock_question_keys_with_no_row_highlighted_a_digit_still_picks_the_row_it_names() {
    let qs = questions();
    let a = blank(&qs, 0);
    assert_eq!(go(&a, &qs, &text("2")), Some(Action::Pick(1)));
    assert_eq!(go(&a, &qs, &text("4")), Some(Action::Pick(3)));
    assert_eq!(go(&a, &qs, &text("5")), None);
}

#[test]
fn chat_dock_question_keys_with_no_row_highlighted_enter_goes_on_only_when_the_question_is_answered() {
    let qs = questions();
    // An answer the app set itself is an answer whatever is highlighted.
    let mut a = Answers::new(&qs);
    a.draft_mut(0).insert("Oracle");
    a.typed(&qs, 0);
    assert_eq!(a.focus(), None, "typed in without moving the highlight");
    assert_eq!(go(&a, &qs, &press(Key::Enter)), Some(Action::Next), "it has an answer: Enter goes on");
    assert_eq!(go(&a, &qs, &with(Key::Enter, primary())), Some(Action::Next));
    assert_eq!(go(&blank(&qs, 1), &qs, &press(Key::Enter)), None, "another question, unanswered");
}

#[test]
fn chat_dock_question_keys_a_digit_picks_that_row_and_one_past_the_rows_does_nothing() {
    let qs = questions();
    let a = at(&qs, 0, 0);
    for (digit, action) in
        [("1", Some(Action::Pick(0))), ("3", Some(Action::Pick(2))), ("4", Some(Action::Pick(3))), ("5", None), ("9", None), ("0", None)]
    {
        assert_eq!(go(&a, &qs, &text(digit)), action, "{digit}");
    }
    let many = at(&qs, 1, 0);
    assert_eq!(go(&many, &qs, &text("2")), Some(Action::Pick(1)));
    assert_eq!(go(&many, &qs, &text("3")), None, "a question with no custom row has two");
}

#[test]
fn chat_dock_question_keys_space_picks_or_toggles_the_highlighted_row() {
    let qs = questions();
    for (q, focus) in [(0, 0), (0, 2), (0, 3), (1, 1)] {
        assert_eq!(go(&at(&qs, q, focus), &qs, &text(" ")), Some(Action::Pick(focus)), "q{q} row {focus}");
    }
}

#[test]
fn chat_dock_question_keys_enter_chooses_the_highlighted_row() {
    let qs = questions();
    for (q, focus) in [(0, 0), (0, 1), (0, 3), (1, 1)] {
        assert_eq!(go(&at(&qs, q, focus), &qs, &press(Key::Enter)), Some(Action::Choose(focus)), "q{q} row {focus}");
    }
    assert_eq!(go(&at(&qs, 0, 0), &qs, &with(Key::Enter, Mods { shift: true, ..Mods::default() })), None, "Shift+Enter is not the dock's");
}

#[test]
fn chat_dock_question_keys_the_primary_modifier_with_enter_goes_on_once_something_is_picked() {
    let qs = questions();
    let mut a = at(&qs, 0, 0);
    assert_eq!(go(&a, &qs, &with(Key::Enter, primary())), None, "nothing to go on with");
    a.apply(&qs, Action::Pick(1));
    assert_eq!(go(&a, &qs, &with(Key::Enter, primary())), Some(Action::Next));
    // Off macOS the primary modifier is Ctrl, reported as both flags.
    let ctrl = Mods { cmd: true, ctrl: true, ..Mods::default() };
    assert_eq!(go(&a, &qs, &with(Key::Enter, ctrl)), Some(Action::Next));
    // A bare Ctrl on macOS is not the primary modifier.
    assert_eq!(go(&a, &qs, &with(Key::Enter, Mods { ctrl: true, ..Mods::default() })), None);
    assert_eq!(go(&a, &qs, &with(Key::Enter, Mods { cmd: true, alt: true, ..Mods::default() })), None);
}

#[test]
fn chat_dock_question_keys_left_and_right_change_question_and_mirror_under_right_to_left() {
    let qs = questions();
    let mid = at(&qs, 1, 0);
    assert_eq!(route_in(&mid, &qs, &press(Key::Left), false), Some(Action::Go(0)));
    assert_eq!(route_in(&mid, &qs, &press(Key::Right), false), Some(Action::Go(2)));
    assert_eq!(route_in(&mid, &qs, &press(Key::Left), true), Some(Action::Go(2)), "mirrored");
    assert_eq!(route_in(&mid, &qs, &press(Key::Right), true), Some(Action::Go(0)));
    let first = at(&qs, 0, 0);
    assert_eq!(go(&first, &qs, &press(Key::Left)), None, "no question before the first");
    assert_eq!(route_in(&first, &qs, &press(Key::Right), true), None);
    let last = at(&qs, 2, 0);
    assert_eq!(go(&last, &qs, &press(Key::Right)), None, "none after the last");
    assert_eq!(route_in(&last, &qs, &press(Key::Left), true), None);
}

#[test]
fn chat_dock_question_keys_escape_dismisses() {
    let qs = questions();
    assert_eq!(go(&at(&qs, 0, 1), &qs, &press(Key::Escape)), Some(Action::Dismiss));
    assert_eq!(go(&at(&qs, 2, 0), &qs, &press(Key::Escape)), Some(Action::Dismiss));
}

#[test]
fn chat_dock_question_keys_a_printable_key_on_the_custom_row_starts_typing_it() {
    let qs = questions();
    let custom = at(&qs, 0, 3);
    assert_eq!(go(&custom, &qs, &text("h")), Some(Action::Type("h".into())));
    assert_eq!(go(&custom, &qs, &text("é")), Some(Action::Type("é".into())));
    assert_eq!(go(&custom, &qs, &text("7")), Some(Action::Type("7".into())), "a digit past the rows is text");
    assert_eq!(go(&custom, &qs, &text("2")), Some(Action::Pick(1)), "a digit that names a row picks it");
    assert_eq!(go(&at(&qs, 0, 1), &qs, &text("h")), None, "not on an option");
    assert_eq!(go(&at(&qs, 1, 1), &qs, &text("h")), None, "a question with no custom row");
    assert_eq!(go(&at(&qs, 2, 0), &qs, &text("h")), Some(Action::Type("h".into())), "the only row");
    assert_eq!(go(&custom, &qs, &text("")), None);
    assert_eq!(go(&custom, &qs, &text("\u{7}")), None, "no control characters");
}

#[test]
fn chat_dock_question_keys_other_keys_and_chords_are_not_the_docks() {
    let qs = questions();
    let a = at(&qs, 0, 3);
    for ev in [
        press(Key::Tab),
        press(Key::Backspace),
        press(Key::PageDown),
        with(Key::Down, primary()),
        with(Key::Down, Mods { alt: true, ..Mods::default() }),
        with(Key::Left, primary()),
        with(Key::Command('a'), primary()),
        with(Key::Text("1".into()), primary()),
        with(Key::Text("x".into()), Mods { alt: true, ..Mods::default() }),
    ] {
        assert_eq!(go(&a, &qs, &ev), None, "{ev:?}");
    }
    assert_eq!(go(&a, &[], &press(Key::Down)), None, "no questions");
}

#[test]
fn chat_dock_question_keys_nothing_acts_while_an_input_method_is_composing() {
    let qs = questions();
    let mut a = at(&qs, 0, 0);
    a.apply(&qs, Action::Pick(1));
    a.apply(&qs, Action::Move(3));
    for ev in [press(Key::Enter), press(Key::Escape), text("1"), text("h"), press(Key::Up), with(Key::Enter, primary())] {
        assert!(go(&a, &qs, &ev).is_some(), "{ev:?} acts at rest");
    }
    a.draft_mut(0).ime(&Ime::Preedit("か".into(), Some((0, 3)), Vec::new()));
    assert!(a.draft(0).is_composing());
    for ev in [press(Key::Enter), press(Key::Escape), text("1"), text("h"), press(Key::Up), with(Key::Enter, primary())] {
        assert_eq!(go(&a, &qs, &ev), None, "{ev:?} while composing");
    }
}

#[test]
fn chat_dock_question_keys_in_the_field_escape_leaves_and_the_primary_modifier_with_enter_goes_on() {
    let qs = questions();
    let mut a = at(&qs, 0, 3);
    assert_eq!(field_key(&a, &qs, &press(Key::Escape), false), Some(Action::Leave));
    assert_eq!(field_key(&a, &qs, &with(Key::Enter, primary()), false), None, "nothing typed yet");
    a.apply(&qs, Action::Type("x".into()));
    assert_eq!(field_key(&a, &qs, &with(Key::Enter, primary()), false), Some(Action::Next));
    assert_eq!(field_key(&a, &qs, &press(Key::Enter), false), None, "a bare Enter is the field's submit");
    assert_eq!(field_key(&a, &qs, &text("y"), true), None, "letters type");
}

#[test]
fn chat_dock_question_keys_in_the_field_up_at_the_start_goes_to_the_last_option() {
    let qs = questions();
    let a = at(&qs, 0, 3);
    assert_eq!(field_key(&a, &qs, &press(Key::Up), true), Some(Action::Move(2)));
    assert_eq!(field_key(&a, &qs, &press(Key::Up), false), None, "the caret moves up inside the text");
    assert_eq!(field_key(&a, &qs, &with(Key::Up, Mods { shift: true, ..Mods::default() }), true), None, "Shift+Up selects");
    assert_eq!(field_key(&a, &qs, &with(Key::Up, primary()), true), None);
    let only = at(&qs, 2, 0);
    assert_eq!(field_key(&only, &qs, &press(Key::Up), true), None, "no option above a lone custom row");
    assert_eq!(field_key(&a, &[], &press(Key::Escape), true), None, "no questions");
}

#[test]
fn chat_dock_question_keys_in_the_field_nothing_acts_while_an_input_method_is_composing() {
    let qs = questions();
    let mut a = at(&qs, 0, 3);
    a.apply(&qs, Action::Type("x".into()));
    a.draft_mut(0).ime(&Ime::Preedit("か".into(), Some((0, 3)), Vec::new()));
    for ev in [press(Key::Escape), press(Key::Up), with(Key::Enter, primary())] {
        assert_eq!(field_key(&a, &qs, &ev, true), None, "{ev:?}");
    }
}
