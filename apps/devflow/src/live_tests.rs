//! The races the live start path filters: a late message about a server that is no longer the
//! current one must not change what the home shows or what the policy believes.

use std::sync::Arc;
use std::time::Instant;

use sleipnir_shell::supervisor::{Event, Spec};
use sleipnir_shell::{Inbox, Supervisor};

use super::{Live, Msg};
use crate::sidecar::policy::{Policy, State as PolicyState, StderrTail};
use crate::state::{Conn, State};

/// A `Live` with a fake `Supervisor` that really runs `sh`, and no workers.
fn live() -> Live {
    let waker: rune::Waker = Arc::new(|| {});
    let events = Inbox::new(waker.clone());
    let sup = Supervisor::new(false, events.outbox());
    Live {
        link: crate::live_sessions::Link::new(waker.clone(), "/nonexistent/data".into()),
        inbox: Inbox::new(waker),
        events,
        sup,
        policy: None,
        tail: StderrTail::default(),
        child: None,
        port: None,
        password: "pw".into(),
        binary: None,
        env: Vec::new(),
        serve_env: Vec::new(),
        skills_dir: "/nonexistent/skills".into(),
        data_dir: "/nonexistent/data".into(),
        cancel: Arc::new(std::sync::atomic::AtomicBool::new(false)),
        closed: false,
    }
}

fn sh(live: &mut Live, script: &str) -> sleipnir_shell::supervisor::ChildId {
    live.sup.spawn(Spec::new("test", "/bin/sh").arg("-c").arg(script)).unwrap()
}

/// After a respawn, the exit of the earlier child (it was stopped, or it raced) is not an
/// unexpected exit of the current one.
#[test]
fn devflow_opencode_an_exit_of_an_old_child_does_not_touch_the_policy() {
    let mut live = live();
    let (mut conn, mut banner, now) = (Some(Conn::Starting), false, Instant::now());
    let old = sh(&mut live, "exit 0");
    let current = sh(&mut live, "sleep 30");
    let (mut policy, _) = Policy::start(now);
    policy.answered(now);
    live.policy = Some(policy);
    live.child = Some(current);
    live.port = Some(4242);

    let changed = live.event(Event::Exited { child: old, code: Some(0), signal: None }, now, &mut conn, &mut banner);
    assert!(!changed, "an old child's exit changes nothing");
    assert_eq!(live.policy_state(), Some(PolicyState::Up), "the policy did not see an exit");
    assert_eq!(live.child, Some(current), "the current child is still the current one");
    assert!(!banner && conn == Some(Conn::Starting));
    // Its stderr is not the current server's either.
    let line = Event::Line { child: old, stream: sleipnir_shell::supervisor::Stream::Stderr, line: "old".into() };
    assert!(!live.event(line, now, &mut conn, &mut banner));
    assert_eq!(live.stderr_tail(), "");
    live.sup.stop_all();
}

/// `/api/info` answering on an earlier port (a poller of the server before the respawn) does not
/// mark the current server connected.
#[test]
fn devflow_opencode_an_answer_from_an_old_port_does_not_mark_connected() {
    let mut live = live();
    let now = Instant::now();
    let current = sh(&mut live, "sleep 30");
    live.policy = Some(Policy::start(now).0);
    live.child = Some(current);
    live.port = Some(5002);
    let mut conn = Some(Conn::Starting);

    live.answered(5001, "2.4.3".into(), now, &mut conn);
    assert_eq!(conn, Some(Conn::Starting));
    assert_eq!(live.policy_state(), Some(PolicyState::Starting { attempt: 1 }));

    live.answered(5002, "2.4.3".into(), now, &mut conn);
    assert_eq!(conn, Some(Conn::Connected { version: "2.4.3".into(), address: "127.0.0.1:5002".into() }));
    assert_eq!(live.policy_state(), Some(PolicyState::Up));
    live.sup.stop_all();
}

/// An answer delivered after the close is ignored, whatever the policy and the port say.
#[test]
fn devflow_opencode_an_answer_after_close_is_ignored() {
    let mut live = live();
    let now = Instant::now();
    let current = sh(&mut live, "sleep 30");
    live.policy = Some(Policy::start(now).0);
    live.child = Some(current);
    live.port = Some(5002);
    live.closed = true;
    live.inbox.outbox().send(Msg::Answered { port: 5002, version: "2.4.3".into() });
    let mut st = State { conn: Some(Conn::Stopped { tail: String::new() }), live: Some(live), ..State::default() };

    assert!(!super::drain(&mut st, now), "nothing to show");
    assert_eq!(st.conn, Some(Conn::Stopped { tail: String::new() }));
    assert_eq!(st.live.as_ref().and_then(Live::policy_state), Some(PolicyState::Starting { attempt: 1 }));
    if let Some(live) = st.live.as_mut() {
        live.sup.stop_all();
    }
}
