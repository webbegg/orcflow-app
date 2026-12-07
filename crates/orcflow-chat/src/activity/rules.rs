//! What a tool call is to a group: its [`Kind`] from its name, what a [`Step`] counts as, and
//! when a step was stopped or failed. Pure.
//!
//! Ported from opencode-rune's session-view `activity/rules.rs` (MIT, Copyright (c) 2026
//! Anomaly; see `NOTICE`), cut to plain data: opencode's rule also placed a call by Timeline
//! detail category and layout (a line, a file, an event), and read its status and metadata from
//! the session. Here the app maps its own model onto [`Step`]; Code Mode scripts, subagents
//! and background shells have no kind of their own.

/// What a tool did, which names and orders a group's summary.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    /// Changed files: edit, write, patch.
    Edit,
    /// Read a file.
    Read,
    /// Looked for files or text: glob, grep, list.
    Search,
    /// Ran a command.
    Command,
    /// Fetched a page or searched the web.
    Web,
    /// Any other tool.
    Other,
}

impl Kind {
    /// Every kind in the order a summary counts them after its lead: edits, reads, searches,
    /// fetches, commands, the rest.
    pub const ALL: [Kind; 6] = [Kind::Edit, Kind::Read, Kind::Search, Kind::Web, Kind::Command, Kind::Other];
    /// Every kind in the order one leads a summary: the most consequential work names a group,
    /// changing files over running commands, and both over looking (opencode's `modePriority`,
    /// where exploring is last; reading leads a search, as "Read 4 files" names a group better).
    pub const LEAD: [Kind; 6] = [Kind::Edit, Kind::Command, Kind::Other, Kind::Web, Kind::Read, Kind::Search];

    /// This kind's place in [`ALL`](Self::ALL).
    pub const fn index(self) -> usize {
        match self {
            Kind::Edit => 0,
            Kind::Read => 1,
            Kind::Search => 2,
            Kind::Web => 3,
            Kind::Command => 4,
            Kind::Other => 5,
        }
    }
}

/// A tool's kind from its name, case and edges aside; a name this does not know is
/// [`Kind::Other`]. The old names sessions migrated from (`bash`, `apply_patch`, `multiedit`)
/// read as their current ones.
pub fn kind(name: &str) -> Kind {
    match name.trim().to_ascii_lowercase().as_str() {
        "edit" | "write" | "patch" | "apply_patch" | "multiedit" | "notebookedit" => Kind::Edit,
        "read" => Kind::Read,
        "glob" | "grep" | "list" | "search" => Kind::Search,
        "bash" | "shell" | "execute" | "exec" => Kind::Command,
        "webfetch" | "websearch" | "fetch" => Kind::Web,
        _ => Kind::Other,
    }
}

/// What a command's cancelled run reports as its error.
pub const CANCELLED: &str = "Command cancelled";
/// The whole messages a step stopped by the user reports as its error, besides [`CANCELLED`]
/// (compared trimmed and in any case): opencode's "aborted" and "interrupted", and the abort
/// signal's own error name (`AbortError`) and message ("The operation was aborted").
pub const STOPS: [&str; 4] = ["The operation was aborted", "AbortError", "aborted", "interrupted"];

/// Whether the user stopped a step, by stopping the turn or cancelling its command: it
/// `errored`, and its error `message` is the whole of [`CANCELLED`] or one of [`STOPS`] (trimmed,
/// in any case).
///
/// opencode's `toolStopped` took any message that merely *contained* "abort" or "interrupt", which
/// reads a real failure ("Connection aborted", "ECONNABORTED", "Interrupted system call") as a
/// stop and hides it from the group's count. This fails closed: a message it does not know is a
/// failure. An app that knows better says so with [`Step::stopped`].
pub fn stopped(errored: bool, message: &str) -> bool {
    if !errored {
        return false;
    }
    let message = message.trim();
    std::iter::once(CANCELLED).chain(STOPS).any(|stop| message.eq_ignore_ascii_case(stop))
}

/// Whether a step failed: it `errored` and the user did not stop it (opencode's `toolFailed`).
pub fn failed(errored: bool, message: &str) -> bool {
    errored && !stopped(errored, message)
}

/// One tool call as a group counts it: plain data the app builds from its own model.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Step {
    /// What the tool did.
    pub kind: Kind,
    /// It ended in an error the user did not cause ([`failed`]).
    pub failed: bool,
    /// It is still under way, so the group's label shimmers.
    pub running: bool,
    /// How many files an edit or a read touched; `None` is one. `Some(0)`: nothing has landed
    /// yet (a patch still being written), and the step counts as a plain step ([`Step::counts`]).
    pub files: Option<usize>,
}

impl Step {
    /// A settled step of `kind` that succeeded and touched one file.
    pub const fn new(kind: Kind) -> Self {
        Self { kind, failed: false, running: false, files: None }
    }

    /// A step of the tool called `name` (see [`kind`]), failed or not by its error, if it
    /// `errored`, and its `message` ([`failed`]).
    pub fn of_tool(name: &str, errored: bool, message: &str) -> Self {
        Self { failed: failed(errored, message), ..Self::new(kind(name)) }
    }

    pub const fn failed(mut self, failed: bool) -> Self {
        self.failed = failed;
        self
    }

    /// The user stopped the step (the app knows: its own abort flag, say, rather than the words
    /// of an error, see [`stopped`]): it did not fail, and it is no longer under way.
    pub const fn stopped(mut self) -> Self {
        self.failed = false;
        self.running = false;
        self
    }

    pub const fn running(mut self, running: bool) -> Self {
        self.running = running;
        self
    }

    pub const fn files(mut self, files: usize) -> Self {
        self.files = Some(files);
        self
    }

    /// The kind this step counts as, and how many of it. An edit or a read counts as the files
    /// it touched; any other step counts as one. An edit or a read with no file yet counts as
    /// one step of [`Kind::Other`], so a patch still being written never leads a group "Edited
    /// 0 files" (opencode: an edit step leads only once its files have landed).
    pub const fn counts(&self) -> (Kind, usize) {
        match (self.kind, self.files) {
            (Kind::Edit | Kind::Read, Some(0)) => (Kind::Other, 1),
            (Kind::Edit | Kind::Read, Some(n)) => (self.kind, n),
            (kind, _) => (kind, 1),
        }
    }
}

#[cfg(test)]
mod tests;
