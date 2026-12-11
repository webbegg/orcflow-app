//! Run state (S5, D20, T7): the [`Tracker`] over the recorded fixtures and over hand-written
//! events copied from opencode's schema, and a session's last steps.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::PathBuf;

use serde_json::{Value, json};
use sleipnir_devflow::client::Event;
use sleipnir_devflow::session::{RunState, StepStatus, Steps, Tracker, Wait};

fn fixture(scenario: &str) -> Vec<Event> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("tests/fixtures/opencode/{scenario}.jsonl"));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    text.lines()
        .map(|line| {
            let mut v: Value = serde_json::from_str(line).unwrap();
            Event { kind: v["type"].as_str().unwrap().to_owned(), data: v["data"].take() }
        })
        .collect()
}

fn ev(kind: &str, data: Value) -> Event {
    Event { kind: kind.to_owned(), data }
}

/// The root session of a scenario: the first `session.created`.
fn root(events: &[Event]) -> String {
    events.iter().find(|e| e.kind == "session.created").and_then(|e| e.data["sessionID"].as_str()).unwrap().to_owned()
}

/// Every state the root went through, in order, with no repeats.
fn states(events: &[Event]) -> Vec<RunState> {
    let root = root(events);
    let mut tracker = Tracker::new();
    tracker.track(&root);
    let mut out = vec![tracker.state(&root).unwrap()];
    for event in events {
        for (session, state) in tracker.apply(event) {
            assert_eq!(session, root, "only the root is tracked");
            out.push(state);
        }
    }
    out
}

fn last(events: &[Event]) -> RunState {
    states(events).pop().unwrap()
}

use RunState::{Idle, Interrupted, Working};

#[test]
fn devflow_sessions_state_tool_fixture() {
    assert_eq!(states(&fixture("tool")), [Idle, Working, Idle]);
}

#[test]
fn devflow_sessions_state_permission_fixture() {
    let s = states(&fixture("permission"));
    assert_eq!(s.first(), Some(&Idle));
    assert!(s.contains(&RunState::WaitingUser(Wait::Approval)), "{s:?}");
    assert_eq!(s.last(), Some(&Idle));
    // Each wait ends back in Working.
    for pair in s.windows(2) {
        if pair[0] == RunState::WaitingUser(Wait::Approval) {
            assert_eq!(pair[1], Working, "{s:?}");
        }
    }
}

#[test]
fn devflow_sessions_state_form_fixture() {
    let s = states(&fixture("form"));
    assert!(s.contains(&RunState::WaitingUser(Wait::Answer)), "{s:?}");
    assert_eq!(s.last(), Some(&Idle));
}

#[test]
fn devflow_sessions_state_interrupt_fixture() {
    assert_eq!(states(&fixture("interrupt")), [Idle, Working, Interrupted]);
}

#[test]
fn devflow_sessions_state_failed_fixture_or_schema_event() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/opencode/failed.jsonl");
    let events = if path.exists() {
        fixture("failed")
    } else {
        // `session.execution.failed` as `packages/schema/src/session-event.ts` defines it.
        vec![
            ev("session.created", json!({ "sessionID": "s1" })),
            ev("session.execution.started", json!({ "sessionID": "s1" })),
            ev("session.execution.failed", json!({ "sessionID": "s1", "error": { "type": "provider", "message": "model not found" } })),
        ]
    };
    let last = last(&events);
    assert!(matches!(&last, RunState::Failed(m) if !m.is_empty()), "{last:?}");
}

#[test]
fn devflow_sessions_state_subagent_fixture() {
    let events = fixture("subagent");
    let s = states(&events);
    // The parent's own run ends while its subagent works on.
    assert!(s.iter().any(|st| matches!(st, RunState::WaitingSubagents(n) if *n >= 1)), "{s:?}");
    // The subagent's shell request makes the root wait on the user.
    assert!(s.contains(&RunState::WaitingUser(Wait::Approval)), "{s:?}");
    // It reports back in a later run, and only then is the root Idle.
    assert_eq!(s.last(), Some(&Idle), "{s:?}");
    let first_idle_after_start = s.iter().skip(1).position(|st| *st == Idle).unwrap() + 1;
    assert_eq!(first_idle_after_start, s.len() - 1, "Idle only at the end: {s:?}");
}

