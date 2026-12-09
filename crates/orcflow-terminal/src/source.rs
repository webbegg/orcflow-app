//! What the app gives a terminal: [`Source`], bytes in and bytes out.

use std::io;

/// The write side of a [`Source`]: what a view's input and the engine's replies go through, and
/// the size the widget owns.
///
/// One `Control` is shared by the UI (key presses, paste, resize) and the worker (replies), under
/// a lock; keep `write` short, and make it return rather than wait for the program to read.
/// Dropping the last handle (the `Terminal` and its worker are done) is the cue to close the
/// source.
pub trait Control {
    /// Sends `bytes` to the program.
    fn write(&mut self, bytes: &[u8]) -> io::Result<()>;

    /// Tells the program its screen is now `cols` by `rows` cells.
    fn resize(&mut self, cols: u16, rows: u16) -> io::Result<()>;
}

/// Where a terminal's bytes come from and go to: a PTY, a server's terminal stream, a test.
///
/// The two halves are split so the worker can block in `output.read` while the UI writes through
/// `control`.
pub struct Source {
    /// The program's output. `read` may block; `Ok(0)` or an error ends the terminal.
    pub output: Box<dyn io::Read + Send>,
    /// Input, replies and resize.
    pub control: Box<dyn Control + Send>,
}

/// A control that goes nowhere: canned terminals.
pub(crate) struct Sink;

impl Control for Sink {
    fn write(&mut self, _bytes: &[u8]) -> io::Result<()> {
        Ok(())
    }

    fn resize(&mut self, _cols: u16, _rows: u16) -> io::Result<()> {
        Ok(())
    }
}
