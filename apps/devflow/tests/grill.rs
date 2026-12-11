//! The grill UI (S8, D22, T10): a server's forms in sleipnir-chat's `QuestionDock` on the session
//! view. The form-to-dock mapping and the reply (`session::form`), the rounds in the hub, the
//! dock on the view, and the calls to the server (fake).

#![allow(clippy::unwrap_used, clippy::expect_used)]

#[path = "support/fake_api.rs"]
mod fake_api;

use fake_api::FakeApi;
use rune::Runtime;
use serde_json::{Value, json};
use sleipnir_chat::dock::question::keys::{self, Action as Key};
use sleipnir_devflow::client::{Error, Event};
use sleipnir_devflow::config::Role;
use sleipnir_devflow::session::control;
use sleipnir_devflow::session::form::{Form, Invalid, Round, refusal};
use sleipnir_devflow::session::hub::Action;
use sleipnir_devflow::session::{RunState, SessionUi, Sessions, Snapshot, Wait, scenes};
use sleipnir_devflow::{DEF, STATE};
use sleipnir_shell::App;
use sleipnir_shell::testing::{click, has_text, runtime_for, shown, type_text};

const RECORDED: &str = include_str!("fixtures/opencode/form.jsonl");

/// The recorded events of the `form` scenario.
fn recorded() -> Vec<Event> {
    RECORDED
        .lines()
        .map(|l| serde_json::from_str::<Value>(l).unwrap())
        .map(|v| Event { kind: v["type"].as_str().unwrap().to_owned(), data: v["data"].clone() })
        .collect()
}

fn form_of(title: &str, fields: Value) -> Form {
    Form::from_value(&json!({ "id": "f1", "sessionID": "s1", "title": title, "fields": fields })).unwrap()
}

fn round_of(fields: Value) -> Round {
    Round::new(&form_of("Questions", fields))
}

fn labels(round: &Round, q: usize) -> Vec<String> {
    round.questions[q].options.iter().map(|o| o.label.clone()).collect()
}

fn descriptions(round: &Round, q: usize) -> Vec<Option<String>> {
    round.questions[q].options.iter().map(|o| o.description.clone()).collect()
}

fn pick(round: &mut Round, row: usize) {
    round.answers.apply(&round.questions, Key::Pick(row));
}

/// Types `text` in question `q`'s custom row, as the field's edit and change do.
fn type_in(round: &mut Round, q: usize, text: &str) {
    round.answers.draft_mut(q).insert(text);
    round.answers.typed(&round.questions, q);
}

fn options(values: &[&str]) -> Value {
    Value::Array(values.iter().map(|v| json!({ "value": v, "label": v.to_uppercase(), "description": format!("about {v}") })).collect())
}

#[test]
fn devflow_grill_the_recorded_form_maps_to_the_dock_and_its_answer_is_the_reply() {
    let events = recorded();
    let created = events.iter().find(|e| e.kind == "form.created").unwrap();
    let replied = events.iter().find(|e| e.kind == "form.replied").unwrap();
    let mut round = Round::new(&Form::from_event(&created.data).unwrap());
    assert_eq!((round.id.as_str(), round.session.as_str()), ("<form-1>", "<session-4>"));
    assert_eq!(round.questions.len(), 1);
    let q = &round.questions[0];
    assert_eq!(q.prompt, "Color\nPick one:", "the field's title, then its description");
    assert_eq!(labels(&round, 0), ["red", "green"]);
    assert_eq!(descriptions(&round, 0), [Some("Pick red".into()), Some("Pick green".into())]);
    assert!(!q.many && keys::has_custom(q), "a single pick, and the typed row (custom: true)");
    assert!(q.optional, "the question tool's field has no `required`");
    pick(&mut round, 1);
    assert_eq!(round.reply().unwrap(), replied.data["answer"], "the recorded answer is the reply body");
    assert_eq!(round.reply().unwrap(), json!({ "q0": "green" }));
}

