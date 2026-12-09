//! Each role session's [`RunState`], from the server's events (S5, D20). Adapted from
//! opencode-rune's `session-view/src/run_state.rs` (MIT, credited in `NOTICE`), with the events
//! T6 recorded:
//!
//! - `session.execution.started` → Working; a reasoning part (`session.reasoning.*`) → Thinking,
//!   back to Working at the next text or tool part; `session.retry.scheduled` → Retrying until
//!   the next step starts;
//! - `permission.asked` → WaitingUser(Approval) until its `permission.replied`; `form.created` →
//!   WaitingUser(Answer) until its `form.replied` or `form.cancelled`. A sub-session's own request
//!   makes its root WaitingUser too;
//! - `session.execution.failed` → Failed(its `error.message`); `session.execution.interrupted` →
//!   Interrupted, except reason `shutdown`, which is not an end (the server resumes the run);
//! - `experimental.job.updated` (kind `subagent`) counts the jobs `running`. A run that ended
//!   `succeeded` while any runs is WaitingSubagents{n}; once a job ends `completed` or `error`, a
//!   report-back is pending until a run of the session that started after it ends. A job ended
//!   `cancelled` leaves nothing pending.
//! - Idle: a succeeded run with no job running and no report-back pending (or no run yet).
//!
//! The [`Tracker`] only follows the sessions it is told to [`track`](Tracker::track) (the role
//! sessions) and the sub-sessions they start; everything else is ignored.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use serde_json::Value;

use crate::client::Event;

/// What a user is asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wait {
    /// A permission request.
    Approval,
    /// A form (the question tool).
    Answer,
}

/// Where a role session's run stands; the one source every surface reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RunState {
    Idle,
    Working,
    Thinking,
    /// The session's own run ended, but `n` subagent jobs still run, or (`n == 0`) one ended and
    /// has not reported back yet.
    WaitingSubagents(u32),
    WaitingUser(Wait),
    Retrying,
    Interrupted,
    /// The run failed; the error's message.
    Failed(String),
}

impl RunState {
    /// Whether the session is busy: a run, a wait on the user, or on subagents. Restore treats
    /// these as runs a shutdown stopped (S5).
    pub fn is_active(&self) -> bool {
        matches!(self, RunState::Working | RunState::Thinking | RunState::Retrying | RunState::WaitingSubagents(_) | RunState::WaitingUser(_))
    }

    /// A short stable name (`flows.json`, logs).
    pub fn key(&self) -> &'static str {
        match self {
            RunState::Idle => "idle",
            RunState::Working => "working",
            RunState::Thinking => "thinking",
            RunState::WaitingSubagents(_) => "waitingSubagents",
            RunState::WaitingUser(Wait::Approval) => "waitingApproval",
            RunState::WaitingUser(Wait::Answer) => "waitingAnswer",
            RunState::Retrying => "retrying",
            RunState::Interrupted => "interrupted",
            RunState::Failed(_) => "failed",
        }
    }
}

/// How a session's last run ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ended {
    Succeeded,
    Interrupted,
    Failed(String),
}

/// One root (role) session, as its events left it.
#[derive(Clone, Debug, Default)]
struct Track {
    /// A run is going: `session.execution.started` with no end since.
    running: bool,
    thinking: bool,
    retrying: bool,
    /// The last run's end, while no run is going.
    ended: Option<Ended>,
    /// Subagent jobs by id, with their last status.
    jobs: BTreeMap<String, String>,
    /// When a job last ended `completed` or `error` with no run of the root ended since that
    /// started after it: the event's sequence number.
    report_pending: Option<u64>,
    /// The sequence number of the root's last `session.execution.started`.
    last_start: u64,
    /// Open permission requests and forms, as `(session, request id)`; the session may be a
    /// sub-session.
    approvals: BTreeSet<(String, String)>,
    answers: BTreeSet<(String, String)>,
}

impl Track {
    fn state(&self) -> RunState {
        if !self.approvals.is_empty() {
            return RunState::WaitingUser(Wait::Approval);
        }
        if !self.answers.is_empty() {
            return RunState::WaitingUser(Wait::Answer);
        }
        if self.running {
            return if self.retrying {
                RunState::Retrying
            } else if self.thinking {
                RunState::Thinking
            } else {
                RunState::Working
            };
        }
        let jobs = u32::try_from(self.jobs.values().filter(|s| *s == "running").count()).unwrap_or(u32::MAX);
        match &self.ended {
            Some(Ended::Failed(reason)) => RunState::Failed(reason.clone()),
            Some(Ended::Interrupted) => RunState::Interrupted,
            Some(Ended::Succeeded) | None if jobs > 0 => RunState::WaitingSubagents(jobs),
            Some(Ended::Succeeded) | None if self.report_pending.is_some() => RunState::WaitingSubagents(0),
            Some(Ended::Succeeded) | None => RunState::Idle,
        }
    }
}

