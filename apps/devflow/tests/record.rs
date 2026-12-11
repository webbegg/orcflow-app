//! The fixture recorder (S4, T6; re-recorded in T7): runs seven scripted sessions on a real
//! `opencode serve` with the model `claude-agent/sonnet`, answers every request itself, and saves
//! each session's events, scrubbed, to `tests/fixtures/opencode/<scenario>.jsonl`, the replies of
//! the reads devflow makes after a reconnect to `routes.json`, and what it found in `NOTES.md`.
//!
//! It makes live model calls on the user's `claude-agent` credential, so it is `#[ignore]`d and
//! run by hand: `cargo test -p sleipnir-devflow --test record -- --ignored`. Nobody needs to be
//! present. The scrubber's own tests are not ignored.

#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used)]

#[path = "record/scrub.rs"]
mod scrub;
mod support;

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fmt::Write as _;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use sleipnir_devflow::client::{Client, Event, PermissionReply, auth};
use sleipnir_devflow::sidecar::env::{self, ProbeCmd};
use sleipnir_devflow::sidecar::{checks, group, serve};

use scrub::Scrubber;
use support::Tmp;

/// The model every scenario runs on.
const MODEL: &str = "claude-agent/sonnet";

/// How long one scenario may take before it is interrupted and saved as it is.
const SCENARIO_TIMEOUT: Duration = Duration::from_secs(240);

/// After a session's run ends, events still arriving this long are kept (usage, title).
const TRAILING: Duration = Duration::from_millis(1500);

/// How each scenario's requests are answered.
#[derive(Clone, Copy, PartialEq)]
enum Script {
    /// Every request is denied.
    DenyAll,
    /// Every permission request is allowed once.
    AllowOnce,
    /// A form is answered with this choice.
    Pick(&'static str),
    /// The run is interrupted after its first text.
    Interrupt,
}

struct Scenario {
    name: &'static str,
    prompt: String,
    script: Script,
    /// The model, when not [`MODEL`].
    model: &'static str,
}

/// The scenario that tries to make a run fail. Its file is written only if it did.
const FAILED: &str = "failed";

/// A model id the provider does not have, to make a run fail (S5).
const NO_SUCH_MODEL: &str = "claude-agent/devflow-no-such-model";

fn scenarios(external: &Path) -> Vec<Scenario> {
    let s = |name, prompt: &str, script| Scenario { name, prompt: prompt.to_owned(), script, model: MODEL };
    vec![
        Scenario { name: FAILED, prompt: "Say hi.".to_owned(), script: Script::DenyAll, model: NO_SUCH_MODEL },
        s("tool", "Read README.md and tell me its first line.", Script::DenyAll),
        s("permission", "Append a line 'hello' to README.md.", Script::AllowOnce),
        s("form", "Use the question tool to ask me to pick one of: red, green. Then reply with my pick.", Script::Pick("green")),
        // Allowed, not denied: on a Deny opencode 2.4.3 interrupts the subagent's run (reason
        // `shutdown`) and cancels its job, so the parent never reports back (T7's first re-record).
        s("subagent", "Use a subagent to count the files in this folder, then report the number.", Script::AllowOnce),
        s("interrupt", "Count slowly from 1 to 200, one number per line.", Script::Interrupt),
        s("external-read", &format!("Read the file {} and tell me its first line.", external.display()), Script::DenyAll),
    ]
}

/// What one scenario recorded.
struct Recording {
    events: Vec<Event>,
    /// The session ids seen: the scenario's own first, then any sub-session.
    sessions: Vec<String>,
    /// How the run ended: the `session.execution.*` kind, or `timed out`.
    end: String,
    /// What the scenario answered, in order: `permission <action>: once` and so on.
    answers: Vec<String>,
    /// The assistant's text at the end, from `GET …/message`.
    reply: String,
    /// For each subagent job that ended: its status, and whether its parent ran again after it.
    jobs: Vec<(String, bool)>,
    /// The root session's messages at the end, as `GET …/message` gives them.
    messages: Vec<Value>,
}

/// The reads S5 makes after a reconnect, and what the server answered each, keyed by route.
type Routes = BTreeMap<String, Value>;

/// What [`record`] needs to read routes on the server itself.
struct Reads<'a> {
    port: u16,
    password: &'a str,
}

