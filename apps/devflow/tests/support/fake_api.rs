//! A fake opencode API for the session tests: each request is answered from a table of routes
//! (`"GET /api/session/active"` → status and JSON) and recorded. Stops when dropped.

#![allow(dead_code, clippy::unwrap_used, clippy::expect_used)]

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use orcflow_devflow::client::Client;
use serde_json::Value;

/// One request the fake saw: `"POST /api/session/s1/prompt"` and its JSON body.
#[derive(Clone, Debug, PartialEq)]
pub struct Seen {
    pub route: String,
    pub body: Value,
}

pub struct FakeApi {
    pub client: Client,
    routes: Arc<Mutex<HashMap<String, (u16, Value)>>>,
    seen: Arc<Mutex<Vec<Seen>>>,
    stop: Arc<AtomicBool>,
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
        let (r, s, flag) = (routes.clone(), seen.clone(), stop.clone());
        std::thread::spawn(move || {
            while !flag.load(Ordering::SeqCst) {
                let Ok((stream, _)) = listener.accept() else {
                    std::thread::sleep(Duration::from_millis(5));
                    continue;
                };
                stream.set_nonblocking(false).unwrap();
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
                let (status, reply) = r.lock().unwrap().get(&route).cloned().unwrap_or((404, Value::String("not found".into())));
                let text = reply.to_string();
                let out = format!(
                    "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
                    text.len()
                );
                let _ = (&stream).write_all(out.as_bytes());
            }
        });
        FakeApi { client: Client::new(&format!("http://127.0.0.1:{port}"), "pw"), routes, seen, stop }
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
