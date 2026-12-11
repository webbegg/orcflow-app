//! The session view and what it shows (S5, T7): the transcript from the recorded messages, the
//! sessions in memory (requests, resumed runs, `flows.json` changes, a Retry's replacement), and
//! the view's actions.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::PathBuf;

use rune::{Key, Mods, Runtime};
use serde_json::{Value, json};
use sleipnir_devflow::client::{Event, PermissionReply};
use sleipnir_devflow::config::Role;
use sleipnir_devflow::session::control::run_end;
use sleipnir_devflow::session::hub::Action;
use sleipnir_devflow::session::saved::{FlowRecord, Saved, SessionRecord, TicketRecord, TicketState};
use sleipnir_devflow::session::transcript::{self, Entry, Part, ToolStatus, Turn};
use sleipnir_devflow::session::{Change, Ended, Request, RunState, SessionUi, Sessions, Snapshot, Wait, scenes};
use sleipnir_devflow::{DEF, STATE};
use sleipnir_shell::App;
use sleipnir_shell::testing::{click, has_text, runtime_for, shown, type_text};

fn fixture_messages(scenario: &str) -> Vec<Value> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("tests/fixtures/opencode/{scenario}.messages.json"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// A turn as `(tools as name:status, reply, end)`.
type TurnRow = (Vec<String>, String, Option<Ended>);

fn turns(entries: &[Entry]) -> (Vec<String>, Vec<TurnRow>) {
    let mut users = Vec::new();
    let mut turns = Vec::new();
    for entry in entries {
        match entry {
            Entry::User(text) => users.push(text.clone()),
            Entry::Turn(turn) => {
                let tools = turn.tools().map(|t| format!("{}:{:?}", t.name, t.status)).collect();
                turns.push((tools, turn.reply(), turn.end.clone()));
            }
        }
    }
    (users, turns)
}

#[test]
fn devflow_sessions_transcript_from_the_fixtures() {
    let ok = Some(Ended::Succeeded);
    for (scenario, prompt, tools, reply_has, end) in [
        ("tool", "Read README.md and tell me its first line.", vec!["read:Completed"], "# demo", ok.clone()),
        ("permission", "Append a line 'hello' to README.md.", vec!["shell:Completed", "shell:Completed"], "hello", ok.clone()),
        ("form", "Use the question tool", vec!["question:Completed"], "green", ok.clone()),
        ("failed", "Say hi.", vec![], "", Some(Ended::Failed("Model unavailable: claude-agent/devflow-no-such-model".into()))),
        ("interrupt", "", vec![], "", Some(Ended::Interrupted)),
    ] {
        let (users, got) = turns(&transcript::build(&fixture_messages(scenario)));
        assert_eq!(users.len(), 1, "{scenario}: one prompt");
        assert!(users[0].starts_with(prompt), "{scenario}: {users:?}");
        assert_eq!(got.len(), 1, "{scenario}: one turn: {got:?}");
        let (got_tools, reply, got_end) = &got[0];
        assert_eq!(got_tools, &tools, "{scenario}");
        assert!(reply.contains(reply_has), "{scenario}: {reply}");
        assert_eq!(got_end, &end, "{scenario}");
    }
}

#[test]
fn devflow_sessions_transcript_takes_either_order_and_keeps_tool_subjects() {
    let mut messages = fixture_messages("tool");
    let newest_first = transcript::build(&messages);
    messages.reverse();
    assert_eq!(transcript::build(&messages), newest_first, "oldest first gives the same transcript");
    let Entry::Turn(turn) = &newest_first[1] else { panic!("a turn") };
    let tool = turn.tools().next().unwrap();
    assert_eq!((tool.subject.as_str(), tool.status), ("<repo>/README.md", ToolStatus::Completed));
    assert!(tool.output.contains("1: # demo"));
    assert_eq!(turn.model.as_deref(), Some("claude-agent/sonnet"));
}

#[test]
fn devflow_sessions_run_end_from_the_fixture_messages() {
    for (scenario, want) in [
        ("tool", Ended::Succeeded),
        ("failed", Ended::Failed("Model unavailable: claude-agent/devflow-no-such-model".into())),
        ("interrupt", Ended::Interrupted),
    ] {
        // Newest first, as a resync reads them: the first `idle` is the last run's end.
        let got = fixture_messages(scenario).iter().find_map(run_end);
        assert_eq!(got, Some(want), "{scenario}");
    }
}

fn ev(kind: &str, data: Value) -> Event {
    Event { kind: kind.into(), data }
}

fn sessions_with(id: &str, ticket: Option<&str>, state: &str) -> Sessions {
    let mut sessions = Sessions::default();
    let flow = FlowRecord {
        project: "/p".into(),
        slug: "export-csv".into(),
        tickets: vec![TicketRecord { id: "t01".into(), state: TicketState::Running, reason: None }],
        sessions: vec![SessionRecord {
            id: id.into(),
            role: Role::Implementer,
            dir: "/p".into(),
            ticket: ticket.map(Into::into),
            state: state.into(),
        }],
        ..FlowRecord::default()
    };
    sessions.restore(Saved { format: 1, flows: vec![flow] });
    sessions
}

#[test]
fn devflow_sessions_hub_permission_requests_come_and_go() {
    let mut sessions = sessions_with("s1", Some("t01"), "idle");
    sessions.apply(&ev("session.execution.started", json!({ "sessionID": "s1" })));
    sessions.apply(&ev("session.created", json!({ "sessionID": "c1", "parentID": "s1" })));
    let asked = json!({ "id": "p1", "sessionID": "c1", "action": "shell", "resources": ["ls"], "save": ["ls *"] });
    let changes = sessions.apply(&ev("permission.asked", asked));
    let ui = &sessions.list["s1"];
    assert_eq!(ui.state, RunState::WaitingUser(Wait::Approval), "a sub-session's request waits on the root");
    assert_eq!(ui.requests.len(), 1);
    assert_eq!(ui.requests[0].session, "c1", "the reply goes to the session that asked");
    assert!(changes.contains(&Change::State { session: "s1".into(), old: RunState::Working }));
    assert!(changes.contains(&Change::Saved), "the new state is saved");
    assert_eq!(sessions.saved.flows[0].sessions[0].state, "waitingApproval");
    sessions.apply(&ev("permission.replied", json!({ "sessionID": "c1", "requestID": "p1", "reply": "once" })));
    assert!(sessions.list["s1"].requests.is_empty());
    assert_eq!(sessions.list["s1"].state, RunState::Working);
}

#[test]
fn devflow_sessions_hub_a_resumed_run_changes_nothing_and_a_steered_one_runs() {
    let mut sessions = sessions_with("s1", Some("t01"), "working");
    assert_eq!(sessions.list["s1"].state, RunState::Interrupted, "restored busy: interrupted");
    assert_eq!(sessions.saved.flows[0].tickets[0].state, TicketState::Failed);
    let started = ev("session.execution.started", json!({ "sessionID": "s1" }));
    assert_eq!(sessions.apply(&started), [Change::Resumed { session: "s1".into() }]);
    assert_eq!(sessions.list["s1"].state, RunState::Interrupted, "no state changed");
    sessions.resumes.prompted("s1");
    let changes = sessions.apply(&started);
    assert!(changes.contains(&Change::Saved), "{changes:?}");
    assert_eq!(sessions.list["s1"].state, RunState::Working);
    assert_eq!(sessions.saved.flows[0].tickets[0].state, TicketState::Running, "the ticket runs again");
}

#[test]
fn devflow_sessions_hub_a_retry_replacement_takes_the_old_place() {
    let mut sessions = sessions_with("s1", None, "failed");
    sessions.open = Some("s1".into());
    sessions.replace("s1", "s9");
    assert!(!sessions.list.contains_key("s1"));
    assert_eq!(sessions.open.as_deref(), Some("s9"));
    assert_eq!(sessions.saved.flows[0].sessions[0].id, "s9");
    assert!(sessions.tracker.state("s9").is_some(), "tracked");
}

/// B3: the retry worker replaces the old id before it prompts the new session, so the new run's
/// events find it; that run is the user's, so the failed ticket runs again, and its end shows.
#[test]
fn devflow_sessions_hub_retry_replacement_then_the_new_runs_events() {
    let mut sessions = sessions_with("s1", Some("t01"), "failed");
    sessions.saved.flows[0].tickets[0].state = TicketState::Failed;
    sessions.replace("s1", "s9");
    let changes = sessions.apply(&ev("session.execution.started", json!({ "sessionID": "s9" })));
    assert!(changes.contains(&Change::Saved), "{changes:?}");
    assert_eq!(sessions.saved.flows[0].tickets[0].state, TicketState::Running);
    assert_eq!(sessions.list["s9"].state, RunState::Working);
    sessions.apply(&ev("session.execution.failed", json!({ "sessionID": "s9", "error": { "message": "overloaded" } })));
    assert!(matches!(sessions.list["s9"].state, RunState::Failed(_)), "{:?}", sessions.list["s9"].state);
}

/// B2: a run the server resumes on a restored session changes no state, whatever it does before
/// the interrupt lands.
#[test]
fn devflow_sessions_hub_a_resumed_run_changes_no_state() {
    let mut sessions = sessions_with("s1", Some("t01"), "working");
    assert_eq!(sessions.apply(&ev("session.execution.started", json!({ "sessionID": "s1" }))), [Change::Resumed { session: "s1".into() }]);
    let asked = json!({ "id": "p1", "sessionID": "s1", "action": "shell", "resources": ["ls"], "save": ["ls *"] });
    assert_eq!(sessions.apply(&ev("permission.asked", asked)), []);
    assert_eq!(sessions.apply(&ev("session.execution.succeeded", json!({ "sessionID": "s1" }))), []);
    assert_eq!(sessions.list["s1"].state, RunState::Interrupted);
    assert!(sessions.list["s1"].requests.is_empty(), "no dock for a resumed run");
    assert_eq!(sessions.saved.flows[0].sessions[0].state, "interrupted");
    assert_eq!(sessions.saved.flows[0].tickets[0].state, TicketState::Failed);
}

/// B1: a resync keeps a restored session Interrupted: a run the server resumed is interrupted
/// again, and an older `idle` end does not undo the restore.
#[test]
fn devflow_sessions_hub_resync_keeps_the_shutdown_rule() {
    for (name, snapshot, resumed) in [
        ("resumed", Snapshot { running: true, ..Snapshot::default() }, true),
        ("ended", Snapshot { ended: Some(Ended::Succeeded), ..Snapshot::default() }, false),
    ] {
        let mut sessions = sessions_with("s1", Some("t01"), "working");
        let changes = sessions.resynced(vec![("s1".into(), snapshot)]);
        assert_eq!(changes.contains(&Change::Resumed { session: "s1".into() }), resumed, "{name}: {changes:?}");
        assert_eq!(sessions.list["s1"].state, RunState::Interrupted, "{name}");
        assert_eq!(sessions.saved.flows[0].sessions[0].state, "interrupted", "{name}");
        assert_eq!(sessions.saved.flows[0].tickets[0].state, TicketState::Failed, "{name}");
    }
}

/// B1: S4 restarted the server under a running app: the shutdown rule applies to what runs.
#[test]
fn devflow_sessions_hub_a_server_restart_applies_the_shutdown_rule() {
    let mut sessions = sessions_with("s1", Some("t01"), "idle");
    sessions.add(SessionUi::new("s2", Role::Research, "research"));
    sessions.resumes.prompted("s1");
    sessions.apply(&ev("session.execution.started", json!({ "sessionID": "s1" })));
    assert_eq!(sessions.list["s1"].state, RunState::Working);
    assert_eq!(sessions.server_restarted(), ["s1".to_owned()], "only the busy one");
    assert_eq!(sessions.list["s1"].state, RunState::Interrupted);
    assert_eq!(sessions.list["s2"].state, RunState::Idle);
    let flow = &sessions.saved.flows[0];
    assert_eq!((flow.sessions[0].state.as_str(), flow.tickets[0].state), ("interrupted", TicketState::Failed));
    assert_eq!(sessions.apply(&ev("session.execution.started", json!({ "sessionID": "s1" }))), [Change::Resumed { session: "s1".into() }]);
}

#[test]
fn devflow_sessions_hub_transcript_refetch_on_ends() {
    let mut sessions = Sessions::default();
    sessions.add(SessionUi::new("s1", Role::Research, "research"));
    sessions.apply(&ev("session.execution.started", json!({ "sessionID": "s1" })));
    let changes = sessions.apply(&ev("session.execution.succeeded", json!({ "sessionID": "s1" })));
    assert!(changes.contains(&Change::Messages { session: "s1".into() }), "{changes:?}");
    assert!(sessions.apply(&ev("session.text.delta", json!({ "sessionID": "s1" }))).is_empty());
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

fn actions(rt: &Runtime<App>) -> Vec<Action> {
    rt.state.kernel.slots.get(&STATE).sessions.actions.clone()
}

#[test]
fn devflow_sessions_view_shows_the_transcript() {
    let rt = scene(scenes::done);
    for key in ["devflow-session-head", "devflow-session-timeline", "devflow-session-composer", "devflow-session-timeline-0-row"] {
        assert!(shown(&rt, key), "{key}");
    }
    assert!(has_text(&rt, "Read README.md and tell me its first line."));
    assert!(has_text(&rt, "Idle"));
    assert!(!shown(&rt, "devflow-session-retry"), "nothing to retry");
}

/// How many times the `done` scene's prompt and turn repeat in a long session.
const LONG_REPEATS: usize = 300;
/// The rows the session's view holds, mounted margin included: 42 today, with a little room so a
/// change in a row's height doesn't fail it, and not so much that building twice as many would
/// pass.
const BUILT_AT_MOST: usize = 50;

/// The `done` scene's session, its prompt and turn repeated [`LONG_REPEATS`] times.
fn long_session(s: &mut App) {
    scenes::done(s);
    if let Some(ui) = s.kernel.slots.get_mut(&STATE).sessions.shown_mut() {
        let once = ui.transcript.clone();
        ui.transcript = (0..LONG_REPEATS).flat_map(|_| once.iter().cloned()).collect();
    }
}

fn row_built(rt: &Runtime<App>, i: usize) -> bool {
    rt.elements().iter().any(|e| e.key.as_deref().is_some_and(|k| k.starts_with(&format!("devflow-session-timeline-{i}-")) && k.ends_with("row")))
}

#[test]
fn devflow_sessions_view_builds_only_the_rows_near_the_end_of_a_long_session() {
    let rt = scene(long_session);
    let last = 2 * LONG_REPEATS - 1;
    assert!(row_built(&rt, last), "the last turn shows");
    assert!(!row_built(&rt, 0), "the first prompt is not built");
    let built =
        rt.elements().iter().filter(|e| e.key.as_deref().is_some_and(|k| k.starts_with("devflow-session-timeline-") && k.ends_with("row"))).count();
    assert!(built < BUILT_AT_MOST, "{built} rows built of {}", 2 * LONG_REPEATS);
    assert!(has_text(&rt, "Idle"));
}

fn rows_built(rt: &Runtime<App>) -> usize {
    rt.elements().iter().filter(|e| e.key.as_deref().is_some_and(|k| k.starts_with("devflow-session-timeline-") && k.ends_with("row"))).count()
}

#[test]
fn devflow_sessions_view_a_long_session_that_grows_builds_its_new_end_only() {
    let mut rt = scene(long_session);
    let next = 2 * LONG_REPEATS;
    rt.update(|s, _| {
        let ui = s.kernel.slots.get_mut(&STATE).sessions.shown_mut().unwrap();
        ui.transcript.push(Entry::User("one more".into()));
        ui.transcript.push(Entry::Turn(Turn { parts: vec![Part::Text("Streaming".into())], ..Turn::default() }));
    });
    settle(&mut rt);
    assert!(row_built(&rt, next) && row_built(&rt, next + 1), "the new prompt and turn show");
    assert!(!row_built(&rt, 0), "the first prompt is still not built");
    assert!(rows_built(&rt) < BUILT_AT_MOST, "{} rows built", rows_built(&rt));

    rt.update(|s, _| {
        let ui = s.kernel.slots.get_mut(&STATE).sessions.shown_mut().unwrap();
        if let Some(Entry::Turn(turn)) = ui.transcript.last_mut() {
            turn.parts.push(Part::Text("and its second paragraph".into()));
        }
    });
    settle(&mut rt);
    assert!(shown(&rt, &format!("devflow-session-timeline-{}-reply-row", next + 1)));
    assert!(has_text(&rt, "and its second paragraph"), "the streamed text shows");
    assert!(!row_built(&rt, 0) && rows_built(&rt) < BUILT_AT_MOST, "{} rows built", rows_built(&rt));
}

#[test]
fn devflow_sessions_transcript_blank_reasoning_is_no_thoughts() {
    let turn = Turn { parts: vec![Part::Reasoning(" ".into()), Part::Reasoning(String::new()), Part::Text("hi".into())], ..Turn::default() };
    assert_eq!((turn.thoughts(), turn.has_thoughts(), turn.has_reply()), (String::new(), false, true));
    let thinking = Turn { parts: vec![Part::Reasoning("a".into()), Part::Reasoning(" ".into()), Part::Reasoning("b".into())], ..Turn::default() };
    assert_eq!((thinking.thoughts(), thinking.has_thoughts(), thinking.has_reply()), ("a\n\nb".to_owned(), true, false));
}

#[test]
fn devflow_sessions_view_composer_steers_the_open_session() {
    let mut rt = scene(scenes::done);
    click(&mut rt, "devflow-session-composer-text");
    for ch in "use v2".chars() {
        type_text(&mut rt, &ch.to_string());
    }
    sleipnir_shell::testing::press(&mut rt, Key::Enter, Mods::default());
    assert_eq!(actions(&rt), [Action::Steer { session: "scene".into(), text: "use v2".into() }]);
}

#[test]
fn devflow_sessions_view_permission_dock_answers_once() {
    let mut rt = scene(scenes::permission);
    assert!(shown(&rt, "devflow-session-permission"));
    assert!(!shown(&rt, "devflow-session-composer"), "the dock takes the composer's place");
    click(&mut rt, "devflow-session-permission-once");
    click(&mut rt, "devflow-session-permission-once");
    let got = actions(&rt);
    assert_eq!(got.len(), 1, "a second press answers nothing: {got:?}");
    let Action::Reply { request, reply } = &got[0] else { panic!("{got:?}") };
    assert_eq!(*reply, PermissionReply::Once);
    assert_eq!(
        request,
        &Request {
            session: "<session-3>".into(),
            id: "<permission-1>".into(),
            action: "shell".into(),
            resources: vec!["tail -c 50 README.md".into(), "od -c".into(), "tail -3".into()],
            save: vec!["tail *".into(), "od *".into(), "tail *".into()]
        }
    );
}

#[test]
fn devflow_sessions_view_failed_offers_retry() {
    let mut rt = scene(scenes::failed);
    assert!(has_text(&rt, "Failed: Model unavailable: claude-agent/devflow-no-such-model"));
    click(&mut rt, "devflow-session-retry");
    assert_eq!(actions(&rt), [Action::Retry { session: "scene".into() }]);
}