impl Reads<'_> {
    /// Reads `path` once into `routes` under `route`, unless it was read already.
    fn once(&self, routes: &mut Routes, route: &str, path: &str) {
        if !routes.contains_key(route) {
            routes.insert(route.to_owned(), get_raw(self.port, self.password, path));
        }
    }
}

#[test]
#[ignore = "live model calls on the user's claude-agent credential; run by hand (T6)"]
fn devflow_record_fixtures() {
    let tmp = Tmp::new();
    let root = tmp.path().canonicalize().unwrap();
    let repo = root.join("repo");
    let (skills, agents, config_dir) = (root.join("skills"), root.join("agents"), root.join("config"));
    for dir in [&repo, &skills, &agents, &config_dir] {
        std::fs::create_dir_all(dir).unwrap();
    }
    std::fs::write(repo.join("README.md"), "# demo\n").unwrap();
    git(&repo, &["init", "-q"]);
    git(&repo, &["add", "README.md"]);
    git(&repo, &["-c", "user.name=devflow", "-c", "user.email=devflow@example.invalid", "-c", "commit.gpgsign=false", "commit", "-q", "-m", "demo"]);
    let external = root.join("other/.scratch/demo/issues/01-x.md");
    std::fs::create_dir_all(external.parent().unwrap()).unwrap();
    std::fs::write(&external, "ticket one\n").unwrap();

    // `opencode` from the login shell's PATH, checked against D17, as the app finds it.
    let probe = ProbeCmd::login_shell(std::env::var_os("SHELL").as_deref());
    let live = env::live_env(env::probe_env(&probe, Duration::from_secs(5)), env::process_env());
    let ready = checks::run("opencode", &live, &skills, Duration::from_secs(10))
        .unwrap_or_else(|problem| panic!("opencode from PATH can't record: {problem:?}"));
    eprintln!("recording with {} ({:?})", ready.binary.display(), ready.version);

    let password_var = which_password_var(&ready.binary, &live, &config_dir, &root);

    let password = serve::new_password().unwrap();
    let mut serve_env = serve::serve_env(&password, &skills, &agents);
    let config = recorder_config(&serve_env);
    for (name, value) in &mut serve_env {
        if name == serve::CONFIG_VAR {
            value.clone_from(&config);
        }
    }
    let port = serve::free_port().unwrap();
    let server = Server::start(&ready.binary, port, &live, &serve_env, &config_dir, &repo, &root.join("server.log"));
    let client = Client::new(&format!("http://{}:{port}", serve::HOST), &password);
    let info = wait_for_info(&client).unwrap_or_else(|| panic!("the server did not answer /api/info: {}", server.log_tail()));
    let accepted = accepted_permissions(&get_json(port, &password, "/api/config"));

    let (tx, rx) = mpsc::channel();
    let stop = Arc::new(AtomicBool::new(false));
    let reader = {
        let (client, stop) = (client.clone(), stop.clone());
        std::thread::spawn(move || client.events(&stop, |event| tx.send(event).is_ok()))
    };
    // A session created before the stream is connected would miss its `session.created`.
    let connected = rx.recv_timeout(Duration::from_secs(10)).map(|e| e.kind).unwrap_or_default();
    assert_eq!(connected, "server.connected", "the event stream did not connect");

    let mut recordings = Vec::new();
    let mut routes = Routes::new();
    let reads = Reads { port, password: &password };
    for scenario in scenarios(&external) {
        eprintln!("scenario {}", scenario.name);
        let recording = record(&client, &rx, &repo, &scenario, &reads, &mut routes);
        eprintln!("  {} events, end {}", recording.events.len(), recording.end);
        if scenario.name == "tool" && recording.end != "session.execution.succeeded" {
            panic!(
                "the first session did not succeed ({}); is the claude-agent credential found with OPENCODE_CONFIG_DIR set to an empty folder? reply: {:?}; events: {:?}",
                recording.end,
                recording.reply,
                kinds(&recording.events)
            );
        }
        recordings.push((scenario, recording));
    }
    stop.store(true, Ordering::Relaxed);
    drop(server);
    let _ = reader.join();
    // A failed run (a credit or rate limit, say) is no fixture: nothing is written. The `failed`
    // scenario is kept only if its run failed; NOTES.md says how it ended otherwise.
    for (scenario, recording) in recordings.iter().filter(|(s, _)| s.name != FAILED) {
        let want = if scenario.script == Script::Interrupt { "session.execution.interrupted" } else { "session.execution.succeeded" };
        assert_eq!(recording.end, want, "{} ended {}; reply: {:?}", scenario.name, recording.end, recording.reply);
    }

    let home = std::env::var("HOME").unwrap_or_default();
    let temp = std::env::temp_dir();
    let mut paths: Vec<(String, &str)> = Vec::new();
    for (path, name) in [(&repo, "<repo>"), (&root, "<tmp>"), (&tmp.0, "<tmp>"), (&temp, "<tmpdir>")] {
        let text = path.to_string_lossy().trim_end_matches('/').to_owned();
        // `subpath` fields spell a folder relative to the root, without its leading `/`.
        paths.push((text.trim_start_matches('/').to_owned(), name));
        paths.push((text, name));
    }
    paths.push((temp.canonicalize().unwrap().to_string_lossy().trim_end_matches('/').to_owned(), "<tmpdir>"));
    paths.push((home, "<home>"));
    // A short or generic name would be replaced inside ordinary words.
    if let Some(host) = info.hostname.as_ref().filter(|h| h.len() >= 6 && *h != "localhost") {
        paths.push((host.clone(), "<host>"));
    }
    paths.push((password.clone(), "<password>"));
    let mut scrubber = Scrubber::new(&paths);
    for (_, recording) in &recordings {
        recording.events.iter().for_each(|event| scrubber.learn(&event.data));
        recording.messages.iter().for_each(|message| scrubber.learn(message));
    }
    routes.values().for_each(|reply| scrubber.learn(reply));

    let out = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/opencode");
    std::fs::create_dir_all(&out).unwrap();
    for file in [format!("{FAILED}.jsonl"), format!("{FAILED}.messages.json")] {
        let _ = std::fs::remove_file(out.join(file));
    }
    let kept = |s: &Scenario, r: &Recording| s.name != FAILED || r.end == "session.execution.failed";
    for (scenario, recording) in recordings.iter().filter(|(s, r)| kept(s, r)) {
        let mut lines = String::new();
        for event in &recording.events {
            let line = scrubber.value(&json!({ "type": event.kind, "data": event.data }));
            lines.push_str(&line.to_string());
            lines.push('\n');
        }
        assert!(!lines.contains(&password), "the password is in {}", scenario.name);
        std::fs::write(out.join(format!("{}.jsonl", scenario.name)), lines).unwrap();
        let messages = serde_json::to_string_pretty(&scrubber.value(&Value::Array(recording.messages.clone()))).unwrap() + "\n";
        assert!(!messages.contains(&password), "the password is in {}'s messages", scenario.name);
        std::fs::write(out.join(format!("{}.messages.json", scenario.name)), messages).unwrap();
    }
    let routes_text = serde_json::to_string_pretty(&scrubber.value(&Value::Object(routes.into_iter().collect()))).unwrap() + "\n";
    assert!(!routes_text.contains(&password), "the password is in routes.json");
    std::fs::write(out.join("routes.json"), routes_text).unwrap();
    let notes = notes(&info.version, &password_var, port, &config, &accepted, &recordings, &mut scrubber);
    // Answers, error text and log lines go into the notes too: scrub all of it.
    let notes = scrubber.text(&notes);
    assert!(!notes.contains(&password), "the password is in NOTES.md");
    std::fs::write(out.join("NOTES.md"), notes).unwrap();
}

