//! The startup and unexpected-exit policy (S4) as a pure state machine. Time is an input
//! (`now`), nothing sleeps, and the machine never touches a process: it returns [`Action`]s the
//! app executes, and the app feeds it what happened.
//!
//! - **Bind failure**: an exit before `/api/info` first answered. The server is spawned again
//!   on a new port; the third such failure in a row stops for good.
//! - **No answer**: nothing answered within [`ANSWER_WITHIN`] of the spawn. The server is stopped
//!   and the machine stops.
//! - **Unexpected exit** (after an answer): a banner, and one restart. A second exit within
//!   [`RESTART_WINDOW`] of the first stops; one after the window restarts again.
//!
//! The app's loop: execute `Spawn` (a fresh [`free_port`](super::serve::free_port), start the
//! server, tell the machine nothing), call [`Policy::answered`] when `/api/info` answers,
//! [`Policy::exited`] when the child's exit event arrives (not for a child the app itself
//! stopped), and [`Policy::tick`] from the INGEST tick. A stopped machine ignores every input;
//! the stopped page's "Restart" builds a new one with [`Policy::start`].

use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// How long `/api/info` has to answer after a spawn.
pub const ANSWER_WITHIN: Duration = Duration::from_secs(15);
/// Spawns in a row that may fail before the first answer.
pub const MAX_BIND_FAILURES: u32 = 3;
/// A second exit this soon after the first is not restarted.
pub const RESTART_WINDOW: Duration = Duration::from_secs(60);
/// How many stderr lines the stopped page shows.
pub const STDERR_LINES: usize = 20;

/// Why the server is stopped for good.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    /// It exited before answering, [`MAX_BIND_FAILURES`] times in a row.
    BindFailed,
    /// It did not answer within [`ANSWER_WITHIN`].
    NoAnswer,
    /// It exited again within [`RESTART_WINDOW`] of the last time.
    Crashed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// Spawned, not answered yet; `attempt` counts spawns of this startup, from 1.
    Starting {
        attempt: u32,
    },
    Up,
    Stopped {
        reason: Reason,
    },
}

/// What the app does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Start the server on a new free port (the app picks it) and record its pgid and port.
    Spawn,
    /// End the server's group.
    Stop,
    /// Show the "opencode stopped" banner.
    ShowBanner,
    /// Show the "server stopped" page, with the stderr tail.
    ShowStopped(Reason),
}

#[derive(Clone, Debug)]
pub struct Policy {
    state: State,
    /// When the current child was spawned.
    spawned: Instant,
    /// When the server last exited after it was up.
    last_exit: Option<Instant>,
}

impl Policy {
    /// A new run, spawned at `now`: the machine and its first action, [`Action::Spawn`].
    pub fn start(now: Instant) -> (Self, Vec<Action>) {
        (Self { state: State::Starting { attempt: 1 }, spawned: now, last_exit: None }, vec![Action::Spawn])
    }

    pub fn state(&self) -> State {
        self.state
    }

    /// `/api/info` answered: the server is up. (Ignored once up or stopped.)
    pub fn answered(&mut self, _now: Instant) -> Vec<Action> {
        if matches!(self.state, State::Starting { .. }) {
            self.state = State::Up;
        }
        Vec::new()
    }

    /// The child exited (on its own: not one the app stopped).
    pub fn exited(&mut self, now: Instant) -> Vec<Action> {
        match self.state {
            State::Starting { attempt } if attempt >= MAX_BIND_FAILURES => self.stop(Reason::BindFailed, false),
            State::Starting { attempt } => {
                self.state = State::Starting { attempt: attempt + 1 };
                self.spawned = now;
                vec![Action::Spawn]
            }
            State::Up => {
                let soon = self.last_exit.is_some_and(|first| now.saturating_duration_since(first) < RESTART_WINDOW);
                self.last_exit = Some(now);
                if soon {
                    return self.stop(Reason::Crashed, false);
                }
                self.state = State::Starting { attempt: 1 };
                self.spawned = now;
                vec![Action::ShowBanner, Action::Spawn]
            }
            State::Stopped { .. } => Vec::new(),
        }
    }

    /// Time passed: a server that has not answered [`ANSWER_WITHIN`] after its spawn is stopped.
    pub fn tick(&mut self, now: Instant) -> Vec<Action> {
        match self.state {
            State::Starting { .. } if now.saturating_duration_since(self.spawned) >= ANSWER_WITHIN => self.stop(Reason::NoAnswer, true),
            _ => Vec::new(),
        }
    }

    fn stop(&mut self, reason: Reason, end_server: bool) -> Vec<Action> {
        self.state = State::Stopped { reason };
        let mut actions = Vec::new();
        if end_server {
            actions.push(Action::Stop);
        }
        actions.push(Action::ShowStopped(reason));
        actions
    }
}

/// The last [`STDERR_LINES`] lines of the server's stderr, for the stopped page. The app feeds
/// it from the `Supervisor`'s stderr events; stdout is not kept.
#[derive(Clone, Debug, Default)]
pub struct StderrTail {
    lines: VecDeque<String>,
}

impl StderrTail {
    pub fn push(&mut self, line: impl Into<String>) {
        if self.lines.len() == STDERR_LINES {
            self.lines.pop_front();
        }
        self.lines.push_back(line.into());
    }

    /// The kept lines, oldest first.
    pub fn lines(&self) -> impl Iterator<Item = &str> {
        self.lines.iter().map(String::as_str)
    }

    /// The kept lines as one text, for the page.
    pub fn text(&self) -> String {
        self.lines().collect::<Vec<_>>().join("\n")
    }

    pub fn clear(&mut self) {
        self.lines.clear();
    }
}
