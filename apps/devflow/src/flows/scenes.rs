//! The flow view's scenes (S7), from fixtures and never from a live server:
//!
//! - `flow-new`: the new-flow form, filled in, with the base branch's error;
//! - `flow-route-approval`: the planning session waits on the route approval. `FLOW.md` says
//!   `Status: routing` with a route that runs Grill, so the route table and its label show beside
//!   the dock;
//! - `flow-tickets`: planning is done and the flow is ready to build; the Tickets tab lists the
//!   tickets in `tests/fixtures/tickets/` with their edges, one of them naming a ticket that is
//!   not there;
//! - `flow-spec`: the same flow on its Spec tab;
//! - `flow-board`: the flow building, on its board ([`super::board_scene`]).

use std::path::PathBuf;

use rune::TextEdit;
use serde_json::Value;
use sleipnir_shell::{App, views};

use super::{Key, Screen, Tab};
use crate::config::Role;
use crate::flow::doc::FlowDoc;
use crate::flow::tickets::{self, Plan, Tickets};
use crate::flow::triage::Kind;
use crate::home;
use crate::session::form::{Form, Round};
use crate::session::saved::{FlowRecord, Phase, SessionRecord};
use crate::session::transcript::Entry;
use crate::session::{RunState, SessionUi, Wait};
use crate::state::STATE;

const ROUTING: &str = include_str!("../../tests/fixtures/flow/routing.md");

const SPEC: &str = include_str!("../../tests/fixtures/flow/spec.md");

/// The ticket fixtures, by file name: built in, so a scene reads no file.
pub(super) const TICKETS: [(&str, &str); 4] = [
    ("01-csv-writer.md", include_str!("../../tests/fixtures/tickets/01-csv-writer.md")),
    ("02-export-button.md", include_str!("../../tests/fixtures/tickets/02-export-button.md")),
    ("03-keep-filters.md", include_str!("../../tests/fixtures/tickets/03-keep-filters.md")),
    ("04-large-exports.md", include_str!("../../tests/fixtures/tickets/04-large-exports.md")),
];

/// The route approval the planning session asks, as the question tool sends it.
const APPROVAL: &str = r#"{"id":"<form-route>","sessionID":"scene-planning","title":"Route approval","fields":[{"key":"route","title":"Approve this route?","description":"Grill runs because \"export\" is a new domain term; the spec and tickets follow.","type":"string","options":[{"value":"approve","label":"Approve","description":"Go on with Grill, Spec and Tickets"},{"value":"change","label":"Change the route","description":"Say what to skip or add"}],"custom":true}]}"#;

/// The first line of the planning prompt, as the transcript's first message.
const PROMPT: &str = "This is a feature request. You are devflow's planning session for the flow `export-csv`.";

/// The new-flow form, filled in, with the error a detached HEAD gives under the base branch.
pub fn new_flow(s: &mut App) {
    views::open(s, home::VIEW);
    let flows = &mut s.kernel.slots.get_mut(&STATE).flows;
    flows.screen = Screen::New;
    let form = &mut flows.form;
    form.kind = Kind::Bug;
    form.title = TextEdit::new("Fix the SSO login loop");
    form.description = TextEdit::new("Logging in with SSO sends me back to the login page, and the session cookie is never set.");
    form.project = TextEdit::new("/Users/ada/projects/export-csv");
    form.errors.base = Some(crate::t!("new.base.detached").to_owned());
}

/// The scene's flow.
pub fn key() -> Key {
    (PathBuf::from("/Users/ada/projects/export-csv"), "export-csv".to_owned())
}

/// The flow at its route approval.
pub fn route_approval(s: &mut App) {
    views::open(s, home::VIEW);
    let key = key();
    let st = s.kernel.slots.get_mut(&STATE);
    let record = |id: &str, role: Role, state: &str| SessionRecord { id: id.into(), role, dir: key.0.clone(), ticket: None, state: state.into() };
    let flow = FlowRecord {
        project: key.0.clone(),
        slug: key.1.clone(),
        kind: Some(Kind::Feature),
        base_branch: "main".into(),
        phase: Phase::Planning,
        sessions: vec![record("scene-research", Role::Research, "idle"), record("scene-planning", Role::Planning, "waitingAnswer")],
        ..FlowRecord::default()
    };
    st.sessions.saved.flows.push(flow);
    st.sessions.add(SessionUi::new("scene-research", Role::Research, "export-csv · research"));
    let mut planning = SessionUi::new("scene-planning", Role::Planning, "export-csv · planning");
    planning.state = RunState::WaitingUser(Wait::Answer);
    planning.transcript = vec![Entry::User(PROMPT.to_owned())];
    let form = serde_json::from_str::<Value>(APPROVAL).ok().as_ref().and_then(Form::from_value);
    planning.forms.extend(form.map(|f| Round::new(&f)));
    st.sessions.add(planning);
    st.flows.docs.insert(key.clone(), FlowDoc::parse(ROUTING));
    st.flows.open(&mut st.sessions, key);
}

/// The flow once planning wrote its spec and tickets: ready to build, on tab `tab`.
fn planned(s: &mut App, tab: Tab) {
    views::open(s, home::VIEW);
    let key = key();
    let st = s.kernel.slots.get_mut(&STATE);
    let record = |id: &str, role: Role| SessionRecord { id: id.into(), role, dir: key.0.clone(), ticket: None, state: "idle".into() };
    let flow = FlowRecord {
        project: key.0.clone(),
        slug: key.1.clone(),
        kind: Some(Kind::Feature),
        base_branch: "main".into(),
        phase: Phase::Build,
        sessions: vec![record("scene-research", Role::Research), record("scene-planning", Role::Planning)],
        ..FlowRecord::default()
    };
    st.sessions.saved.flows.push(flow);
    st.sessions.add(SessionUi::new("scene-research", Role::Research, "export-csv · research"));
    let mut planning = SessionUi::new("scene-planning", Role::Planning, "export-csv · planning");
    planning.state = RunState::Idle;
    planning.transcript = vec![Entry::User(PROMPT.to_owned())];
    st.sessions.add(planning);
    let list = TICKETS.iter().filter_map(|(file, text)| tickets::parse(file, text)).collect();
    st.flows.plans.insert(key.clone(), Plan { spec: Some(SPEC.to_owned()), tickets: Tickets::new(list, Vec::new()) });
    st.flows.docs.insert(key.clone(), FlowDoc::parse(ROUTING));
    st.flows.open(&mut st.sessions, key);
    st.flows.tab = tab;
}

/// The flow's tickets, ready to build.
pub fn tickets(s: &mut App) {
    planned(s, Tab::Tickets);
}

/// The flow's spec, ready to build.
pub fn spec(s: &mut App) {
    planned(s, Tab::Spec);
}
