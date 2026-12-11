//! The recorded opencode fixtures (S4, T6): each line goes through the client's SSE parser as
//! one event, together they hold every kind the scenarios were made for, each run ended as its
//! scenario meant, and nothing of the recording machine or account is left. `tests/record.rs`
//! writes them.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::PathBuf;

use serde_json::Value;
use sleipnir_devflow::client::sse::{MAX_EVENT, Parser};

const SCENARIOS: [&str; 6] = ["tool", "permission", "form", "subagent", "interrupt", "external-read"];

fn dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/opencode")
}

/// The scenario's events, as `(type, data)`, each line fed to the client's SSE parser as the
/// `data:` of one message.
fn events(scenario: &str) -> Vec<(String, Value)> {
    let path = dir().join(format!("{scenario}.jsonl"));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    text.lines()
        .enumerate()
        .map(|(i, line)| {
            let mut parser = Parser::new(MAX_EVENT);
            let mut messages = Vec::new();
            parser.feed(format!("data: {line}\n\n").as_bytes(), &mut messages).unwrap();
            assert_eq!(messages.len(), 1, "{scenario}.jsonl:{} is not one event", i + 1);
            let mut v: Value = serde_json::from_str(&messages[0].data).unwrap_or_else(|e| panic!("{scenario}.jsonl:{}: {e}", i + 1));
            let kind = v["type"].as_str().unwrap_or_else(|| panic!("{scenario}.jsonl:{}: no type", i + 1)).to_owned();
            assert!(!kind.is_empty(), "{scenario}.jsonl:{}: empty type", i + 1);
            (kind, v["data"].take())
        })
        .collect()
}

fn has(scenario: &str, kind: &str) -> bool {
    events(scenario).iter().any(|(k, _)| k == kind)
}

/// How the scenario's own session's run ended: the last `session.execution.*` end of the first
/// session created.
fn root_end(scenario: &str) -> String {
    let events = events(scenario);
    let root = events.iter().find(|(k, _)| k == "session.created").and_then(|(_, d)| d["sessionID"].as_str()).map(str::to_owned);
    let root = root.unwrap_or_else(|| panic!("{scenario} has no session.created"));
    events
        .iter()
        .filter(|(k, d)| k.starts_with("session.execution.") && k != "session.execution.started" && d["sessionID"] == root.as_str())
        .map(|(k, _)| k.clone())
        .next_back()
        .unwrap_or_else(|| panic!("{scenario}'s run never ended"))
}

#[test]
fn devflow_fixtures_every_scenario_parses_and_ends_as_meant() {
    for scenario in SCENARIOS {
        assert!(!events(scenario).is_empty(), "{scenario} has no events");
        let want = if scenario == "interrupt" { "session.execution.interrupted" } else { "session.execution.succeeded" };
        assert_eq!(root_end(scenario), want, "{scenario}");
    }
}

#[test]
fn devflow_fixtures_hold_each_event_kind() {
    assert!(has("tool", "session.tool.called"), "the tool scenario called no tool");
    assert!(has("permission", "permission.asked"), "the permission scenario asked nothing");
    assert!(has("permission", "permission.replied"), "the permission answer was not taken");
    assert!(has("form", "form.created"), "the form scenario showed no form");
    assert!(has("form", "form.replied"), "the form answer was not taken");
    assert!(has("interrupt", "session.execution.interrupted"), "the interrupt scenario was not interrupted");
    let sessions = events("subagent").iter().filter(|(k, _)| k == "session.created").count();
    assert!(sessions >= 2, "the subagent scenario started no sub-session");
}

/// The subagent jobs of `scenario`, by id: each `experimental.job.updated` status in order.
fn job_statuses(scenario: &str) -> Vec<(usize, String)> {
    let events = events(scenario);
    events
        .iter()
        .enumerate()
        .filter(|(_, (k, d))| k == "experimental.job.updated" && d["info"]["kind"] == "subagent")
        .map(|(i, (_, d))| (i, d["info"]["status"].as_str().unwrap_or_default().to_owned()))
        .collect()
}

