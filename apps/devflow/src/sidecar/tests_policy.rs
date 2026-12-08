use std::time::{Duration, Instant};

use super::policy::{ANSWER_WITHIN, Action, Policy, Reason, STDERR_LINES, State, StderrTail};

const S: fn(u64) -> Duration = Duration::from_secs;

/// A run started at a fixed instant, and the instant `secs` after it.
fn run() -> (Policy, impl Fn(u64) -> Instant) {
    let t0 = Instant::now();
    let (policy, actions) = Policy::start(t0);
    assert_eq!(actions, [Action::Spawn]);
    assert_eq!(policy.state(), State::Starting { attempt: 1 });
    (policy, move |secs| t0 + S(secs))
}

#[test]
fn devflow_opencode_policy_retries_a_bind_failure_on_a_new_port_and_stops_after_three() {
    let (mut p, at) = run();
    assert_eq!(p.exited(at(1)), [Action::Spawn]);
    assert_eq!(p.state(), State::Starting { attempt: 2 });
    assert_eq!(p.exited(at(2)), [Action::Spawn]);
    assert_eq!(p.state(), State::Starting { attempt: 3 });
    assert_eq!(p.exited(at(3)), [Action::ShowStopped(Reason::BindFailed)]);
    assert_eq!(p.state(), State::Stopped { reason: Reason::BindFailed });
    // A stopped machine ignores everything.
    assert_eq!(p.exited(at(4)), []);
    assert_eq!(p.tick(at(100)), []);
    assert_eq!(p.answered(at(101)), []);
    assert_eq!(p.state(), State::Stopped { reason: Reason::BindFailed });
}

#[test]
fn devflow_opencode_policy_a_bind_failure_is_not_an_unexpected_exit() {
    let (mut p, at) = run();
    assert_eq!(p.exited(at(1)), [Action::Spawn], "no banner");
    assert_eq!(p.answered(at(2)), []);
    assert_eq!(p.state(), State::Up);
    // The first exit after an answer is the first "unexpected" one: restarted, whatever came before.
    assert_eq!(p.exited(at(3)), [Action::ShowBanner, Action::Spawn]);
}

#[test]
fn devflow_opencode_policy_stops_the_server_when_nothing_answers_in_15_seconds() {
    let (mut p, at) = run();
    assert_eq!(p.tick(at(0)), []);
    assert_eq!(p.tick(at(14)), []);
    assert_eq!(p.state(), State::Starting { attempt: 1 });
    assert_eq!(p.tick(at(15)), [Action::Stop, Action::ShowStopped(Reason::NoAnswer)]);
    assert_eq!(p.state(), State::Stopped { reason: Reason::NoAnswer });
    assert_eq!(p.tick(at(30)), [], "once");
}

#[test]
fn devflow_opencode_policy_the_15_seconds_count_from_the_latest_spawn() {
    let (mut p, at) = run();
    assert_eq!(p.exited(at(10)), [Action::Spawn]);
    assert_eq!(p.tick(at(24)), []);
    assert_eq!(p.tick(at(10) + ANSWER_WITHIN), [Action::Stop, Action::ShowStopped(Reason::NoAnswer)]);
}

#[test]
fn devflow_opencode_policy_an_answer_in_time_ends_the_wait() {
    let (mut p, at) = run();
    assert_eq!(p.answered(at(14)), []);
    assert_eq!(p.state(), State::Up);
    assert_eq!(p.tick(at(600)), []);
    assert_eq!(p.answered(at(601)), []);
    assert_eq!(p.state(), State::Up);
}

#[test]
fn devflow_opencode_policy_an_exit_after_up_shows_a_banner_and_restarts_once() {
    let (mut p, at) = run();
    p.answered(at(1));
    assert_eq!(p.exited(at(100)), [Action::ShowBanner, Action::Spawn]);
    assert_eq!(p.state(), State::Starting { attempt: 1 });
    assert_eq!(p.answered(at(102)), []);
    assert_eq!(p.state(), State::Up);
}

#[test]
fn devflow_opencode_policy_a_second_exit_within_60_seconds_stops() {
    let (mut p, at) = run();
    p.answered(at(1));
    assert_eq!(p.exited(at(100)), [Action::ShowBanner, Action::Spawn]);
    p.answered(at(101));
    assert_eq!(p.exited(at(159)), [Action::ShowStopped(Reason::Crashed)]);
    assert_eq!(p.state(), State::Stopped { reason: Reason::Crashed });
}

#[test]
fn devflow_opencode_policy_an_exit_after_60_seconds_restarts_again() {
    let (mut p, at) = run();
    p.answered(at(1));
    assert_eq!(p.exited(at(100)), [Action::ShowBanner, Action::Spawn]);
    p.answered(at(101));
    assert_eq!(p.exited(at(160)), [Action::ShowBanner, Action::Spawn], "60 s after is outside the window");
    p.answered(at(161));
    // The window runs from the latest exit.
    assert_eq!(p.exited(at(200)), [Action::ShowStopped(Reason::Crashed)]);
}

#[test]
fn devflow_opencode_policy_a_restart_that_never_answers_is_stopped_too() {
    let (mut p, at) = run();
    p.answered(at(1));
    assert_eq!(p.exited(at(100)), [Action::ShowBanner, Action::Spawn]);
    assert_eq!(p.tick(at(114)), []);
    assert_eq!(p.tick(at(115)), [Action::Stop, Action::ShowStopped(Reason::NoAnswer)]);
}

#[test]
fn devflow_opencode_policy_stderr_tail_keeps_the_last_20_lines() {
    let mut tail = StderrTail::default();
    assert_eq!(tail.text(), "");
    for i in 0..(STDERR_LINES + 5) {
        tail.push(format!("line {i}"));
    }
    let lines: Vec<&str> = tail.lines().collect();
    assert_eq!(lines.len(), STDERR_LINES);
    assert_eq!((lines[0], lines[STDERR_LINES - 1]), ("line 5", "line 24"));
    assert!(tail.text().starts_with("line 5\nline 6"));
    tail.clear();
    assert_eq!(tail.lines().count(), 0);
}
