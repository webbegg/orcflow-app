//! Child processes an app runs and must not leave behind (Unix only): each [`Supervisor`] child
//! runs in a process group of its own, its output lines and exit arrive as [`Event`]s in the
//! app's [`Inbox`](crate::worker::Inbox) through [`Worker`] threads, and stopping it ends the
//! whole group: SIGTERM, then SIGKILL after [`GRACE`] for whatever is left.
//!
//! Signals are sent by running `kill -<SIG> -- -<pgid>`, so no `unsafe` and no new dependency.
//! A supervisor ends its children when dropped; an app also calls [`Supervisor::stop_all`] from
//! its close hook (`KernelBuilder::add_close`), which runs before the process exits.
//!
//! A headless run (`--snap`, tests that pass `headless: true`) starts nothing:
//! [`Supervisor::spawn`] returns [`SpawnError::Headless`].

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fmt;
use std::io::{self, BufRead, BufReader, Read};
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use crate::worker::{Outbox, Worker};

/// How long a group has to end after SIGTERM before it gets SIGKILL.
pub const GRACE: Duration = Duration::from_secs(2);

/// How long a child's exit waits for its last output lines, so they arrive first.
const TAIL: Duration = Duration::from_millis(200);

/// How often a stopping group is checked.
const POLL: Duration = Duration::from_millis(20);

/// A child to start.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Spec {
    /// Names its threads (`<name>-out`, `<name>-err`, `<name>-wait`).
    pub name: String,
    pub program: OsString,
    pub args: Vec<OsString>,
    /// Its working directory; the app's own when none.
    pub dir: Option<PathBuf>,
    /// Variables set on top of its environment.
    pub env: Vec<(OsString, OsString)>,
    /// Starts from an empty environment instead of the app's.
    pub clear_env: bool,
}

impl Spec {
    pub fn new(name: impl Into<String>, program: impl Into<OsString>) -> Self {
        Self { name: name.into(), program: program.into(), ..Self::default() }
    }

    pub fn arg(mut self, arg: impl Into<OsString>) -> Self {
        self.args.push(arg.into());
        self
    }

    pub fn dir(mut self, dir: impl Into<PathBuf>) -> Self {
        self.dir = Some(dir.into());
        self
    }

    pub fn env(mut self, key: impl Into<OsString>, value: impl Into<OsString>) -> Self {
        self.env.push((key.into(), value.into()));
        self
    }

    pub fn clear_env(mut self) -> Self {
        self.clear_env = true;
        self
    }
}

/// A child, as its events name it. A restarted child gets a new id.
pub type ChildId = u64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stream {
    Stdout,
    Stderr,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// One line of its output, without its line ending (invalid UTF-8 replaced).
    Line { child: ChildId, stream: Stream, line: String },
    /// It ended: with an exit code, or by a signal. Its last lines come first, unless something
    /// it started keeps its output open past [`TAIL`].
    Exited { child: ChildId, code: Option<i32>, signal: Option<i32> },
}

#[derive(Debug)]
pub enum SpawnError {
    /// A headless run starts no process.
    Headless,
    /// No such child to restart.
    Unknown(ChildId),
    Io(io::Error),
}

impl fmt::Display for SpawnError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Headless => f.write_str("a headless run starts no process"),
            Self::Unknown(id) => write!(f, "no child {id}"),
            Self::Io(e) => write!(f, "couldn't start it: {e}"),
        }
    }
}

impl std::error::Error for SpawnError {}

struct Running {
    spec: Spec,
    /// Its pid, which is also its process group's id.
    pid: u32,
}

/// Starts, stops and restarts child processes, each in its own process group.
pub struct Supervisor {
    headless: bool,
    outbox: Outbox<Event>,
    running: BTreeMap<ChildId, Running>,
    next: ChildId,
}

impl Supervisor {
    /// A supervisor sending its events to `outbox`. With `headless`, it starts nothing.
    pub fn new(headless: bool, outbox: Outbox<Event>) -> Self {
        Self { headless, outbox, running: BTreeMap::new(), next: 1 }
    }

