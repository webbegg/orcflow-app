//! A tool call: its row, what it opens to, and a failed call's card (P7b).
//!
//! Ported from opencode-rune's session-view `tools/{mod,error,codemode}.rs` and its
//! `disclosure.rs` (MIT, Copyright (c) 2026 Anomaly; see `NOTICE`), with its session model cut:
//! the pieces take plain data and callbacks, and what is open is the app's (D21: no ghost
//! bodies that fold shut, no transcript, no per-tool dispatch; the app draws the body).
//!
//! - [`ToolCall`]: a 28 pt trigger row (the tool's title, its subject, arguments, a count, a
//!   tag, a repeat badge) and, while open, the app's body under it.
//! - [`ToolError`]: a failed call, a 24 pt trigger that opens to the whole error and Copy.
//! - [`RepeatBadge`]: the `×N` that says a call ran again and again.
//!
//! Every piece is stateless: the app holds `open` (and `copied`) and passes a callback that
//! flips them. Parts are keyed `<key>-<part>`; each piece documents its own.
//!
//! Copy: [`ToolError`] puts its text on the clipboard itself, then calls back so the app can show
//! the tick (as [`sleipnir_ui::content::CodeBlock`] does; so does [`Console`](crate::card::Console)).
//! The turn's tail ([`TurnTail`](crate::turn::TurnTail)) is the other way: it only reports the
//! press and leaves the copy to the app.
//!
//! A subject, an argument and a gist are one line of at most [`LINE_MAX`](crate::card::plain::LINE_MAX)
//! characters: text that long is cut on a character with a `…` before it reaches the shaper.

mod badge;
mod call;
mod error;
#[cfg(test)]
mod testing;
#[cfg(test)]
mod tests;

pub use badge::{RepeatBadge, repeat_text};
pub use call::{Phase, ToolCall, matches_label};
pub use error::{ToolError, clean_error, gist};

use rune::El;
use sleipnir_ui::foundations::SPACE;

/// A tool call's trigger row: the tool's title, its subject and the rest on one line.
pub const TRIGGER_H: f32 = 28.0;
/// A failed call's trigger row: a little lower, as it is a card's head, not a row.
pub const ERROR_H: f32 = 24.0;
const _: () = assert!(ERROR_H < TRIGGER_H);
/// How far an open body sits in from the start of its row.
pub const BODY_INSET: f32 = SPACE.md;
/// Between a body and the trigger above it.
const BODY_TOP: f32 = SPACE.xs;
/// Between the parts of a trigger line: title, subject, arguments, count, tag, badge.
const WORDS_GAP: f32 = SPACE.sm;

/// `body` inset [`BODY_INSET`] from the start of its line. Rune's left padding is the start
/// side (the root's `flow` turns it to the right in a right-to-left locale), so one
/// call serves both.
fn inset(body: El) -> El {
    body.pl(BODY_INSET)
}
