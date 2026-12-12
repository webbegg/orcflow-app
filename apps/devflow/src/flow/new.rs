//! Intake (S7): the base branch a new flow starts from, and the flow's folder and first
//! `FLOW.md` under `.scratch/<slug>/` in the project folder.
//!
//! Both read or write the disk (and run `git`): call them from a worker.

use std::fmt;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use super::doc::FlowDoc;
use super::triage;

/// The folder a flow's files live in, inside the project.
pub const SCRATCH: &str = ".scratch";

/// Why a base branch could not be found; the form shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BaseError {
    /// The folder is not a git repository (or does not exist, or git is not installed).
    NotARepo,
    /// The repo has no origin HEAD and its HEAD points at no branch.
    Detached,
}

impl fmt::Display for BaseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            BaseError::NotARepo => crate::t!("new.base.not_a_repo"),
            BaseError::Detached => crate::t!("new.base.detached"),
        })
    }
}

/// Runs `git` in `dir`: its trimmed stdout when it succeeds.
fn git(dir: &Path, args: &[&str]) -> Option<String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_owned()).filter(|s| !s.is_empty())
}

/// The branch a flow in `dir` starts from: the repo's default branch (`origin/HEAD` without
/// `origin/`), else the branch checked out now; with neither, the error the form shows.
pub fn base_branch(dir: &Path) -> Result<String, BaseError> {
    if !dir.is_dir() || git(dir, &["rev-parse", "--git-dir"]).is_none() {
        return Err(BaseError::NotARepo);
    }
    if let Some(head) = git(dir, &["symbolic-ref", "--short", "refs/remotes/origin/HEAD"]) {
        return Ok(head.strip_prefix("origin/").unwrap_or(&head).to_owned());
    }
    git(dir, &["symbolic-ref", "--short", "HEAD"]).ok_or(BaseError::Detached)
}

/// Whether the repo in `dir` has branches `devflow/<slug>/*` (a flow devflow built).
pub fn has_devflow_refs(dir: &Path, slug: &str) -> bool {
    git(dir, &["for-each-ref", "--format=%(refname)", &format!("refs/heads/devflow/{slug}/")]).is_some()
}

/// A flow made on disk.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Created {
    pub slug: String,
    /// `<project>/.scratch/<slug>`.
    pub dir: PathBuf,
}

/// The folder of flow `slug` in `project`.
pub fn flow_dir(project: &Path, slug: &str) -> PathBuf {
    project.join(SCRATCH).join(slug)
}

/// Makes `.scratch/<slug>/` in `project`, the slug from `title` (suffixed `-2`, `-3`, … when the
/// folder exists: nothing is ever overwritten), and writes the first `FLOW.md` into it with
/// `request` verbatim.
pub fn create(project: &Path, title: &str, request: &str) -> io::Result<Created> {
    let scratch = project.join(SCRATCH);
    std::fs::create_dir_all(&scratch)?;
    let base = triage::slug(title);
    let mut slug = triage::unique(&base, |s| scratch.join(s).exists());
    // `create_dir` fails if the folder appeared meanwhile: take the next free one.
    let mut tries = 0;
    let dir = loop {
        let dir = scratch.join(&slug);
        match std::fs::create_dir(&dir) {
            Ok(()) => break dir,
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists && tries < 100 => {
                tries += 1;
                slug = triage::unique(&base, |s| scratch.join(s).exists());
            }
            Err(e) => return Err(e),
        }
    };
    let flow_md = FlowDoc::new(&slug, request).to_text();
    sleipnir_settings::durable::write(&dir.join("FLOW.md"), flow_md.as_bytes())?;
    Ok(Created { slug, dir })
}
