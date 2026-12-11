use super::*;
use crate::card::log;
use crate::card::plain::LINE_MAX;
use crate::dock::DOCK_MAX_H;
use crate::dock::question::{Choice, OPTIONS_MAX, Question};
use rune::{Cx, Env, Ime, Key, KeyEvent, Mods, Runtime, col};
use sleipnir_ui::elements::testing::{a11y, both, click, info, inside, states};

/// What a test window holds: the theme, the questions and the answers, how the dock is built,
/// and what its callbacks did.
struct Demo {
    t: Theme<'static>,
    questions: Vec<Question>,
    answers: Answers,
    rtl: bool,
    wired: bool,
    log: Vec<String>,
}

/// A single choice of three (two described) with a custom row, then a "Pick any" with one.
fn two() -> Vec<Question> {
    vec![
        Question::new(
            "Which database?",
            vec![Choice::described("Postgres", "A server"), Choice::described("SQLite", "A file"), Choice::new("MySQL")],
        )
        .custom(),
        Question::new("Which extras?", vec![Choice::new("Auth"), Choice::new("Search"), Choice::new("Mail")]).many().custom(),
    ]
}

fn demo(t: Theme<'static>, questions: Vec<Question>) -> Demo {
    let answers = Answers::new(&questions);
    Demo { t, questions, answers, rtl: false, wired: true, log: Vec::new() }
}

fn view(s: &Demo, _: &mut Cx<Demo>) -> El {
    let dock = QuestionDock::new("ask", &s.questions, &s.answers);
    let dock = if s.wired {
        dock.on_answers(|s: &mut Demo| &mut s.answers)
            .on_submit(|s: &mut Demo, _: &mut Tx| s.log.push(format!("submit {:?}", s.answers.texts(&s.questions))))
            .on_dismiss(|s: &mut Demo, _: &mut Tx| s.log.push("dismiss".to_owned()))
    } else {
        dock
    };
    col().key("window").w_full().child(dock.build_in(s.t, s.rtl))
}

const WIN: (f32, f32) = (480.0, 640.0);

fn mount_with(state: Demo) -> Runtime<Demo> {
    let t = state.t;
    let mut rt = Runtime::new(state, view, WIN, Env::new(t.dark(), 2.0));
    settle(&mut rt);
    rt
}

fn mount(t: Theme<'static>) -> Runtime<Demo> {
    mount_with(demo(t, two()))
}

/// Frames of 1/60 s until nothing moves; how many it took.
fn settle(rt: &mut Runtime<Demo>) -> usize {
    (0..600).position(|_| !rt.frame(1.0 / 60.0)).expect("it comes to rest")
}

fn has(rt: &Runtime<Demo>, key: &str) -> bool {
    rt.elements().iter().any(|e| e.key.as_deref() == Some(key) && !e.exiting)
}

fn press_with(rt: &mut Runtime<Demo>, key: Key, mods: Mods) {
    rt.key(KeyEvent { key, mods });
    settle(rt);
}

fn press(rt: &mut Runtime<Demo>, key: Key) {
    press_with(rt, key, Mods::default());
}

fn digit(rt: &mut Runtime<Demo>, d: &str) {
    press(rt, Key::Text(d.to_owned()));
}

fn primary() -> Mods {
    Mods { cmd: true, ..Mods::default() }
}

fn focused(rt: &Runtime<Demo>, key: &str) -> bool {
    info(rt, key).focused
}

fn name(rt: &Runtime<Demo>, key: &str) -> Option<String> {
    a11y(rt, key).and_then(|n| n.get("name").and_then(|v| v.as_str()).map(str::to_owned))
}

/// The element's role as the app set it (the accessibility tree spells some differently).
fn role(rt: &Runtime<Demo>, key: &str) -> Option<String> {
    Some(info(rt, key).role.to_owned())
}

/// The text a text element shows.
fn shows(rt: &Runtime<Demo>, key: &str) -> Option<String> {
    info(rt, key).text
}

fn lit(rt: &Runtime<Demo>, key: &str) -> bool {
    info(rt, key).opacity > 0.5
}

fn go_to(rt: &mut Runtime<Demo>, q: usize) {
    rt.update(move |s, _| {
        s.answers.apply(&s.questions, Action::Go(q));
    });
    settle(rt);
}

fn pick(rt: &mut Runtime<Demo>, row: usize) {
    rt.update(move |s, _| {
        s.answers.apply(&s.questions, Action::Pick(row));
    });
    settle(rt);
}

#[test]
fn chat_dock_question_footer_runs_dismiss_room_position_back_next_and_mirrors_under_right_to_left() {
    assert_eq!(footer_order(false, vec!["dismiss"], "room", vec!["pos", "back", "next"]), ["dismiss", "room", "pos", "back", "next"]);
    assert_eq!(footer_order(true, vec!["dismiss"], "room", vec!["pos", "back", "next"]), ["next", "back", "pos", "room", "dismiss"]);
    assert_eq!(footer_order(false, vec!["dismiss"], "room", vec!["next"]), ["dismiss", "room", "next"]);
    assert_eq!(footer_order(true, vec!["dismiss"], "room", vec!["next"]), ["next", "room", "dismiss"]);
}

