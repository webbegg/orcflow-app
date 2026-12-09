//! Child processes an app runs and must not leave behind (Unix only): each [`Supervisor`] child
//! runs in a process group of its own, its output lines and exit arrive as [`Event`]s in the
//! app's [`Inbox`](crate::worker::Inbox) through [`Worker`] threads, and stopping it ends the
//! whole group: SIGTERM, then SIGKILL after [`GRACE`] for whatever is left.
//!
//! - [`Supervisor::stop`] and [`Supervisor::restart`] return at once: the group is ended on a
//!   thread of its own, so the window never waits for it.
//! - [`Supervisor::stop_all`], which drop runs too, blocks until every group is gone (and every
//!   stop still under way has finished). An app also calls it from its close hook
//!   (`KernelBuilder::add_close`), which runs before the process exits.
//! - When a child exits on its own, the rest of its group is ended too, and the supervisor
//!   forgets it: an exited child's pid is never signalled again, so a pid the system reuses is
//!   safe. A grandchild that leaves the group (`setsid`, a daemon) is not the supervisor's.
//! - Signals are sent by running `/bin/kill -<SIG> -- -<pgid>`, so no `unsafe` and no new
//!   dependency. If `kill` can't be run, the group counts as still there, and a warning is
//!   logged.
//! - A child dies of SIGPIPE if it writes after the inbox is gone: keep the inbox as long as
//!   its children.
//!
//! A headless run (`--snap`, tests that pass `headless: true`) starts nothing:
//! [`Supervisor::spawn`] returns [`SpawnError::Headless`].

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fmt;
use std::io::{self, BufRead, BufReader, Read};
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError, mpsc};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crate::worker::{Outbox, Worker};

/// How long a group has to end after SIGTERM before it gets SIGKILL.
pub const GRACE: Duration = Duration::from_secs(2);

/// How long a child's exit waits for its last output lines, so they arrive first.
const TAIL: Duration = Duration::from_millis(200);

/// How often a stopping group is checked.
const POLL: Duration = Duration::from_millis(20);

/// The longest line an [`Event::Line`] carries; a longer one arrives in pieces this long.
pub const MAX_LINE: usize = 64 * 1024;

/// The signalling program, by absolute path so the app's `PATH` can't change it.
const KILL: &str = "/bin/kill";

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
    /// It ended: with an exit code, or by a signal. The rest of its group is ended first (so a
    /// member that ignores SIGTERM delays this by up to [`GRACE`]). Its last lines come first,
    /// unless something that left its group keeps its output open past a short wait for them. A spawn that
    /// failed after the child started may still report its exit, under an id never returned.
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
    /// Set once its leader was reaped and the rest of its group ended: it is not signalled again.
    exited: Arc<AtomicBool>,
}

