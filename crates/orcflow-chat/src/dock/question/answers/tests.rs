use super::*;
use crate::dock::question::{Choice, Question};

fn questions() -> Vec<Question> {
    vec![
        Question::new("Database?", vec![Choice::new("Postgres"), Choice::new("SQLite"), Choice::new("MySQL")]).custom(),
        Question::new("Extras?", vec![Choice::new("Auth"), Choice::new("Search"), Choice::new("Mail")]).many().custom(),
        Question::new("Anything else?", Vec::new()),
    ]
}

fn fresh() -> (Vec<Question>, Answers) {
    let qs = questions();
    let a = Answers::new(&qs);
    (qs, a)
}

fn type_in(a: &mut Answers, qs: &[Question], q: usize, text: &str) {
    a.draft_mut(q).insert(text);
    a.typed(qs, q);
}

#[test]
fn chat_dock_question_answers_start_on_the_first_question_and_row_with_nothing_picked() {
    let (qs, a) = fresh();
    assert_eq!((a.at(), a.focus()), (0, None), "no row is the default");
    for q in 0..qs.len() {
        assert!(a.picked(q).is_empty() && !a.custom_on(q) && !a.is_answered(&qs, q), "q{q}");
        assert_eq!(a.draft(q).text, "");
    }
    assert_eq!(a.texts(&qs), ["", "", ""]);
    assert!(a.picked(9).is_empty() && !a.custom_on(9) && !a.is_picked(9, 0), "a question that is not there holds nothing");
    assert_eq!(a.draft(9).text, "");
}

#[test]
fn chat_dock_question_answers_move_clamps_to_the_rows() {
    let (qs, mut a) = fresh();
    assert_eq!(a.apply(&qs, Action::Move(2)), Outcome::Stay);
    assert_eq!(a.focus(), Some(2));
    a.apply(&qs, Action::Move(99));
    assert_eq!(a.focus(), Some(3), "the custom row is the last");
    a.apply(&qs, Action::Go(1));
    a.apply(&qs, Action::Move(99));
    assert_eq!(a.focus(), Some(3));
}

#[test]
fn chat_dock_question_answers_a_single_choice_holds_one_pick_and_moves_the_highlight_to_it() {
    let (qs, mut a) = fresh();
    assert_eq!(a.apply(&qs, Action::Pick(1)), Outcome::Stay);
    assert_eq!((a.picked(0), a.focus()), (&[1][..], Some(1)));
    a.apply(&qs, Action::Pick(2));
    assert_eq!(a.picked(0), [2], "the new pick replaces the old");
    a.apply(&qs, Action::Pick(2));
    assert_eq!(a.picked(0), [2], "picking it again keeps it");
    assert!(a.is_picked(0, 2) && !a.is_picked(0, 1));
}

#[test]
fn chat_dock_question_answers_many_toggle_each_option_and_keep_them_in_order() {
    let (qs, mut a) = fresh();
    a.apply(&qs, Action::Go(1));
    for i in [2, 0, 1] {
        a.apply(&qs, Action::Pick(i));
    }
    assert_eq!(a.picked(1), [0, 1, 2]);
    a.apply(&qs, Action::Pick(1));
    assert_eq!(a.picked(1), [0, 2], "picking a picked one lets it go");
    assert_eq!(a.answer(&qs, 1), ["Auth", "Mail"]);
}

#[test]
fn chat_dock_question_answers_the_custom_row_opens_its_field_and_replaces_a_single_pick() {
    let (qs, mut a) = fresh();
    a.apply(&qs, Action::Pick(0));
    assert_eq!(a.apply(&qs, Action::Pick(3)), Outcome::Typing, "the field takes the caret");
    assert!(a.custom_on(0) && a.picked(0).is_empty(), "a single choice drops its pick for the custom answer");
    a.apply(&qs, Action::Pick(2));
    assert!(!a.custom_on(0) && a.picked(0) == [2], "and a pick drops the custom answer, which keeps its text");
    type_in(&mut a, &qs, 0, "Oracle");
    assert!(a.custom_on(0) && a.picked(0).is_empty(), "typing is choosing it");
    assert_eq!(a.draft(0).text, "Oracle");
}

#[test]
fn chat_dock_question_answers_many_keep_the_custom_answer_beside_the_picks_and_toggle_it() {
    let (qs, mut a) = fresh();
    a.apply(&qs, Action::Go(1));
    a.apply(&qs, Action::Pick(0));
    assert_eq!(a.apply(&qs, Action::Pick(3)), Outcome::Typing);
    assert!(a.custom_on(1) && a.picked(1) == [0], "both count");
    assert_eq!(a.apply(&qs, Action::Pick(3)), Outcome::Stay, "again turns it off");
    assert!(!a.custom_on(1) && a.picked(1) == [0]);
    type_in(&mut a, &qs, 1, "Billing");
    assert!(a.custom_on(1) && a.picked(1) == [0], "typing turns it on and keeps the picks");
}

