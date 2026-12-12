//! The files a hand-off reads (S5, S7): when a research or planning session goes Idle, devflow
//! reads `research.md` and `FLOW.md` at that moment, not what the last poll saw, and decides with
//! [`triage`]'s tables. Also the list of flows a project folder holds.
//!
//! Everything here reads the disk (and runs `git`): call it from a worker.

use std::path::{Path, PathBuf};

use super::doc::Status;
use super::new::flow_dir;
use super::store;
use super::triage::{self, Next};
use crate::config::Role;
use crate::session::RunState;

/// What a hand-off decided, and the `FLOW.md` it read (for the flow view's route table).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Decision {
    pub next: Next,
    /// `FLOW.md`'s text as read, if it could be.
    pub doc: Option<String>,
}

/// The hand-off of `role`'s session in flow `slug` of `project`, which just went Idle: reads its
/// files now and decides. `role` is research or planning; any other role waits.
pub fn decide(project: &Path, slug: &str, role: Role) -> Decision {
    let dir = flow_dir(project, slug);
    let flow = store::read(&dir.join("FLOW.md"));
    let doc_text = flow.as_ref().ok().map(|r| r.doc.to_text());
    let next = match (role, flow) {
        (Role::Research, _) => {
            let found = dir.join("research.md").is_file();
            triage::research_idle(&RunState::Idle, found).unwrap_or(Next::Planning)
        }
        (Role::Planning, Ok(read)) => triage::planning_idle(&read.doc),
        (Role::Planning, Err(e)) => Next::Waiting(format!("FLOW.md can't be read: {e}")),
        (_, _) => Next::Waiting(triage::PLANNING_STOPPED.to_owned()),
    };
    Decision { next, doc: doc_text }
}

/// A flow found in a project folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub project: PathBuf,
    pub slug: String,
    pub status: Option<Status>,
}

/// The flows in `project`: each `.scratch/*/FLOW.md`, by slug.
pub fn scan(project: &Path) -> Vec<Entry> {
    let Ok(dirs) = std::fs::read_dir(project.join(super::new::SCRATCH)) else { return Vec::new() };
    let mut out: Vec<Entry> = dirs
        .flatten()
        .filter(|d| d.path().join("FLOW.md").is_file())
        .filter_map(|d| {
            let slug = d.file_name().into_string().ok()?;
            let status = store::read(&d.path().join("FLOW.md")).ok().and_then(|r| r.doc.status());
            Some(Entry { project: project.to_owned(), slug, status })
        })
        .collect();
    out.sort_by(|a, b| a.slug.cmp(&b.slug));
    out
}