/// Starts, stops and restarts child processes, each in its own process group.
pub struct Supervisor {
    headless: bool,
    outbox: Outbox<Event>,
    running: BTreeMap<ChildId, Running>,
    /// Stops still ending their groups.
    stopping: Vec<JoinHandle<()>>,
    next: ChildId,
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Supervisor {
    /// A supervisor sending its events to `outbox`. With `headless`, it starts nothing.
    pub fn new(headless: bool, outbox: Outbox<Event>) -> Self {
        Self { headless, outbox, running: BTreeMap::new(), stopping: Vec::new(), next: 1 }
    }

    /// Starts `spec` in a process group of its own.
    pub fn spawn(&mut self, spec: Spec) -> Result<ChildId, SpawnError> {
        if self.headless {
            return Err(SpawnError::Headless);
        }
        self.forget_exited();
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
        // The child stays here until the waiter takes it, so a waiter that never started leaves
        // it to be reaped below.
        let slot: Arc<Mutex<Option<Child>>> = Arc::new(Mutex::new(Some(child)));
        let exited = Arc::new(AtomicBool::new(false));
        // Readers hold `read_tx` clones; the waiter sees them all dropped when output ends.
        let (read_tx, read_rx) = mpsc::channel::<()>();
        let waiter = {
            let (slot, exited) = (slot.clone(), exited.clone());
            Worker::spawn(format!("{}-wait", spec.name), self.outbox.clone(), move |out| {
                let Some(mut child) = lock(&slot).take() else { return };
                let status = child.wait();
                // The leader is gone: whatever it started in its group goes too.
                end_groups(&[pid]);
                exited.store(true, Ordering::SeqCst);
                let _ = read_rx.recv_timeout(TAIL);
                let (code, signal) = status.map_or((None, None), |s| (s.code(), s.signal()));
                out.send(Event::Exited { child: id, code, signal });
            })
        };
        let mut started = waiter.map(drop);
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
        if let Err(e) = started {
            if let Some(mut child) = lock(&slot).take() {
                let _ = child.kill();
                let _ = child.wait();
            }
            end_groups(&[pid]);
            return Err(SpawnError::Io(e));
        }
        self.running.insert(id, Running { spec, pid, exited });
        Ok(id)
    }

    /// Child `id`'s pid (its process group's id too), until it is stopped or has exited.
    pub fn pid(&self, id: ChildId) -> Option<u32> {
        self.running.get(&id).filter(|r| !r.exited.load(Ordering::SeqCst)).map(|r| r.pid)
    }

    /// Ends child `id`'s whole process group: SIGTERM, then SIGKILL after [`GRACE`]. Returns at
    /// once; the group is ended on a thread of its own, which [`Self::stop_all`] waits for.
    /// False if there was no such child, or it had already exited.
    pub fn stop(&mut self, id: ChildId) -> bool {
        self.forget_exited();
        let Some(r) = self.running.remove(&id) else { return false };
        let pid = r.pid;
        match std::thread::Builder::new().name(format!("{}-stop", r.spec.name)).spawn(move || end_groups(&[pid])) {
            Ok(handle) => self.stopping.push(handle),
            // No thread to run on: end it here.
            Err(_) => end_groups(&[pid]),
        }
        true
    }

    /// Stops child `id` (see [`Self::stop`]) and starts it again, under a new id, in a new
    /// group. The new child starts at once, while the old group may still be ending: a child
    /// that needs the old one gone (a port, a lock) should be stopped, its exit awaited, then
    /// spawned. A child that has exited is started again with [`Self::spawn`].
    pub fn restart(&mut self, id: ChildId) -> Result<ChildId, SpawnError> {
        self.forget_exited();
        let spec = self.running.get(&id).map(|r| r.spec.clone()).ok_or(SpawnError::Unknown(id))?;
        self.stop(id);
        self.spawn(spec)
    }

    /// Ends every child's group at once, and blocks until they are gone, along with every stop
    /// still under way: at most [`GRACE`] after SIGTERM, then SIGKILL.
    pub fn stop_all(&mut self) {
        self.forget_exited();
        let groups: Vec<u32> = std::mem::take(&mut self.running).into_values().map(|r| r.pid).collect();
        end_groups(&groups);
        for handle in self.stopping.drain(..) {
            let _ = handle.join();
        }
    }

    /// Drops exited children (they are never signalled again) and finished stops.
    fn forget_exited(&mut self) {
        self.running.retain(|_, r| !r.exited.load(Ordering::SeqCst));
        self.stopping.retain(|h| !h.is_finished());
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
    // The last piece was cut at the cap, so a line ending alone next is that line's, not a line.
    let mut cut = false;
    loop {
        buf.clear();
        match (&mut reader).take(MAX_LINE as u64).read_until(b'\n', &mut buf) {
            Ok(0) | Err(_) => return,
            Ok(_) => {
                let was_cut = std::mem::replace(&mut cut, buf.len() == MAX_LINE && buf.last() != Some(&b'\n'));
                if was_cut && (buf == b"\n" || buf == b"\r\n") {
                    continue;
                }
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

/// Signals process group `pgid` (`kill -<signal> -- -<pgid>`): whether any of it was there,
/// or none if `kill` couldn't be run.
fn signal(pgid: u32, signal: &str) -> Option<bool> {
    Command::new(KILL)
        .arg(format!("-{signal}"))
        .arg("--")
        .arg(format!("-{pgid}"))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .ok()
}

/// Whether anything of group `pgid` is still there. When `kill` can't be run, it counts as
/// there: never assume a group ended because it couldn't be asked.
fn alive(pgid: u32) -> bool {
    signal(pgid, "0").unwrap_or_else(|| {
        crate::log::warn(format_args!("couldn't run {KILL} to check process group {pgid}"));
        true
    })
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
        let _ = signal(*g, "TERM");
    }
    let left = wait_gone(&live, GRACE);
    for g in &left {
        let _ = signal(*g, "KILL");
    }
    let stuck = wait_gone(&left, GRACE);
    if !stuck.is_empty() {
        crate::log::warn(format_args!("process groups {stuck:?} didn't end after SIGKILL"));
    }
}
