//! A fake opencode API for the session tests: each request is answered from a table of routes
//! (`"GET /api/session/active"` → status and JSON) and recorded. Stops when dropped.

#![allow(dead_code, clippy::unwrap_used, clippy::expect_used)]

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::Value;
use sleipnir_devflow::client::Client;

/// One request the fake saw: `"POST /api/session/s1/prompt"` and its JSON body.
#[derive(Clone, Debug, PartialEq)]
pub struct Seen {
    pub route: String,
    pub body: Value,
}

/// What the fake does with a PTY's WebSocket (`GET …/connect?…`), once [`FakeApi::with_ws`] says it
/// takes them: the text frames it sends on connecting, and the data frames it receives.
#[derive(Default)]
struct Ws {
    enabled: bool,
    frames: Vec<String>,
    received: Vec<Vec<u8>>,
}

pub struct FakeApi {
    pub client: Client,
    /// The server's address, `http://127.0.0.1:<port>`.
    pub url: String,
    routes: Arc<Mutex<HashMap<String, (u16, Value)>>>,
    seen: Arc<Mutex<Vec<Seen>>>,
    stop: Arc<AtomicBool>,
    ws: Arc<Mutex<Ws>>,
    /// The sessions [`FakeApi::with_sessions`] made so far; `None` while it is off.
    made: Arc<Mutex<Option<u32>>>,
}

/// What [`FakeApi::with_sessions`] answers for a route the table lacks, if anything: a new session
/// id for `POST /api/session`, and 200 for any session's model, prompt and interrupt.
fn auto_reply(made: &Mutex<Option<u32>>, route: &str) -> Option<(u16, Value)> {
    let mut made = made.lock().unwrap();
    let n = made.as_mut()?;
    if route == "POST /api/session" {
        *n += 1;
        return Some((200, serde_json::json!({ "data": { "id": format!("s{n}") } })));
    }
    let rest = route.strip_prefix("POST /api/session/")?;
    ["/model", "/prompt", "/interrupt"].iter().any(|end| rest.ends_with(end)).then_some((200, Value::Null))
}

