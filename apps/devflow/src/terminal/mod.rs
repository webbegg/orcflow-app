//! Terminals in devflow (S12), over the server's plain PTY routes (not the `experimental`
//! persistent PTY, D17), on `sleipnir-terminal`'s widget.
//!
//! Two buttons on the session view open one (D25: they belong to sessions, not flows):
//! "Open terminal", a shell in the session's folder (an implementer's is its ticket worktree),
//! and "Raw view", opencode's own TUI attached to the same session. Both end when the user
//! closes the terminal and when devflow closes: every open PTY is removed from the server.
//!
//! - [`hub`]: the terminals in memory and which one the session view shows;
//! - [`view`]: the terminals in the session view, over its transcript;
//! - [`open`]: opening one on the server, the PTY registry, the raw view's program;
//! - [`socket`]: a PTY's WebSocket as the widget's `Source`;
//! - [`scenes`]: the `terminal` scene (canned bytes: no server, no process).
//!
//! [`crate::live_sessions`] carries the work out on workers; nothing here runs a server call on
//! the UI thread.

pub mod hub;
pub mod open;
pub mod scenes;
pub mod socket;
pub mod view;

#[cfg(test)]
mod socket_tests;

pub use hub::{Kind, Pty, Term, Terminals};
