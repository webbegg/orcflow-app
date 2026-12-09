//! `opencode --version` and the range devflow supports (D17: 2.4.x; the recorded fixtures are
//! the API contract, and a server of another minor version may differ from them).

use std::ffi::OsString;
use std::fmt;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

use super::exec;

/// The supported range, as the startup page words it.
pub const SUPPORTED: &str = "2.4.x";

/// How long `opencode --version` gets; it only prints.
pub const VERSION_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Version {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

impl Version {
    /// Whether devflow's client speaks to this server (D17): any 2.4.x.
    pub fn supported(self) -> bool {
        self.major == 2 && self.minor == 4
    }
}

/// The first `major.minor.patch` in `output`, as `opencode --version` prints it (`2.4.3`), with
/// a prefix or suffix tolerated (`v2.4.10`, `opencode/2.4.3`, `2.5.0-beta.1`).
pub fn parse_version(output: &str) -> Option<Version> {
    output.split_whitespace().find_map(parse_token)
}

fn parse_token(token: &str) -> Option<Version> {
    let token = token.trim_start_matches(|c: char| !c.is_ascii_digit());
    let mut parts = token.splitn(3, '.');
    let major = whole_number(parts.next()?)?;
    let minor = whole_number(parts.next()?)?;
    // The patch may carry a suffix: `3-beta.1`.
    let patch = parts.next()?;
    let digits = patch.find(|c: char| !c.is_ascii_digit()).unwrap_or(patch.len());
    Some(Version { major, minor, patch: patch[..digits].parse().ok()? })
}

fn whole_number(s: &str) -> Option<u32> {
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse().ok()
}

/// Runs `<binary> --version` in exactly `env` (nothing of the process's own), and returns what
/// it printed, trimmed. `None` if it can't run, fails, prints nothing, or is still running
/// after `timeout`. Pass an absolute `binary` (from `lookup`): a bare name would be searched on
/// the app's own `PATH`, not on `env`'s.
pub fn read_version(binary: &Path, env: &[(OsString, OsString)], timeout: Duration) -> Option<String> {
    let mut cmd = Command::new(binary);
    cmd.arg("--version").env_clear().envs(env.iter().map(|(k, v)| (k, v)));
    let out = exec::capture(cmd, timeout)?;
    let text = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    (out.success && !text.is_empty()).then_some(text)
}
