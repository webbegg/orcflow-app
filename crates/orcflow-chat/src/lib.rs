//! Orcflow's chat, an optional crate on `orcflow-ui` (see `docs/ui-library.md`, P7): an app
//! with no chat never builds it. [`timeline`] holds the scroll that follows a conversation's
//! end and the button back to it; [`message`] the user's bubble and the assistant's reply;
//! [`turn`] what sits under a turn (its status while it runs, Copy once it is done) and the
//! rhythm between parts; [`composer`] where the user writes, with its Send and Stop button.
//!
//! Each piece is a builder keyed in `new` that ends in `.build(t: Theme) -> El`, like every
//! component: stateless (the transcript, what is open and where the timeline holds belong to
//! the app), named for assistive technology, its parts keyed `<key>-<part>`. Ported from
//! opencode-rune's `session-view` (MIT, see `NOTICE`) with its session model cut: the pieces
//! take plain data and callbacks.

#![forbid(unsafe_code)]

pub mod composer;
pub mod message;
pub mod timeline;
pub mod turn;

/// Whether the current locale's text runs right to left: bubbles align to the end and the
/// composer's toolbar mirrors by it.
#[allow(dead_code)]
fn rtl() -> bool {
    orcflow_i18n::direction() == orcflow_i18n::Direction::Rtl
}