#[test]
fn chat_dock_question_is_a_dialog_named_by_the_prompt_over_a_radiogroup_of_named_radios() {
    for t in both() {
        let mut rt = mount(t);
        let node = a11y(&rt, "ask-box").unwrap_or_default();
        assert_eq!((node["role"].as_str(), node["name"].as_str()), (Some("dialog"), Some("Which database?")), "{node}");
        assert_eq!((role(&rt, "ask-options").as_deref(), name(&rt, "ask-options").as_deref()), (Some("radiogroup"), Some("Which database?")));
        for (i, label) in ["Postgres", "SQLite", "MySQL"].into_iter().enumerate() {
            let key = format!("ask-option-{i}");
            assert_eq!((role(&rt, &key).as_deref(), name(&rt, &key).as_deref()), (Some("radio"), Some(label)), "{key}");
        }
        assert_eq!((role(&rt, "ask-custom").as_deref(), name(&rt, "ask-custom").as_deref()), (Some("radio"), Some("Type your own answer")));
        go_to(&mut rt, 1);
        assert_eq!(name(&rt, "ask-box").as_deref(), Some("Which extras?"), "the frame follows the question");
        assert_eq!(role(&rt, "ask-options").as_deref(), Some("group"));
        assert_eq!(role(&rt, "ask-option-0").as_deref(), Some("checkbox"), "many are checkboxes");
        assert_eq!(role(&rt, "ask-custom").as_deref(), Some("checkbox"));
    }
}

#[test]
fn chat_dock_question_a_blank_prompt_is_named_question() {
    let t = both()[0];
    let rt = mount_with(demo(t, vec![Question::new("  ", vec![Choice::new("A")])]));
    assert_eq!(name(&rt, "ask-box").as_deref(), Some("Question"));
}

#[test]
fn chat_dock_question_shows_the_prompt_numbered_options_their_descriptions_and_a_hint_for_many() {
    for t in both() {
        let mut rt = mount(t);
        assert_eq!(shows(&rt, "ask-prompt").as_deref(), Some("Which database?"));
        for (i, (mark, label)) in [("1", "Postgres"), ("2", "SQLite"), ("3", "MySQL")].into_iter().enumerate() {
            assert_eq!(shows(&rt, &format!("ask-option-{i}-mark")).as_deref(), Some(mark));
            assert_eq!(shows(&rt, &format!("ask-option-{i}-label")).as_deref(), Some(label));
        }
        assert_eq!(shows(&rt, "ask-option-0-description").as_deref(), Some("A server"));
        assert!(!has(&rt, "ask-option-2-description"), "an option with no description draws none");
        assert!(!has(&rt, "ask-hint"), "no hint for a single choice");
        assert_eq!(shows(&rt, "ask-custom-mark").as_deref(), Some("4"));
        assert_eq!(shows(&rt, "ask-custom-label").as_deref(), Some("Type your own answer"));
        go_to(&mut rt, 1);
        assert_eq!(shows(&rt, "ask-hint").as_deref(), Some("Pick any"));
    }
}

#[test]
fn chat_dock_question_a_hint_shows_in_the_hint_part_beside_pick_any() {
    for t in both() {
        let questions = vec![
            Question::new("Which database?", vec![Choice::new("Postgres"), Choice::new("SQLite")]).hint("Suggested: SQLite"),
            Question::new("Which extras?", vec![Choice::new("Auth")]).many().hint("Skip it if none apply"),
            Question::new("Which mail?", vec![Choice::new("SMTP")]).many(),
        ];
        let mut rt = mount_with(demo(t, questions));
        assert_eq!(shows(&rt, "ask-hint").as_deref(), Some("Suggested: SQLite"), "a single choice shows the hint alone");
        go_to(&mut rt, 1);
        assert_eq!(shows(&rt, "ask-hint").as_deref(), Some("Pick any · Skip it if none apply"));
        go_to(&mut rt, 2);
        assert_eq!(shows(&rt, "ask-hint").as_deref(), Some("Pick any"), "no hint, as before");
    }
}

#[test]
fn chat_dock_question_an_empty_hint_draws_none() {
    let rt = mount_with(demo(both()[0], vec![Question::new("Q?", vec![Choice::new("A")]).hint("  ")]));
    assert!(!has(&rt, "ask-hint"));
}