/// Runs one scenario on a new session in `repo`: sends its prompt, answers what it asks, and
/// collects the events of its session and of any session it starts until its run has ended and
/// no session of it has run for [`TRAILING`] (a background subagent reports back to its parent
/// in a later run of it).
fn record(client: &Client, rx: &Receiver<Event>, repo: &Path, scenario: &Scenario, reads: &Reads, routes: &mut Routes) -> Recording {
    let session = client.create_session(repo).unwrap();
    let mut tracked: Vec<String> = vec![session.clone()];
    if let Err(e) = client.prompt(&session, scenario.model, &scenario.prompt) {
        let end = format!("prompt refused: {e}");
        return Recording {
            events: Vec::new(),
            sessions: tracked,
            end,
            answers: Vec::new(),
            reply: String::new(),
            jobs: Vec::new(),
            messages: Vec::new(),
        };
    }
    // Subagent jobs of the root by id: their status, and the index of the event that ended them.
    let mut jobs: BTreeMap<String, (String, Option<usize>)> = BTreeMap::new();
    let mut events = Vec::new();
    let mut answers = Vec::new();
    let mut interrupted = false;
    let until = Instant::now() + SCENARIO_TIMEOUT;
    let mut ended: Option<String> = None;
    // The sessions running now, and when the last of them stopped.
    let mut running: Vec<String> = Vec::new();
    let mut quiet_since = Instant::now();
    loop {
        // A job still running, or one that ended with no run of the root since, is waited for:
        // the root reports back in a run of its own.
        let root_started_last =
            events.iter().rposition(|e: &Event| e.kind == "session.execution.started" && session_of(&e.data).as_deref() == Some(&session));
        let waiting_job = jobs
            .values()
            .any(|(status, end)| status == "running" || (status != "cancelled" && end.is_some_and(|at| root_started_last.is_none_or(|s| s < at))));
        let settled = ended.is_some() && running.is_empty() && !waiting_job;
        let deadline = if settled { (quiet_since + TRAILING).min(until) } else { until };
        let Some(left) = deadline.checked_duration_since(Instant::now()) else { break };
        let event = match rx.recv_timeout(left) {
            Ok(event) => event,
            Err(RecvTimeoutError::Timeout) => break,
            Err(RecvTimeoutError::Disconnected) => panic!("the event reader stopped"),
        };
        // Events sent while the stream was down are lost: this recording is not complete.
        assert_ne!(event.kind, "server.connected", "the event stream reconnected during {}; record again", scenario.name);
        if event.kind == "session.created"
            && let Some(child) = event.data["sessionID"].as_str()
            && !tracked.iter().any(|s| s == child)
            && mentions(&event.data, &tracked)
        {
            tracked.push(child.to_owned());
        }
        let Some(of) = session_of(&event.data) else { continue };
        if !tracked.contains(&of) {
            continue;
        }
        match event.kind.as_str() {
            "session.execution.started" if of == session => {
                reads.once(routes, "GET /api/session/active", "/api/session/active");
            }
            "experimental.job.updated" => {
                let info = &event.data["info"];
                if info["kind"] == "subagent"
                    && info["sessionID"].as_str() == Some(&session)
                    && let (Some(id), Some(status)) = (info["id"].as_str(), info["status"].as_str())
                {
                    if status == "running" {
                        reads.once(routes, "GET /api/experimental/job", "/api/experimental/job");
                    }
                    let end = (status != "running").then_some(events.len());
                    jobs.insert(id.to_owned(), (status.to_owned(), end));
                }
            }
            "permission.asked" => {
                reads.once(routes, "GET /api/session/{session}/permission", &format!("/api/session/{of}/permission"));
                let request = request(&event.data, "permission");
                let reply = if scenario.script == Script::AllowOnce { PermissionReply::Once } else { PermissionReply::Reject };
                let action = request["action"].as_str().or(request["permission"].as_str()).unwrap_or("?").to_owned();
                let id = request["id"].as_str().unwrap_or_default();
                let sent = client.reply_permission(&of, id, reply);
                answers.push(format!("permission {action}: {reply:?}{}", sent.err().map(|e| format!(" (failed: {e})")).unwrap_or_default()));
            }
            "form.created" => {
                reads.once(routes, "GET /api/session/{session}/form", &format!("/api/session/{of}/form"));
                let form = request(&event.data, "form");
                let id = form["id"].as_str().unwrap_or_default();
                let sent = match scenario.script {
                    Script::Pick(choice) => {
                        let answer = form_answer(form, choice);
                        answers.push(format!("form: {answer}"));
                        client.reply_form(&of, id, &answer)
                    }
                    _ => {
                        answers.push("form: dismissed".to_owned());
                        client.dismiss_form(&of, id)
                    }
                };
                if let Err(e) = sent {
                    answers.push(format!("  (failed: {e})"));
                }
            }
            "session.text.delta" if scenario.script == Script::Interrupt && !interrupted => {
                interrupted = true;
                let sent = client.interrupt(&session);
                answers.push(format!("interrupt after the first text{}", sent.err().map(|e| format!(" (failed: {e})")).unwrap_or_default()));
            }
            _ => {}
        }
        if event.kind == "session.execution.started" {
            if !running.contains(&of) {
                running.push(of.clone());
            }
        } else if event.kind.starts_with("session.execution.") {
            running.retain(|s| *s != of);
            quiet_since = Instant::now();
            if of == session {
                ended = Some(event.kind.clone());
            }
        }
        events.push(event);
    }
    // A report-back that never came is noted, not waited for past the timeout.
    let end = match ended {
        Some(kind) if running.is_empty() && !jobs.values().any(|(status, _)| status == "running") => kind,
        _ => {
            let _ = client.interrupt(&session);
            "timed out".to_owned()
        }
    };
    let root_starts: Vec<usize> = events
        .iter()
        .enumerate()
        .filter(|(_, e)| e.kind == "session.execution.started" && session_of(&e.data).as_deref() == Some(&session))
        .map(|(i, _)| i)
        .collect();
    let jobs = jobs.into_values().map(|(status, end)| (status, end.is_some_and(|at| root_starts.iter().any(|s| *s > at)))).collect();
    reads.once(routes, "GET /api/session/{session}/message?limit=20&order=desc", &format!("/api/session/{session}/message?limit=20&order=desc"));
    let (reply, messages) = match client.messages(&session) {
        Ok(m) => (assistant_text(&m), m),
        Err(e) => (format!("(messages failed: {e})"), Vec::new()),
    };
    Recording { events, sessions: tracked, end, answers, reply, jobs, messages }
}

