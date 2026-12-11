//! A server an app left behind: one that was killed before its close hook ran.
//!
//! After spawning, the app records the server's process group and port in
//! `<data_dir>/run/opencode.pid`. At the next start it asks what that process is, and only if
//! it is an `opencode serve` on loopback at the recorded port does it end the group (SIGTERM,
//! SIGKILL after 2 s, as the `Supervisor` does). Anything else is left alone: the pid may have
//! been reused by a program that is not ours.

use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde::{Deserialize, Serialize};
use sleipnir_settings::durable;

use super::{group, serve};

/// The record's folder and file name under the app's data folder.
pub const RUN_DIR: &str = "run";
pub const PID_FILE: &str = "opencode.pid";

/// The program that lists a process's command line, by absolute path like `/bin/kill`.
const PS: &str = "/bin/ps";

/// What the pid file holds: the server's process group (its pid, as it leads the group) and port.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PidFile {
    pub pgid: u32,
    pub port: u16,
}

/// `<data_dir>/run/opencode.pid`.
pub fn pid_path(data_dir: &Path) -> PathBuf {
    data_dir.join(RUN_DIR).join(PID_FILE)
}

/// Records the running server, durably, replacing any earlier record.
pub fn write_pid(data_dir: &Path, record: PidFile) -> io::Result<()> {
    std::fs::create_dir_all(data_dir.join(RUN_DIR))?;
    let json = serde_json::to_vec(&record).map_err(io::Error::other)?;
    durable::write(&pid_path(data_dir), &json)
}

/// The record, if there is one that reads. A pgid of 0 or 1 is no record: `kill -- -0` and
/// `-1` would reach our own group, or everything.
pub fn read_pid(data_dir: &Path) -> Option<PidFile> {
    let bytes = std::fs::read(pid_path(data_dir)).ok()?;
    let record: PidFile = serde_json::from_slice(&bytes).ok()?;
    (record.pgid > 1).then_some(record)
}

/// Removes the record (a clean stop, or one that was dealt with).
pub fn clear_pid(data_dir: &Path) {
    let _ = std::fs::remove_file(pid_path(data_dir));
}

/// Whether `command_line` (what `ps -o command=` prints) is our kind of server on `port`: it
/// has the argument `serve` after a program named `opencode`, `--hostname` followed by
/// `127.0.0.1`, and `--port` followed by exactly `port` (so `--port 40960` is not 4096).
///
/// The program is the last token before `serve` that is not a flag: `argv[0]`, or for a script
/// run by a shell (`/bin/sh /tmp/x/opencode serve ...`) the script. Only its last path part
/// counts, so a folder with a space in it is no problem. (The record file is the user's own; a
/// start-time or nonce check would be stricter, and is left for later.)
pub fn is_our_server(command_line: &str, port: u16) -> bool {
    let args: Vec<&str> = command_line.split_whitespace().collect();
    let pair = |flag: &str, value: &str| args.windows(2).any(|w| w[0] == flag && w[1] == value);
    let Some(serve_at) = args.iter().position(|a| *a == "serve") else { return false };
    let is_opencode = args[..serve_at].iter().rev().find(|a| !a.starts_with('-')).is_some_and(|program| basename(program) == PROGRAM);
    is_opencode && pair("--hostname", serve::HOST) && pair("--port", &port.to_string())
}

/// The program's name in a command line.
const PROGRAM: &str = "opencode";

fn basename(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// The command line of process `pid`, from `ps -o command= -p <pid>`. `None` if there is no
/// such process or `ps` can't run.
pub fn command_of(pid: u32) -> Option<String> {
    let out = Command::new(PS).args(["-o", "command=", "-p", &pid.to_string()]).stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    (out.status.success() && !text.is_empty()).then_some(text)
}

/// What the stale step did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stale {
    /// No record (or one that did not read).
    NoRecord,
    /// The recorded group was our server and is gone.
    Ended(PidFile),
    /// The recorded group was our server and survived TERM and KILL.
    Stuck(PidFile),
    /// The recorded process is something else, or gone: left alone. Holds its command, if any.
    LeftAlone(PidFile, Option<String>),
}

/// What the log says about an outcome; `None` when there is nothing to say. It names the group
/// and port only: the other process's command line may hold anything.
pub fn note(outcome: &Stale) -> Option<String> {
    match outcome {
        Stale::NoRecord | Stale::Ended(_) => None,
        Stale::Stuck(r) => Some(format!(
            "the opencode server of an earlier run (group {}, port {}) is still there after TERM and KILL; starting on a new port",
            r.pgid, r.port
        )),
        Stale::LeftAlone(r, command) => {
            let what = if command.is_some() { "not an opencode server of ours" } else { "no longer running" };
            Some(format!("the process group {} recorded by an earlier run (port {}) is {what}: left alone", r.pgid, r.port))
        }
    }
}

/// The stale step at start: ends a server the last run left behind, then removes the record
/// either way (the app writes a new one after spawning). Blocks up to a few seconds while the
/// group ends, so the app runs it on its `Worker`.
pub fn end_stale(data_dir: &Path) -> Stale {
    end_stale_with(data_dir, command_of)
}

/// [`end_stale`] with the process lookup as a parameter.
pub fn end_stale_with(data_dir: &Path, command_of: impl FnOnce(u32) -> Option<String>) -> Stale {
    let Some(record) = read_pid(data_dir) else {
        clear_pid(data_dir);
        return Stale::NoRecord;
    };
    let command = command_of(record.pgid);
    let ours = command.as_deref().is_some_and(|c| is_our_server(c, record.port));
    let outcome = if !ours {
        Stale::LeftAlone(record, command)
    } else if group::end(record.pgid) {
        Stale::Ended(record)
    } else {
        Stale::Stuck(record)
    };
    clear_pid(data_dir);
    outcome
}
