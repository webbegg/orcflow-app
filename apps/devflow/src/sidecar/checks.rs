//! The startup checks (S4): before anything starts, the binary must be found, report a
//! supported version (D17) and the skills folder must exist. A failure names what was found and
//! shows a `StatePage` with "Open settings"; nothing starts.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::Duration;

use super::env::{self, lookup};
use super::version::{Version, parse_version, read_version};

/// Why devflow does not start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    /// `opencodePath` (as the lookup got it) is not an executable, and not on `PATH`.
    NoBinary { looked_for: String },
    /// `opencode --version` is outside 2.4.x; `found` is what it printed, or says it printed
    /// nothing.
    UnsupportedVersion { found: String },
    /// The skills folder is not there.
    MissingSkills { path: PathBuf },
}

/// What the checks found when all is well.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ready {
    pub binary: PathBuf,
    pub version: Version,
}

/// What [`Problem::UnsupportedVersion`] says when the binary printed nothing usable.
pub const NO_VERSION: &str = "no version output";

/// The checks on what was found, in order: the binary, then its version, then the skills
/// folder. `looked_for` is the program as given (for the message), `binary` the lookup's result,
/// `version` what `--version` printed (`None`: it printed nothing or did not run).
pub fn check(looked_for: &str, binary: Option<&Path>, version: Option<&str>, skills_dir: &Path, skills_exist: bool) -> Result<(), Problem> {
    if binary.is_none() {
        return Err(Problem::NoBinary { looked_for: looked_for.to_owned() });
    }
    match version.and_then(parse_version) {
        Some(v) if v.supported() => {}
        _ => return Err(Problem::UnsupportedVersion { found: version.map(first_line).unwrap_or(NO_VERSION).to_owned() }),
    }
    if !skills_exist {
        return Err(Problem::MissingSkills { path: skills_dir.to_owned() });
    }
    Ok(())
}

fn first_line(s: &str) -> &str {
    s.lines().next().unwrap_or(s).trim()
}

/// Runs the checks for real: finds `opencode_path` on `env`'s `PATH`, runs it with `--version`
/// in `env` (within `timeout`) and looks at `skills_dir`. Blocking: the app runs it on its
/// `Worker`, after the live env is known.
pub fn run(opencode_path: &str, env: &[(OsString, OsString)], skills_dir: &Path, timeout: Duration) -> Result<Ready, Problem> {
    let path_var = env::get(env, "PATH").unwrap_or_default();
    let binary = lookup(opencode_path, path_var);
    let printed = binary.as_deref().and_then(|b| read_version(b, env, timeout));
    check(opencode_path, binary.as_deref(), printed.as_deref(), skills_dir, skills_dir.is_dir())?;
    match (binary, printed.as_deref().and_then(parse_version)) {
        (Some(binary), Some(version)) => Ok(Ready { binary, version }),
        // `check` passed, so both are there.
        _ => Err(Problem::UnsupportedVersion { found: NO_VERSION.to_owned() }),
    }
}