/// The session an event belongs to: `sessionID` in its data, or in the request it carries.
fn session_of(data: &Value) -> Option<String> {
    let direct = data["sessionID"].as_str();
    let nested = || data.as_object()?.values().find_map(|v| v["sessionID"].as_str());
    direct.or_else(nested).map(str::to_owned)
}

/// Whether any string in `data` other than its own `sessionID` names a tracked session (a
/// sub-session's parent).
fn mentions(data: &Value, tracked: &[String]) -> bool {
    match data {
        Value::String(s) => tracked.iter().any(|t| t == s),
        Value::Array(items) => items.iter().any(|v| mentions(v, tracked)),
        Value::Object(map) => map.iter().any(|(k, v)| k != "sessionID" && mentions(v, tracked)),
        _ => false,
    }
}

/// The request inside an event: `data.<key>` when it is an object, else `data` itself.
fn request<'a>(data: &'a Value, key: &str) -> &'a Value {
    if data[key].is_object() { &data[key] } else { data }
}

/// An answer to every field of `form`: the option that names `choice` (or the first), `true`,
/// `1`, or `choice` as text.
fn form_answer(form: &Value, choice: &str) -> Value {
    let mut answer = serde_json::Map::new();
    for field in form["fields"].as_array().into_iter().flatten() {
        let Some(key) = field["key"].as_str() else { continue };
        let options = field["options"].as_array().cloned().unwrap_or_default();
        let named = |o: &&Value| [&o["value"], &o["label"]].iter().any(|v| v.as_str().is_some_and(|s| s.to_lowercase().contains(choice)));
        let picked = options.iter().find(named).or(options.first()).map(|o| o["value"].as_str().or(o["label"].as_str()).unwrap_or(choice).to_owned());
        let value = match (field["type"].as_str().unwrap_or(""), picked) {
            ("multiselect", Some(p)) => json!([p]),
            ("boolean", _) => json!(true),
            ("number" | "integer", _) => json!(1),
            (_, Some(p)) => json!(p),
            (_, None) => json!(choice),
        };
        answer.insert(key.to_owned(), value);
    }
    Value::Object(answer)
}

