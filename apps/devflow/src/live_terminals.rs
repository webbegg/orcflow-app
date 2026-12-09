//! The live side of the terminals (S12), Unix only (D13): what a session's "Open terminal" and
//! "Raw view" need to know about the server (its address, its password, the resolved opencode
//! program), the request each makes, and the worker that opens it. [`crate::live_sessions`]'s
//! `Link` owns a [`Ptys`], starts the worker on a `Worker` and, when devflow closes, removes
//! every PTY the [`Registry`] still holds.

use std::path::PathBuf;

use crate::live_sessions::Msg;
use crate::terminal::Kind;
use crate::terminal::open::{self, Registry, Request};
use crate::{client::Client, client::pty::PtyCreate, t};

/// What opening a terminal needs, and the PTYs that are open.
#[derive(Default)]
pub struct Ptys {
    pub registry: Registry,
    /// The server's address (`http://127.0.0.1:<port>`) and password, once it answered.
    server: Option<(String, String)>,
    /// The resolved `opencodePath` (S4): what the raw view runs.
    binary: Option<PathBuf>,
}

impl Ptys {
    /// A server answered: terminals are opened on it from now on. The PTYs of an earlier one are
    /// gone with it.
    pub fn connect(&mut self, base_url: &str, password: &str) {
        self.registry.reset();
        self.server = Some((base_url.to_owned(), password.to_owned()));
    }

    /// The opencode program the startup checks resolved.
    pub fn set_binary(&mut self, binary: PathBuf) {
        self.binary = Some(binary);
    }

    /// The request for a `kind` terminal on `session`, running in `dir`; or what is missing.
    pub fn request(&self, kind: Kind, session: &str, dir: PathBuf) -> Result<Request, String> {
        let create = match kind {
            Kind::Shell => PtyCreate::shell(),
            Kind::Raw => {
                let (url, password) = self.server.as_ref().ok_or_else(|| t!("terminal.no_server").to_owned())?;
                let binary = self.binary.as_ref().ok_or_else(|| t!("terminal.no_binary").to_owned())?;
                open::raw_view(binary, url, password, session)
            }
        };
        Ok(Request { session: session.to_owned(), kind, dir, create })
    }
}

/// What a worker sends back for `request`: the terminal, or why it could not be opened.
pub fn work(client: &Client, registry: &Registry, request: Request) -> Msg {
    match open::open(client, registry, request) {
        Ok(opened) => Msg::Terminal(opened),
        Err(why) => Msg::TerminalFailed(why),
    }
}
