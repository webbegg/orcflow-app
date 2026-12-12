//! The `flow-board` scene (S10), from fixtures and never from a live server or git: the flow
//! `export-csv` building, a ticket in each column (01 merged, 02 waiting to merge, 03 and 06
//! running, 04 waiting on a merge conflict, 05 queued behind it) and the capsule's list of agents
//! open. The clock is fixed, so the cards' elapsed times are the same in every run.

use serde_json::json;
use sleipnir_shell::{App, views};

use super::build::Board;
use super::scenes::{TICKETS, key};
use crate::client::Event;
use crate::config::Role;
use crate::flow::doc::FlowDoc;
use crate::flow::tickets::{self, Plan, Tickets};
use crate::flow::triage::Kind;
use crate::home;
use crate::session::saved::{FlowRecord, Phase, SessionRecord, TicketRecord, TicketState};
use crate::session::{RunState, SessionUi, Wait};
use crate::state::STATE;

const ROUTING: &str = include_str!("../../tests/fixtures/flow/routing.md");

/// Two more tickets, so every column has one.
const MORE: [(&str, &str); 2] = [
    (
        "05-export-history.md",
        "# 05: Keep a history of exports\n\n**What to build:** The report page lists the last ten exports with their filters.\n\n**Blocked by:** 04\n\n**Status:** ready-for-agent\n\n- [ ] The last ten exports are listed\n",
    ),
    (
        "06-csv-settings.md",
        "# 06: Let users pick the separator\n\n**What to build:** A setting picks the CSV separator: comma, semicolon or tab.\n\n**Blocked by:** None\n\n**Status:** ready-for-agent\n\n- [ ] The separator is used in the file\n",
    ),
];

/// The scene's "now" (Unix ms).
const NOW: u64 = 1_765_000_000_000;

fn ev(kind: &str, data: serde_json::Value) -> Event {
    Event { kind: kind.to_owned(), data }
}

/// A tool call that ran (or runs, without `done`) on `ui`.
fn step(ui: &mut SessionUi, id: &str, tool: &str, input: serde_json::Value, done: bool) {
    ui.steps.apply(&ev("session.tool.input.started", json!({ "id": id, "name": tool })));
    ui.steps.apply(&ev("session.tool.called", json!({ "id": id, "input": input })));
    if done {
        ui.steps.apply(&ev("session.tool.success", json!({ "id": id })));
    }
}

/// The board, building, with the capsule open.
pub fn board(s: &mut App) {
    views::open(s, home::VIEW);
    let key = key();
    let st = s.kernel.slots.get_mut(&STATE);
    let worktree = |id: &str| key.0.join(format!(".worktrees/{id}"));
    let session = |id: &str, role: Role, ticket: Option<&str>, state: &str| SessionRecord {
        id: id.into(),
        role,
        dir: ticket.map_or_else(|| key.0.clone(), worktree),
        ticket: ticket.map(Into::into),
        state: state.into(),
    };
    let ticket = |id: &str, state: TicketState, reason: Option<&str>| TicketRecord { id: id.into(), state, reason: reason.map(Into::into) };
    let flow = FlowRecord {
        project: key.0.clone(),
        slug: key.1.clone(),
        kind: Some(Kind::Feature),
        base_branch: "main".into(),
        base_sha: "4f1c2ab9d0e3".into(),
        integration_branch: Some("devflow/export-csv/integration".into()),
        phase: Phase::Build,
        tickets: vec![
            ticket("t01", TicketState::Done, None),
            ticket("t02", TicketState::Review, None),
            ticket("t03", TicketState::Running, None),
            ticket("t04", TicketState::Waiting, Some(crate::t!("board.reason.conflict"))),
            ticket("t05", TicketState::Blocked, None),
            ticket("t06", TicketState::Running, None),
        ],
        sessions: vec![
            session("scene-research", Role::Research, None, "idle"),
            session("scene-planning", Role::Planning, None, "idle"),
            session("scene-t01", Role::Implementer, Some("t01"), "idle"),
            session("scene-t02", Role::Implementer, Some("t02"), "idle"),
            session("scene-t03", Role::Implementer, Some("t03"), "working"),
            session("scene-t04", Role::Implementer, Some("t04"), "idle"),
            session("scene-t06", Role::Implementer, Some("t06"), "waitingApproval"),
        ],
        merge_queue: vec!["t02".into()],
        ..FlowRecord::default()
    };
    for record in &flow.sessions {
        let label = format!("{} · {}", record.ticket.as_deref().unwrap_or(&key.1), record.role.key());
        let mut ui = SessionUi::new(&record.id, record.role, &label);
        match record.id.as_str() {
            "scene-t03" => {
                ui.state = RunState::Working;
                step(&mut ui, "c1", "read", json!({ "filePath": "src/report/filters.rs" }), true);
                step(&mut ui, "c2", "edit", json!({ "filePath": "src/report/export.rs" }), true);
                step(&mut ui, "c3", "shell", json!({ "command": "cargo test export" }), false);
            }
            "scene-t06" => {
                ui.state = RunState::WaitingUser(Wait::Approval);
                step(&mut ui, "c4", "edit", json!({ "filePath": "src/settings/csv.rs" }), true);
            }
            "scene-t04" => step(&mut ui, "c5", "shell", json!({ "command": "git merge devflow/export-csv/integration" }), true),
            _ => {}
        }
        st.sessions.add(ui);
    }
    st.sessions.saved.flows.push(flow);
    let list = TICKETS.iter().chain(MORE.iter()).filter_map(|(file, text)| tickets::parse(file, text)).collect();
    st.flows.plans.insert(key.clone(), Plan { spec: None, tickets: Tickets::new(list, Vec::new()) });
    st.flows.docs.insert(key.clone(), FlowDoc::parse(ROUTING));
    let since = [("scene-t03".to_owned(), NOW - 754_000), ("scene-t06".to_owned(), NOW - 125_000)].into_iter().collect();
    st.flows.boards.insert(key.clone(), Board { capsule: true, since, clock: Some(NOW), ..Board::default() });
    st.flows.open(&mut st.sessions, key);
}
