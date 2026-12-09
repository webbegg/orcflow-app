//! The client against a fake server on loopback: a thread that reads each request and writes a
//! canned answer, so the tests see exactly what goes over the wire.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Duration;

use serde_json::{Value, json};

use super::{Client, Error, Event, PermissionReply};

/// `base64("opencode:secret")`.
const AUTH: &str = "Basic b3BlbmNvZGU6c2VjcmV0";

/// A request as the fake server read it.
struct Seen {
    method: String,
    path: String,
    headers: Vec<(String, String)>,
    body: String,
}

impl Seen {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
    }

    fn json(&self) -> Value {
        serde_json::from_str(&self.body).unwrap()
    }
}

fn read_request(stream: &TcpStream) -> Seen {
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader.read_line(&mut line).unwrap();
    let mut parts = line.split_whitespace();
    let method = parts.next().unwrap_or_default().to_owned();
    let path = parts.next().unwrap_or_default().to_owned();
    let mut headers = Vec::new();
    loop {
        line.clear();
        reader.read_line(&mut line).unwrap();
        let line = line.trim_end();
        if line.is_empty() {
            break;
        }
        if let Some((k, v)) = line.split_once(':') {
            headers.push((k.trim().to_owned(), v.trim().to_owned()));
        }
    }
    let length = headers.iter().find(|(k, _)| k.eq_ignore_ascii_case("content-length")).and_then(|(_, v)| v.parse().ok()).unwrap_or(0);
    let mut body = vec![0; length];
    reader.read_exact(&mut body).unwrap();
    Seen { method, path, headers, body: String::from_utf8(body).unwrap() }
}

/// A canned answer.
struct Reply(u16, &'static str, String);

fn ok(body: Value) -> Reply {
    Reply(200, "application/json", body.to_string())
}

fn fail(status: u16, text: &str) -> Reply {
    Reply(status, "text/plain", text.to_owned())
}

/// A server that answers its next connection with each reply in turn, one request per
/// connection, and reports each request it read.
fn fake(replies: Vec<Reply>) -> (Client, Receiver<Seen>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        for Reply(status, content_type, body) in replies {
            let Ok((mut stream, _)) = listener.accept() else { return };
            tx.send(read_request(&stream)).ok();
            let head =
                format!("HTTP/1.1 {status} X\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
            stream.write_all(head.as_bytes()).ok();
        }
    });
    (Client::new(&base, "secret"), rx)
}

/// A server whose connections each answer `status` and then write the chunks of an event stream,
/// pausing between them, and close. It reports each request it read.
fn fake_stream(connections: Vec<(u16, Vec<&'static str>)>) -> (Client, Receiver<Seen>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        for (status, chunks) in connections {
            let Ok((mut stream, _)) = listener.accept() else { return };
            tx.send(read_request(&stream)).ok();
            let content_type = if status == 200 { "text/event-stream" } else { "text/plain" };
            stream.write_all(format!("HTTP/1.1 {status} X\r\nContent-Type: {content_type}\r\nConnection: close\r\n\r\n").as_bytes()).ok();
            for chunk in chunks {
                stream.write_all(chunk.as_bytes()).ok();
                stream.flush().ok();
                thread::sleep(Duration::from_millis(30));
            }
        }
    });
    let client = Client::new(&base, "secret").with_reconnect(Duration::from_millis(10), Duration::from_millis(40));
    (client, rx)
}

fn seen_one(rx: &Receiver<Seen>) -> Seen {
    rx.recv_timeout(Duration::from_secs(5)).unwrap()
}

/// An address nothing listens on.
fn closed_client() -> Client {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    drop(listener);
    Client::new(&base, "secret")
}

fn frame(kind: &str, data: Value) -> String {
    format!("data: {}\n\n", json!({ "type": kind, "data": data }))
}