#[test]
fn chat_dock_question_answers_a_question_with_only_the_custom_row_is_answered_by_its_text() {
    let (qs, mut a) = fresh();
    a.apply(&qs, Action::Go(2));
    assert_eq!(a.apply(&qs, Action::Pick(0)), Outcome::Typing);
    assert!(a.custom_on(2) && !a.is_answered(&qs, 2), "chosen, but empty");
    type_in(&mut a, &qs, 2, "  later  ");
    assert!(a.is_answered(&qs, 2));
    assert_eq!(a.answer(&qs, 2), ["later"], "trimmed");
}

#[test]
fn chat_dock_question_answers_text_is_the_picks_then_the_custom_answer_joined_by_commas() {
    let (qs, mut a) = fresh();
    a.apply(&qs, Action::Pick(1));
    a.apply(&qs, Action::Go(1));
    for i in [0, 2] {
        a.apply(&qs, Action::Pick(i));
    }
    a.apply(&qs, Action::Pick(3));
    type_in(&mut a, &qs, 1, "Billing");
    assert_eq!(a.texts(&qs), ["SQLite", "Auth, Mail, Billing", ""]);
    a.apply(&qs, Action::Pick(3));
    assert_eq!(a.texts(&qs)[1], "Auth, Mail", "turned off, its text no longer counts");
}

#[test]
fn chat_dock_question_answers_typed_text_is_the_custom_answer_when_it_counts() {
    let (qs, mut a) = fresh();
    assert_eq!(a.typed_text(&qs, 0), None, "nothing typed");
    type_in(&mut a, &qs, 0, "  Oracle ");
    assert_eq!(a.typed_text(&qs, 0).as_deref(), Some("Oracle"), "trimmed");
    type_in(&mut a, &qs, 1, "   ");
    assert_eq!(a.typed_text(&qs, 1), None, "blanks are none");
    a.apply(&qs, Action::Pick(1));
    assert_eq!(a.typed_text(&qs, 0), None, "a pick replaces it on a single choice");
    let no_row = vec![Question::new("One?", vec![Choice::new("A")])];
    let mut b = Answers::new(&no_row);
    type_in(&mut b, &no_row, 0, "x");
    assert_eq!(b.typed_text(&no_row, 0), None, "a question with no custom row has no typed answer");
    assert_eq!(b.typed_text(&no_row, 3), None, "and one that is not there");
}

#[test]
fn chat_dock_question_answers_an_option_that_is_no_longer_there_is_no_answer() {
    let (qs, mut a) = fresh();
    a.apply(&qs, Action::Pick(2));
    let fewer = vec![Question::new("Database?", vec![Choice::new("Postgres")])];
    assert!(!a.is_answered(&fewer, 0));
    assert!(a.answer(&fewer, 0).is_empty());
    assert_eq!(a.apply(&fewer, Action::Pick(5)), Outcome::Stay, "a row past the end picks nothing");
    assert!(!a.is_picked(0, 5));
}

#[test]
fn chat_dock_question_answers_go_opens_the_question_on_its_initial_row() {
    let (qs, mut a) = fresh();
    a.apply(&qs, Action::Go(1));
    a.apply(&qs, Action::Pick(2));
    a.apply(&qs, Action::Go(0));
    assert_eq!((a.at(), a.focus()), (0, None), "nothing picked there: nothing highlighted");
    a.apply(&qs, Action::Go(1));
    assert_eq!((a.at(), a.focus()), (1, Some(2)), "back where its pick is");
    a.apply(&qs, Action::Go(7));
    assert_eq!(a.at(), 1, "no such question");
    a.apply(&qs, Action::Move(0));
    a.apply(&qs, Action::Go(1));
    assert_eq!(a.focus(), Some(0), "going where it already is changes nothing");
}

#[test]
fn chat_dock_question_answers_going_on_after_an_answer_opens_the_next_question_with_no_row_highlighted() {
    let (qs, mut a) = fresh();
    a.apply(&qs, Action::Choose(1));
    assert_eq!((a.at(), a.focus()), (1, None), "the Enter that answered does not carry its highlight on");
    assert_eq!(a.apply(&qs, Action::Next), Outcome::Stay);
    assert_eq!(a.at(), 1, "and nothing is answered there");
    a.apply(&qs, Action::Go(0));
    assert_eq!(a.focus(), Some(1), "back to the answered one: its pick");
    a.apply(&qs, Action::Go(1));
    assert_eq!(a.focus(), None, "and forward again: none");
    a.apply(&qs, Action::Move(2));
    a.apply(&qs, Action::Go(0));
    a.apply(&qs, Action::Go(1));
    assert_eq!(a.focus(), None, "a highlight is not kept past the question");
}

