//! The live side of intake and triage (S7, T9), Unix only: making a flow and starting research,
//! Resume, the hand-offs and the watch on the open flow, against a fake server and temp repos.

#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used)]

#[path = "support/fake_api.rs"]
mod fake_api;

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use fake_api::FakeApi;
use serde_json::{Value, json};
use sleipnir_devflow::config::{Role, Settings};
use sleipnir_devflow::flow::doc::{FlowDoc, Status};
use sleipnir_devflow::flow::triage::{Kind, Next};
use sleipnir_devflow::flows::apply::{Field, Handoff, How, Msg};
use sleipnir_devflow::flows::{Action, Flows, Request, Screen};
use sleipnir_devflow::live_sessions::triage::{Plan, after_idle, create, resume};
use sleipnir_devflow::live_sessions::{self, Link};
use sleipnir_devflow::session::saved::{self, Phase};
use sleipnir_devflow::session::{RunState, Sessions};
use sleipnir_devflow::terminal::Terminals;

const ROUTING: &str = include_str!("fixtures/flow/routing.md");
const INITIAL: &str = include_str!("fixtures/flow/initial.md");
const REQUEST: &str = "Let users export the report table as CSV, with the filters they set | kept.";

struct Tmp(PathBuf);

impl Tmp {
    fn new() -> Self {
        static N: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!("devflow-triage-live-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn join(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.name=t", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false"])
        .args(args)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

/// A project: a repo on `main` with one commit, in a temp folder.
fn project(tmp: &Tmp) -> PathBuf {
    let dir = tmp.join("app");
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "-q", "-b", "main"]);
    git(&dir, &["commit", "-q", "--allow-empty", "-m", "first"]);
    dir
}

fn server() -> FakeApi {
    FakeApi::new(&[
        ("POST /api/session", 200, json!({ "data": { "id": "s1" } })),
        ("POST /api/session/s1/model", 200, json!(null)),
        ("POST /api/session/s1/prompt", 200, json!(null)),
        ("POST /api/session/s2/model", 200, json!(null)),
        ("POST /api/session/s2/prompt", 200, json!(null)),
    ])
}

fn plan() -> Plan {
    Plan { skills_dir: "/skills".into(), research_model: "claude-agent/sonnet".into(), planning_model: "claude-agent/opus".into() }
}

fn body(api: &FakeApi, route: &str) -> Value {
    api.seen().into_iter().find(|s| s.route == route).unwrap_or_else(|| panic!("{route} not requested: {:?}", api.routes())).body
}

fn request(project: &Path, kind: Kind, base: Option<&str>) -> Request {
    Request { kind, title: "Export CSV".into(), description: REQUEST.into(), project: project.to_owned(), base: base.map(Into::into) }
}

/// Runs `f` with a `send` that keeps each message with the number of writes the server had seen
/// when it was sent.
fn collect(api: &FakeApi, f: impl FnOnce(&dyn Fn(Msg))) -> Vec<(Msg, usize)> {
    let got = Mutex::new(Vec::new());
    f(&|m| got.lock().unwrap().push((m, api.writes().len())));
    got.into_inner().unwrap()
}

fn started(msg: &Msg) -> &sleipnir_devflow::flows::apply::Started {
    match msg {
        Msg::Started(s) => s,
        other => panic!("not Started: {other:?}"),
    }
}

// --- creating a flow ---

#[test]
fn devflow_triage_live_create_writes_flow_md_and_starts_research_in_the_project_folder() {
    let tmp = Tmp::new();
    let dir = project(&tmp);
    let api = server();
    let sent = collect(&api, |send| create(&api.client, &plan(), request(&dir, Kind::Bug, None), send));
    assert_eq!(sent.len(), 1, "{sent:?}");
    let (msg, writes_then) = &sent[0];
    let s = started(msg);
    assert_eq!(
        (s.key.clone(), s.kind, s.base_branch.as_str(), s.phase, s.focus),
        ((dir.clone(), "export-csv".into()), Some(Kind::Bug), "main", Phase::Research, true)
    );
    assert_eq!((s.session.id.as_str(), s.session.role, &s.session.dir), ("s1", Role::Research, &dir));
    assert_eq!(*writes_then, 1, "the session is handed over before its prompt, so its events find it");
    assert_eq!(s.doc.as_deref(), Some(INITIAL), "FLOW.md as written");
    assert_eq!(std::fs::read_to_string(dir.join(".scratch/export-csv/FLOW.md")).unwrap(), INITIAL);
    assert_eq!(body(&api, "POST /api/session")["location"]["directory"], dir.to_string_lossy().as_ref());
    assert_eq!(
        body(&api, "POST /api/session/s1/model")["model"],
        json!({ "id": "sonnet", "providerID": "claude-agent" }),
        "the research role's model"
    );
    let prompt = body(&api, "POST /api/session/s1/prompt")["text"].as_str().unwrap().to_owned();
    assert!(prompt.starts_with("This is a bug request."), "{prompt}");
    assert!(
        prompt.contains(&format!("{}/.scratch/export-csv/research.md", dir.display())) && prompt.contains("/skills/research/SKILL.md"),
        "{prompt}"
    );
    // A second flow with the same title is another folder, and the first is untouched.
    let api = server();
    let sent = collect(&api, |send| create(&api.client, &plan(), request(&dir, Kind::Feature, Some("develop")), send));
    let s = started(&sent[0].0);
    assert_eq!((s.key.1.as_str(), s.base_branch.as_str(), s.kind), ("export-csv-2", "develop", Some(Kind::Feature)), "a typed base wins");
    assert_eq!(std::fs::read_to_string(dir.join(".scratch/export-csv/FLOW.md")).unwrap(), INITIAL);
}

#[test]
fn devflow_triage_live_create_says_why_it_cannot_and_writes_nothing() {
    let tmp = Tmp::new();
    // Not a repo.
    let plain = tmp.join("plain");
    std::fs::create_dir_all(&plain).unwrap();
    let api = server();
    let sent = collect(&api, |send| create(&api.client, &plan(), request(&plain, Kind::Feature, Some("main")), send));
    assert!(matches!(&sent[0].0, Msg::CreateFailed(Field::Project, why) if why.contains("not a git repository")), "{sent:?}");
    assert!(!plain.join(".scratch").exists() && api.writes().is_empty());
    // A detached HEAD and no base typed: the base's error.
    let dir = project(&tmp);
    git(&dir, &["checkout", "-q", "--detach"]);
    let sent = collect(&api, |send| create(&api.client, &plan(), request(&dir, Kind::Feature, None), send));
    assert!(matches!(&sent[0].0, Msg::CreateFailed(Field::Base, why) if why.contains("detached")), "{sent:?}");
    assert!(!dir.join(".scratch").exists() && api.writes().is_empty(), "nothing written, no session");
    // A server that refuses the session: the flow is on disk, and the form says how to get it back.
    let down = FakeApi::new(&[]);
    let sent = collect(&down, |send| create(&down.client, &plan(), request(&dir, Kind::Feature, Some("main")), send));
    assert!(matches!(&sent[0].0, Msg::CreateFailed(Field::Form, why) if why.contains("export-csv") && why.contains("Resume")), "{sent:?}");
    assert!(dir.join(".scratch/export-csv/FLOW.md").is_file());
}

#[test]
fn devflow_triage_live_a_refused_research_prompt_leaves_the_flow_waiting_with_the_reason() {
    let tmp = Tmp::new();
    let dir = project(&tmp);
    let api = FakeApi::new(&[("POST /api/session", 200, json!({ "data": { "id": "s1" } })), ("POST /api/session/s1/model", 200, json!(null))]);
    let sent = collect(&api, |send| create(&api.client, &plan(), request(&dir, Kind::Goal, None), send));
    assert_eq!(sent.len(), 2, "{sent:?}");
    assert!(matches!(&sent[1].0, Msg::Decided { session, next: Next::Waiting(_), .. } if session == "s1"), "{sent:?}");
}

// --- Resume ---

fn flow_file(dir: &Path, text: &str) {
    let flow = dir.join(".scratch/export-csv");
    std::fs::create_dir_all(&flow).unwrap();
    std::fs::write(flow.join("FLOW.md"), text).unwrap();
}

#[test]
fn devflow_triage_live_resume_goes_by_the_flow_md() {
    let tmp = Tmp::new();
    let dir = project(&tmp);
    let key = (dir.clone(), "export-csv".to_owned());
    // Routing, Tickets not done: a planning session told to resume.
    flow_file(&dir, ROUTING);
    let api = server();
    let sent = collect(&api, |send| resume(&api.client, &plan(), key.clone(), send));
    let s = started(&sent[0].0);
    assert_eq!((s.phase, s.kind, s.focus, s.session.role, s.base_branch.as_str()), (Phase::Planning, None, true, Role::Planning, "main"));
    assert_eq!(body(&api, "POST /api/session/s1/model")["model"]["id"], "opus", "the planning role's model");
    let prompt = body(&api, "POST /api/session/s1/prompt")["text"].as_str().unwrap().to_owned();
    assert!(prompt.contains("resume export-csv") && !prompt.contains("This is a"), "{prompt}");
    // Tickets done, Build not started: the board. Nothing is started on the server.
    let tickets_done = ROUTING.replace("| 8 | Tickets | run | always | pending | |", "| 8 | Tickets | run | always | done | |");
    flow_file(&dir, &tickets_done);
    let api = server();
    let sent = collect(&api, |send| resume(&api.client, &plan(), key.clone(), send));
    assert!(matches!(&sent[0].0, Msg::Opened(o) if o.next == Next::Board && o.base_branch == "main" && o.doc.is_some()), "{sent:?}");
    assert!(api.writes().is_empty());
    // Build in progress without devflow's branches: read only; with them: the board.
    let building = tickets_done
        .replace("| 9 | Build | run | always | pending | |", "| 9 | Build | run | always | in progress | |")
        .replace("Status: routing", "Status: in progress");
    flow_file(&dir, &building);
    let sent = collect(&api, |send| resume(&api.client, &plan(), key.clone(), send));
    assert!(matches!(&sent[0].0, Msg::Opened(o) if o.next == Next::ReadOnly), "{sent:?}");
    git(&dir, &["branch", "devflow/export-csv/integration"]);
    let sent = collect(&api, |send| resume(&api.client, &plan(), key.clone(), send));
    assert!(matches!(&sent[0].0, Msg::Opened(o) if o.next == Next::Board), "{sent:?}");
    // No FLOW.md: it says so.
    let missing = (dir.clone(), "nope".to_owned());
    let sent = collect(&api, |send| resume(&api.client, &plan(), missing, send));
    assert!(matches!(&sent[0].0, Msg::ResumeFailed(why) if why.contains("FLOW.md")), "{sent:?}");
}

// --- the hand-offs ---

fn handoff(dir: &Path, role: Role) -> Handoff {
    Handoff { key: (dir.to_owned(), "export-csv".to_owned()), role, kind: Some(Kind::Goal), how: How::Read }
}

#[test]
fn devflow_triage_live_research_idle_reads_its_files_then_starts_planning_or_waits() {
    let tmp = Tmp::new();
    let dir = project(&tmp);
    flow_file(&dir, INITIAL);
    let api = server();
    // Idle without research.md: waiting, "research.md missing", and no session.
    let sent = collect(&api, |send| after_idle(&api.client, &plan(), &handoff(&dir, Role::Research), "r1", "main", send));
    assert!(
        matches!(&sent[0].0, Msg::Decided { next: Next::Waiting(why), session, .. } if why == "research.md missing" && session == "r1"),
        "{sent:?}"
    );
    assert!(api.writes().is_empty());
    // The file lands before the Idle is handled (not before the last poll): planning starts.
    std::fs::write(dir.join(".scratch/export-csv/research.md"), "# notes\n").unwrap();
    let sent = collect(&api, |send| after_idle(&api.client, &plan(), &handoff(&dir, Role::Research), "r1", "main", send));
    let s = started(&sent[0].0);
    assert_eq!((s.phase, s.kind, s.focus, s.session.role), (Phase::Planning, Some(Kind::Goal), false, Role::Planning));
    assert_eq!(sent[0].1, 1, "handed over before its prompt");
    let prompt = body(&api, "POST /api/session/s1/prompt")["text"].as_str().unwrap().to_owned();
    assert!(prompt.starts_with("This is a goal request.") && prompt.contains("resume export-csv"), "{prompt}");
    // A server that cannot make the session: the flow waits with why.
    let down = FakeApi::new(&[]);
    let sent = collect(&down, |send| after_idle(&down.client, &plan(), &handoff(&dir, Role::Research), "r1", "main", send));
    assert!(matches!(&sent[0].0, Msg::Decided { next: Next::Waiting(_), session, .. } if session == "r1"), "{sent:?}");
}

#[test]
fn devflow_triage_live_planning_idle_reads_flow_md_at_that_moment() {
    let tmp = Tmp::new();
    let dir = project(&tmp);
    let api = server();
    let decide = |api: &FakeApi| {
        let sent = collect(api, |send| after_idle(&api.client, &plan(), &handoff(&dir, Role::Planning), "p1", "main", send));
        match &sent[0].0 {
            Msg::Decided { next, doc, .. } => (next.clone(), doc.clone()),
            other => panic!("{other:?}"),
        }
    };
    flow_file(&dir, ROUTING);
    assert_eq!(decide(&api).0, Next::Waiting("planning stopped before Tickets".into()));
    let map = ROUTING.replace("| 3 | Map | skip | well scoped | skipped | |", "| 3 | Map | run | unknown area | pending | |");
    flow_file(&dir, &map);
    assert_eq!(decide(&api).0, Next::Paused("Map"));
    let bug = ROUTING
        .replace("Status: routing", "Status: approved")
        .replace("| 2 | Diagnose | skip | nothing is broken | skipped | |", "| 2 | Diagnose | run | it is broken | pending | |");
    flow_file(&dir, &bug);
    assert_eq!(decide(&api).0, Next::Diagnose);
    let done = ROUTING.replace("| 8 | Tickets | run | always | pending | |", "| 8 | Tickets | run | always | done | |");
    flow_file(&dir, &done);
    let (next, doc) = decide(&api);
    assert_eq!(next, Next::Board);
    assert_eq!(FlowDoc::parse(&doc.unwrap()).row(8).unwrap().state, "done", "the FLOW.md it read goes to the view");
    std::fs::remove_file(dir.join(".scratch/export-csv/FLOW.md")).unwrap();
    assert!(matches!(decide(&api).0, Next::Waiting(why) if why.contains("FLOW.md")));
    assert!(api.writes().is_empty(), "no hand-off of planning starts a session");
}

// --- through the link ---

struct Rig {
    link: Link,
    sessions: Sessions,
    terminals: Terminals,
    flows: Flows,
    settings: Settings,
    data: Tmp,
}

impl Rig {
    fn new(api: &FakeApi) -> Rig {
        let data = Tmp::new();
        let mut link = Link::new(Arc::new(|| {}), data.0.clone());
        let mut sessions = Sessions::default();
        link.connect(&api.url, "pw", &mut sessions);
        Rig { link, sessions, terminals: Terminals::default(), flows: Flows::default(), settings: Settings::default(), data }
    }

