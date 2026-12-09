//! The server's plain PTY routes (S12), adapted from opencode-rune's `opencode-kit` `pty.rs`
//! (MIT, credited in `NOTICE`): create a PTY, set its size (the client owns it), mint a connect
//! ticket and name the WebSocket it opens, remove it. Not the `experimental` persistent PTY
//! (D17). Every route takes the folder as `?location[directory]=`: the server scopes PTYs by it
//! and starts them there. opencode 2.4.3 reads only that query (or the `x-opencode-directory`
//! header) and otherwise falls back to its own working directory; a plain `?directory=` is
//! ignored.

use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

use serde_json::{Value, json};

use super::{Client, Error, WRITE_TIMEOUT, segment};

/// How long a remove waits: it also runs when the app closes, which must not hang on a server
/// that is already gone.
pub const REMOVE_TIMEOUT: Duration = Duration::from_secs(3);

/// What a PTY is made to run: nothing named (the server's own login shell), or a program.
/// Its `Debug` names the `env` variables but not their values: the Raw view's carries the
/// server's password.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct PtyCreate {
    /// The program, an absolute path or a name; `None` is the server's shell.
    pub command: Option<String>,
    pub args: Vec<String>,
    /// Variables the program gets on top of the server's own.
    pub env: BTreeMap<String, String>,
}

impl std::fmt::Debug for PtyCreate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PtyCreate")
            .field("command", &self.command)
            .field("args", &self.args)
            .field("env", &self.env.keys().collect::<Vec<_>>())
            .finish()
    }
}

impl PtyCreate {
    /// The server's login shell: no command is sent, so it picks the user's own.
    pub fn shell() -> PtyCreate {
        PtyCreate::default()
    }

    /// `command args…` with `env`.
    pub fn program(command: impl Into<String>, args: Vec<String>, env: BTreeMap<String, String>) -> PtyCreate {
        PtyCreate { command: Some(command.into()), args, env }
    }

    /// The request's JSON: only what is set.
    pub fn body(&self) -> Value {
        let mut body = serde_json::Map::new();
        if let Some(command) = &self.command {
            body.insert("command".into(), json!(command));
            body.insert("args".into(), json!(self.args));
        }
        if !self.env.is_empty() {
            body.insert("env".into(), json!(self.env));
        }
        Value::Object(body)
    }
}

/// `?location[directory]=<dir>` (the brackets encoded), as one query value.
fn query(directory: &Path) -> String {
    format!("?location%5Bdirectory%5D={}", segment(&directory.to_string_lossy()))
}

impl Client {
    /// `POST /api/pty?location[directory]=…`: starts a PTY in `directory`; returns its id.
    pub fn pty_create(&self, directory: &Path, create: &PtyCreate) -> Result<String, Error> {
        let v = self.send("POST", &format!("/api/pty{}", query(directory)), Some(create.body()), WRITE_TIMEOUT)?;
        v.get("data").unwrap_or(&v)["id"]
            .as_str()
            .filter(|id| !id.is_empty())
            .map(str::to_owned)
            .ok_or_else(|| Error::Decode("no PTY id in the reply".into()))
    }

    /// `PUT /api/pty/{id}?location[directory]=…` with `{"size": {"cols", "rows"}}`: the PTY's size, which
    /// the client owns.
    pub fn pty_resize(&self, directory: &Path, pty: &str, cols: u16, rows: u16) -> Result<(), Error> {
        let path = format!("/api/pty/{}{}", segment(pty), query(directory));
        self.send("PUT", &path, Some(json!({ "size": { "cols": cols, "rows": rows } })), WRITE_TIMEOUT).map(|_| ())
    }

    /// `POST /api/pty/{id}/connect-token?location[directory]=…` (with the `x-opencode-ticket: 1` header the
    /// server asks for) and the WebSocket URL the ticket opens:
    /// `ws://…/api/pty/{id}/connect?location[directory]=…&ticket=…`. A ticket is single use.
    pub fn pty_connect_url(&self, directory: &Path, pty: &str) -> Result<String, Error> {
        let path = format!("/api/pty/{}/connect-token{}", segment(pty), query(directory));
        let v = self.send_with("POST", &path, None, WRITE_TIMEOUT, &[("x-opencode-ticket", "1")])?;
        let ticket =
            v.get("data").unwrap_or(&v)["ticket"].as_str().filter(|t| !t.is_empty()).ok_or_else(|| Error::Decode("no ticket in the reply".into()))?;
        let base = self.base.strip_prefix("http://").ok_or_else(|| Error::Decode(format!("{} is not an http:// address", self.base)))?;
        Ok(format!("ws://{base}/api/pty/{}/connect{}&ticket={}", segment(pty), query(directory), segment(ticket)))
    }

    /// `DELETE /api/pty/{id}?location[directory]=…`: ends the PTY's program and forgets it. Waits at most
    /// [`REMOVE_TIMEOUT`]: the app's close calls it for each PTY.
    pub fn pty_remove(&self, directory: &Path, pty: &str) -> Result<(), Error> {
        self.send("DELETE", &format!("/api/pty/{}{}", segment(pty), query(directory)), None, REMOVE_TIMEOUT).map(|_| ())
    }
}