#[test]
fn chat_dock_question_an_optional_question_goes_on_and_submits_with_no_answer() {
    let questions = vec![
        Question::new("Which database?", vec![Choice::new("Postgres")]).optional(),
        Question::new("Which extras?", vec![Choice::new("Auth")]).many().optional(),
    ];
    let mut rt = mount_with(demo(both()[0], questions));
    assert!(!states(&rt, "ask-next").contains("disabled"), "{}", states(&rt, "ask-next"));
    click(&mut rt, "ask-next");
    settle(&mut rt);
    assert_eq!(rt.state.answers.at(), 1);
    assert!(!states(&rt, "ask-submit").contains("disabled"));
    click(&mut rt, "ask-submit");
    settle(&mut rt);
    assert_eq!(rt.state.log, [r#"submit ["", ""]"#], "nothing answered, and the reply is empty lines");
}

#[test]
fn chat_dock_question_has_no_custom_row_unless_asked_or_without_options() {
    let t = both()[0];
    let plain = vec![Question::new("Ok?", vec![Choice::new("Yes"), Choice::new("No")])];
    let rt = mount_with(demo(t, plain));
    assert!(!has(&rt, "ask-custom") && !has(&rt, "ask-custom-field"));
    let rt = mount_with(demo(t, vec![Question::new("Why?", Vec::new())]));
    assert!(has(&rt, "ask-custom") && has(&rt, "ask-custom-field") && !has(&rt, "ask-option-0"));
    assert_eq!(shows(&rt, "ask-custom-mark").as_deref(), Some("1"));
}

#[test]
fn chat_dock_question_the_field_is_a_named_text_area_with_its_placeholder() {
    let rt = mount(both()[0]);
    let input = inside(&rt, "ask-custom-field", "input");
    assert!(input.focusable);
    let json = rt.accessibility_json().to_string();
    assert!(json.contains("\"Your answer\""), "the placeholder is shown: {json}");
}

#[test]
fn chat_dock_question_at_rest_no_row_is_highlighted_and_nothing_is_picked() {
    for t in both() {
        let rt = mount(t);
        assert_eq!(rt.state.answers.focus(), None);
        for key in ["ask-option-0-cursor", "ask-option-1-cursor", "ask-option-2-cursor", "ask-custom-cursor"] {
            assert!(!lit(&rt, key), "{key}: no row is the default");
        }
        for i in 0..3 {
            assert!(!lit(&rt, &format!("ask-option-{i}-wash")) && !lit(&rt, &format!("ask-option-{i}-check")));
            assert!(
                states(&rt, &format!("ask-option-{i}")).contains("\"checked\":false")
                    || !states(&rt, &format!("ask-option-{i}")).contains("\"checked\":true")
            );
        }
    }
}

#[test]
fn chat_dock_question_a_picked_row_is_washed_checked_and_read_as_checked() {
    for t in both() {
        let mut rt = mount(t);
        pick(&mut rt, 1);
        assert!(lit(&rt, "ask-option-1-wash") && lit(&rt, "ask-option-1-check"));
        assert!(!lit(&rt, "ask-option-0-wash") && !lit(&rt, "ask-option-2-check"));
        assert!(states(&rt, "ask-option-1").contains("checked"), "{}", states(&rt, "ask-option-1"));
        assert!(lit(&rt, "ask-option-1-cursor"), "the highlight moved to the pick");
        assert_eq!(info(&rt, "ask-option-1").rect[2], info(&rt, "ask-option-0").rect[2], "a pick does not change the row's size");
    }
}

#[test]
fn chat_dock_question_the_footer_has_dismiss_and_submit_alone_and_adds_the_position_and_back_with_several() {
    let t = both()[0];
    let mut rt = mount_with(demo(t, two().into_iter().take(1).collect()));
    for key in ["ask-dismiss", "ask-submit"] {
        assert!(has(&rt, key), "{key}");
    }
    for key in ["ask-position", "ask-back", "ask-next"] {
        assert!(!has(&rt, key), "{key} waits for more questions");
    }
    assert_eq!(name(&rt, "ask-submit").as_deref(), Some("Submit"));
    assert_eq!(name(&rt, "ask-dismiss").as_deref(), Some("Dismiss"));
    rt = mount(t);
    assert_eq!(shows(&rt, "ask-position").as_deref(), Some("1 of 2"));
    assert!(has(&rt, "ask-next") && !has(&rt, "ask-back") && !has(&rt, "ask-submit"));
    assert_eq!(name(&rt, "ask-next").as_deref(), Some("Next"));
    go_to(&mut rt, 1);
    assert_eq!(shows(&rt, "ask-position").as_deref(), Some("2 of 2"));
    assert!(has(&rt, "ask-back") && has(&rt, "ask-submit") && !has(&rt, "ask-next"));
    assert_eq!(name(&rt, "ask-back").as_deref(), Some("Back"));
}

#[test]
fn chat_dock_question_next_and_submit_wait_for_a_pick_or_text() {
    let mut rt = mount(both()[0]);
    assert!(states(&rt, "ask-next").contains("disabled"), "{}", states(&rt, "ask-next"));
    pick(&mut rt, 0);
    assert!(!states(&rt, "ask-next").contains("disabled"));
    click(&mut rt, "ask-next");
    settle(&mut rt);
    assert_eq!(rt.state.answers.at(), 1);
    assert!(states(&rt, "ask-submit").contains("disabled"), "the next question has no answer yet");
    pick(&mut rt, 0);
    assert!(!states(&rt, "ask-submit").contains("disabled"));
}

#[test]
fn chat_dock_question_the_footer_keeps_inside_the_cap_while_the_options_scroll() {
    for t in both() {
        let many: Vec<Choice> = (0..20).map(|i| Choice::described(format!("Option {i}"), "with a line that explains it")).collect();
        let mut rt = mount_with(demo(t, vec![Question::new("Pick one of many", many).custom(), two().remove(1)]));
        let (boxed, footer, scroll) = (info(&rt, "ask-box").rect, info(&rt, "ask-footer").rect, info(&rt, "ask-scroll"));
        assert!(boxed[3] <= DOCK_MAX_H, "{boxed:?}");
        assert!(footer[1] + footer[3] <= boxed[1] + boxed[3] + 0.5, "the footer stays inside the box: {footer:?} in {boxed:?}");
        assert!(scroll.rect[3] < 20.0 * 44.0, "the options are held to what is left: {:?}", scroll.rect);
        assert!(has(&rt, "ask-prompt") && has(&rt, "ask-dismiss"));
        // The highlight reaches the last row, which scrolls into sight with it.
        press(&mut rt, Key::End);
        assert!(lit(&rt, "ask-custom-cursor"));
    }
}

#[test]
fn chat_dock_question_a_press_on_a_row_picks_it_and_a_single_choice_holds_one() {
    let mut rt = mount(both()[0]);
    click(&mut rt, "ask-option-1");
    assert_eq!(rt.state.answers.picked(0), [1]);
    click(&mut rt, "ask-option-2");
    assert_eq!(rt.state.answers.picked(0), [2]);
    assert_eq!(rt.state.answers.at(), 0, "a press picks, it does not go on");
    assert!(rt.state.log.is_empty());
}

#[test]
fn chat_dock_question_presses_on_rows_of_many_toggle_them() {
    let mut rt = mount(both()[0]);
    go_to(&mut rt, 1);
    for key in ["ask-option-0", "ask-option-2", "ask-option-0"] {
        click(&mut rt, key);
    }
    assert_eq!(rt.state.answers.picked(1), [2]);
}

#[test]
fn chat_dock_question_the_buttons_go_back_and_on_submit_and_dismiss() {
    let mut rt = mount(both()[0]);
    click(&mut rt, "ask-option-0");
    click(&mut rt, "ask-next");
    assert_eq!(rt.state.answers.at(), 1);
    click(&mut rt, "ask-back");
    assert_eq!((rt.state.answers.at(), rt.state.answers.picked(0).to_vec()), (0, vec![0]), "back keeps the answer");
    click(&mut rt, "ask-next");
    click(&mut rt, "ask-option-1");
    click(&mut rt, "ask-option-2");
    click(&mut rt, "ask-submit");
    assert_eq!(rt.state.log, [r#"submit ["Postgres", "Search, Mail"]"#]);
    click(&mut rt, "ask-dismiss");
    assert_eq!(rt.state.log.last().map(String::as_str), Some("dismiss"));
}

#[test]
fn chat_dock_question_focus_lands_on_the_options_when_the_dock_appears() {
    let rt = mount(both()[0]);
    assert!(focused(&rt, "ask-options"));
}

#[test]
fn chat_dock_question_digits_and_arrows_and_space_drive_the_options() {
    for t in both() {
        let mut rt = mount(t);
        digit(&mut rt, "2");
        assert_eq!(rt.state.answers.picked(0), [1]);
        press(&mut rt, Key::Down);
        assert!(lit(&rt, "ask-option-2-cursor") && !lit(&rt, "ask-option-1-cursor"));
        press(&mut rt, Key::Text(" ".into()));
        assert_eq!(rt.state.answers.picked(0), [2], "Space picks the highlighted row");
        press(&mut rt, Key::Up);
        press(&mut rt, Key::Up);
        press(&mut rt, Key::Up);
        assert!(lit(&rt, "ask-option-0-cursor"), "stops at the first");
        digit(&mut rt, "9");
        assert_eq!(rt.state.answers.picked(0), [2], "a digit past the rows does nothing");
        assert!(rt.state.log.is_empty());
    }
}

#[test]
fn chat_dock_question_enter_picks_and_goes_on_and_submits_on_the_last() {
    let mut rt = mount(both()[0]);
    press(&mut rt, Key::Down);
    press(&mut rt, Key::Down);
    press(&mut rt, Key::Enter);
    assert_eq!((rt.state.answers.picked(0).to_vec(), rt.state.answers.at()), (vec![1], 1), "picked, and on to the next");
    assert!(!lit(&rt, "ask-option-0-cursor"), "the next question opens with no row highlighted");
    press(&mut rt, Key::Enter);
    assert_eq!(rt.state.answers.at(), 1, "nothing marked: it stays");
    digit(&mut rt, "1");
    digit(&mut rt, "3");
    press(&mut rt, Key::Enter);
    assert_eq!(rt.state.log, [r#"submit ["SQLite", "Auth, Mail"]"#], "many goes on with what is marked");
}

#[test]
fn chat_dock_question_left_and_right_change_question_and_the_primary_modifier_with_enter_goes_on() {
    let mut rt = mount(both()[0]);
    press(&mut rt, Key::Right);
    assert_eq!(rt.state.answers.at(), 1);
    press(&mut rt, Key::Left);
    assert_eq!(rt.state.answers.at(), 0);
    press_with(&mut rt, Key::Enter, primary());
    assert_eq!(rt.state.answers.at(), 0, "nothing picked: it stays");
    digit(&mut rt, "1");
    press_with(&mut rt, Key::Enter, primary());
    assert_eq!(rt.state.answers.at(), 1);
    digit(&mut rt, "2");
    press_with(&mut rt, Key::Enter, primary());
    assert_eq!(rt.state.log, [r#"submit ["Postgres", "Search"]"#]);
}

#[test]
fn chat_dock_question_escape_dismisses_from_the_options_and_from_a_button() {
    let mut rt = mount(both()[0]);
    press(&mut rt, Key::Escape);
    assert_eq!(rt.state.log, ["dismiss"]);
    rt.update(|_, tx| tx.focus("ask-dismiss", true));
    settle(&mut rt);
    assert!(focused(&rt, "ask-dismiss"));
    press(&mut rt, Key::Escape);
    assert_eq!(rt.state.log, ["dismiss", "dismiss"], "from the footer too");
    pick(&mut rt, 0);
    rt.update(|_, tx| tx.focus("ask-next", true));
    settle(&mut rt);
    press_with(&mut rt, Key::Enter, primary());
    assert_eq!(rt.state.answers.at(), 1, "the primary modifier with Enter goes on from a button too");
}

#[test]
fn chat_dock_question_enter_on_a_footer_button_presses_it_and_is_not_the_options() {
    let mut rt = mount(both()[0]);
    pick(&mut rt, 0);
    rt.update(|_, tx| tx.focus("ask-dismiss", true));
    settle(&mut rt);
    press(&mut rt, Key::Enter);
    assert_eq!(rt.state.log, ["dismiss"], "Enter pressed the focused Dismiss");
    assert_eq!(rt.state.answers.at(), 0);
}

/// Three single choices, each already holding its first option: an Enter that went on again
/// would reach the next question, and on the last it would submit.
fn three_picked() -> Vec<Question> {
    ['A', 'B', 'C'].map(|c| Question::new(format!("Question {c}?"), vec![Choice::new("Yes"), Choice::new("No")])).to_vec()
}

fn mount_picked(t: Theme<'static>) -> Runtime<Demo> {
    let mut rt = mount_with(demo(t, three_picked()));
    rt.update(|s, _| {
        for q in 0..3 {
            s.answers.apply(&s.questions, Action::Go(q));
            s.answers.apply(&s.questions, Action::Pick(0));
        }
        s.answers.apply(&s.questions, Action::Go(0));
    });
    settle(&mut rt);
    rt
}

fn repeat(rt: &mut Runtime<Demo>, key: Key, mods: Mods) {
    rt.repeat_key(KeyEvent { key, mods });
    settle(rt);
}

#[test]
fn chat_dock_question_a_held_enter_goes_on_once() {
    let mut rt = mount_picked(both()[0]);
    press(&mut rt, Key::Enter);
    assert_eq!(rt.state.answers.at(), 1, "the first Enter goes on");
    repeat(&mut rt, Key::Enter, Mods::default());
    repeat(&mut rt, Key::Enter, Mods::default());
    assert_eq!(rt.state.answers.at(), 1, "the repeats go no further, though the question holds a pick");
    go_to(&mut rt, 2);
    repeat(&mut rt, Key::Enter, Mods::default());
    assert!(rt.state.log.is_empty(), "a held Enter on an answered last question submits nothing: {:?}", rt.state.log);
    press(&mut rt, Key::Enter);
    assert_eq!(rt.state.log, [r#"submit ["Yes", "Yes", "Yes"]"#], "a fresh one does");
}

#[test]
fn chat_dock_question_a_held_digit_or_arrow_acts_as_the_keys_do() {
    let mut rt = mount_picked(both()[0]);
    repeat(&mut rt, Key::Down, Mods::default());
    assert!(lit(&rt, "ask-option-1-cursor"), "an arrow repeats");
    repeat(&mut rt, Key::Text("2".into()), Mods::default());
    assert_eq!(rt.state.answers.picked(0), [0], "a held digit picks nothing more");
}

#[test]
fn chat_dock_question_a_held_escape_or_primary_enter_from_a_button_acts_once() {
    let mut rt = mount_picked(both()[0]);
    go_to(&mut rt, 2);
    rt.update(|_, tx| tx.focus("ask-dismiss", true));
    settle(&mut rt);
    repeat(&mut rt, Key::Escape, Mods::default());
    repeat(&mut rt, Key::Enter, primary());
    assert!(rt.state.log.is_empty(), "{:?}", rt.state.log);
    press_with(&mut rt, Key::Enter, primary());
    assert_eq!(rt.state.log, [r#"submit ["Yes", "Yes", "Yes"]"#]);
    press(&mut rt, Key::Escape);
    assert_eq!(rt.state.log.last().map(String::as_str), Some("dismiss"));
}

#[test]
fn chat_dock_question_a_held_enter_in_the_field_submits_once() {
    let mut rt = mount_with(demo(both()[0], vec![Question::new("Why?", Vec::new())]));
    press(&mut rt, Key::Down);
    press(&mut rt, Key::Text("a".into()));
    assert_eq!(rt.state.answers.draft(0).text, "a");
    repeat(&mut rt, Key::Enter, Mods::default());
    assert!(rt.state.log.is_empty(), "{:?}", rt.state.log);
    press(&mut rt, Key::Enter);
    assert_eq!(rt.state.log, [r#"submit ["a"]"#]);
}

/// The same single question as a verifier's probe asked: a destructive yes or no.
fn delete_it() -> Vec<Question> {
    vec![Question::new("Delete the folder build/?", vec![Choice::new("Yes, delete it"), Choice::new("No")])]
}

#[test]
fn chat_dock_question_a_stray_enter_as_it_appears_submits_nothing() {
    for t in both() {
        // The dock has settled, or it has not drawn a frame yet: an Enter meant for the composer
        // that it replaces answers nothing either way.
        let mut rt = mount_with(demo(t, delete_it()));
        press(&mut rt, Key::Enter);
        assert!(rt.state.log.is_empty() && rt.state.answers.picked(0).is_empty(), "{:?}", rt.state.log);
        let mut early = Runtime::new(demo(t, delete_it()), view, WIN, Env::new(t.dark(), 2.0));
        early.frame(0.0);
        early.key(KeyEvent { key: Key::Enter, mods: Mods::default() });
        early.frame(0.0);
        assert!(early.state.log.is_empty() && early.state.answers.picked(0).is_empty(), "{:?}", early.state.log);
        // Space and Cmd+Enter answer nothing, and nothing is highlighted to be chosen.
        press(&mut rt, Key::Text(" ".into()));
        press_with(&mut rt, Key::Enter, primary());
        assert!(rt.state.log.is_empty() && rt.state.answers.picked(0).is_empty(), "{:?}", rt.state.log);
        for key in ["ask-option-0-cursor", "ask-option-1-cursor"] {
            assert!(!lit(&rt, key), "{key}: no row is the default");
        }
        assert!(focused(&rt, "ask-options"), "the keys still land on the options");
        // The keys the user aims do answer: Down enters the list, Enter chooses.
        press(&mut rt, Key::Down);
        assert!(lit(&rt, "ask-option-0-cursor"));
        press(&mut rt, Key::Enter);
        assert_eq!(rt.state.log, [r#"submit ["Yes, delete it"]"#]);
    }
}

#[test]
fn chat_dock_question_an_enter_on_the_next_question_answers_nothing_until_a_row_is_chosen() {
    let t = both()[0];
    let questions = vec![
        Question::new("Which database?", vec![Choice::new("Postgres"), Choice::new("SQLite")]),
        Question::new("Proceed?", vec![Choice::new("Yes"), Choice::new("No")]),
    ];
    let mut rt = mount_with(demo(t, questions));
    digit(&mut rt, "1");
    press(&mut rt, Key::Enter);
    assert_eq!(rt.state.answers.at(), 1, "the aimed Enter went on");
    assert!(!lit(&rt, "ask-option-0-cursor"), "the next question opens with no row highlighted");
    press(&mut rt, Key::Enter);
    press(&mut rt, Key::Text(" ".into()));
    assert!(rt.state.log.is_empty() && rt.state.answers.picked(1).is_empty(), "{:?}", rt.state.log);
    assert_eq!(rt.state.answers.at(), 1);
    // Back to the answered one: its pick is highlighted; forward again: nothing is.
    press(&mut rt, Key::Left);
    assert!(lit(&rt, "ask-option-0-cursor"), "its own pick");
    press(&mut rt, Key::Right);
    assert!(!lit(&rt, "ask-option-0-cursor") && !lit(&rt, "ask-option-1-cursor"));
    press(&mut rt, Key::Down);
    press(&mut rt, Key::Enter);
    assert_eq!(rt.state.log, [r#"submit ["Postgres", "Yes"]"#]);
}

#[test]
fn chat_dock_question_up_from_no_highlight_goes_to_the_last_row_and_down_to_the_first() {
    let mut rt = mount_with(demo(both()[0], delete_it()));
    press(&mut rt, Key::Up);
    assert!(lit(&rt, "ask-option-1-cursor"), "Up enters at the end");
    let mut rt = mount_with(demo(both()[0], delete_it()));
    press(&mut rt, Key::Down);
    assert!(lit(&rt, "ask-option-0-cursor"), "Down enters at the start");
    let mut rt = mount_with(demo(both()[0], delete_it()));
    digit(&mut rt, "2");
    assert!(lit(&rt, "ask-option-1-cursor") && lit(&rt, "ask-option-1-wash"), "a digit highlights and picks");
}

#[test]
fn chat_dock_question_huge_strings_reach_the_shaper_capped() {
    let big = "x".repeat(4 * 1024 * 1024);
    let questions = vec![Question::new(big.clone(), vec![Choice::described(big.clone(), big.clone()); 3])];
    let rt = mount_with(demo(both()[0], questions));
    let cap = 2 * log::CAPS.bytes;
    let prompt = shows(&rt, "ask-prompt").unwrap_or_default();
    assert!(prompt.len() <= cap && prompt.ends_with('…'), "the prompt keeps its start: {} bytes", prompt.len());
    let label = shows(&rt, "ask-option-0-label").unwrap_or_default();
    assert!(label.chars().count() <= LINE_MAX && label.ends_with('…'), "a label is one capped line: {} chars", label.chars().count());
    let description = shows(&rt, "ask-option-0-description").unwrap_or_default();
    assert!(description.len() <= cap && description.ends_with('…'), "{} bytes", description.len());
    for key in ["ask-box", "ask-options", "ask-option-0", "ask-option-2"] {
        let named = name(&rt, key).unwrap_or_default();
        assert!(named.chars().count() <= LINE_MAX, "{key} is named by {} chars", named.chars().count());
    }
    let said = a11y(&rt, "ask-option-0").unwrap_or_default().to_string();
    assert!(said.len() < cap, "what a reader hears of a row is capped too: {} bytes", said.len());
}

#[test]
fn chat_dock_question_builds_at_most_the_most_options_and_says_the_rest_are_dropped() {
    let many: Vec<Choice> = (0..OPTIONS_MAX + 40).map(|i| Choice::new(format!("Option {i}"))).collect();
    let mut rt = mount_with(demo(both()[0], vec![Question::new("Which?", many).custom()]));
    assert!(has(&rt, &format!("ask-option-{}", OPTIONS_MAX - 1)), "the last that is kept");
    assert!(!has(&rt, &format!("ask-option-{OPTIONS_MAX}")), "the ones past it are not built");
    press(&mut rt, Key::End);
    assert!(lit(&rt, "ask-custom-cursor"), "the custom row follows the last kept option");
}

#[test]
fn chat_dock_question_a_printable_key_on_the_custom_row_starts_typing_in_its_field() {
    for t in both() {
        let mut rt = mount(t);
        press(&mut rt, Key::End);
        assert!(lit(&rt, "ask-custom-cursor"));
        press(&mut rt, Key::Text("h".into()));
        assert_eq!(rt.state.answers.draft(0).text, "h", "the key is not lost");
        assert!(inside(&rt, "ask-custom-field", "input").focused, "the field holds the caret");
        assert!(rt.state.answers.custom_on(0) && rt.state.answers.picked(0).is_empty());
        press(&mut rt, Key::Text("i".into()));
        assert_eq!(rt.state.answers.draft(0).text, "hi", "the field types now");
        assert!(states(&rt, "ask-custom").contains("checked"), "{}", states(&rt, "ask-custom"));
        assert!(rt.state.log.is_empty());
    }
}

#[test]
fn chat_dock_question_in_the_field_digits_type_enter_goes_on_and_escape_leaves() {
    let mut rt = mount(both()[0]);
    press(&mut rt, Key::End);
    press(&mut rt, Key::Text("x".into()));
    digit(&mut rt, "1");
    assert_eq!(rt.state.answers.draft(0).text, "x1", "a digit types in the field and picks nothing");
    assert!(rt.state.answers.picked(0).is_empty());
    press(&mut rt, Key::Escape);
    assert!(rt.state.log.is_empty(), "Escape in the field only leaves it");
    assert!(focused(&rt, "ask-options") && !inside(&rt, "ask-custom-field", "input").focused);
    assert!(lit(&rt, "ask-custom-cursor"));
    press(&mut rt, Key::Escape);
    assert_eq!(rt.state.log, ["dismiss"], "and Escape again dismisses");
    press(&mut rt, Key::Enter);
    assert_eq!(rt.state.answers.at(), 1, "Enter on the custom row with text goes on");
}

#[test]
fn chat_dock_question_enter_in_the_field_goes_on_and_shift_enter_breaks_the_line() {
    let mut rt = mount(both()[0]);
    press(&mut rt, Key::End);
    press(&mut rt, Key::Text("a".into()));
    press_with(&mut rt, Key::Enter, Mods { shift: true, ..Mods::default() });
    press(&mut rt, Key::Text("b".into()));
    assert_eq!(rt.state.answers.draft(0).text, "a\nb");
    assert_eq!(rt.state.answers.at(), 0);
    press(&mut rt, Key::Enter);
    assert_eq!(rt.state.answers.at(), 1, "Enter goes on with what is typed");
    assert_eq!(rt.state.answers.texts(&rt.state.questions)[0], "a\nb");
}

#[test]
fn chat_dock_question_up_at_the_start_of_the_field_goes_back_to_the_option_above() {
    let mut rt = mount(both()[0]);
    press(&mut rt, Key::End);
    press(&mut rt, Key::Text("a".into()));
    press(&mut rt, Key::Up);
    assert!(inside(&rt, "ask-custom-field", "input").focused, "the caret is after the text, not at its start: Up stays in the field");
    press(&mut rt, Key::Home);
    press(&mut rt, Key::Up);
    assert!(focused(&rt, "ask-options"), "from the start it leaves");
    assert!(lit(&rt, "ask-option-2-cursor"));
}

#[test]
fn chat_dock_question_the_enter_of_an_input_method_composition_never_acts() {
    let mut rt = mount(both()[0]);
    press(&mut rt, Key::End);
    press(&mut rt, Key::Text("a".into()));
    rt.ime(Ime::Preedit("か".into(), Some((0, 3)), Vec::new()));
    settle(&mut rt);
    press(&mut rt, Key::Enter);
    assert_eq!(rt.state.answers.at(), 0, "the composition's Enter commits, it does not go on");
    rt.ime(Ime::Commit("か".into()));
    settle(&mut rt);
    assert_eq!(rt.state.answers.draft(0).text, "aか");
    press(&mut rt, Key::Enter);
    assert_eq!(rt.state.answers.at(), 1);
}

#[test]
fn chat_dock_question_a_single_choice_drops_its_pick_for_typed_text_and_back() {
    let mut rt = mount(both()[0]);
    digit(&mut rt, "2");
    press(&mut rt, Key::End);
    press(&mut rt, Key::Text("z".into()));
    assert!(rt.state.answers.picked(0).is_empty());
    assert!(!lit(&rt, "ask-option-1-wash") && lit(&rt, "ask-custom-wash"));
    press(&mut rt, Key::Escape);
    digit(&mut rt, "1");
    assert!(!lit(&rt, "ask-custom-wash") && lit(&rt, "ask-option-0-wash"));
    assert_eq!(rt.state.answers.draft(0).text, "z", "the text is kept for later");
}

#[test]
fn chat_dock_question_a_press_on_the_chip_toggles_the_custom_answer_of_many() {
    let mut rt = mount(both()[0]);
    go_to(&mut rt, 1);
    click(&mut rt, "ask-custom-mark");
    assert!(rt.state.answers.custom_on(1));
    assert!(inside(&rt, "ask-custom-field", "input").focused);
    click(&mut rt, "ask-custom-mark");
    assert!(!rt.state.answers.custom_on(1), "pressed again it turns off");
}

#[test]
fn chat_dock_question_a_press_in_the_field_focuses_it_and_chooses_nothing_until_typed() {
    let mut rt = mount(both()[0]);
    click(&mut rt, "ask-custom-field");
    assert!(inside(&rt, "ask-custom-field", "input").focused);
    assert!(!rt.state.answers.custom_on(0), "an empty field is not an answer");
    assert!(lit(&rt, "ask-custom-cursor"), "but the highlight is on its row");
}

#[test]
fn chat_dock_question_mirrors_its_footer_under_right_to_left() {
    for t in both() {
        let mut ltr = mount_with(demo(t, two()));
        go_to(&mut ltr, 1);
        let mut rtl = mount_with(Demo { rtl: true, ..demo(t, two()) });
        go_to(&mut rtl, 1);
        let x = |rt: &Runtime<Demo>, key: &str| info(rt, key).rect[0];
        assert!(x(&ltr, "ask-dismiss") < x(&ltr, "ask-back") && x(&ltr, "ask-back") < x(&ltr, "ask-submit"));
        assert!(x(&rtl, "ask-dismiss") > x(&rtl, "ask-back") && x(&rtl, "ask-back") > x(&rtl, "ask-submit"));
    }
}

#[test]
fn chat_dock_question_without_an_answers_accessor_nothing_presses() {
    let t = both()[0];
    let mut rt = mount_with(Demo { wired: false, ..demo(t, two()) });
    click(&mut rt, "ask-option-1");
    click(&mut rt, "ask-dismiss");
    assert!(rt.state.answers.picked(0).is_empty() && rt.state.log.is_empty());
    assert!(states(&rt, "ask-next").contains("disabled"));
    assert!(has(&rt, "ask-option-1"), "it is still drawn");
}

#[test]
fn chat_dock_question_under_reduce_motion_the_face_rests_at_once() {
    let frames = |reduced: bool| {
        let t = both()[0];
        let state = demo(t, two());
        let mut rt = Runtime::new(state, view, WIN, Env::new(t.dark(), 2.0));
        rt.set_system_reduced_motion(reduced);
        (0..600).position(|_| !rt.frame(1.0 / 60.0)).expect("it comes to rest")
    };
    let (moving, reduced) = (frames(false), frames(true));
    assert!(reduced <= moving, "{reduced} against {moving}");
    assert!(reduced <= 2, "it rests within a frame or two: {reduced}");
}
