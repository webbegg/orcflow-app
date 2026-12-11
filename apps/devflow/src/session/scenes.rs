//! The session view's scenes (S5), from the recorded fixtures (`tests/fixtures/opencode`), so
//! `--snap` and the goldens show what opencode 2.4.3 really sent:
//!
//! - `session`: the `tool` scenario, done;
//! - `session-permission`: the `permission` scenario, waiting on its first shell request;
//! - `session-failed`: the `failed` scenario, with Retry;
//! - `session-question`: the `form` scenario, waiting on its question in the dock (S8).

use std::path::PathBuf;

use serde_json::Value;
use sleipnir_shell::{App, views};

use super::form::{Form, Round};
use super::hub::{Request, SessionUi};
use super::run_state::{RunState, Wait};
use super::saved::{FlowRecord, SessionRecord};
use super::view::VIEW;
use crate::config::Role;
use crate::state::STATE;

const TOOL: &str = include_str!("../../tests/fixtures/opencode/tool.messages.json");
const PERMISSION: &str = include_str!("../../tests/fixtures/opencode/permission.messages.json");
const FAILED: &str = include_str!("../../tests/fixtures/opencode/failed.messages.json");
const FORM: &str = include_str!("../../tests/fixtures/opencode/form.messages.json");
const FORM_EVENTS: &str = include_str!("../../tests/fixtures/opencode/form.jsonl");

/// The `form` scenario's `form.created` data, as recorded.
pub fn recorded_form() -> Option<Form> {
    let created = FORM_EVENTS.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()).find(|e| e["type"] == "form.created")?;
    Form::from_event(&created["data"])
}
/// The `permission` scenario's first `permission.asked`, as recorded.
const ASKED: &str = r#"{"id":"<permission-1>","sessionID":"<session-3>","action":"shell","resources":["tail -c 50 README.md","od -c","tail -3"],"save":["tail *","od *","tail *"]}"#;

fn messages(json: &str) -> Vec<Value> {
    serde_json::from_str(json).unwrap_or_default()
}

/// The messages up to the first assistant one: the run as it stood at its first request.
fn until_first_answer(mut all: Vec<Value>) -> Vec<Value> {
    all.sort_by_key(|m| m["time"]["created"].as_u64().unwrap_or(0));
    let end = all.iter().position(|m| m["type"] == "assistant").map_or(all.len(), |i| i + 1);
    all.truncate(end);
    all
}

/// Opens the session view on a session with `messages`, `state` and `requests`.
fn open(s: &mut App, label: &str, role: Role, messages: Vec<Value>, state: RunState, requests: Vec<Request>) {
    views::open(s, VIEW);
    let mut ui = SessionUi::new("scene", role, label);
    ui.set_messages(&messages);
    ui.state = state;
    ui.requests = requests;
    let sessions = &mut s.kernel.slots.get_mut(&STATE).sessions;
    sessions.add(ui);
    sessions.open = Some("scene".to_owned());
    // Its folder, as `flows.json` would have it, so the terminal buttons (S12) have one to open in.
    let dir = PathBuf::from("/Users/ada/projects/export-csv");
    let record = SessionRecord { id: "scene".into(), role, dir: dir.clone(), ticket: None, state: "idle".into() };
    sessions.saved.flows.push(FlowRecord { project: dir, slug: "export-csv".into(), sessions: vec![record], ..FlowRecord::default() });
}

pub fn done(s: &mut App) {
    open(s, "t01 · implementer", Role::Implementer, messages(TOOL), RunState::Idle, Vec::new());
}

pub fn permission(s: &mut App) {
    let request = serde_json::from_str(ASKED).ok().as_ref().and_then(Request::from_event);
    let state = RunState::WaitingUser(Wait::Approval);
    open(s, "t02 · implementer", Role::Implementer, until_first_answer(messages(PERMISSION)), state, request.into_iter().collect());
}

pub fn question(s: &mut App) {
    let prompt = messages(FORM).into_iter().filter(|m| m["type"] == "user").collect();
    open(s, "export-csv · planning", Role::Planning, prompt, RunState::WaitingUser(Wait::Answer), Vec::new());
    let round = recorded_form().map(|form| Round::new(&form));
    let sessions = &mut s.kernel.slots.get_mut(&STATE).sessions;
    if let Some(ui) = sessions.list.get_mut("scene") {
        ui.forms.extend(round);
    }
}

pub fn failed(s: &mut App) {
    let reason = "Model unavailable: claude-agent/devflow-no-such-model".to_owned();
    open(s, "export-csv · research", Role::Research, messages(FAILED), RunState::Failed(reason), Vec::new());
}