#[test]
fn chat_dock_question_answers_next_goes_on_when_answered_and_submits_on_the_last() {
    let (qs, mut a) = fresh();
    assert_eq!(a.apply(&qs, Action::Next), Outcome::Stay);
    assert_eq!(a.at(), 0, "nothing picked: it stays");
    a.apply(&qs, Action::Pick(0));
    assert_eq!(a.apply(&qs, Action::Next), Outcome::Stay);
    assert_eq!(a.at(), 1);
    a.apply(&qs, Action::Pick(1));
    a.apply(&qs, Action::Next);
    assert_eq!(a.at(), 2);
    assert_eq!(a.apply(&qs, Action::Next), Outcome::Stay, "the last, empty: it stays");
    a.apply(&qs, Action::Pick(0));
    type_in(&mut a, &qs, 2, "ok");
    assert_eq!(a.apply(&qs, Action::Next), Outcome::Submit);
}

#[test]
fn chat_dock_question_answers_choose_picks_a_single_choice_and_goes_on() {
    let (qs, mut a) = fresh();
    assert_eq!(a.apply(&qs, Action::Choose(2)), Outcome::Stay);
    assert_eq!((a.picked(0), a.at()), (&[2][..], 1), "picked and on to the next");
}

#[test]
fn chat_dock_question_answers_choose_with_many_goes_on_with_what_is_marked_and_picks_nothing() {
    let (qs, mut a) = fresh();
    a.apply(&qs, Action::Go(1));
    assert_eq!(a.apply(&qs, Action::Choose(1)), Outcome::Stay);
    assert!(a.picked(1).is_empty() && a.at() == 1, "nothing marked: it stays, and the Enter picked nothing");
    a.apply(&qs, Action::Pick(0));
    a.apply(&qs, Action::Choose(2));
    assert_eq!((a.picked(1), a.at()), (&[0][..], 2), "the highlighted row is not added");
}

#[test]
fn chat_dock_question_answers_choose_on_the_last_question_submits() {
    let (qs, mut a) = fresh();
    a.apply(&qs, Action::Go(2));
    a.apply(&qs, Action::Pick(0));
    type_in(&mut a, &qs, 2, "yes");
    assert_eq!(a.apply(&qs, Action::Choose(0)), Outcome::Submit);
    let one = vec![Question::new("Ok?", vec![Choice::new("Yes"), Choice::new("No")])];
    let mut b = Answers::new(&one);
    assert_eq!(b.apply(&one, Action::Choose(1)), Outcome::Submit);
    assert_eq!(b.picked(0), [1]);
}

#[test]
fn chat_dock_question_answers_choose_on_an_empty_custom_row_opens_it_and_with_text_goes_on() {
    let (qs, mut a) = fresh();
    assert_eq!(a.apply(&qs, Action::Choose(3)), Outcome::Typing, "nothing to send yet: the caret goes in");
    assert_eq!(a.at(), 0);
    type_in(&mut a, &qs, 0, "Oracle");
    assert_eq!(a.apply(&qs, Action::Choose(3)), Outcome::Stay);
    assert_eq!((a.at(), a.custom_on(0)), (1, true), "with its text it goes on");
}

#[test]
fn chat_dock_question_answers_type_puts_the_key_in_the_custom_answer() {
    let (qs, mut a) = fresh();
    a.apply(&qs, Action::Pick(1));
    a.apply(&qs, Action::Move(3));
    assert_eq!(a.apply(&qs, Action::Type("h".into())), Outcome::Typing);
    assert_eq!(a.draft(0).text, "h");
    assert!(a.custom_on(0) && a.picked(0).is_empty());
    a.apply(&qs, Action::Type("i".into()));
    assert_eq!(a.draft(0).text, "hi");
}

#[test]
fn chat_dock_question_answers_leave_and_dismiss_are_the_apps_to_act_on() {
    let (qs, mut a) = fresh();
    a.apply(&qs, Action::Pick(0));
    assert_eq!(a.apply(&qs, Action::Leave), Outcome::Leave);
    assert_eq!(a.apply(&qs, Action::Dismiss), Outcome::Dismiss);
    assert_eq!(a.picked(0), [0], "neither changes the answers");
}

#[test]
fn chat_dock_question_answers_an_empty_list_changes_nothing() {
    let mut a = Answers::new(&[]);
    for action in [Action::Move(1), Action::Pick(0), Action::Choose(0), Action::Go(1), Action::Next, Action::Type("x".into())] {
        assert_eq!(a.apply(&[], action), Outcome::Stay);
    }
    assert!(a.texts(&[]).is_empty());
}