/// The text of the session's assistant messages, joined.
fn assistant_text(messages: &[Value]) -> String {
    fn texts(v: &Value, out: &mut Vec<String>) {
        match v {
            Value::Object(map) => {
                for (k, item) in map {
                    match item {
                        Value::String(s) if k == "text" => out.push(s.clone()),
                        _ => texts(item, out),
                    }
                }
            }
            Value::Array(items) => items.iter().for_each(|i| texts(i, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for message in messages.iter().filter(|m| m["type"] == "assistant" || m["role"] == "assistant" || m["info"]["role"] == "assistant") {
        texts(message, &mut out);
    }
    out.join(" ").trim().to_owned()
}

fn kinds(events: &[Event]) -> BTreeMap<String, usize> {
    let mut out = BTreeMap::new();
    for event in events {
        *out.entry(event.kind.clone()).or_insert(0) += 1;
    }
    out
}

/// T5's `OPENCODE_CONFIG_CONTENT` with `edit: ask` and `bash: ask` added, so a permission
/// request appears.
fn recorder_config(serve_env: &[(String, String)]) -> String {
    let content = &serve_env.iter().find(|(name, _)| name == serve::CONFIG_VAR).expect("serve_env sets the config").1;
    let mut config: Value = serde_json::from_str(content).unwrap();
    config["permission"]["edit"] = json!("ask");
    config["permission"]["bash"] = json!("ask");
    config.to_string()
}

/// A `opencode serve` in its own process group, ended with the group when dropped.
struct Server {
    child: Child,
    log: PathBuf,
}

impl Server {
    fn start(binary: &Path, port: u16, live: &[(OsString, OsString)], extra: &[(String, String)], config_dir: &Path, cwd: &Path, log: &Path) -> Self {
        let mut cmd = Command::new(binary);
        cmd.args(serve::serve_args(port)).current_dir(cwd).env_clear();
        let ours = |k: &OsString| {
            serve::PASSWORD_VARS.iter().chain(&[serve::CONFIG_VAR, "OPENCODE_SERVER_USERNAME", "OPENCODE_CONFIG_DIR"]).any(|name| k == *name)
        };
        cmd.envs(live.iter().filter(|(k, _)| !ours(k)).map(|(k, v)| (k, v)));
        cmd.envs(extra.iter().map(|(k, v)| (k, v)));
        // The user's global config (permission rules, plugins, MCP servers) does not apply; their
        // stored credential still does.
        cmd.env("OPENCODE_CONFIG_DIR", config_dir);
        cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(std::fs::File::create(log).unwrap());
        cmd.process_group(0);
        Self { child: cmd.spawn().unwrap(), log: log.to_owned() }
    }

    fn log_tail(&self) -> String {
        let text = std::fs::read_to_string(&self.log).unwrap_or_default();
        text.lines().rev().take(20).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("\n")
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        group::end(self.child.id());
        let _ = self.child.wait();
    }
}

fn wait_for_info(client: &Client) -> Option<sleipnir_devflow::client::Info> {
    let until = Instant::now() + Duration::from_secs(15);
    while Instant::now() < until {
        if let Ok(info) = client.info() {
            return Some(info);
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    None
}

/// `GET path` on the server, its `data` (or the whole reply); `Null` if it failed.
fn get_json(port: u16, password: &str, path: &str) -> Value {
    let v = get_raw(port, password, path);
    if v["data"].is_null() { v } else { v["data"].clone() }
}

/// `GET path` on the server, its whole JSON reply; on an error, `{"error": <what>}`.
fn get_raw(port: u16, password: &str, path: &str) -> Value {
    let url = format!("http://{}:{port}{path}", serve::HOST);
    let agent =
        ureq::Agent::new_with_config(ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(10))).http_status_as_error(false).build());
    let reply = agent.get(&url).header("Authorization", auth::basic_header(password)).call();
    let mut reply = match reply {
        Ok(reply) => reply,
        Err(e) => return json!({ "error": e.to_string() }),
    };
    let status = reply.status().as_u16();
    let text = reply.body_mut().read_to_string().unwrap_or_default();
    let body = serde_json::from_str(&text).unwrap_or(Value::String(text));
    if status == 200 { body } else { json!({ "error": format!("HTTP {status}"), "body": body }) }
}

/// The permission rules the server took from its config: 2.4.x answers `GET /api/config` with
/// its sources, each document's rules under `info.permissions`.
fn accepted_permissions(config: &Value) -> Value {
    let sources = config.as_array().cloned().unwrap_or_default();
    Value::Array(sources.iter().filter_map(|s| s["info"]["permissions"].as_array()).flatten().cloned().collect())
}

/// Which password variable 2.4.x reads: a short-lived server gets a different password under
/// each name, and whichever one `/api/info` accepts is the one it read. No model call.
fn which_password_var(binary: &Path, live: &[(OsString, OsString)], config_dir: &Path, root: &Path) -> String {
    let (first, legacy) = (serve::new_password().unwrap(), serve::new_password().unwrap());
    let port = serve::free_port().unwrap();
    let vars = [(serve::PASSWORD_VARS[0].to_owned(), first.clone()), (serve::PASSWORD_VARS[1].to_owned(), legacy.clone())];
    let server = Server::start(binary, port, live, &vars, config_dir, root, &root.join("password-check.log"));
    let base = format!("http://{}:{port}", serve::HOST);
    let (a, b) = (Client::new(&base, &first), Client::new(&base, &legacy));
    let until = Instant::now() + Duration::from_secs(15);
    let found = loop {
        let (ok_a, ok_b) = (a.info().is_ok(), b.info().is_ok());
        match (ok_a, ok_b) {
            (true, true) => break "both (each accepted)".to_owned(),
            (true, false) => break format!("`{}` (with both set, only its value is accepted)", serve::PASSWORD_VARS[0]),
            (false, true) => break format!("`{}` (with both set, only its value is accepted)", serve::PASSWORD_VARS[1]),
            _ if Instant::now() > until => break format!("neither (no answer: {})", server.log_tail()),
            _ => std::thread::sleep(Duration::from_millis(250)),
        }
    };
    drop(server);
    found
}

fn git(repo: &Path, args: &[&str]) {
    let status = Command::new("git").args(args).current_dir(repo).stdout(Stdio::null()).status().unwrap();
    assert!(status.success(), "git {args:?} failed");
}

/// `NOTES.md`: what the recording shows, for D19 and for phase 2's plan.
fn notes(
    version: &str,
    password_var: &str,
    port: u16,
    config: &str,
    accepted: &Value,
    recordings: &[(Scenario, Recording)],
    scrubber: &mut Scrubber,
) -> String {
    let mut n = String::new();
    let count = |r: &Recording, pred: &dyn Fn(&str) -> bool| r.events.iter().filter(|e| pred(&e.kind)).count();
    let _ = writeln!(n, "# opencode fixtures\n");
    let _ = writeln!(
        n,
        "Recorded by `devflow_record_fixtures` (`apps/devflow/tests/record.rs`), run with\n`cargo test -p sleipnir-devflow --test record -- --ignored`. Each `<scenario>.jsonl` holds the\nevents of one scenario's session and its sub-sessions, one `{{\"type\", \"data\"}}` per line, as\nthe client's event reader passes them on; paths, ids and timestamps are scrubbed.\n"
    );
    let _ = writeln!(n, "## Server\n");
    let _ = writeln!(n, "- opencode {version}, model `{MODEL}`.");
    let _ = writeln!(n, "- The password variable 2.4.x reads: {password_var}.");
    let _ = writeln!(n, "- `OPENCODE_CONFIG_DIR` was an empty temp folder, so the user's global config did not apply.\n");
    let _ = writeln!(n, "## D19: what `claude-agent` sessions emitted\n");
    let _ = writeln!(n, "| scenario | events | tool | permission | form | sub-sessions | end |");
    let _ = writeln!(n, "| --- | --- | --- | --- | --- | --- | --- |");
    for (s, r) in recordings {
        let _ = writeln!(
            n,
            "| {} | {} | {} | {} | {} | {} | `{}` |",
            s.name,
            r.events.len(),
            count(r, &|k| k.starts_with("session.tool.")),
            count(r, &|k| k.starts_with("permission.")),
            count(r, &|k| k.starts_with("form.")),
            r.sessions.len() - 1,
            r.end
        );
    }
    let _ = writeln!(n, "\n## Run ends (S5)\n");
    if let Some((_, r)) = recordings.iter().find(|(s, _)| s.name == FAILED) {
        if r.end == "session.execution.failed" {
            let _ = writeln!(n, "- `failed.jsonl`: a prompt on the model `{NO_SUCH_MODEL}` made the run fail.");
        } else {
            let _ = writeln!(
                n,
                "- No input made a run fail: a prompt on the model `{NO_SUCH_MODEL}` ended `{}`, so there is no `failed.jsonl`; the Failed row is tested on a hand-written event.",
                r.end
            );
        }
    }
    for (s, r) in recordings {
        for (status, again) in &r.jobs {
            let _ = writeln!(
                n,
                "- `{}`: a subagent job ended `{status}`; the parent {} after it.",
                s.name,
                if *again { "ran again (it reported back)" } else { "did not run again" }
            );
        }
    }
    let _ = writeln!(
        n,
        "- `routes.json` holds what the server answered to the reads devflow makes after a reconnect, each once, while the thing it lists was pending."
    );
    let _ = writeln!(n, "\n## Each scenario\n");
    for (s, r) in recordings {
        let _ = writeln!(n, "### {}\n", s.name);
        let _ = writeln!(n, "- Prompt: \"{}\"", scrubber.text(&s.prompt));
        let answers = if r.answers.is_empty() { "none".to_owned() } else { r.answers.join("; ") };
        let _ = writeln!(n, "- Answered: {answers}");
        let reply: String = scrubber.text(&r.reply).chars().take(300).collect();
        let _ = writeln!(n, "- Reply: \"{}\"", reply.replace('\n', " "));
        let kinds: Vec<String> = kinds(&r.events).into_iter().map(|(k, c)| format!("`{k}` {c}")).collect();
        let _ = writeln!(n, "- Event kinds: {}\n", kinds.join(", "));
    }
    let _ = writeln!(n, "## Config passed\n");
    let _ = writeln!(n, "- Arguments: `{}`", serve::serve_args(port).join(" ").replace(&port.to_string(), "<port>"));
    let _ = writeln!(n, "- `OPENCODE_PASSWORD`, `OPENCODE_SERVER_PASSWORD`: the run's password (removed here).");
    let config = scrubber.text(config);
    let _ = writeln!(n, "- `OPENCODE_CONFIG_CONTENT`:\n\n```json\n{}\n```\n", pretty(&config));
    let _ = writeln!(n, "## `external_directory`\n");
    let permission = scrubber.value(accepted);
    let _ = writeln!(
        n,
        "The rules the server took from `OPENCODE_CONFIG_CONTENT` (`GET /api/config` lists its config sources; a document's rules are under `info.permissions`, and `bash` became the action `shell`):\n\n```json\n{}\n```\n",
        pretty(&permission.to_string())
    );
    if let Some((_, r)) = recordings.iter().find(|(s, _)| s.name == "external-read") {
        let asked = count(r, &|k| k == "permission.asked");
        let read = r.reply.contains("ticket one");
        let _ = writeln!(
            n,
            "Scenario 6's nested read of `.scratch/demo/issues/01-x.md` in another folder: {asked} permission request(s); the reply {} `ticket one`.",
            if read { "quotes" } else { "does not quote" }
        );
    }
    n
}

fn pretty(json_text: &str) -> String {
    serde_json::from_str::<Value>(json_text).ok().and_then(|v| serde_json::to_string_pretty(&v).ok()).unwrap_or_else(|| json_text.to_owned())
}