#[test]
fn devflow_sessions_state_hand_written_table() {
    let s = |id: &str| json!({ "sessionID": id });
    let cases: Vec<(&str, Vec<Event>, RunState)> = vec![
        ("reasoning → Thinking", vec![ev("session.execution.started", s("r")), ev("session.reasoning.started", s("r"))], RunState::Thinking),
        (
            "text after reasoning → Working",
            vec![ev("session.execution.started", s("r")), ev("session.reasoning.delta", s("r")), ev("session.text.started", s("r"))],
            Working,
        ),
        (
            "tool after reasoning → Working",
            vec![
                ev("session.execution.started", s("r")),
                ev("session.reasoning.started", s("r")),
                ev("session.tool.input.started", json!({"sessionID": "r", "id": "t", "name": "read"})),
            ],
            Working,
        ),
        ("retry → Retrying", vec![ev("session.execution.started", s("r")), ev("session.retry.scheduled", s("r"))], RunState::Retrying),
        (
            "next step after retry → Working",
            vec![ev("session.execution.started", s("r")), ev("session.retry.scheduled", s("r")), ev("session.step.started", s("r"))],
            Working,
        ),
        (
            "form cancelled → Working",
            vec![
                ev("session.execution.started", s("r")),
                ev("form.created", json!({ "form": { "id": "f1", "sessionID": "r", "fields": [] } })),
                ev("form.cancelled", json!({ "id": "f1", "sessionID": "r" })),
            ],
            Working,
        ),
        (
            "shutdown is not an end",
            vec![ev("session.execution.started", s("r")), ev("session.execution.interrupted", json!({ "sessionID": "r", "reason": "shutdown" }))],
            Working,
        ),
        (
            "user interrupt",
            vec![ev("session.execution.started", s("r")), ev("session.execution.interrupted", json!({ "sessionID": "r", "reason": "user" }))],
            Interrupted,
        ),
        (
            "failed carries its message",
            vec![
                ev("session.execution.started", s("r")),
                ev("session.execution.failed", json!({ "sessionID": "r", "error": { "type": "x", "message": "boom" } })),
            ],
            RunState::Failed("boom".into()),
        ),
        ("an untracked session changes nothing", vec![ev("session.execution.started", s("other"))], Idle),
    ];
    for (name, events, want) in cases {
        let mut tracker = Tracker::new();
        tracker.track("r");
        for event in &events {
            tracker.apply(event);
        }
        assert_eq!(tracker.state("r").unwrap(), want, "{name}");
    }
}

/// A root `r` whose subagent job `j` (sub-session `c`) ends `status` after `r`'s run ended.
fn job_events(status: &str) -> Vec<Event> {
    let job = |status: &str| json!({ "info": { "kind": "subagent", "id": "j", "sessionID": "r", "childSessionID": "c", "status": status, "time": { "started": 1 } } });
    vec![
        ev("session.execution.started", json!({ "sessionID": "r" })),
        ev("session.created", json!({ "sessionID": "c", "parentID": "r" })),
        ev("experimental.job.updated", job("running")),
        ev("session.execution.succeeded", json!({ "sessionID": "r" })),
        ev("experimental.job.updated", job(status)),
    ]
}

