//! Orcflow's terminal on `orcflow-ui`: a VT engine, fed by a [`Source`], shown as immutable
//! [`Snapshot`]s. An optional crate: it knows nothing of opencode, and does not depend on
//! `orcflow-shell`.
//!
//! This is the engine half. The grid widget, input encodings, paste, selection and the
//! scrollback bar build on [`Terminal`] and [`Snapshot`] next.
//!
//! # Design
//!
//! Adapted from opencode-rune's `crates/terminal` (MIT; credited in `NOTICE`), with a pure-Rust
//! engine, `alacritty_terminal`'s `Term` and parser, in place of Ghostty over FFI (D2). Its
//! `tty` and event loop are not used: there is no local PTY here. Terminals run on a server's
//! PTY and arrive as a [`Source`].
//!
//! - **Source.** What the app gives: `output`, a blocking [`std::io::Read`], and a [`Control`]
//!   for bytes out (input and the engine's replies, such as the answer to `ESC [ c`) and for
//!   resize. The widget owns the size; a server-owned size, suppressed replies and restoring
//!   from a checkpoint are not built (nothing needs them yet).
//! - **Worker.** [`Terminal::new`] starts one worker thread (`orcflow-terminal-<n>`) which owns
//!   the engine. A small reader thread beside it (`orcflow-terminal-<n>-read`) only blocks in
//!   `output.read` and hands chunks over, so the worker can also wait on a timer. The worker
//!   feeds each chunk to the engine at once and shows the screen once 2 ms or 256 KiB of output
//!   have gathered: it builds a [`Snapshot`], stores it and calls the [`rune::Waker`]. The UI
//!   reads [`Terminal::snapshot`] (an `Arc` clone) and sends requests ([`Terminal::resize`],
//!   [`Command`]) the other way. The worker ends when the `Terminal` is dropped; the reader ends
//!   when the output does, so closing the source when the [`Control`] is dropped is the way to
//!   let it go.
//! - **Hidden terminals.** After `set_visible(false)` the worker keeps parsing, so the program
//!   never stalls and the state is right, but builds no snapshot and does not wake the UI;
//!   `set_visible(true)` builds one at once.
//! - **Snapshot.** Plain data with no engine type in it (colours, flags, widths, modes are our
//!   own), so another engine can replace this one. Rows are `Arc<Row>`; a rebuilt snapshot
//!   reuses the previous `Arc` for every row whose content is unchanged.
//! - **Canned.** [`Terminal::canned`] has no process and no threads: it parses its bytes on the
//!   caller's thread, so its snapshot is ready at once and scenes and goldens are deterministic.
//!
//! Not answered (yet): colour and text-area-size queries, clipboard requests.

mod engine;
mod snapshot;
mod source;
mod terminal;

#[cfg(test)]
mod tests;

pub use snapshot::{Cell, CellFlags, CellWidth, Color, Cursor, CursorShape, Modes, Row, Snapshot};
pub use source::{Control, Source};
pub use terminal::{Command, TermEvent, Terminal};
