//! The timeline: a scroll of the app's rows that follows its end while the reader is there,
//! holds still while they read further up, and offers a way back.
//!
//! - [`follow`]: the pure machine the app steps (`Following`, `Detached`, `Anchored`);
//! - [`Timeline`]: the keyed scroll of the app's rows, reporting [`follow::Event`]s;
//! - [`VirtualTimeline`]: the same timeline with its rows built from the app's state, only those
//!   near the view, for a long conversation;
//! - [`JumpToLatest`]: a small raised button, shown only while far, that rises in.
//!
//! The app holds the [`follow::Follow`] state (the transcript and where the reader stands are
//! the app's): the timeline reports, the app steps, and passes the result back as
//! `.following(..)` and `JumpToLatest::shown(..)`.

pub mod follow;
mod frame;
pub mod jump;
pub mod scroll;
pub mod virtualized;

pub use follow::{Effect, Event, Follow, step};
pub use jump::JumpToLatest;
pub use scroll::{FAR_MIN, Timeline, jump_to_end, scroll_key};
pub use virtualized::VirtualTimeline;