    fn drain(&mut self) {
        let skills = Path::new("/skills");
        live_sessions::drain(&mut self.link, &mut self.sessions, &mut self.terminals, &mut self.flows, &self.settings, skills);
    }

    fn until(&mut self, what: &str, done: impl Fn(&Rig) -> bool) {
        let until = Instant::now() + Duration::from_secs(15);
        while !done(self) {
            self.drain();
            assert!(Instant::now() < until, "timed out waiting for {what}");
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

#[test]
fn devflow_triage_live_the_link_creates_a_flow_hands_off_and_watches_its_flow_md() {
    let tmp = Tmp::new();
    let dir = project(&tmp);
    let api = server();
    let mut rig = Rig::new(&api);
    let key = (dir.clone(), "export-csv".to_owned());
    // Start: FLOW.md, flows.json, research running.
    rig.flows.screen = Screen::New;
    rig.flows.actions.push(Action::Create(request(&dir, Kind::Feature, None)));
    rig.until("the flow", |r| !r.sessions.saved.flows.is_empty());
    assert_eq!(rig.flows.screen, Screen::Flow(key.clone()));
    let on_disk = saved::load(&rig.data.0).unwrap();
    let flow = &on_disk.flows[0];
    assert_eq!((flow.slug.as_str(), flow.kind, flow.phase, flow.base_branch.as_str()), ("export-csv", Some(Kind::Feature), Phase::Research, "main"));
    assert_eq!(flow.sessions.len(), 1, "flows.json has its research session");
    // The open flow's FLOW.md is watched (S6): a change on disk reaches the view within the poll.
    rig.until("the first read", |r| r.flows.docs.contains_key(&key));
    let approved = ROUTING.replace("Status: routing", "Status: approved");
    std::fs::write(dir.join(".scratch/export-csv/FLOW.md"), &approved).unwrap();
    rig.until("the poll to see the change", |r| r.flows.docs[&key].status() == Some(Status::Approved));
    // Research went Idle with research.md: planning starts, in its own session, in the project folder.
    std::fs::write(dir.join(".scratch/export-csv/research.md"), "# notes\n").unwrap();
    api.set("POST /api/session", 200, json!({ "data": { "id": "s2" } }));
    rig.link.handoffs(&mut rig.sessions, &mut rig.flows, vec![("s1".into(), RunState::Idle)], &rig.settings, Path::new("/skills"));
    rig.until("the planning session", |r| r.sessions.saved.flows[0].sessions.len() == 2);
    rig.until("flows.json to hold it", |r| saved::load(&r.data.0).is_ok_and(|s| s.flows[0].sessions.len() == 2));
    assert_eq!(rig.sessions.saved.flows[0].phase, Phase::Planning);
    assert_eq!(rig.sessions.open.as_deref(), Some("s2"), "the flow is on screen, so its new session is shown");
    rig.until("the prompt", |_| api.routes().iter().any(|r| r == "POST /api/session/s2/prompt"));
    assert!(body(&api, "POST /api/session/s2/prompt")["text"].as_str().unwrap().contains("resume export-csv"));
    // Planning went Idle with the route approved and Tickets done: the board's ready state.
    let done = approved.replace("| 8 | Tickets | run | always | pending | |", "| 8 | Tickets | run | always | done | |");
    std::fs::write(dir.join(".scratch/export-csv/FLOW.md"), done).unwrap();
    rig.link.handoffs(&mut rig.sessions, &mut rig.flows, vec![("s2".into(), RunState::Idle)], &rig.settings, Path::new("/skills"));
    rig.until("the board", |r| r.sessions.saved.flows[0].phase == Phase::Build);
    rig.until("flows.json to hold it", |r| saved::load(&r.data.0).is_ok_and(|s| s.flows[0].phase == Phase::Build));
    // A failure is decided at once, with no worker and no file read.
    let api2 = server();
    let mut rig2 = Rig::new(&api2);
    rig2.flows.actions.push(Action::Create(request(&dir, Kind::Feature, None)));
    rig2.until("the second flow", |r| !r.sessions.saved.flows.is_empty());
    rig2.link.handoffs(
        &mut rig2.sessions,
        &mut rig2.flows,
        vec![("s1".into(), RunState::Failed("overloaded".into()))],
        &rig2.settings,
        Path::new("/skills"),
    );
    assert_eq!(rig2.sessions.saved.flows[0].waiting.as_deref(), Some("overloaded"));
    rig2.link.close();
    rig.link.close();
}