fn leak(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

fn event(kind: &str, data: Value) -> Event {
    Event { kind: kind.to_owned(), data }
}

/// Reads events until `want` have come, or the server has no more.
fn collect(client: &Client, want: usize) -> Vec<Event> {
    let stop = AtomicBool::new(false);
    let mut got = Vec::new();
    client.events(&stop, |e| {
        got.push(e);
        got.len() < want
    });
    got
}

#[test]
fn devflow_opencode_client_info_sends_basic_auth_and_parses_the_version() {
    let (client, rx) = fake(vec![ok(json!({ "version": "2.4.3", "hostname": "127.0.0.1", "pid": 7 }))]);
    let info = client.info().unwrap();
    assert_eq!((info.version.as_str(), info.hostname.as_deref()), ("2.4.3", Some("127.0.0.1")));
    let seen = seen_one(&rx);
    assert_eq!((seen.method.as_str(), seen.path.as_str()), ("GET", "/api/info"));
    assert_eq!(seen.header("authorization"), Some(AUTH));
}

#[test]
fn devflow_opencode_client_info_without_a_version_is_a_decode_error() {
    let (client, _rx) = fake(vec![ok(json!({ "hostname": "x" })), Reply(200, "text/html", "<html>".into())]);
    assert!(matches!(client.info(), Err(Error::Decode(_))));
    assert!(matches!(client.info(), Err(Error::Decode(_))));
}

#[test]
fn devflow_opencode_client_a_server_that_is_not_listening_is_a_transport_error() {
    assert!(matches!(closed_client().info(), Err(Error::Transport(_))));
}

#[test]
fn devflow_opencode_client_a_non_2xx_becomes_the_status_error_with_its_body() {
    let (client, _rx) = fake(vec![fail(401, "Unauthorized\n"), fail(500, ""), fail(404, "no such session")]);
    match client.info() {
        Err(Error::Status { status: 401, body }) => assert_eq!(body, "Unauthorized"),
        other => panic!("{other:?}"),
    }
    assert!(matches!(client.interrupt("s"), Err(Error::Status { status: 500, .. })));
    let err = client.interrupt("s").unwrap_err();
    assert!(matches!(&err, Error::Status { status: 404, body } if body == "no such session"));
    assert_eq!(err.to_string(), "opencode answered 404: no such session");
}

#[test]
fn devflow_opencode_client_a_redirect_is_a_status_error_and_is_not_followed() {
    let (client, rx) = fake(vec![fail(302, "")]);
    assert!(matches!(client.info(), Err(Error::Status { status: 302, .. })));
    seen_one(&rx);
    assert!(rx.recv_timeout(Duration::from_millis(100)).is_err());
}

#[test]
fn devflow_opencode_client_create_session_posts_the_directory_and_returns_the_id() {
    let (client, rx) = fake(vec![ok(json!({ "data": { "id": "ses_1", "title": "" } })), ok(json!({ "id": "ses_2" })), ok(json!({ "data": {} }))]);
    assert_eq!(client.create_session(std::path::Path::new("/work/my repo")).unwrap(), "ses_1");
    let seen = seen_one(&rx);
    assert_eq!((seen.method.as_str(), seen.path.as_str()), ("POST", "/api/session"));
    assert_eq!(seen.header("authorization"), Some(AUTH));
    assert_eq!(seen.header("content-type"), Some("application/json"));
    assert_eq!(seen.json(), json!({ "location": { "directory": "/work/my repo" } }));
    // A reply with the session at the top, and one with no id.
    assert_eq!(client.create_session(std::path::Path::new("/a")).unwrap(), "ses_2");
    assert!(matches!(client.create_session(std::path::Path::new("/a")), Err(Error::Decode(_))));
}

#[test]
fn devflow_opencode_client_prompt_switches_the_model_then_posts_the_text() {
    let (client, rx) = fake(vec![ok(json!({})), ok(json!({ "data": { "id": "msg_1" } }))]);
    client.prompt("ses_1", "claude-agent/sonnet", "hello there").unwrap();
    let switch = seen_one(&rx);
    assert_eq!((switch.method.as_str(), switch.path.as_str()), ("POST", "/api/session/ses_1/model"));
    assert_eq!(switch.header("authorization"), Some(AUTH));
    assert_eq!(switch.json(), json!({ "model": { "id": "sonnet", "providerID": "claude-agent" } }));
    let prompt = seen_one(&rx);
    assert_eq!((prompt.method.as_str(), prompt.path.as_str()), ("POST", "/api/session/ses_1/prompt"));
    assert_eq!(prompt.header("authorization"), Some(AUTH));
    assert_eq!(prompt.json(), json!({ "text": "hello there", "metadata": { "model": { "providerID": "claude-agent", "modelID": "sonnet" } } }));
}

#[test]
fn devflow_opencode_client_prompt_keeps_everything_after_the_first_slash_in_the_model_id() {
    let (client, rx) = fake(vec![ok(json!({})), ok(json!({}))]);
    client.prompt("s", "openrouter/anthropic/sonnet", "x").unwrap();
    assert_eq!(seen_one(&rx).json()["model"], json!({ "id": "anthropic/sonnet", "providerID": "openrouter" }));
}

#[test]
fn devflow_opencode_client_prompt_refuses_a_model_that_is_not_provider_slash_model() {
    let client = closed_client();
    for model in ["sonnet", "/sonnet", "claude-agent/", ""] {
        assert!(matches!(client.prompt("s", model, "x"), Err(Error::BadModel(m)) if m == model), "{model:?}");
    }
}

#[test]
fn devflow_opencode_client_a_failed_model_switch_stops_the_prompt() {
    let (client, rx) = fake(vec![fail(400, "unknown model"), ok(json!({}))]);
    assert!(matches!(client.prompt("s", "a/b", "x"), Err(Error::Status { status: 400, .. })));
    seen_one(&rx);
    assert!(rx.recv_timeout(Duration::from_millis(100)).is_err());
}

#[test]
fn devflow_opencode_client_interrupt_posts_an_empty_object() {
    let (client, rx) = fake(vec![Reply(204, "application/json", String::new())]);
    client.interrupt("ses_1").unwrap();
    let seen = seen_one(&rx);
    assert_eq!((seen.method.as_str(), seen.path.as_str()), ("POST", "/api/session/ses_1/interrupt"));
    assert_eq!(seen.header("authorization"), Some(AUTH));
    assert_eq!(seen.json(), json!({}));
}

#[test]
fn devflow_opencode_client_reply_permission_sends_the_decision() {
    let (client, rx) = fake(vec![ok(json!(true)), ok(json!(true)), ok(json!(true))]);
    for (reply, decision) in [(PermissionReply::Once, "once"), (PermissionReply::Always, "always"), (PermissionReply::Reject, "reject")] {
        client.reply_permission("ses_1", "per_9", reply).unwrap();
        let seen = seen_one(&rx);
        assert_eq!((seen.method.as_str(), seen.path.as_str()), ("POST", "/api/session/ses_1/permission/per_9/reply"));
        assert_eq!(seen.header("authorization"), Some(AUTH));
        assert_eq!(seen.json(), json!({ "decision": decision }));
    }
}

#[test]
fn devflow_opencode_client_reply_form_sends_the_answers() {
    let (client, rx) = fake(vec![ok(json!(true))]);
    client.reply_form("ses_1", "frm_2", &json!({ "pick": "green", "n": 2, "many": ["a", "b"] })).unwrap();
    let seen = seen_one(&rx);
    assert_eq!((seen.method.as_str(), seen.path.as_str()), ("POST", "/api/session/ses_1/form/frm_2/reply"));
    assert_eq!(seen.header("authorization"), Some(AUTH));
    assert_eq!(seen.json(), json!({ "answer": { "pick": "green", "n": 2, "many": ["a", "b"] } }));
}

#[test]
fn devflow_opencode_client_dismiss_form_is_a_delete_with_no_body() {
    let (client, rx) = fake(vec![Reply(204, "application/json", String::new())]);
    client.dismiss_form("ses_1", "frm_2").unwrap();
    let seen = seen_one(&rx);
    assert_eq!((seen.method.as_str(), seen.path.as_str()), ("DELETE", "/api/session/ses_1/form/frm_2"));
    assert_eq!(seen.header("authorization"), Some(AUTH));
    assert_eq!(seen.body, "");
}

#[test]
fn devflow_opencode_client_messages_gets_the_session_messages() {
    let (client, rx) = fake(vec![ok(json!({ "data": [{ "id": "m1" }, { "id": "m2" }] })), ok(json!([{ "id": "m3" }]))]);
    assert_eq!(client.messages("ses_1").unwrap(), vec![json!({ "id": "m1" }), json!({ "id": "m2" })]);
    let seen = seen_one(&rx);
    assert_eq!((seen.method.as_str(), seen.path.as_str()), ("GET", "/api/session/ses_1/message"));
    assert_eq!(seen.header("authorization"), Some(AUTH));
    assert_eq!(client.messages("ses_1").unwrap(), vec![json!({ "id": "m3" })]);
}

#[test]
fn devflow_opencode_client_an_id_cannot_add_a_path_segment_or_a_query() {
    let (client, rx) = fake(vec![ok(json!({}))]);
    client.interrupt("a/b?c").unwrap();
    assert_eq!(seen_one(&rx).path, "/api/session/a%2Fb%3Fc/interrupt");
}

#[test]
fn devflow_opencode_client_a_trailing_slash_on_the_base_url_is_ignored() {
    let (client, rx) = fake(vec![ok(json!({ "version": "1" }))]);
    let slashed = Client::new(&format!("{}/", client.base), "secret");
    slashed.info().unwrap();
    assert_eq!(seen_one(&rx).path, "/api/info");
}

#[test]
fn devflow_opencode_client_debug_does_not_print_the_password() {
    let client = Client::new("http://127.0.0.1:1", "hunter2");
    let shown = format!("{client:?}");
    assert!(!shown.contains("hunter2") && !shown.contains(&super::auth::basic_header("hunter2")), "{shown}");
}

#[test]
fn devflow_opencode_client_events_reads_the_stream_with_auth_and_skips_comments_and_heartbeats() {
    let (client, rx) = fake_stream(vec![(
        200,
        vec![
            ": hello\n\n",
            leak(frame("server.connected", json!({}))),
            leak(frame("server.heartbeat", json!(null))),
            leak(frame("session.created", json!({ "id": "ses_1" }))),
        ],
    )]);
    let got = collect(&client, 2);
    assert_eq!(got, vec![event("server.connected", json!({})), event("session.created", json!({ "id": "ses_1" }))]);
    let seen = seen_one(&rx);
    assert_eq!((seen.method.as_str(), seen.path.as_str()), ("GET", "/api/event"));
    assert_eq!(seen.header("authorization"), Some(AUTH));
    assert_eq!(seen.header("accept"), Some("text/event-stream"));
}

#[test]
fn devflow_opencode_client_events_reads_an_event_split_across_reads_with_crlf() {
    let (client, _rx) = fake_stream(vec![(200, vec!["data: {\"type\":\"x\",", "\"data\":{\"k\":", "1}}\r", "\n\r\n"])]);
    assert_eq!(collect(&client, 1), vec![event("x", json!({ "k": 1 }))]);
}

#[test]
fn devflow_opencode_client_events_reconnects_after_the_server_closes_the_stream() {
    let (client, rx) = fake_stream(vec![
        (200, vec![leak(frame("server.connected", json!({}))), leak(frame("a", json!({ "n": 1 })))]),
        (200, vec![leak(frame("server.connected", json!({}))), leak(frame("b", json!({ "n": 2 })))]),
    ]);
    let got = collect(&client, 4);
    let kinds: Vec<&str> = got.iter().map(|e| e.kind.as_str()).collect();
    assert_eq!(kinds, ["server.connected", "a", "server.connected", "b"]);
    assert_eq!(got[3].data, json!({ "n": 2 }));
    let (first, second) = (seen_one(&rx), seen_one(&rx));
    for seen in [first, second] {
        assert_eq!((seen.method.as_str(), seen.path.as_str()), ("GET", "/api/event"));
        assert_eq!(seen.header("authorization"), Some(AUTH));
    }
}

#[test]
fn devflow_opencode_client_events_reconnects_after_a_refused_connection_and_after_bad_json() {
    let (client, rx) = fake_stream(vec![(401, vec!["Unauthorized"]), (200, vec!["data: not json\n\n"]), (200, vec![leak(frame("ok", json!(1)))])]);
    assert_eq!(collect(&client, 1), vec![event("ok", json!(1))]);
    for _ in 0..3 {
        seen_one(&rx);
    }
}

#[test]
fn devflow_opencode_client_events_waits_for_a_server_that_comes_up_later() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    drop(listener);
    let client = Client::new(&format!("http://{addr}"), "secret").with_reconnect(Duration::from_millis(10), Duration::from_millis(40));
    let server = thread::spawn(move || {
        thread::sleep(Duration::from_millis(150));
        let listener = TcpListener::bind(addr).unwrap();
        let (mut stream, _) = listener.accept().unwrap();
        read_request(&stream);
        stream.write_all(b"HTTP/1.1 200 X\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n").unwrap();
        stream.write_all(frame("late", json!(true)).as_bytes()).unwrap();
        thread::sleep(Duration::from_millis(50));
    });
    assert_eq!(collect(&client, 1), vec![event("late", json!(true))]);
    server.join().unwrap();
}

