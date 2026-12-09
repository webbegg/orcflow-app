//! The recorded opencode fixtures (S4, T6): each parses as the client's events, together they
//! hold every kind the scenarios were made for, and nothing of the recording machine is left.
//! `tests/record.rs` writes them.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::PathBuf;

use serde_json::Value;

const SCENARIOS: [&str; 6] = ["tool", "permission", "form", "subagent", "interrupt", "external-read"];

fn dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/opencode")
}

/// The scenario's events, as `(type, data)`.
fn events(scenario: &str) -> Vec<(String, Value)> {
    let path = dir().join(format!("{scenario}.jsonl"));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    text.lines()
        .enumerate()
        .map(|(i, line)| {
            let mut v: Value = serde_json::from_str(line).unwrap_or_else(|e| panic!("{scenario}.jsonl:{}: {e}", i + 1));
            let kind = v["type"].as_str().unwrap_or_else(|| panic!("{scenario}.jsonl:{}: no type", i + 1)).to_owned();
            assert!(!kind.is_empty(), "{scenario}.jsonl:{}: empty type", i + 1);
            (kind, v["data"].take())
        })
        .collect()
}

fn has(scenario: &str, kind: &str) -> bool {
    events(scenario).iter().any(|(k, _)| k == kind)
}

#[test]
fn devflow_fixtures_every_scenario_parses() {
    for scenario in SCENARIOS {
        let events = events(scenario);
        assert!(!events.is_empty(), "{scenario} has no events");
        // Each scenario's session was created and its run ended.
        assert!(events.iter().any(|(k, _)| k == "session.created"), "{scenario} has no session.created");
        assert!(events.iter().any(|(k, _)| k.starts_with("session.execution.") && k != "session.execution.started"), "{scenario}'s run never ended");
    }
}

#[test]
fn devflow_fixtures_hold_each_event_kind() {
    assert!(has("tool", "session.tool.called"), "the tool scenario called no tool");
    assert!(has("permission", "permission.asked"), "the permission scenario asked nothing");
    assert!(has("form", "form.created"), "the form scenario showed no form");
    assert!(has("interrupt", "session.execution.interrupted"), "the interrupt scenario was not interrupted");
    let subagent = events("subagent");
    let sessions = subagent.iter().filter(|(k, _)| k == "session.created").count();
    assert!(sessions >= 2, "the subagent scenario started no sub-session");
}

#[test]
fn devflow_fixtures_external_read_needs_no_permission() {
    let events = events("external-read");
    assert!(!events.iter().any(|(k, _)| k.starts_with("permission.")), "the external read asked for a permission");
    assert!(events.iter().any(|(k, _)| k == "session.tool.called"), "the external read called no tool");
}

#[test]
fn devflow_fixtures_are_scrubbed() {
    let home = std::env::var("HOME").unwrap_or_default();
    for scenario in SCENARIOS {
        let text = std::fs::read_to_string(dir().join(format!("{scenario}.jsonl"))).unwrap();
        for leak in ["/var/folders/", "/private/", "/Users/", "/home/"] {
            assert!(!text.contains(leak), "{scenario} names {leak}");
        }
        assert!(home.is_empty() || !text.contains(&home), "{scenario} names the home folder");
        for prefix in ["ses_", "msg_", "evt_", "toolu_"] {
            assert!(!text.contains(prefix), "{scenario} has an unscrubbed id ({prefix})");
        }
        assert!(!text.contains("utilization"), "{scenario} holds the account's rate-limit state");
    }
}