/// Whether the request on `stream` is a PTY's WebSocket upgrade, read without consuming it.
fn is_pty_connect(stream: &TcpStream) -> bool {
    stream.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
    let mut buf = [0u8; 512];
    for _ in 0..100 {
        let n = stream.peek(&mut buf).unwrap_or(0);
        if let Some(end) = buf[..n].iter().position(|b| *b == b'\n') {
            let line = String::from_utf8_lossy(&buf[..end]);
            return line.starts_with("GET /api/pty/") && line.contains("/connect?");
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    false
}

/// Serves one WebSocket: records the request, sends the configured frames, records what comes.
fn serve_ws(stream: TcpStream, seen: &Mutex<Vec<Seen>>, ws: &Mutex<Ws>, stop: &AtomicBool) {
    stream.set_read_timeout(Some(Duration::from_millis(50))).unwrap();
    let mut route = String::new();
    let record = |req: &tungstenite::handshake::server::Request, resp: tungstenite::handshake::server::Response| {
        route = format!("GET {}", req.uri());
        Ok(resp)
    };
    let Ok(mut socket) = tungstenite::accept_hdr(stream, record) else { return };
    seen.lock().unwrap().push(Seen { route, body: Value::Null });
    for frame in ws.lock().unwrap().frames.clone() {
        socket.send(tungstenite::Message::text(frame)).unwrap();
    }
    while !stop.load(Ordering::SeqCst) {
        match socket.read() {
            Ok(tungstenite::Message::Binary(data)) => ws.lock().unwrap().received.push(data.to_vec()),
            Ok(tungstenite::Message::Text(data)) => ws.lock().unwrap().received.push(data.as_bytes().to_vec()),
            Ok(tungstenite::Message::Close(_)) | Err(tungstenite::Error::ConnectionClosed | tungstenite::Error::AlreadyClosed) => return,
            Err(tungstenite::Error::Io(e)) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {}
            Err(_) => return,
            Ok(_) => {}
        }
    }
}

impl FakeApi {
    /// A fake answering each of `routes` (`"METHOD /path"`, with the query) with its status and
    /// JSON; anything else is a 404.
    pub fn new(routes: &[(&str, u16, Value)]) -> FakeApi {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        listener.set_nonblocking(true).unwrap();
        let table: HashMap<String, (u16, Value)> = routes.iter().map(|(r, s, v)| ((*r).to_owned(), (*s, v.clone()))).collect();
        let routes = Arc::new(Mutex::new(table));
        let seen = Arc::new(Mutex::new(Vec::new()));
        let stop = Arc::new(AtomicBool::new(false));
        let ws = Arc::new(Mutex::new(Ws::default()));
        let made = Arc::new(Mutex::new(None));
        let (r, s, flag, w, m) = (routes.clone(), seen.clone(), stop.clone(), ws.clone(), made.clone());
        std::thread::spawn(move || {
            while !flag.load(Ordering::SeqCst) {
                let Ok((stream, _)) = listener.accept() else {
                    std::thread::sleep(Duration::from_millis(5));
                    continue;
                };
                stream.set_nonblocking(false).unwrap();
                if w.lock().unwrap().enabled && is_pty_connect(&stream) {
                    let (s, w, flag) = (s.clone(), w.clone(), flag.clone());
                    std::thread::spawn(move || serve_ws(stream, &s, &w, &flag));
                    continue;
                }
                let mut reader = BufReader::new(&stream);
                let mut first = String::new();
                reader.read_line(&mut first).unwrap();
                let mut length = 0usize;
                let mut line = String::new();
                while reader.read_line(&mut line).is_ok_and(|n| n > 0) {
                    if let Some(v) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                        length = v.trim().parse().unwrap_or(0);
                    }
                    if line.trim_end().is_empty() {
                        break;
                    }
                    line.clear();
                }
                let mut body = vec![0u8; length];
                reader.read_exact(&mut body).unwrap();
                let mut parts = first.split_whitespace();
                let route = format!("{} {}", parts.next().unwrap_or(""), parts.next().unwrap_or(""));
                let body = serde_json::from_slice(&body).unwrap_or(Value::Null);
                s.lock().unwrap().push(Seen { route: route.clone(), body });
                let listed = r.lock().unwrap().get(&route).cloned();
                let (status, reply) = listed.or_else(|| auto_reply(&m, &route)).unwrap_or((404, Value::String("not found".into())));
                let text = reply.to_string();
                let out = format!(
                    "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
                    text.len()
                );
                let _ = (&stream).write_all(out.as_bytes());
            }
        });
        let url = format!("http://127.0.0.1:{port}");
        FakeApi { client: Client::new(&url, "pw"), url, routes, seen, stop, ws, made }
    }

    /// Answers every `POST /api/session` the table lacks with a new id (`s1`, `s2`, …), and any
    /// session's model, prompt and interrupt with 200.
    pub fn with_sessions(self) -> FakeApi {
        *self.made.lock().unwrap() = Some(0);
        self
    }

    /// Takes a PTY's WebSocket from now on, sending `frames` (text) when one connects.
    pub fn with_ws(self, frames: &[&str]) -> FakeApi {
        *self.ws.lock().unwrap() = Ws { enabled: true, frames: frames.iter().map(|f| (*f).to_owned()).collect(), received: Vec::new() };
        self
    }

    /// What the WebSocket clients sent, one entry per frame.
    pub fn ws_received(&self) -> Vec<Vec<u8>> {
        self.ws.lock().unwrap().received.clone()
    }

    /// Answers `route` with `status` and `reply` from now on.
    pub fn set(&self, route: &str, status: u16, reply: Value) {
        self.routes.lock().unwrap().insert(route.to_owned(), (status, reply));
    }

    /// The routes requested so far, in order.
    pub fn routes(&self) -> Vec<String> {
        self.seen.lock().unwrap().iter().map(|s| s.route.clone()).collect()
    }

    /// The requests so far.
    pub fn seen(&self) -> Vec<Seen> {
        self.seen.lock().unwrap().clone()
    }

    /// The writes (non-GET requests) so far.
    pub fn writes(&self) -> Vec<Seen> {
        self.seen().into_iter().filter(|s| !s.route.starts_with("GET ")).collect()
    }
}

impl Drop for FakeApi {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}