#[test]
fn devflow_opencode_client_events_ends_when_the_callback_says_stop_without_reconnecting() {
    let (client, rx) = fake_stream(vec![(200, vec![leak(frame("one", json!(1)))]), (200, vec![leak(frame("two", json!(2)))])]);
    assert_eq!(collect(&client, 1), vec![event("one", json!(1))]);
    seen_one(&rx);
    assert!(rx.recv_timeout(Duration::from_millis(300)).is_err());
}

#[test]
fn devflow_opencode_client_events_ends_when_the_stop_flag_is_set() {
    let (client, _rx) = fake_stream(vec![(200, vec![leak(frame("one", json!(1))), leak(frame("two", json!(2))), leak(frame("three", json!(3)))])]);
    let stop = AtomicBool::new(false);
    let mut got = Vec::new();
    client.events(&stop, |e| {
        got.push(e.kind);
        stop.store(true, Ordering::Relaxed);
        true
    });
    assert_eq!(got, ["one"]);
}

#[test]
fn devflow_opencode_client_events_returns_at_once_when_stopped_before_it_starts() {
    let stop = AtomicBool::new(true);
    closed_client().events(&stop, |_| panic!("no event"));
}

#[test]
fn devflow_opencode_client_events_stops_between_reconnect_attempts() {
    let stop = std::sync::Arc::new(AtomicBool::new(false));
    let flag = stop.clone();
    let client = closed_client().with_reconnect(Duration::from_secs(60), Duration::from_secs(60));
    let setter = thread::spawn(move || {
        thread::sleep(Duration::from_millis(150));
        flag.store(true, Ordering::Relaxed);
    });
    // The pause is a minute, but the flag is seen within a slice of it.
    let started = std::time::Instant::now();
    client.events(&stop, |_| true);
    assert!(started.elapsed() < Duration::from_secs(5));
    setter.join().unwrap();
}