#[test]
fn devflow_grill_an_option_shows_its_label_and_replies_its_value_and_a_field_takes_the_forms_title() {
    let value_label = json!([{ "key": "db", "type": "string", "options": [
        { "value": "pg", "label": "Postgres" }, { "value": "lite", "label": "SQLite", "description": "A file" }] }]);
    let mut round = Round::new(&form_of("Pick a stack", value_label));
    assert_eq!(round.questions[0].prompt, "Pick a stack", "no title on the field: the form's");
    assert_eq!(labels(&round, 0), ["Postgres", "SQLite"], "shown by label");
    pick(&mut round, 1);
    assert_eq!(round.reply().unwrap(), json!({ "db": "lite" }), "replied by value");
    // The title, then the description; and with no title anywhere, the key.
    let round = Round::new(&form_of("", json!([{ "key": "name", "type": "string", "description": "Your name" }, { "key": "n", "type": "number" }])));
    assert_eq!(round.questions[0].prompt, "name\nYour name");
    assert_eq!(round.questions[1].prompt, "n");
    let field_title = Round::new(&form_of("Form", json!([{ "key": "k", "title": "Field", "type": "string" }])));
    assert_eq!(field_title.questions[0].prompt, "Field", "the field's title wins");
}

/// One row of the type table: the field, what the dock holds for it, then what the user did and
/// the reply that makes.
struct Case {
    name: &'static str,
    field: Value,
    labels: &'static [&'static str],
    many: bool,
    custom: bool,
    act: fn(&mut Round),
    reply: Value,
}

#[test]
fn devflow_grill_each_field_type_maps_to_the_dock() {
    let cases = [
        Case {
            name: "string with options and custom",
            field: json!({ "key": "k", "type": "string", "options": options(&["a", "b"]), "custom": true }),
            labels: &["A", "B"],
            many: false,
            custom: true,
            act: |r| pick(r, 1),
            reply: json!({ "k": "b" }),
        },
        Case {
            name: "string with options, typed instead",
            field: json!({ "key": "k", "type": "string", "options": options(&["a", "b"]), "custom": true }),
            labels: &["A", "B"],
            many: false,
            custom: true,
            act: |r| type_in(r, 0, " mine "),
            reply: json!({ "k": "mine" }),
        },
        Case {
            name: "string with options, no custom",
            field: json!({ "key": "k", "type": "string", "options": options(&["a", "b"]) }),
            labels: &["A", "B"],
            many: false,
            custom: false,
            act: |r| pick(r, 0),
            reply: json!({ "k": "a" }),
        },
        Case {
            name: "string without options",
            field: json!({ "key": "k", "type": "string" }),
            labels: &[],
            many: false,
            custom: true,
            act: |r| type_in(r, 0, "hello"),
            reply: json!({ "k": "hello" }),
        },
        Case {
            name: "multiselect with custom",
            field: json!({ "key": "k", "type": "multiselect", "options": options(&["a", "b", "c"]), "custom": true }),
            labels: &["A", "B", "C"],
            many: true,
            custom: true,
            act: |r| {
                pick(r, 2);
                pick(r, 0);
                type_in(r, 0, "x");
            },
            reply: json!({ "k": ["a", "c", "x"] }),
        },
        Case {
            name: "multiselect without custom",
            field: json!({ "key": "k", "type": "multiselect", "options": options(&["a", "b"]) }),
            labels: &["A", "B"],
            many: true,
            custom: false,
            act: |r| pick(r, 1),
            reply: json!({ "k": ["b"] }),
        },
        Case {
            name: "boolean, No",
            field: json!({ "key": "k", "type": "boolean" }),
            labels: &["Yes", "No"],
            many: false,
            custom: false,
            act: |r| pick(r, 1),
            reply: json!({ "k": false }),
        },
        Case {
            name: "boolean, Yes",
            field: json!({ "key": "k", "type": "boolean" }),
            labels: &["Yes", "No"],
            many: false,
            custom: false,
            act: |r| pick(r, 0),
            reply: json!({ "k": true }),
        },
        Case {
            name: "number",
            field: json!({ "key": "k", "type": "number", "minimum": 0, "maximum": 10 }),
            labels: &[],
            many: false,
            custom: true,
            act: |r| type_in(r, 0, " 2.5 "),
            reply: json!({ "k": 2.5 }),
        },
        Case {
            name: "integer",
            field: json!({ "key": "k", "type": "integer", "minimum": 1 }),
            labels: &[],
            many: false,
            custom: true,
            act: |r| type_in(r, 0, "7"),
            reply: json!({ "k": 7 }),
        },
        Case {
            name: "unanswered is left out",
            field: json!({ "key": "k", "type": "string", "options": options(&["a"]) }),
            labels: &["A"],
            many: false,
            custom: false,
            act: |_| {},
            reply: json!({}),
        },
    ];
    for case in cases {
        let mut round = round_of(json!([case.field]));
        assert_eq!(round.questions.len(), 1, "{}", case.name);
        assert_eq!(labels(&round, 0), case.labels, "{}", case.name);
        let q = &round.questions[0];
        assert_eq!((q.many, keys::has_custom(q)), (case.many, case.custom), "{}", case.name);
        (case.act)(&mut round);
        assert_eq!(round.reply().unwrap(), case.reply, "{}", case.name);
    }
}

