//! What sits under a turn, and the rhythm between parts.

pub mod rhythm;
pub mod tail;

pub use rhythm::{Part, gap_before};
pub use tail::{Tail, TurnTail};