    /// Starts `spec` in a process group of its own.
    pub fn spawn(&mut self, spec: Spec) -> Result<ChildId, SpawnError> {
        if self.headless {
            return Err(SpawnError::Headless);
        }
        let mut cmd = Command::new(&spec.program);
        cmd.args(&spec.args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).process_group(0);
        if let Some(dir) = &spec.dir {
            cmd.current_dir(dir);
        }
        if spec.clear_env {
            cmd.env_clear();
        }
        cmd.envs(spec.env.iter().map(|(k, v)| (k, v)));
        let mut child = cmd.spawn().map_err(SpawnError::Io)?;
        let id = self.next;
        self.next += 1;
        let pid = child.id();
        let pipes = [
            (Stream::Stdout, child.stdout.take().map(|p| Box::new(p) as Box<dyn Read + Send>)),
            (Stream::Stderr, child.stderr.take().map(|p| Box::new(p) as Box<dyn Read + Send>)),
        ];
        // Readers hold `read_tx` clones; the waiter sees them all dropped when output ends.
        let (read_tx, read_rx) = mpsc::channel::<()>();
        let mut started = Ok(());
        for (stream, pipe) in pipes {
            let Some(pipe) = pipe else { continue };
            let done = read_tx.clone();
            let suffix = if stream == Stream::Stdout { "out" } else { "err" };
            let reader = Worker::spawn(format!("{}-{suffix}", spec.name), self.outbox.clone(), move |out| {
                read_lines(pipe, |line| out.send(Event::Line { child: id, stream, line }));
                drop(done);
            });
            started = started.and(reader.map(drop));
        }
        drop(read_tx);
        let waiter = started.and_then(|()| {
            Worker::spawn(format!("{}-wait", spec.name), self.outbox.clone(), move |out| {
                let status = child.wait();
                let _ = read_rx.recv_timeout(TAIL);
                let (code, signal) = status.map_or((None, None), |s| (s.code(), s.signal()));
                out.send(Event::Exited { child: id, code, signal });
            })
        });
        if let Err(e) = waiter {
            end_groups(&[pid]);
            return Err(SpawnError::Io(e));
        }
        self.running.insert(id, Running { spec, pid });
        Ok(id)
    }

    /// Child `id`'s pid (its process group's id too), until it is stopped.
    pub fn pid(&self, id: ChildId) -> Option<u32> {
        self.running.get(&id).map(|r| r.pid)
    }

    /// Ends child `id`'s whole process group, blocking until it is gone: at most [`GRACE`] after
    /// SIGTERM, then SIGKILL. False if there was no such child.
    pub fn stop(&mut self, id: ChildId) -> bool {
        let Some(r) = self.running.remove(&id) else { return false };
        end_groups(&[r.pid]);
        true
    }

    /// Stops child `id` and starts it again, under a new id.
    pub fn restart(&mut self, id: ChildId) -> Result<ChildId, SpawnError> {
        let spec = self.running.get(&id).map(|r| r.spec.clone()).ok_or(SpawnError::Unknown(id))?;
        self.stop(id);
        self.spawn(spec)
    }

    /// Ends every child's group at once, blocking until they are gone (see [`Self::stop`]).
    pub fn stop_all(&mut self) {
        let groups: Vec<u32> = std::mem::take(&mut self.running).into_values().map(|r| r.pid).collect();
        end_groups(&groups);
    }
}

impl Drop for Supervisor {
    fn drop(&mut self) {
        self.stop_all();
    }
}

/// Sends `pipe`'s lines to `send` until it ends or `send` says nobody listens.
fn read_lines(pipe: Box<dyn Read + Send>, send: impl Fn(String) -> bool) {
    let mut reader = BufReader::new(pipe);
    let mut buf = Vec::new();
    loop {
        buf.clear();
        match reader.read_until(b'\n', &mut buf) {
            Ok(0) | Err(_) => return,
            Ok(_) => {
                while buf.last().is_some_and(|b| *b == b'\n' || *b == b'\r') {
                    buf.pop();
                }
                if !send(String::from_utf8_lossy(&buf).into_owned()) {
                    return;
                }
            }
        }
    }
}

/// Signals process group `pgid` (`kill -<signal> -- -<pgid>`); true if any of it was there.
fn signal(pgid: u32, signal: &str) -> bool {
    Command::new("kill")
        .arg(format!("-{signal}"))
        .arg("--")
        .arg(format!("-{pgid}"))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// Whether anything of group `pgid` is still there.
fn alive(pgid: u32) -> bool {
    signal(pgid, "0")
}

/// The groups still there after waiting up to `within` for them to go.
fn wait_gone(groups: &[u32], within: Duration) -> Vec<u32> {
    let deadline = Instant::now() + within;
    loop {
        let left: Vec<u32> = groups.iter().copied().filter(|g| alive(*g)).collect();
        if left.is_empty() || Instant::now() >= deadline {
            return left;
        }
        std::thread::sleep(POLL);
    }
}

/// SIGTERM to every group, then SIGKILL to what is left after [`GRACE`]; returns once they are
/// gone (a SIGKILL'd group gets [`GRACE`] again to be reaped).
fn end_groups(groups: &[u32]) {
    let live: Vec<u32> = groups.iter().copied().filter(|g| alive(*g)).collect();
    for g in &live {
        signal(*g, "TERM");
    }
    let left = wait_gone(&live, GRACE);
    for g in &left {
        signal(*g, "KILL");
    }
    let stuck = wait_gone(&left, GRACE);
    if !stuck.is_empty() {
        crate::log::warn(format_args!("process groups {stuck:?} didn't end after SIGKILL"));
    }
}