#[test]
fn devflow_sessions_state_subagent_jobs_table() {
    for (status, after_end, after_report) in
        [("completed", RunState::WaitingSubagents(0), Some(Idle)), ("error", RunState::WaitingSubagents(0), Some(Idle)), ("cancelled", Idle, None)]
    {
        let mut tracker = Tracker::new();
        tracker.track("r");
        let events = job_events(status);
        for (i, event) in events.iter().enumerate() {
            tracker.apply(event);
            if i == 3 {
                assert_eq!(tracker.state("r").unwrap(), RunState::WaitingSubagents(1), "{status}: the parent waits on its job");
            }
        }
        assert_eq!(tracker.state("r").unwrap(), after_end, "{status}: after the job ends");
        if let Some(want) = after_report {
            tracker.apply(&ev("session.execution.started", json!({ "sessionID": "r" })));
            assert_eq!(tracker.state("r").unwrap(), Working, "{status}: the report-back run");
            tracker.apply(&ev("session.execution.succeeded", json!({ "sessionID": "r" })));
            assert_eq!(tracker.state("r").unwrap(), want, "{status}: after the report-back");
        }
    }
}

#[test]
fn devflow_sessions_state_sub_session_request_waits_on_root() {
    let mut tracker = Tracker::new();
    tracker.track("r");
    for event in job_events("running").into_iter().take(4) {
        tracker.apply(&event);
    }
    let asked = ev("permission.asked", json!({ "id": "p1", "sessionID": "c", "action": "shell" }));
    assert_eq!(tracker.apply(&asked), [("r".to_owned(), RunState::WaitingUser(Wait::Approval))]);
    assert_eq!(tracker.root_of("c"), Some("r"));
    tracker.apply(&ev("permission.replied", json!({ "sessionID": "c", "requestID": "p1", "reply": "reject" })));
    assert_eq!(tracker.state("r").unwrap(), RunState::WaitingSubagents(1));
}

#[test]
fn devflow_sessions_state_mark_interrupted() {
    let mut tracker = Tracker::new();
    tracker.track("r");
    tracker.apply(&ev("session.execution.started", json!({ "sessionID": "r" })));
    tracker.mark_interrupted("r");
    assert_eq!(tracker.state("r").unwrap(), Interrupted);
    assert!(Working.is_active() && !Interrupted.is_active() && !Idle.is_active());
}

#[test]
fn devflow_sessions_steps_from_the_fixtures() {
    for (scenario, want) in [
        ("tool", vec![("read", "<repo>/README.md", StepStatus::Done)]),
        (
            "permission",
            vec![
                ("shell", "tail -c 50 README.md | od -c | tail -3", StepStatus::Done),
                ("shell", "echo hello >> README.md && cat README.md", StepStatus::Done),
            ],
        ),
        ("external-read", vec![("read", "<tmp>/other/.scratch/demo/issues/01-x.md", StepStatus::Done)]),
    ] {
        let events = fixture(scenario);
        let root = root(&events);
        let mut steps = Steps::new();
        events.iter().filter(|e| e.data["sessionID"] == root.as_str()).for_each(|e| steps.apply(e));
        let got: Vec<(String, String, StepStatus)> = steps.list().map(|s| (s.tool.clone(), s.title.clone(), s.status)).collect();
        let want: Vec<(String, String, StepStatus)> = want.into_iter().map(|(a, b, c)| (a.to_owned(), b.to_owned(), c)).collect();
        assert_eq!(got, want, "{scenario}");
    }
}

#[test]
fn devflow_sessions_steps_keep_the_newest_three() {
    let mut steps = Steps::new();
    for (i, end) in ["success", "failed", "success", "success"].into_iter().enumerate() {
        let id = format!("t{i}");
        steps.apply(&ev("session.tool.input.started", json!({ "sessionID": "r", "id": id, "name": "shell" })));
        steps.apply(&ev("session.tool.called", json!({ "sessionID": "r", "id": id, "input": { "command": format!("echo {i}\nmore") } })));
        steps.apply(&ev(&format!("session.tool.{end}"), json!({ "sessionID": "r", "id": id })));
    }
    steps.apply(&ev("session.tool.input.started", json!({ "sessionID": "r", "id": "t4", "name": "read" })));
    let got: Vec<(&str, &str, StepStatus)> = steps.list().map(|s| (s.id.as_str(), s.title.as_str(), s.status)).collect();
    assert_eq!(got, [("t2", "echo 2", StepStatus::Done), ("t3", "echo 3", StepStatus::Done), ("t4", "", StepStatus::Running)]);
}
