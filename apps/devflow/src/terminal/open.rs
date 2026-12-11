//! Opening a terminal on the server (S12): what a worker does for "Open terminal" and "Raw
//! view", and the registry of the PTYs that are open, which the app's close removes.
//!
//! The steps, in order: `POST /api/pty` (a shell, or opencode's TUI), `PUT` its size (the client
//! owns it), `POST …/connect-token`, then the WebSocket. A step that fails after the PTY exists
//! removes it again, so a failed open leaves nothing behind.

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use sleipnir_terminal::Source;

use super::hub::{Kind, Pty};
use super::socket;
use crate::client::Client;
use crate::client::pty::PtyCreate;

/// The size a terminal starts at, before its view measures the space it has and resizes it.
pub const START: (u16, u16) = (80, 24);

/// The variable opencode's client reads its server's password from (2.4.3).
pub const PASSWORD_VAR: &str = "OPENCODE_PASSWORD";

/// A terminal to open.
#[derive(Clone, Debug)]
pub struct Request {
    pub session: String,
    pub kind: Kind,
    /// The folder the program runs in.
    pub dir: PathBuf,
    pub create: PtyCreate,
}

/// A terminal that opened: its source, ready to give a `Terminal`.
pub struct Opened {
    pub source: Source,
    pub pty: Pty,
    pub kind: Kind,
    pub session: String,
}

/// The raw view's program: opencode's own TUI (`binary`, the resolved `opencodePath`) attached
/// to `session` on the server at `base_url`. The password goes in the PTY's `env` explicitly:
/// the client reads it from there, and the PTY's inherited environment is not relied on.
pub fn raw_view(binary: &Path, base_url: &str, password: &str, session: &str) -> PtyCreate {
    let args = ["--server", base_url, "-s", session].map(str::to_owned).to_vec();
    PtyCreate::program(binary.to_string_lossy(), args, BTreeMap::from([(PASSWORD_VAR.to_owned(), password.to_owned())]))
}

/// The PTYs that are open on the server, shared by the workers that open them and the close
/// that removes them. After [`Registry::close`] no PTY is kept: a worker that was still opening
/// one finds out and removes it itself.
#[derive(Clone, Default)]
pub struct Registry(Arc<Mutex<Inner>>);

#[derive(Default)]
struct Inner {
    closed: bool,
    open: Vec<Pty>,
}

impl Registry {
    fn inner(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Keeps `pty`; `false` when the app is closing, and it must be removed.
    pub fn add(&self, pty: Pty) -> bool {
        let mut inner = self.inner();
        if inner.closed {
            return false;
        }
        inner.open.push(pty);
        true
    }

    /// Forgets the PTY `id` (it was removed); whether it was kept.
    pub fn forget(&self, id: &str) -> bool {
        let mut inner = self.inner();
        let before = inner.open.len();
        inner.open.retain(|p| p.id != id);
        inner.open.len() != before
    }

    /// The server was replaced: its PTYs are gone with it.
    pub fn reset(&self) {
        self.inner().open.clear();
    }

    /// The app closes: the PTYs still open, to remove, and no more are kept.
    pub fn close(&self) -> Vec<Pty> {
        let mut inner = self.inner();
        inner.closed = true;
        std::mem::take(&mut inner.open)
    }

    /// The PTYs open now.
    pub fn open(&self) -> Vec<Pty> {
        self.inner().open.clone()
    }
}

/// Opens `request` on the server `client` talks to. Blocks: call it on a worker.
pub fn open(client: &Client, registry: &Registry, request: Request) -> Result<Opened, String> {
    let Request { session, kind, dir, create } = request;
    let id = client.pty_create(&dir, &create).map_err(|e| e.to_string())?;
    let pty = Pty { dir, id };
    if !registry.add(pty.clone()) {
        client.pty_remove(&pty.dir, &pty.id).ok();
        return Err("Devflow is closing".to_owned());
    }
    match attach(client, &pty) {
        Ok(source) => Ok(Opened { source, pty, kind, session }),
        Err(why) => {
            registry.forget(&pty.id);
            client.pty_remove(&pty.dir, &pty.id).ok();
            Err(why)
        }
    }
}

/// Sizes the PTY, mints its ticket and connects.
fn attach(client: &Client, pty: &Pty) -> Result<Source, String> {
    client.pty_resize(&pty.dir, &pty.id, START.0, START.1).map_err(|e| e.to_string())?;
    let url = client.pty_connect_url(&pty.dir, &pty.id).map_err(|e| e.to_string())?;
    let (client, pty) = (client.clone(), pty.clone());
    socket::connect(&url, Box::new(move |cols, rows| client.pty_resize(&pty.dir, &pty.id, cols, rows).map_err(io::Error::other)))
}