// --- the PTY routes (S12) ---

use super::pty::PtyCreate;

#[test]
fn devflow_terminals_client_a_create_debugs_without_its_env_values() {
    let env = std::collections::BTreeMap::from([("OPENCODE_PASSWORD".to_owned(), "s3cret-pw".to_owned())]);
    let raw = PtyCreate::program("/opt/oc/opencode", vec!["-s".into(), "ses_1".into()], env);
    let shown = format!("{raw:?}");
    assert!(!shown.contains("s3cret-pw"), "the password is not in {shown}");
    assert!(shown.contains("OPENCODE_PASSWORD") && shown.contains("/opt/oc/opencode"), "the names still are: {shown}");
}

#[test]
fn devflow_terminals_client_create_sends_the_command_args_and_env_in_the_directory() {
    let (client, rx) = fake(vec![ok(json!({ "data": { "id": "pty_1", "status": "running" } })), ok(json!({ "data": { "id": "pty_2" } }))]);
    // The raw view: a program with its args, and the password in its env.
    let env = [("OPENCODE_PASSWORD".to_owned(), "pw".to_owned())].into();
    let raw = PtyCreate::program("/opt/oc/opencode", vec!["--server".into(), "http://127.0.0.1:4096".into(), "-s".into(), "ses_1".into()], env);
    assert_eq!(client.pty_create(std::path::Path::new("/work/my repo"), &raw).unwrap(), "pty_1");
    let seen = seen_one(&rx);
    assert_eq!((seen.method.as_str(), seen.path.as_str()), ("POST", "/api/pty?location%5Bdirectory%5D=%2Fwork%2Fmy%20repo"));
    assert_eq!(seen.header("authorization"), Some(AUTH));
    assert_eq!(
        seen.json(),
        json!({
            "command": "/opt/oc/opencode",
            "args": ["--server", "http://127.0.0.1:4096", "-s", "ses_1"],
            "env": { "OPENCODE_PASSWORD": "pw" },
        })
    );
    // A shell names nothing: the server starts the user's own.
    assert_eq!(client.pty_create(std::path::Path::new("/work/p"), &PtyCreate::shell()).unwrap(), "pty_2");
    let seen = seen_one(&rx);
    assert_eq!((seen.method.as_str(), seen.path.as_str(), seen.json()), ("POST", "/api/pty?location%5Bdirectory%5D=%2Fwork%2Fp", json!({})));
}

