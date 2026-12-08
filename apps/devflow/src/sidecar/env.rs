//! The environment the sidecar runs in, and the binary lookup on its `PATH`.
//!
//! An app opened from the Dock or Finder gets launchd's bare `PATH`, and opencode is often added
//! to `PATH` only by the shell's rc file, so after the live gate devflow asks the login shell for
//! its env once (adapted from opencode-rune's `shell_env.rs`, MIT). The logic is pure or takes
//! its inputs as parameters; [`process_env`] is the one place that reads the process's own env.

use std::collections::HashMap;
use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::OsStringExt;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use super::exec;

/// An environment: variables in order, names and values as the OS has them.
pub type Env = Vec<(OsString, OsString)>;

/// How long the app gives the login shell to answer.
pub const PROBE_TIMEOUT: Duration = Duration::from_secs(5);

/// A command that prints the env it runs in: the login-shell probe, or a fake in a test.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProbeCmd {
    pub program: OsString,
    pub args: Vec<OsString>,
}

impl ProbeCmd {
    /// `<shell> -l -c 'env -0'`: the login shell's env, NUL separated so values may hold
    /// newlines. `shell` is `$SHELL` as the caller read it; `/bin/sh` when there is none.
    /// (`-i` is not used: with no terminal an interactive shell stalls on job control.)
    pub fn login_shell(shell: Option<&OsStr>) -> Self {
        let shell = shell.filter(|s| !s.is_empty()).unwrap_or(OsStr::new("/bin/sh"));
        Self { program: shell.to_owned(), args: vec!["-l".into(), "-c".into(), "env -0".into()] }
    }
}

/// The process's own env. The only read of `std::env` in the sidecar: the app calls it, the
/// logic and its tests take an [`Env`] instead.
pub fn process_env() -> Env {
    std::env::vars_os().collect()
}

/// The value of `key` in `env`; the last one wins, as in a child's env.
pub fn get<'a>(env: &'a [(OsString, OsString)], key: &str) -> Option<&'a OsStr> {
    env.iter().rev().find(|(k, _)| k == key).map(|(_, v)| v.as_os_str())
}

/// Runs the probe and parses what it prints: `NAME=value` entries separated by NUL (`env -0`),
/// or by newlines when the output holds no NUL. `None` if it fails, prints nothing usable or
/// is still running after `timeout`.
pub fn probe_env(probe: &ProbeCmd, timeout: Duration) -> Option<Env> {
    let mut cmd = Command::new(&probe.program);
    cmd.args(&probe.args);
    let out = exec::capture(cmd, timeout)?;
    if !out.success {
        return None;
    }
    let env = parse_env(&out.stdout);
    if env.is_empty() { None } else { Some(env) }
}

/// Parses `env` or `env -0` output. A line with no `=` or an empty name is dropped (a shell's
/// banner, say).
pub fn parse_env(bytes: &[u8]) -> Env {
    let sep = if bytes.contains(&0) { 0 } else { b'\n' };
    bytes
        .split(|b| *b == sep)
        .filter_map(|entry| {
            let eq = entry.iter().position(|b| *b == b'=')?;
            let (name, value) = (&entry[..eq], &entry[eq + 1..]);
            let valid = !name.is_empty() && !name.iter().any(|b| b.is_ascii_whitespace());
            valid.then(|| (OsString::from_vec(name.to_vec()), OsString::from_vec(value.to_vec())))
        })
        .collect()
}

/// The env the sidecar runs in: the process's env with the login shell's on top, or the
/// process's own when the probe failed or timed out (`probed` is `None`).
pub fn live_env(probed: Option<Env>, process_env: Env) -> Env {
    let Some(probed) = probed else { return process_env };
    let mut merged: HashMap<OsString, usize> = HashMap::new();
    let mut out: Env = Vec::new();
    for (k, v) in process_env.into_iter().chain(probed) {
        match merged.get(&k) {
            Some(i) => out[*i].1 = v,
            None => {
                merged.insert(k.clone(), out.len());
                out.push((k, v));
            }
        }
    }
    out
}

/// Finds `program`: one with a `/` in it is taken as it is, if it is an executable file;
/// a bare name is searched in the folders of `path_var`, in order.
pub fn lookup(program: &str, path_var: &OsStr) -> Option<PathBuf> {
    if program.is_empty() {
        return None;
    }
    if program.contains('/') {
        let path = PathBuf::from(program);
        return is_executable(&path).then_some(path);
    }
    std::env::split_paths(path_var).filter(|dir| !dir.as_os_str().is_empty()).map(|dir| dir.join(program)).find(|p| is_executable(p))
}

fn is_executable(path: &Path) -> bool {
    std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}
