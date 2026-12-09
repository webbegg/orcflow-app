//! Notifications about role sessions (S5), through `rune_notify` directly:
//!
//! - posted only while the app is not focused, and each kind only when its toggle in the
//!   settings is on (WaitingUser on by default, Done and Failed off);
//! - the id is `devflow-<session>-<kind>`, so a repeat replaces the last one;
//! - a session that leaves WaitingUser takes its waiting notification back.
//!
//! The decision is [`on_change`], over a [`Notifier`]; [`System`] is the real one, which posts
//! from a worker thread since the first post can take seconds on Linux.

use super::run_state::{RunState, Wait};
use crate::config::Notify;
use crate::t;

/// What a notification is about; the last part of its id.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Waiting,
    Done,
    Failed,
}

impl Kind {
    fn key(self) -> &'static str {
        match self {
            Kind::Waiting => "waiting",
            Kind::Done => "done",
            Kind::Failed => "failed",
        }
    }
}

/// The notification id for `session` and `kind`.
pub fn id(session: &str, kind: Kind) -> String {
    format!("devflow-{session}-{}", kind.key())
}

/// Where notifications go.
pub trait Notifier {
    /// Whether the app is in front, focused.
    fn focused(&self) -> bool;
    fn post(&self, id: &str, title: &str, body: &str);
    fn remove(&self, id: &str);
}

/// What to say: `label` names the session to a person (`t01 · implementer`, say).
pub fn on_change(notifier: &dyn Notifier, toggles: &Notify, session: &str, label: &str, old: &RunState, new: &RunState) {
    if matches!(old, RunState::WaitingUser(_)) && !matches!(new, RunState::WaitingUser(_)) {
        notifier.remove(&id(session, Kind::Waiting));
    }
    if old == new {
        return;
    }
    let (kind, on, body) = match new {
        RunState::WaitingUser(Wait::Approval) => (Kind::Waiting, toggles.waiting_user, t!("notify.approval").to_owned()),
        RunState::WaitingUser(Wait::Answer) => (Kind::Waiting, toggles.waiting_user, t!("notify.answer").to_owned()),
        RunState::Idle if old.is_active() => (Kind::Done, toggles.done, t!("notify.done").to_owned()),
        RunState::Failed(reason) => (Kind::Failed, toggles.failed, t!("notify.failed", reason = reason)),
        _ => return,
    };
    if on && !notifier.focused() {
        notifier.post(&id(session, kind), label, &body);
    }
}

/// The system's notifications (`rune_notify`).
pub struct System;

impl Notifier for System {
    fn focused(&self) -> bool {
        rune_notify::app_focused()
    }

    fn post(&self, id: &str, title: &str, body: &str) {
        let n = rune_notify::Notification::new(id, title).body(body);
        // The first post can take seconds (Linux): never on the window's thread. A failed post
        // only loses the notification.
        let _ = std::thread::Builder::new().name("devflow.notify".into()).spawn(move || rune_notify::post(&n));
    }

    fn remove(&self, id: &str) {
        rune_notify::remove(&[id]);
    }
}
