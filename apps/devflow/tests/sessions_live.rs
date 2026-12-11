//! The role sessions in a live start (S5, T7), Unix only: once a (fake) server answers, devflow
//! restores `flows.json`: a session saved busy becomes Interrupted, its ticket fails, and the
//! file is written back. Nothing here sets a process env var.

#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use sleipnir_devflow::Conn;
use sleipnir_devflow::config::{Role, Settings};
use sleipnir_devflow::session::RunState;
use sleipnir_devflow::session::saved::{self, FlowRecord, Saved, SessionRecord, TicketRecord, TicketState};
use support::*;

#[test]
fn devflow_sessions_live_restore_interrupts_a_busy_session_once_connected() {
    let tmp = Tmp::new();
    let (data, home, bin) = (tmp.join("data"), tmp.join("home"), tmp.join("bin"));
    std::fs::create_dir_all(home.join("skills")).unwrap();
    Settings { skills_dir: "~/skills".into(), ..Settings::default() }.save(&data).unwrap();
    let flow = FlowRecord {
        project: tmp.join("project"),
        slug: "export-csv".into(),
        base_branch: "main".into(),
        base_sha: "abc123".into(),
        tickets: vec![TicketRecord { id: "t01".into(), state: TicketState::Running, reason: None }],
        sessions: vec![
            SessionRecord { id: "s1".into(), role: Role::Implementer, dir: tmp.join("project"), ticket: Some("t01".into()), state: "working".into() },
            SessionRecord { id: "s2".into(), role: Role::Research, dir: tmp.join("project"), ticket: None, state: "idle".into() },
        ],
        ..FlowRecord::default()
    };
    saved::save(&data, &Saved { format: saved::FORMAT, flows: vec![flow] }).unwrap();
    fake_opencode(&bin, "2.4.3", "sleep 60 & wait");

    let mut rt = devflow();
    start(&mut rt, inputs(&data, &home, &bin));
    wait_for(&mut rt, "the server to be spawned", |rt| state(rt).live.as_ref().is_some_and(|l| l.port().is_some()));
    let port = state(&rt).live.as_ref().unwrap().port().unwrap();
    let _server = FakeServer::on(port, "2.4.3");
    wait_for(&mut rt, "the server to answer", |rt| matches!(state(rt).conn, Some(Conn::Connected { .. })));
    rt.frame(0.02);

    let sessions = &state(&rt).sessions;
    assert_eq!(sessions.list["s1"].state, RunState::Interrupted);
    assert_eq!(sessions.list["s2"].state, RunState::Idle);
    let written = saved::load(&data).unwrap();
    let flow = &written.flows[0];
    assert_eq!((flow.sessions[0].state.as_str(), flow.sessions[1].state.as_str()), ("interrupted", "idle"));
    assert_eq!((flow.tickets[0].state, flow.tickets[0].reason.as_deref()), (TicketState::Failed, Some("interrupted")));
    assert_eq!(flow.base_sha, "abc123", "the rest is kept");
    close(&mut rt);
}