#[test]
fn devflow_grill_a_default_tags_the_recommended_options_and_picks_nothing() {
    let fields = json!([
        { "key": "a", "type": "string", "options": options(&["x", "y"]), "default": "y" },
        { "key": "b", "type": "multiselect", "options": options(&["x", "y", "z"]), "default": ["x", "z"] },
        { "key": "c", "type": "boolean", "default": true },
        { "key": "d", "type": "string", "options": [{ "value": "v", "label": "V" }], "default": "v" },
        { "key": "e", "type": "number", "default": 5 },
        { "key": "f", "type": "string", "default": "hello" },
        { "key": "g", "type": "integer", "default": 3, "title": "Count" },
    ]);
    let round = round_of(fields);
    let has = |q: usize| descriptions(&round, q);
    assert_eq!(has(0), [Some("about x".into()), Some("Recommended \u{b7} about y".into())]);
    assert_eq!(has(1), [Some("Recommended \u{b7} about x".into()), Some("about y".into()), Some("Recommended \u{b7} about z".into())]);
    assert_eq!(has(2), [Some("Recommended".into()), None], "Yes, with nothing to say after the tag");
    assert_eq!(has(3), [Some("Recommended".into())]);
    let hints: Vec<Option<String>> = round.questions.iter().map(|q| q.hint.clone()).collect();
    assert_eq!(hints, [None, None, None, None, Some("Suggested: 5".into()), Some("Suggested: hello".into()), Some("Suggested: 3".into())]);
    for q in 0..round.questions.len() {
        assert!(round.answers.picked(q).is_empty() && !round.answers.custom_on(q), "question {q}: nothing is picked or filled in");
    }
    assert_eq!(round.answers.focus(), None, "no row highlighted");
    assert_eq!(round.reply().unwrap(), json!({}), "so the reply holds nothing");
}

#[test]
fn devflow_grill_hidden_fields_are_not_asked_and_left_out() {
    let round = round_of(json!([
        { "key": "token", "type": "string", "hidden": true, "default": "secret" },
        { "key": "name", "title": "Name", "type": "string", "required": true },
        { "key": "also", "type": "boolean", "hidden": true }
    ]));
    assert_eq!(round.questions.len(), 1);
    assert_eq!(round.questions[0].prompt, "Name");
    let mut round = round;
    type_in(&mut round, 0, "Ada");
    assert_eq!(round.reply().unwrap(), json!({ "name": "Ada" }), "the hidden keys are not in the reply");
    assert!(round_of(json!([{ "key": "t", "type": "string", "hidden": true }])).is_empty(), "nothing to ask");
}

