//! Process groups ended by signal, for what the `Supervisor` does not own: a server a dead app
//! left behind (the stale step) and a probe that overran its timeout.
//!
//! Like `sleipnir_shell::supervisor`, signals go through `/bin/kill -<SIG> -- -<pgid>`, so no
//! `unsafe`, and an absolute path so the app's `PATH` can't change the program.

use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use sleipnir_shell::supervisor::GRACE;

const KILL: &str = "/bin/kill";
const POLL: Duration = Duration::from_millis(20);

/// Sends `signal` (`TERM`, `KILL`, `0`) to group `pgid`. `Some(true)` if the signal reached
/// something, `None` if `kill` could not be run.
pub(super) fn signal(pgid: u32, signal: &str) -> Option<bool> {
    // `kill -- -0` and `-1` mean "my own group" and "every process": never send those.
    if pgid <= 1 {
        return Some(false);
    }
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

/// Whether anything of group `pgid` is still there. When `kill` can't be run it counts as
/// there: never assume a group ended because it couldn't be asked.
pub fn alive(pgid: u32) -> bool {
    pgid > 1 && signal(pgid, "0").unwrap_or(true)
}

fn wait_gone(pgid: u32, within: Duration) -> bool {
    let deadline = Instant::now() + within;
    loop {
        if !alive(pgid) {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(POLL);
    }
}

/// Ends group `pgid`: SIGTERM, then SIGKILL after [`GRACE`] (2 s) if any of it is left, and
/// waits for it to go. True once nothing of the group is there.
pub fn end(pgid: u32) -> bool {
    if !alive(pgid) {
        return true;
    }
    let _ = signal(pgid, "TERM");
    if wait_gone(pgid, GRACE) {
        return true;
    }
    let _ = signal(pgid, "KILL");
    wait_gone(pgid, GRACE)
}
