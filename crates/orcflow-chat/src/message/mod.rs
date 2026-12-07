//! Messages: the user's bubble and the assistant's reply.

pub mod bubble;
pub mod fold;
pub mod reply;

pub use bubble::{BUBBLE_MAX, LANE, RUN_GAP, UserBubble};
pub use fold::{FOLD_OVER, FOLD_SHOW};
pub use reply::{READING_W, Reply};