#[test]
fn devflow_grill_external_and_when_fields_go_to_the_card_naming_the_field() {
    for (name, fields, field) in [
        (
            "external",
            json!([{ "key": "q0", "type": "string" }, { "key": "auth", "type": "external", "url": "https://x", "title": "Sign in" }]),
            "Sign in",
        ),
        ("external without a title", json!([{ "key": "auth", "type": "external", "url": "https://x" }]), "auth"),
        (
            "when",
            json!([{ "key": "a", "type": "boolean" }, { "key": "why", "type": "string", "when": [{ "key": "a", "op": "eq", "value": true }] }]),
            "why",
        ),
        ("an unknown type", json!([{ "key": "when", "type": "date" }]), "when"),
    ] {
        let round = round_of(fields);
        assert_eq!(round.card(), Some(field), "{name}");
        assert!(round.questions.is_empty(), "{name}: nothing for the dock");
    }
    let ok = round_of(json!([{ "key": "a", "type": "string", "when": [] }]));
    assert_eq!(ok.card(), None, "an empty `when` is no condition");
}

#[test]
fn devflow_grill_a_missing_required_answer_keeps_the_dock_open_and_an_optional_one_is_skipped() {
    let mut round = round_of(json!([
        { "key": "need", "type": "string", "options": options(&["a", "b"]), "required": true },
        { "key": "skip", "type": "string", "options": options(&["a"]) }
    ]));
    assert!(!round.questions[0].optional && round.questions[1].optional);
    assert!(!keys::can_submit(&round.answers, &round.questions), "required, nothing picked");
    round.answers.apply(&round.questions, Key::Next);
    assert_eq!(round.answers.at(), 0, "Next stays on it");
    pick(&mut round, 0);
    assert!(keys::can_submit(&round.answers, &round.questions));
    round.answers.apply(&round.questions, Key::Next);
    assert_eq!(round.answers.at(), 1);
    assert!(keys::can_submit(&round.answers, &round.questions), "optional: the dock can go on with no answer");
    assert_eq!(round.reply().unwrap(), json!({ "need": "a" }), "and its key is left out");
}

#[test]
fn devflow_grill_a_number_out_of_range_or_not_whole_is_refused_with_the_reason() {
    let round_with = |field: Value, text: &str| {
        let mut round = round_of(json!([{ "key": "x", "type": "string" }, field]));
        type_in(&mut round, 1, text);
        round.reply()
    };
    for (name, field, text, want) in [
        ("in range", json!({ "key": "n", "type": "number", "minimum": 1, "maximum": 5 }), "5", Ok(json!({ "n": 5 }))),
        ("below", json!({ "key": "n", "type": "number", "minimum": 1, "maximum": 5 }), "0", Err("Enter a number from 1 to 5")),
        ("above", json!({ "key": "n", "type": "number", "minimum": 1, "maximum": 5 }), "5.5", Err("Enter a number from 1 to 5")),
        ("only a minimum", json!({ "key": "n", "type": "integer", "minimum": 2 }), "1", Err("Enter a number of 2 or more")),
        ("only a maximum", json!({ "key": "n", "type": "number", "maximum": 2.5 }), "3", Err("Enter a number of 2.5 or less")),
        ("not a number", json!({ "key": "n", "type": "number" }), "abc", Err("Enter a number")),
        ("not finite", json!({ "key": "n", "type": "number" }), "inf", Err("Enter a number")),
        ("an integer, not whole", json!({ "key": "n", "type": "integer" }), "2.5", Err("Enter a whole number")),
        ("an integer, whole", json!({ "key": "n", "type": "integer" }), "3.0", Ok(json!({ "n": 3 }))),
        ("a number may be a fraction", json!({ "key": "n", "type": "number" }), "-0.25", Ok(json!({ "n": -0.25 }))),
    ] {
        let got = round_with(field, text);
        match want {
            Ok(body) => assert_eq!(got.unwrap(), body, "{name}"),
            Err(reason) => assert_eq!(got, Err(Invalid { index: 1, reason: reason.into() }), "{name}"),
        }
    }
}

