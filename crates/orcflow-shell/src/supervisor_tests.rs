//! The supervisor on real `sh` children: output, exit, stop of the whole group (with the KILL
//! escalation), restart, drop, and a headless run.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::supervisor::{ChildId, Event, GRACE, SpawnError, Spec, Stream, Supervisor};
use crate::worker::Inbox;

fn inbox() -> Inbox<Event> {
    Inbox::new(Arc::new(|| {}))
}

fn sh(script: &str) -> Spec {
    Spec::new("test-child", "sh").arg("-c").arg(script)
}

/// Events from `inbox` until `done` says so, or panics after 10 s.
fn until(inbox: &Inbox<Event>, mut done: impl FnMut(&[Event]) -> bool) -> Vec<Event> {
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut got = Vec::new();
    while !done(&got) {
        assert!(Instant::now() < deadline, "timed out: {got:?}");
        got.extend(inbox.drain());
        std::thread::sleep(Duration::from_millis(10));
    }
    got
}

fn exited(child: ChildId) -> impl FnMut(&[Event]) -> bool {
    move |got| got.iter().any(|e| matches!(e, Event::Exited { child: c, .. } if *c == child))
}

fn lines(got: &[Event], stream: Stream) -> Vec<String> {
    got.iter()
        .filter_map(|e| match e {
            Event::Line { stream: s, line, .. } if *s == stream => Some(line.clone()),
            _ => None,
        })
        .collect()
}

/// The first stdout line, as a pid.
fn first_pid(inbox: &Inbox<Event>) -> u32 {
    let got = until(inbox, |got| !lines(got, Stream::Stdout).is_empty());
    lines(&got, Stream::Stdout)[0].parse().unwrap()
}

fn alive(pid: u32) -> bool {
    Command::new("kill").arg("-0").arg(pid.to_string()).stderr(Stdio::null()).status().unwrap().success()
}

#[test]
fn supervisor_output_lines_arrive_in_order() {
    let inbox = inbox();
    let mut sup = Supervisor::new(false, inbox.outbox());
    let id = sup.spawn(sh("for i in 1 2 3 4 5; do echo $i; done; printf 'no newline'; echo oops >&2")).unwrap();
    let got = until(&inbox, exited(id));
    assert_eq!(lines(&got, Stream::Stdout), ["1", "2", "3", "4", "5", "no newline"]);
    assert_eq!(lines(&got, Stream::Stderr), ["oops"]);
    assert!(matches!(got.last(), Some(Event::Exited { .. })), "the exit comes after its lines: {got:?}");
}

#[test]
fn supervisor_reports_the_exit_status() {
    let inbox = inbox();
    let mut sup = Supervisor::new(false, inbox.outbox());
    let code = sup.spawn(sh("exit 3")).unwrap();
    let killed = sup.spawn(sh("kill -9 $$")).unwrap();
    let got = until(&inbox, |got| exited(code)(got) && exited(killed)(got));
    assert!(got.contains(&Event::Exited { child: code, code: Some(3), signal: None }), "{got:?}");
    assert!(got.contains(&Event::Exited { child: killed, code: None, signal: Some(9) }), "{got:?}");
}

#[test]
fn supervisor_runs_in_its_dir_with_its_env() {
    let inbox = inbox();
    let mut sup = Supervisor::new(false, inbox.outbox());
    let dir = std::env::temp_dir().canonicalize().unwrap();
    let id = sup.spawn(sh("pwd -P; echo \"$DEVFLOW_TEST\"").dir(&dir).env("DEVFLOW_TEST", "hi")).unwrap();
    let got = until(&inbox, exited(id));
    assert_eq!(lines(&got, Stream::Stdout), [dir.to_string_lossy().into_owned(), "hi".into()]);
}

#[test]
fn supervisor_stop_ends_the_child_and_its_grandchild_and_restart_gives_a_new_pid() {
    let inbox = inbox();
    let mut sup = Supervisor::new(false, inbox.outbox());
    let id = sup.spawn(sh("sleep 60 & echo $!; wait")).unwrap();
    let pid = sup.pid(id).unwrap();
    let grandchild = first_pid(&inbox);
    assert!(alive(pid) && alive(grandchild));
    let again = sup.restart(id).unwrap();
    assert!(!alive(pid) && !alive(grandchild), "the whole group ended");
    assert_eq!(sup.pid(id), None);
    let new = sup.pid(again).unwrap();
    assert_ne!(new, pid);
    assert!(sup.stop(again));
    assert!(!alive(new));
    assert!(!sup.stop(again), "already stopped");
}

#[test]
fn supervisor_stop_kills_a_grandchild_that_ignores_term() {
    let inbox = inbox();
    let mut sup = Supervisor::new(false, inbox.outbox());
    let id = sup.spawn(sh("trap '' TERM; sleep 60 & echo $!; wait")).unwrap();
    let pid = sup.pid(id).unwrap();
    let grandchild = first_pid(&inbox);
    let t = Instant::now();
    sup.stop(id);
    assert!(t.elapsed() >= GRACE, "TERM was ignored, so it waited for the KILL");
    assert!(!alive(pid) && !alive(grandchild));
}

#[test]
fn supervisor_drop_leaves_no_child_alive() {
    let inbox = inbox();
    let mut sup = Supervisor::new(false, inbox.outbox());
    let plain = sup.spawn(sh("sleep 60 & echo $!; wait")).unwrap();
    let plain_kid = first_pid(&inbox);
    let stubborn = sup.spawn(sh("trap '' TERM; sleep 60 & echo $!; wait")).unwrap();
    let got = until(&inbox, |got| !lines(got, Stream::Stdout).is_empty());
    let stubborn_kid: u32 = lines(&got, Stream::Stdout)[0].parse().unwrap();
    let pids = [sup.pid(plain).unwrap(), plain_kid, sup.pid(stubborn).unwrap(), stubborn_kid];
    drop(sup);
    for pid in pids {
        assert!(!alive(pid), "{pid} outlived the supervisor");
    }
}

#[test]
fn supervisor_headless_spawns_nothing() {
    let inbox = inbox();
    let mut sup = Supervisor::new(true, inbox.outbox());
    assert!(matches!(sup.spawn(sh("echo hi")), Err(SpawnError::Headless)));
    std::thread::sleep(Duration::from_millis(100));
    assert!(inbox.drain().is_empty());
}

#[test]
fn supervisor_a_missing_program_is_an_error() {
    let inbox = inbox();
    let mut sup = Supervisor::new(false, inbox.outbox());
    assert!(matches!(sup.spawn(Spec::new("nope", "/nonexistent/devflow-test")), Err(SpawnError::Io(_))));
    assert!(matches!(sup.restart(42), Err(SpawnError::Unknown(42))));
}