/// What the server says of a root session after a reconnect (S5's reads).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Snapshot {
    /// In `GET /api/session/active`.
    pub running: bool,
    /// Open permission requests and forms, as `(session, id)`, the root's and its sub-sessions'.
    pub approvals: Vec<(String, String)>,
    pub answers: Vec<(String, String)>,
    /// The open permission requests as the server lists them (the dock shows them).
    pub asked: Vec<Value>,
    /// The open forms as the server lists them (the dock shows them).
    pub forms: Vec<Value>,
    /// The root's subagent jobs: id, status, child session.
    pub jobs: Vec<(String, String, Option<String>)>,
    /// When not running: how its last run ended, from its newest `idle` message; `None` when
    /// it has none (the tracker keeps an interrupt it marked, else takes it as succeeded).
    pub ended: Option<Ended>,
}

/// The run state of every tracked role session.
#[derive(Clone, Debug, Default)]
pub struct Tracker {
    roots: HashMap<String, Track>,
    /// Each sub-session's root session.
    parents: HashMap<String, String>,
    seq: u64,
}

impl Tracker {
    pub fn new() -> Tracker {
        Tracker::default()
    }

    /// Follows role session `session` from now on, Idle until its events say otherwise.
    pub fn track(&mut self, session: &str) {
        self.roots.entry(session.to_owned()).or_default();
    }

    /// Stops following `session` and its sub-sessions.
    pub fn forget(&mut self, session: &str) {
        self.roots.remove(session);
        self.parents.retain(|_, root| root != session);
    }

    /// Sets `session`'s state to Interrupted (restore, S5), dropping what it waited for.
    pub fn mark_interrupted(&mut self, session: &str) {
        if let Some(track) = self.roots.get_mut(session) {
            *track = Track { ended: Some(Ended::Interrupted), ..Track::default() };
        }
    }

    /// The sub-sessions known to belong to root `session`.
    pub fn children(&self, session: &str) -> Vec<String> {
        let mut out: Vec<String> = self.parents.iter().filter(|(_, root)| *root == session).map(|(child, _)| child.clone()).collect();
        out.sort();
        out
    }

    /// Replaces root `session`'s state with what the server says now (after a reconnect).
    ///
    /// A report-back is pending if one was, or if a job this tracker last saw running (or never
    /// saw) ended `completed` or `error` in the gap. If the root runs now, that run counts as the
    /// report-back: its end clears it.
    pub fn restore_snapshot(&mut self, session: &str, snapshot: Snapshot) {
        let (pending_at, started_at) = (self.seq + 1, self.seq + 2);
        self.seq = started_at;
        for (_, _, child) in &snapshot.jobs {
            if let Some(child) = child {
                self.adopt(child, session);
            }
        }
        let Some(track) = self.roots.get_mut(session) else { return };
        let ended_in_gap = snapshot
            .jobs
            .iter()
            .any(|(id, status, _)| (status == "completed" || status == "error") && track.jobs.get(id).is_none_or(|before| before == "running"));
        let pending = track.report_pending.is_some() || ended_in_gap;
        let ended = (!snapshot.running).then(|| match snapshot.ended {
            Some(ended) => ended,
            None if track.ended == Some(Ended::Interrupted) && !track.running => Ended::Interrupted,
            None => Ended::Succeeded,
        });
        *track = Track {
            running: snapshot.running,
            ended,
            jobs: snapshot.jobs.into_iter().map(|(id, status, _)| (id, status)).collect(),
            report_pending: pending.then_some(pending_at),
            last_start: if snapshot.running { started_at } else { track.last_start },
            approvals: snapshot.approvals.into_iter().collect(),
            answers: snapshot.answers.into_iter().collect(),
            ..Track::default()
        };
    }

    /// `session`'s state; `None` if it is not tracked.
    pub fn state(&self, session: &str) -> Option<RunState> {
        self.roots.get(session).map(Track::state)
    }

    /// The tracked root session `session` belongs to: itself, or the root of the sub-session.
    pub fn root_of(&self, session: &str) -> Option<&str> {
        if let Some((root, _)) = self.roots.get_key_value(session) {
            return Some(root);
        }
        self.parents.get(session).map(String::as_str)
    }

    /// The tracked root sessions.
    pub fn sessions(&self) -> impl Iterator<Item = &str> {
        self.roots.keys().map(String::as_str)
    }

    /// Applies one event; returns each root whose state changed, with its new state.
    pub fn apply(&mut self, event: &Event) -> Vec<(String, RunState)> {
        self.seq += 1;
        let before: Vec<(String, RunState)> = self.roots.iter().map(|(id, t)| (id.clone(), t.state())).collect();
        self.step(&event.kind, &event.data);
        before.into_iter().filter_map(|(id, old)| self.state(&id).filter(|new| *new != old).map(|new| (id, new))).collect()
    }

