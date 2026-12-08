//! Work off the window's thread: a [`Worker`] is a named thread that sends its results to an
//! [`Inbox`], which the app drains once per frame from an `INGEST` system
//! ([`crate::tick::stage::INGEST`]). Each send wakes the window, so a result is drawn without
//! waiting for input.
//!
//! The waker comes from a setup hook (`KernelBuilder::add_setup`), as the plugin watcher's does
//! ([`crate::plugins::hot`]):
//!
//! ```ignore
//! b.add_setup("my-app.start", |s: &mut App, waker| s.kernel.slots.get_mut(&MINE).start(waker));
//! b.schedule(stage::INGEST, "my-app.drain", |s: &mut App, _, _| {
//!     let m = s.kernel.slots.get_mut(&MINE);
//!     let got = m.inbox.drain();
//!     !got.is_empty() && m.apply(got)
//! });
//! ```

use std::io;
use std::sync::mpsc;
use std::thread::JoinHandle;

/// The window's end: what workers sent, in the order they sent it.
pub struct Inbox<M> {
    tx: mpsc::Sender<M>,
    rx: mpsc::Receiver<M>,
    waker: rune::Waker,
}

impl<M: Send + 'static> Inbox<M> {
    /// An empty inbox whose senders wake the window through `waker`.
    pub fn new(waker: rune::Waker) -> Self {
        let (tx, rx) = mpsc::channel();
        Self { tx, rx, waker }
    }

    /// A sender to hand to a worker.
    pub fn outbox(&self) -> Outbox<M> {
        Outbox { tx: self.tx.clone(), waker: self.waker.clone() }
    }

    /// Everything sent since the last call, in order. Never blocks.
    pub fn drain(&self) -> Vec<M> {
        self.rx.try_iter().collect()
    }
}

/// A worker's end of an [`Inbox`].
pub struct Outbox<M> {
    tx: mpsc::Sender<M>,
    waker: rune::Waker,
}

impl<M> Clone for Outbox<M> {
    fn clone(&self) -> Self {
        Self { tx: self.tx.clone(), waker: self.waker.clone() }
    }
}

impl<M> Outbox<M> {
    /// Sends `message` and wakes the window. False once the inbox is gone: the worker should
    /// stop then.
    pub fn send(&self, message: M) -> bool {
        if self.tx.send(message).is_err() {
            return false;
        }
        (self.waker)();
        true
    }
}

/// A named thread sending to an [`Inbox`]. Dropping it doesn't stop the thread: a worker ends
/// on its own, or when [`Outbox::send`] says the inbox is gone.
pub struct Worker {
    name: String,
    handle: Option<JoinHandle<()>>,
}

impl Worker {
    /// Starts thread `name` running `run` with `outbox`.
    pub fn spawn<M: Send + 'static>(name: impl Into<String>, outbox: Outbox<M>, run: impl FnOnce(Outbox<M>) + Send + 'static) -> io::Result<Self> {
        let name = name.into();
        let handle = std::thread::Builder::new().name(name.clone()).spawn(move || run(outbox))?;
        Ok(Self { name, handle: Some(handle) })
    }

    /// The thread's name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Whether its thread has ended.
    pub fn is_finished(&self) -> bool {
        self.handle.as_ref().is_none_or(JoinHandle::is_finished)
    }

    /// Waits for its thread to end. False if it panicked.
    pub fn join(mut self) -> bool {
        self.handle.take().is_none_or(|h| h.join().is_ok())
    }
}