#[test]
fn devflow_fixtures_subagent_reports_back_after_its_job_ends() {
    let events = events("subagent");
    let statuses = job_statuses("subagent");
    assert!(statuses.iter().any(|(_, s)| s == "running"), "no subagent job ran");
    let (ended_at, status) = statuses.iter().find(|(_, s)| s != "running").cloned().expect("the subagent job never ended");
    assert!(status == "completed" || status == "error", "the subagent job ended {status}, not completed or error");
    let root = events.iter().find(|(k, _)| k == "session.created").and_then(|(_, d)| d["sessionID"].as_str()).unwrap().to_owned();
    let again = events[ended_at..].iter().any(|(k, d)| k == "session.execution.started" && d["sessionID"] == root.as_str());
    assert!(again, "the parent did not run again after its subagent's job ended");
}

#[test]
fn devflow_fixtures_failed_run_or_note() {
    let path = dir().join("failed.jsonl");
    if path.exists() {
        assert_eq!(root_end("failed"), "session.execution.failed");
        let failed = events("failed").into_iter().find(|(k, _)| k == "session.execution.failed").unwrap().1;
        assert!(failed["error"]["message"].is_string(), "the failure has no error.message: {failed}");
    } else {
        let notes = std::fs::read_to_string(dir().join("NOTES.md")).unwrap();
        assert!(notes.contains("No input made a run fail"), "no failed.jsonl, and NOTES.md does not say why");
    }
}

#[test]
fn devflow_fixtures_routes_hold_each_reconnect_read() {
    let text = std::fs::read_to_string(dir().join("routes.json")).unwrap();
    let routes: Value = serde_json::from_str(&text).unwrap();
    for route in [
        "GET /api/session/active",
        "GET /api/session/{session}/permission",
        "GET /api/session/{session}/form",
        "GET /api/experimental/job",
        "GET /api/session/{session}/message?limit=20&order=desc",
    ] {
        let reply = &routes[route];
        assert!(!reply.is_null(), "routes.json has no {route}");
        assert!(reply.get("error").is_none(), "{route} failed: {reply}");
    }
}

#[test]
fn devflow_fixtures_external_read_needs_no_permission() {
    let events = events("external-read");
    assert!(!events.iter().any(|(k, _)| k.starts_with("permission.")), "the external read asked for a permission");
    assert!(events.iter().any(|(k, _)| k == "session.tool.called"), "the external read called no tool");
}

/// Whether `text` holds a UUID (`8-4-4-4-12` hex digits).
fn has_uuid(text: &str) -> bool {
    let b = text.as_bytes();
    let hex = |c: &u8| c.is_ascii_hexdigit();
    (0..b.len()).any(|i| {
        let mut at = i;
        [8, 4, 4, 4, 12].into_iter().enumerate().all(|(n, len)| {
            if n > 0 {
                if b.get(at) != Some(&b'-') {
                    return false;
                }
                at += 1;
            }
            let ok = b.len() >= at + len && b[at..at + len].iter().all(hex);
            at += len;
            ok
        })
    })
}

/// Whether `text` holds exactly 40 hex digits in a row (a project id or a git hash). The
/// 64-digit content hashes of `session.instructions.updated` stay: they name no machine.
fn has_sha(text: &str) -> bool {
    text.as_bytes().split(|c| !c.is_ascii_hexdigit()).any(|run| run.len() == 40)
}

#[test]
fn devflow_fixtures_are_scrubbed() {
    let home = std::env::var("HOME").unwrap_or_default();
    let files = SCENARIOS
        .iter()
        .chain(&["failed"])
        .flat_map(|s| [format!("{s}.jsonl"), format!("{s}.messages.json")])
        .chain(["routes.json", "NOTES.md"].map(str::to_owned));
    for file in files {
        let Ok(text) = std::fs::read_to_string(dir().join(&file)) else {
            assert!(file.starts_with("failed."), "{file} is missing");
            continue;
        };
        for leak in ["/var/folders/", "/private/", "/Users/", "/home/", "/tmp/", ".local"] {
            assert!(!text.contains(leak), "{file} names {leak}");
        }
        assert!(home.is_empty() || !text.contains(&home), "{file} names the home folder");
        for prefix in ["ses_", "msg_", "evt_", "toolu_"] {
            assert!(!text.contains(prefix), "{file} has an unscrubbed id ({prefix})");
        }
        assert!(!has_uuid(&text), "{file} has an unscrubbed UUID");
        assert!(!has_sha(&text), "{file} has an unscrubbed hash");
        for account in ["utilization", "overage", "resetsAt"] {
            assert!(!text.contains(account), "{file} holds the account's rate-limit state ({account})");
        }
    }
}
