//! A turn's steps folded into one summary line, and its thoughts (P7b).
//!
//! Ported from opencode-rune's session-view `activity` (`rules`, `label`) and the group and
//! thought rows of `turns/view.rs` (MIT, Copyright (c) 2026 Anomaly; see `NOTICE`), with its
//! session model, Code Mode and MCP rows, subagents and background shells cut (D21): the
//! pieces take plain data and callbacks.
//!
//! - [`rules`]: a tool's [`Kind`] from its name (edit, read, search, command, web, other), the
//!   [`Step`] a group counts and what kind it counts as, and when a step was stopped or failed.
//! - [`label`]: a group's summary from its steps, "Edited 2 files · 3 reads, 1 command".
//! - [`ActivityGroup`]: a disclosure whose trigger is that label, shimmering while a step runs;
//!   open, it shows the app's step rows 14 in from a rail.
//! - [`Thoughts`]: "Thought for 4s", or the live [`heading()`](heading::heading) of the reasoning while it runs,
//!   opening to the reasoning as prose.
//!
//! Stateless like every component: the app holds `open`, passes the steps' facts and rows.

pub mod group;
pub mod heading;
pub mod label;
pub mod rules;
pub mod thoughts;

pub use group::ActivityGroup;
pub use heading::heading;
pub use rules::{Kind, Step};
pub use thoughts::Thoughts;