    fn step(&mut self, kind: &str, data: &Value) {
        let seq = self.seq;
        if kind == "session.created" {
            if let (Some(child), Some(parent)) = (data["sessionID"].as_str(), data["parentID"].as_str()) {
                self.adopt(child, parent);
            }
            return;
        }
        if kind == "experimental.job.updated" {
            let info = &data["info"];
            if info["kind"] != "subagent" {
                return;
            }
            let (Some(owner), Some(id), Some(status)) = (info["sessionID"].as_str(), info["id"].as_str(), info["status"].as_str()) else { return };
            if let Some(child) = info["childSessionID"].as_str() {
                self.adopt(child, owner);
            }
            let Some(root) = self.root_of(owner).map(str::to_owned) else { return };
            let Some(track) = self.roots.get_mut(&root) else { return };
            track.jobs.insert(id.to_owned(), status.to_owned());
            if status == "completed" || status == "error" {
                track.report_pending = Some(seq);
            }
            return;
        }
        let Some(session) = session_of(kind, data) else { return };
        let Some(root) = self.root_of(&session).map(str::to_owned) else { return };
        let own = root == session;
        let Some(track) = self.roots.get_mut(&root) else { return };
        match kind {
            "permission.asked" => {
                if let Some(id) = request_id(data, "permission") {
                    track.approvals.insert((session, id));
                }
            }
            "permission.replied" => {
                if let Some(id) = reply_id(data, "permission") {
                    track.approvals.remove(&(session, id));
                }
            }
            "form.created" => {
                if let Some(id) = request_id(data, "form") {
                    track.answers.insert((session, id));
                }
            }
            "form.replied" | "form.cancelled" => {
                if let Some(id) = reply_id(data, "form") {
                    track.answers.remove(&(session, id));
                }
            }
            _ if !own => {
                // A sub-session's run is its own: only its requests reach the root. Its end
                // drops what it still asked for.
                if kind.starts_with("session.execution.") && kind != "session.execution.started" && !is_shutdown(kind, data) {
                    track.approvals.retain(|(s, _)| *s != session);
                    track.answers.retain(|(s, _)| *s != session);
                }
            }
            "session.execution.started" => {
                *track = Track {
                    running: true,
                    last_start: seq,
                    jobs: std::mem::take(&mut track.jobs),
                    report_pending: track.report_pending,
                    ..Track::default()
                };
            }
            "session.execution.succeeded" | "session.execution.failed" | "session.execution.interrupted" => {
                if is_shutdown(kind, data) {
                    return;
                }
                track.running = false;
                track.thinking = false;
                track.retrying = false;
                track.ended = Some(match kind {
                    "session.execution.succeeded" => Ended::Succeeded,
                    "session.execution.failed" => Ended::Failed(failure(data)),
                    _ => Ended::Interrupted,
                });
                track.approvals.retain(|(s, _)| *s != session);
                track.answers.retain(|(s, _)| *s != session);
                if track.report_pending.is_some_and(|at| track.last_start > at) {
                    track.report_pending = None;
                }
            }
            "session.retry.scheduled" => track.retrying = true,
            "session.step.started" => track.retrying = false,
            k if k.starts_with("session.reasoning.") => track.thinking = true,
            k if k.starts_with("session.text.") || k.starts_with("session.tool.") => track.thinking = false,
            _ => {}
        }
    }

    /// Records `child` as a sub-session of `parent`'s root, if that is tracked.
    fn adopt(&mut self, child: &str, parent: &str) {
        if let Some(root) = self.root_of(parent).map(str::to_owned)
            && root != child
        {
            self.parents.insert(child.to_owned(), root);
        }
    }
}

/// The session an event is about: `data.sessionID`, or the one in the request it carries.
pub fn session_of(kind: &str, data: &Value) -> Option<String> {
    let nested = || {
        let key = if kind.starts_with("permission.") { "permission" } else { "form" };
        data[key]["sessionID"].as_str()
    };
    data["sessionID"].as_str().or_else(nested).map(str::to_owned)
}

/// The id of the request a `*.asked`/`*.created` event opens: `data.id`, or `data.<key>.id`.
fn request_id(data: &Value, key: &str) -> Option<String> {
    data[key]["id"].as_str().or(data["id"].as_str()).map(str::to_owned)
}

/// The id of the request a reply event closes: `requestID`, `<key>ID`, `id`, or the nested one.
fn reply_id(data: &Value, key: &str) -> Option<String> {
    let named = format!("{key}ID");
    data["requestID"].as_str().or(data[named.as_str()].as_str()).or(data["id"].as_str()).or(data[key]["id"].as_str()).map(str::to_owned)
}

/// Whether the event is an interrupt by a server shutdown, which is not an end.
fn is_shutdown(kind: &str, data: &Value) -> bool {
    kind == "session.execution.interrupted" && data["reason"] == "shutdown"
}

/// A failure's text: `error.message`, else its type, else a generic one.
fn failure(data: &Value) -> String {
    let error = &data["error"];
    error["message"].as_str().or(error["type"].as_str()).or(data["message"].as_str()).unwrap_or("the run failed").to_owned()
}
