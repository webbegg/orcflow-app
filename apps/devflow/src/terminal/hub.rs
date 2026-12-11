//! The terminals devflow has open (S12): each is a [`Pane`] on a session's terminal, and which
//! one shows over its session's transcript. Nothing here talks to the server: the view queues what it asks
//! for ([`Terminals::removals`]) and [`crate::live_sessions`] carries it out.

use std::path::PathBuf;
use std::sync::Arc;

use sleipnir_terminal::{Pane, Snapshot, TermEvent, Terminal};

/// What a terminal runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The user's shell, in the session's folder ("Open terminal").
    Shell,
    /// opencode's own TUI, attached to the session ("Raw view").
    Raw,
}

/// A PTY on the server: the folder it was made in and its id, which every route after the first
/// needs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pty {
    pub dir: PathBuf,
    pub id: String,
}

/// One terminal.
pub struct Term {
    pub kind: Kind,
    /// The role session it was opened from.
    pub session: String,
    /// Its PTY on the server; `None` for a canned terminal (a scene).
    pub pty: Option<Pty>,
    pub pane: Pane,
    /// The program is gone: its output ended.
    pub exited: bool,
    /// The snapshot last shown, to tell when the view is out of date.
    seen: Arc<Snapshot>,
}

impl Term {
    pub fn new(kind: Kind, session: &str, pty: Option<Pty>, terminal: Terminal) -> Term {
        let pane = Pane::new(terminal);
        let seen = pane.snapshot();
        Term { kind, session: session.to_owned(), pty, pane, exited: false, seen }
    }
}

/// Every open terminal, and the one the terminal view shows.
pub struct Terminals {
    pub list: Vec<Term>,
    /// The index in [`Self::list`] the session view shows; `None` shows the transcript.
    pub shown: Option<usize>,
    /// Terminals being opened: their PTY is not yet made and connected.
    pub pending: u32,
    /// Why the last one could not be opened.
    pub error: Option<String>,
    /// PTYs the user closed, to remove from the server.
    pub removals: Vec<Pty>,
    /// What the view's handlers get when nothing is shown (a key racing a close).
    spare: Pane,
}

impl Default for Terminals {
    fn default() -> Self {
        Terminals { list: Vec::new(), shown: None, pending: 0, error: None, removals: Vec::new(), spare: Pane::new(Terminal::canned(b"", 80, 24)) }
    }
}

impl Terminals {
    /// Takes a terminal that opened, and shows it.
    pub fn add(&mut self, term: Term) {
        self.pending = self.pending.saturating_sub(1);
        self.error = None;
        self.list.push(term);
        self.shown = Some(self.list.len() - 1);
    }

    /// A terminal could not be opened.
    pub fn failed(&mut self, why: String) {
        self.pending = self.pending.saturating_sub(1);
        self.error = Some(why);
    }

    /// Shows terminal `i`, if there is one.
    pub fn show(&mut self, i: usize) {
        if i < self.list.len() {
            self.shown = Some(i);
        }
    }

    /// Closes terminal `i`: it goes away, and its PTY is queued for removal.
    pub fn close(&mut self, i: usize) {
        if i >= self.list.len() {
            return;
        }
        let term = self.list.remove(i);
        self.removals.extend(term.pty);
        self.shown = match self.shown {
            _ if self.list.is_empty() => None,
            Some(shown) if shown > i => Some(shown - 1),
            // The one closed was shown: the next one takes its place, or the last.
            Some(shown) => Some(shown.min(self.list.len() - 1)),
            None => None,
        };
    }

    /// The terminal shown over `session`'s transcript, if the one shown is its own.
    pub fn current_for(&self, session: &str) -> Option<&Term> {
        self.shown.and_then(|i| self.list.get(i)).filter(|term| term.session == session)
    }

    /// The pane the view's handlers change: the shown terminal's.
    pub fn pane_mut(&mut self) -> &mut Pane {
        match self.shown.filter(|i| *i < self.list.len()) {
            Some(i) => &mut self.list[i].pane,
            None => &mut self.spare,
        }
    }

    /// The terminals' events (a program that ended) and whether any picture is out of date, so
    /// the view is drawn again.
    pub fn poll(&mut self) -> bool {
        let mut changed = false;
        for term in &mut self.list {
            for event in term.pane.take_events() {
                if event == TermEvent::Exited {
                    term.exited = true;
                    changed = true;
                }
            }
            let now = term.pane.snapshot();
            if !Arc::ptr_eq(&now, &term.seen) {
                term.seen = now;
                changed = true;
            }
        }
        changed
    }
}
