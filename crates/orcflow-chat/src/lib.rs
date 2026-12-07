//! Orcflow's chat, an optional crate on `orcflow-ui` (see `docs/ui-library.md`, P7): an app
//! with no chat never builds it. [`timeline`] holds the scroll that follows a conversation's
//! end and the button back to it; [`message`] the user's bubble and the assistant's reply;
//! [`turn`] what sits under a turn (its status while it runs, Copy once it is done) and the
//! rhythm between parts; [`composer`] where the user writes, with its Send and Stop button.
//! What a turn did (P7b): [`tool`] a tool call's row, [`card`] the console and changed files it
//! opens to, [`activity`] a turn's steps folded into one line, [`reveal`] a streaming reply's pace.
//!
//! Each piece is a builder keyed in `new` that ends in `.build(t: Theme) -> El`, like every
//! component: stateless (the transcript, what is open and where the timeline holds belong to
//! the app), named for assistive technology, its parts keyed `<key>-<part>`. Ported from
//! opencode-rune's `session-view` (MIT, see `NOTICE`) with its session model cut: the pieces
//! take plain data and callbacks.

#![forbid(unsafe_code)]

pub mod activity;
pub mod card;
pub mod composer;
pub mod message;
pub mod reveal;
pub mod timeline;
pub mod tool;
pub mod turn;

/// The widest a conversation's column reads: the timeline holds its rows to it (centred, with
/// margins in a wider window) and a reply's prose to at most it, so a wide window never
/// stretches a line of text.
pub const READING_W: f32 = 720.0;
