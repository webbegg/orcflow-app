//! The cards a tool call opens to: a console and the files a turn changed (P7b, writer B).
//!
//! - [`plain`] and [`log`]: pure text for them: ANSI escapes and carriage returns cleaned, an
//!   output cut to its tail within a line, a byte and a line-length cap.
//! - [`Console`]: a command over its output in one capped scroll that follows a running command.
//! - [`FileChanges`]: a card of changed files, each opening its diff ([`sleipnir_ui::content`]'s
//!   `diff_view`) flush beneath; [`TurnDiff`]: "N changed files" with their sums over such a card.
//!
//! Ported from opencode-rune's `session-view` (MIT, see `NOTICE`); each file says what it cut.

mod console;
mod files;
pub mod log;
pub mod plain;
mod turn_diff;

pub use console::{CONSOLE_MAX_H, Console};
pub use files::{DIFF_H, FileChanges, FileRow};
pub use turn_diff::{FILES_SHOWN, TurnDiff};
