//! Runs a short command and captures its output, with a timeout: the login-shell probe and
//! `opencode --version` both need it. Blocking, so the app calls it from a `Worker`.

use std::io::Read;
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use super::group;

/// The most output kept; a login shell's env is a few KiB.
const MAX_OUTPUT: usize = 1 << 20;
const POLL: Duration = Duration::from_millis(10);
/// How long the last output is waited for after the command ended: a background process the
/// shell's rc file started may hold the pipe open, and must not hold the answer up.
const TAIL: Duration = Duration::from_millis(250);

/// A command that ran to its end.
pub(super) struct Captured {
    pub success: bool,
    pub stdout: Vec<u8>,
}

/// Runs `cmd` with no stdin, its stderr dropped, in a group of its own, and returns its
/// stdout once it ends. `None` if it can't start, can't be waited for, or is still running
/// after `timeout` (its group is then killed, so nothing holds the output open).
pub(super) fn capture(mut cmd: Command, timeout: Duration) -> Option<Captured> {
    cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).process_group(0);
    let mut child = cmd.spawn().ok()?;
    let Some(mut pipe) = child.stdout.take() else {
        give_up(&mut child);
        return None;
    };
    let buf = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&buf);
    let reader = std::thread::Builder::new().name("devflow-capture".into()).spawn(move || {
        let mut chunk = [0u8; 8192];
        loop {
            match pipe.read(&mut chunk) {
                Ok(0) | Err(_) => return,
                Ok(n) => {
                    let mut out = sink.lock().unwrap_or_else(PoisonError::into_inner);
                    let room = MAX_OUTPUT.saturating_sub(out.len());
                    out.extend_from_slice(&chunk[..n.min(room)]);
                }
            }
        }
    });
    let Ok(reader) = reader else {
        give_up(&mut child);
        return None;
    };

    let deadline = Instant::now() + timeout;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(POLL),
            Ok(None) | Err(_) => {
                give_up(&mut child);
                return None;
            }
        }
    };
    let until = Instant::now() + TAIL;
    while !reader.is_finished() && Instant::now() < until {
        std::thread::sleep(POLL);
    }
    let stdout = buf.lock().unwrap_or_else(PoisonError::into_inner).clone();
    Some(Captured { success: status.success(), stdout })
}

/// Kills the child's whole group (it is not reaped yet, so its pid is still its own) and reaps it.
fn give_up(child: &mut Child) {
    let _ = group::signal(child.id(), "KILL");
    let _ = child.kill();
    let _ = child.wait();
}
