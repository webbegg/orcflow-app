//! Feed: [`WhatsNew`](whats_new), dated entries grouped by day, and
//! [`StatePage`](state_page), a whole page saying a place is empty, unavailable or failed.

pub mod state_page;
pub mod whats_new;

pub use state_page::StatePage;
pub use whats_new::{Entry, WhatsNew};