#[test]
fn devflow_terminals_client_create_without_an_id_or_with_a_refusal_is_an_error() {
    let (client, _rx) = fake(vec![ok(json!({ "data": {} })), fail(500, "no shell")]);
    let dir = std::path::Path::new("/p");
    assert!(matches!(client.pty_create(dir, &PtyCreate::shell()), Err(Error::Decode(_))));
    assert!(matches!(client.pty_create(dir, &PtyCreate::shell()), Err(Error::Status { status: 500, .. })));
}

#[test]
fn devflow_terminals_client_size_is_put_as_cols_and_rows() {
    let (client, rx) = fake(vec![ok(json!({ "data": { "id": "pty_1" } }))]);
    client.pty_resize(std::path::Path::new("/work/p"), "pty_1", 100, 30).unwrap();
    let seen = seen_one(&rx);
    assert_eq!((seen.method.as_str(), seen.path.as_str()), ("PUT", "/api/pty/pty_1?location%5Bdirectory%5D=%2Fwork%2Fp"));
    assert_eq!(seen.header("content-type"), Some("application/json"));
    assert_eq!(seen.json(), json!({ "size": { "cols": 100, "rows": 30 } }));
}

#[test]
fn devflow_terminals_client_connect_token_names_the_websocket_url() {
    let (client, rx) = fake(vec![ok(json!({ "data": { "ticket": "t-1 2", "expires_in": 60 } })), ok(json!({ "data": {} }))]);
    let url = client.pty_connect_url(std::path::Path::new("/work/p"), "pty_1").unwrap();
    let seen = seen_one(&rx);
    assert_eq!((seen.method.as_str(), seen.path.as_str()), ("POST", "/api/pty/pty_1/connect-token?location%5Bdirectory%5D=%2Fwork%2Fp"));
    assert_eq!(seen.header("x-opencode-ticket"), Some("1"));
    assert_eq!(seen.header("authorization"), Some(AUTH));
    // `ws://`, the same host, the same folder, and the ticket (encoded).
    let host = client.base.strip_prefix("http://").unwrap();
    assert_eq!(url, format!("ws://{host}/api/pty/pty_1/connect?location%5Bdirectory%5D=%2Fwork%2Fp&ticket=t-1%202"));
    assert!(matches!(client.pty_connect_url(std::path::Path::new("/p"), "pty_1"), Err(Error::Decode(_))), "no ticket");
}

#[test]
fn devflow_terminals_client_remove_deletes_the_pty() {
    let (client, rx) = fake(vec![Reply(204, "text/plain", String::new())]);
    client.pty_remove(std::path::Path::new("/work/p"), "pty_1").unwrap();
    let seen = seen_one(&rx);
    assert_eq!((seen.method.as_str(), seen.path.as_str()), ("DELETE", "/api/pty/pty_1?location%5Bdirectory%5D=%2Fwork%2Fp"));
}