#[test]
fn devflow_grill_a_refused_reply_opens_the_dock_on_the_question_its_key_names() {
    let fields = json!([
        { "key": "q0", "type": "string" }, { "key": "q1", "type": "string" }, { "key": "q10", "type": "string" }
    ]);
    for (message, at) in
        [("q10: expected an email", 2), ("field q1 is too long", 1), ("q1 and q10", 1), ("the form is wrong", 0), ("query failed", 0)]
    {
        let mut round = round_of(fields.clone());
        round.sent = true;
        round.refused(message);
        assert!(!round.sent, "{message}: the dock takes answers again");
        assert_eq!(round.answers.at(), at, "{message}");
        assert_eq!(round.questions[at].hint.as_deref(), Some(message), "{message}: the message is the hint");
    }
}

#[test]
fn devflow_grill_a_refusal_is_the_servers_message() {
    let status = |body: &str| Error::Status { status: 400, body: body.into() };
    assert_eq!(refusal(&status(r#"{"message":"q0 is required"}"#)), "q0 is required");
    assert_eq!(refusal(&status(r#"{"error":{"message":"q1 is wrong"}}"#)), "q1 is wrong");
    assert_eq!(refusal(&status("q2 is too short")), "q2 is too short");
    assert_eq!(refusal(&status("")), "opencode answered 400");
    assert_eq!(refusal(&status(r#"{"code":7}"#)), r#"opencode answered 400: {"code":7}"#);
    assert_eq!(refusal(&Error::Transport("refused".into())), "no answer from opencode: refused");
}

#[test]
fn devflow_grill_submit_sends_the_reply_body_and_dismiss_the_delete() {
    let api = FakeApi::new(&[("POST /api/session/s1/form/f1/reply", 200, json!(null)), ("DELETE /api/session/s1/form/f1", 200, json!(null))]);
    control::answer_form(&api.client, "s1", "f1", &json!({ "q0": "green", "n": 3, "on": true, "many": ["a", "b"] })).unwrap();
    control::dismiss_form(&api.client, "s1", "f1").unwrap();
    let writes = api.writes();
    assert_eq!(writes.iter().map(|w| w.route.as_str()).collect::<Vec<_>>(), ["POST /api/session/s1/form/f1/reply", "DELETE /api/session/s1/form/f1"]);
    assert_eq!(writes[0].body, json!({ "answer": { "q0": "green", "n": 3, "on": true, "many": ["a", "b"] } }));
    // A reply the server refuses comes back as its message.
    api.set("POST /api/session/s1/form/f1/reply", 400, json!({ "message": "q0 must be one of red, green" }));
    assert_eq!(control::answer_form(&api.client, "s1", "f1", &json!({ "q0": "blue" })), Err("q0 must be one of red, green".into()));
    api.set("DELETE /api/session/s1/form/f1", 404, json!("form not found"));
    assert_eq!(control::dismiss_form(&api.client, "s1", "f1"), Err("form not found".into()));
}

fn ui_with_forms() -> Sessions {
    let mut sessions = Sessions::default();
    sessions.add(SessionUi::new("<session-4>", Role::Planning, "planning"));
    sessions
}

#[test]
fn devflow_grill_an_answered_round_becomes_a_question_row_data() {
    let mut sessions = ui_with_forms();
    let events = recorded();
    for event in events.iter().take_while(|e| e.kind != "form.replied") {
        sessions.apply(event);
    }
    let ui = &sessions.list["<session-4>"];
    assert_eq!(ui.forms.len(), 1, "the form opened");
    assert_eq!(ui.state, RunState::WaitingUser(Wait::Answer));
    assert!(ui.answered.is_empty());
    sessions.apply(events.iter().find(|e| e.kind == "form.replied").unwrap());
    let ui = &sessions.list["<session-4>"];
    assert!(ui.forms.is_empty());
    assert_eq!(ui.answered.len(), 1);
    assert_eq!((ui.answered[0].texts.clone(), ui.answered[0].dismissed), (vec!["green".to_owned()], false));
    assert_eq!(ui.answered[0].questions[0].prompt, "Color\nPick one:");
    // The same form turned down: a dismissed row.
    let mut sessions = ui_with_forms();
    sessions.apply(events.iter().find(|e| e.kind == "form.created").unwrap());
    sessions.apply(&Event { kind: "form.cancelled".into(), data: json!({ "id": "<form-1>", "sessionID": "<session-4>" }) });
    let ui = &sessions.list["<session-4>"];
    assert!(ui.forms.is_empty() && ui.answered.len() == 1 && ui.answered[0].dismissed);
}

#[test]
fn devflow_grill_a_form_with_every_field_hidden_is_answered_empty_and_a_sub_sessions_goes_to_its_root() {
    let mut sessions = ui_with_forms();
    let hidden =
        json!({ "form": { "id": "f9", "sessionID": "<session-4>", "title": "T", "fields": [{ "key": "k", "type": "string", "hidden": true }] } });
    sessions.apply(&Event { kind: "form.created".into(), data: hidden });
    assert_eq!(sessions.actions, [Action::Answer { session: "<session-4>".into(), form: "f9".into(), answer: json!({}) }]);
    // The reply is on its way, and the server's word leaves no row (nothing was asked).
    sessions.apply(&Event { kind: "form.replied".into(), data: json!({ "id": "f9", "sessionID": "<session-4>", "answer": {} }) });
    assert!(sessions.list["<session-4>"].answered.is_empty());

    let mut sessions = ui_with_forms();
    sessions.apply(&Event { kind: "session.created".into(), data: json!({ "sessionID": "child", "parentID": "<session-4>" }) });
    let asked = json!({ "form": { "id": "f2", "sessionID": "child", "title": "T", "fields": [{ "key": "k", "type": "string" }] } });
    sessions.apply(&Event { kind: "form.created".into(), data: asked });
    let round = &sessions.list["<session-4>"].forms[0];
    assert_eq!((round.session.as_str(), round.id.as_str()), ("child", "f2"), "shown on the root, answered on the sub-session");
    sessions.form_refused("child", "f2", "k is wrong");
    assert_eq!(sessions.list["<session-4>"].forms[0].questions[0].hint.as_deref(), Some("k is wrong"));
}

#[test]
fn devflow_grill_a_resync_brings_back_the_open_forms_and_keeps_the_answers() {
    let mut sessions = ui_with_forms();
    let listed = json!({ "id": "f1", "sessionID": "<session-4>", "title": "T", "fields": [{ "key": "k", "type": "string", "options": options(&["a", "b"]) }] });
    let snapshot = || Snapshot { running: true, forms: vec![listed.clone()], ..Snapshot::default() };
    sessions.resynced(vec![("<session-4>".into(), snapshot())]);
    assert_eq!(sessions.list["<session-4>"].forms.len(), 1);
    let questions = form_questions(&sessions);
    sessions.list.get_mut("<session-4>").unwrap().forms[0].answers.apply(&questions, Key::Pick(1));
    sessions.resynced(vec![("<session-4>".into(), snapshot())]);
    assert_eq!(sessions.list["<session-4>"].forms[0].answers.picked(0), [1], "what the user picked stays");
    sessions.resynced(vec![("<session-4>".into(), Snapshot { running: true, ..Snapshot::default() })]);
    assert!(sessions.list["<session-4>"].forms.is_empty(), "a form the server no longer lists is gone");
}

fn form_questions(sessions: &Sessions) -> Vec<sleipnir_chat::dock::question::Question> {
    sessions.list["<session-4>"].forms[0].questions.clone()
}

// --- the view ---

const FRAME: f64 = 1.0 / 60.0;

fn settle(rt: &mut Runtime<App>) {
    for _ in 0..90 {
        rt.frame(FRAME);
    }
}

fn scene(f: fn(&mut App)) -> Runtime<App> {
    let mut rt = runtime_for(App::new(&DEF), true);
    rt.update(move |s, _| f(s));
    settle(&mut rt);
    rt
}

/// The question scene, with `fields` as its open form.
fn scene_with(fields: Value) -> Runtime<App> {
    let mut rt = scene(scenes::question);
    rt.update(move |s, _| {
        let sessions = &mut s.kernel.slots.get_mut(&STATE).sessions;
        let round = Round::new(&form_of("Questions", fields));
        sessions.list.get_mut("scene").unwrap().forms = vec![round];
    });
    settle(&mut rt);
    rt
}

/// The text the element keyed `key` shows.
fn text_of(rt: &Runtime<App>, key: &str) -> Option<String> {
    rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key) && !e.exiting).and_then(|e| e.text)
}

fn actions(rt: &Runtime<App>) -> Vec<Action> {
    rt.state.kernel.slots.get(&STATE).sessions.actions.clone()
}

#[test]
fn devflow_grill_the_scene_shows_the_dock_in_the_composers_place() {
    let rt = scene(scenes::question);
    for key in ["devflow-session-question", "devflow-session-question-prompt", "devflow-session-question-option-0", "devflow-session-question-submit"]
    {
        assert!(shown(&rt, key), "{key}");
    }
    assert!(!shown(&rt, "devflow-session-composer"), "the dock takes the composer's place");
    assert!(has_text(&rt, "Waiting on your answer"));
    assert_eq!(text_of(&rt, "devflow-session-question-prompt").as_deref(), Some("Color\nPick one:"));
    assert_eq!(text_of(&rt, "devflow-session-question-option-1-label").as_deref(), Some("green"));
}

#[test]
fn devflow_grill_the_view_submits_the_reply_once_and_dismiss_asks_the_server_to_drop_it() {
    let mut rt = scene(scenes::question);
    click(&mut rt, "devflow-session-question-option-1");
    click(&mut rt, "devflow-session-question-submit");
    click(&mut rt, "devflow-session-question-submit");
    assert_eq!(
        actions(&rt),
        [Action::Answer { session: "<session-4>".into(), form: "<form-1>".into(), answer: json!({ "q0": "green" }) }],
        "one reply, and a second press sends nothing"
    );
    let mut rt = scene(scenes::question);
    click(&mut rt, "devflow-session-question-dismiss");
    assert_eq!(actions(&rt), [Action::Dismiss { session: "<session-4>".into(), form: "<form-1>".into() }]);
}

#[test]
fn devflow_grill_the_view_keeps_the_dock_open_for_a_missing_answer_and_a_bad_number() {
    let mut rt = scene_with(json!([{ "key": "n", "type": "integer", "title": "Count", "minimum": 1, "maximum": 9, "required": true }]));
    click(&mut rt, "devflow-session-question-submit");
    assert!(actions(&rt).is_empty(), "a required answer is missing");
    click(&mut rt, "devflow-session-question-custom");
    type_text(&mut rt, "12");
    settle(&mut rt);
    click(&mut rt, "devflow-session-question-submit");
    settle(&mut rt);
    assert!(actions(&rt).is_empty(), "12 is over the maximum");
    assert_eq!(text_of(&rt, "devflow-session-question-hint").as_deref(), Some("Enter a number from 1 to 9"), "the reason is the hint");
    assert!(shown(&rt, "devflow-session-question-submit"), "the dock is still open");
    // Fix it: the reply goes out.
    click(&mut rt, "devflow-session-question-custom");
    for _ in 0..2 {
        sleipnir_shell::testing::press(&mut rt, rune::Key::Backspace, rune::Mods::default());
    }
    type_text(&mut rt, "4");
    settle(&mut rt);
    click(&mut rt, "devflow-session-question-submit");
    assert_eq!(actions(&rt), [Action::Answer { session: "s1".into(), form: "f1".into(), answer: json!({ "n": 4 }) }]);
}

#[test]
fn devflow_grill_an_optional_question_is_skipped_from_the_view() {
    let mut rt = scene_with(json!([{ "key": "n", "type": "string", "options": options(&["a"]) }]));
    click(&mut rt, "devflow-session-question-submit");
    assert_eq!(actions(&rt), [Action::Answer { session: "s1".into(), form: "f1".into(), answer: json!({}) }]);
}

#[test]
fn devflow_grill_a_stray_enter_answers_nothing_on_an_optional_question() {
    // The question tool's fields carry no `required`, so every one is optional.
    let mut rt = scene_with(json!([{ "key": "n", "type": "string", "options": options(&["a", "b"]) }]));
    sleipnir_shell::testing::press(&mut rt, rune::Key::Enter, rune::Mods::default());
    settle(&mut rt);
    assert!(actions(&rt).is_empty(), "no reply");
    assert!(shown(&rt, "devflow-session-question"), "the dock stays open");
}

#[test]
fn devflow_grill_a_refused_reply_reopens_the_dock_from_the_view() {
    let mut rt = scene_with(json!([{ "key": "a", "title": "First", "type": "string" }, { "key": "b", "title": "Second", "type": "string" }]));
    rt.update(|s, _| {
        let sessions = &mut s.kernel.slots.get_mut(&STATE).sessions;
        sessions.list.get_mut("scene").unwrap().forms[0].sent = true;
        sessions.form_refused("s1", "f1", "b: must be an email");
    });
    settle(&mut rt);
    assert_eq!(text_of(&rt, "devflow-session-question-hint").as_deref(), Some("b: must be an email"));
    assert_eq!(text_of(&rt, "devflow-session-question-prompt").as_deref(), Some("Second"), "on the question its key names");
}

#[test]
fn devflow_grill_a_form_the_dock_cannot_show_is_a_card_with_dismiss() {
    let mut rt = scene_with(json!([{ "key": "auth", "type": "external", "url": "https://x", "title": "Sign in" }]));
    assert!(!shown(&rt, "devflow-session-question"), "not in the dock");
    assert!(!shown(&rt, "devflow-session-composer"));
    assert_eq!(text_of(&rt, "devflow-session-card-title").as_deref(), Some("A question needs an answer the dock can't show"));
    assert_eq!(text_of(&rt, "devflow-session-card-field").as_deref(), Some("Field: Sign in"));
    click(&mut rt, "devflow-session-card-dismiss");
    click(&mut rt, "devflow-session-card-dismiss");
    assert_eq!(actions(&rt), [Action::Dismiss { session: "s1".into(), form: "f1".into() }], "once");
}

#[test]
fn devflow_grill_an_answered_round_is_a_question_row_in_the_timeline() {
    let mut rt = scene(scenes::question);
    rt.update(|s, _| {
        let sessions = &mut s.kernel.slots.get_mut(&STATE).sessions;
        let events = recorded();
        let ui = sessions.list.get_mut("scene").unwrap();
        let round = ui.forms.remove(0);
        ui.answered.push(round.answered(&events.iter().find(|e| e.kind == "form.replied").unwrap().data["answer"], ui.transcript.len()));
    });
    settle(&mut rt);
    assert!(!shown(&rt, "devflow-session-question"), "no form open");
    assert!(shown(&rt, "devflow-session-composer"), "the composer is back");
    assert!(shown(&rt, "devflow-session-timeline-form-0"), "the row is in the timeline");
    click(&mut rt, "devflow-session-timeline-form-0-trigger");
    settle(&mut rt);
    assert_eq!(text_of(&rt, "devflow-session-timeline-form-0-qa-0-a").as_deref(), Some("green"));
    assert!(has_text(&rt, "1 question answered"));
}
