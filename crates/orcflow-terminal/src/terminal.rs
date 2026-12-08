//! [`Terminal`]: the UI's handle, and the worker behind it.
//!
//! Both kinds of terminal run the same [`Pump`] (engine, snapshot slot, visibility): a worker
//! terminal on its own thread, a canned one synchronously on the caller's.

use std::io;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use crate::engine::Core;
use crate::snapshot::{Pos, Snapshot};
use crate::source::{Control, Sink, Source};

/// How long output may wait before the screen is rebuilt for it.
pub(crate) const BATCH_BUDGET: Duration = Duration::from_millis(2);
/// How much output may wait before the screen is rebuilt for it.
pub(crate) const BATCH_MAX_BYTES: usize = 256 * 1024;
/// How long [`Terminal::text_between`] waits for the worker's answer.
const TEXT_WAIT: Duration = Duration::from_secs(1);
/// The size of one read from the source.
const READ_CHUNK: usize = 64 * 1024;
/// How many chunks the reader may be ahead of the worker (it blocks beyond that).
const QUEUE_CHUNKS: usize = 64;

/// What the terminal tells the UI besides its picture. Fetched with [`Terminal::take_events`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TermEvent {
    /// The program set the title (OSC 0 / 2); an empty string resets it.
    Title(String),
    /// The program rang the bell (BEL).
    Bell,
    /// The source's output ended: the program is gone.
    Exited,
}

/// A request the UI sends to the worker.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Command {
    /// Scrolls the view this many lines up into the history (negative: down).
    Scroll(i32),
    /// Scrolls the view to this many lines up in the history (0 is the live screen).
    ScrollTo(usize),
    /// Scrolls to the oldest line of the history.
    ScrollToTop,
    /// Scrolls back to the live screen.
    ScrollToBottom,
}

/// Everything the worker's inbox carries.
enum Msg {
    Output(Vec<u8>),
    End,
    Resize(u16, u16),
    Visible(bool),
    Command(Command),
    /// The text between two places, answered on the channel.
    Text(Pos, Pos, SyncSender<String>),
    Shutdown,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What the UI and the worker share.
struct Shared {
    snapshot: Mutex<Arc<Snapshot>>,
    events: Mutex<Vec<TermEvent>>,
    control: Mutex<Box<dyn Control + Send>>,
    /// Asks the UI for a frame; none for a canned terminal.
    waker: Option<rune::Waker>,
}

/// The engine with the rules for when to show it.
struct Pump {
    core: Core,
    shared: Arc<Shared>,
    visible: bool,
    /// The engine changed since the last snapshot.
    dirty: bool,
}

impl Pump {
    fn new(shared: Arc<Shared>, cols: u16, rows: u16) -> Pump {
        Pump { core: Core::new(cols, rows), shared, visible: true, dirty: false }
    }

    /// Parses output, then answers the program and queues the events. Builds nothing.
    fn feed(&mut self, bytes: &[u8]) {
        self.core.feed(bytes);
        self.dirty = true;
        self.settle();
    }

    fn settle(&mut self) {
        let pending = self.core.take_pending();
        if !pending.replies.is_empty() {
            // A failed reply is the source's end, which the output side reports.
            lock(&self.shared.control).write(&pending.replies).ok();
        }
        if !pending.events.is_empty() {
            lock(&self.shared.events).extend(pending.events);
        }
    }

    fn resize(&mut self, cols: u16, rows: u16) {
        self.core.resize(cols, rows);
        self.dirty = true;
    }

    fn command(&mut self, command: Command) {
        match command {
            Command::Scroll(lines) => self.core.scroll(lines),
            Command::ScrollTo(offset) => self.core.scroll_to(offset),
            Command::ScrollToTop => self.core.scroll_to_top(),
            Command::ScrollToBottom => self.core.scroll_to_bottom(),
        }
        self.dirty = true;
    }

    /// Showing builds a snapshot; hiding keeps parsing and builds none.
    fn set_visible(&mut self, visible: bool) {
        self.visible = visible;
        self.dirty |= visible;
    }

    /// The output ended.
    fn end(&mut self) {
        lock(&self.shared.events).push(TermEvent::Exited);
        self.dirty = true;
    }

    /// A synchronized update the program began ran out of time.
    fn expire_sync(&mut self) {
        if self.core.sync_deadline().is_some_and(|d| d <= Instant::now()) {
            self.core.stop_sync();
            self.dirty = true;
            self.settle();
        }
    }

    /// Builds a snapshot and wakes the UI, if the terminal is shown and something changed.
    fn publish(&mut self) {
        if !self.visible || !self.dirty {
            return;
        }
        self.dirty = false;
        *lock(&self.shared.snapshot) = self.core.snapshot();
        if let Some(waker) = &self.shared.waker {
            waker();
        }
    }
}

enum Backend {
    /// Parses on the caller's thread.
    Sync(Box<Mutex<Pump>>),
    /// Parses on a worker thread.
    Worker(SyncSender<Msg>),
}

/// A terminal: a VT engine over a [`Source`], and the picture of it the UI draws.
///
/// All methods take `&self` and are for the UI thread. See the crate docs for the design.
pub struct Terminal {
    shared: Arc<Shared>,
    backend: Backend,
    /// The size last asked for, so a view can call [`Terminal::resize`] every frame.
    size: Mutex<(u16, u16)>,
}

fn clamp_size(cols: u16, rows: u16) -> (u16, u16) {
    (cols.max(2), rows.max(1))
}

impl Terminal {
    /// A terminal on `source`, `cols` by `rows` cells, with a worker thread that reads its
    /// output, batches it (2 ms or 256 KiB), feeds the engine, builds a snapshot and calls
    /// `waker`. Starts shown.
    pub fn new(source: Source, cols: u16, rows: u16, waker: rune::Waker) -> Terminal {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let (cols, rows) = clamp_size(cols, rows);
        let Source { output, control } = source;
        let shared = Arc::new(Shared {
            snapshot: Mutex::new(Arc::new(Snapshot::blank(cols, rows))),
            events: Mutex::new(Vec::new()),
            control: Mutex::new(control),
            waker: Some(waker),
        });
        let (tx, rx) = mpsc::sync_channel(QUEUE_CHUNKS);
        let worker_shared = shared.clone();
        let worker = thread::Builder::new().name(format!("orcflow-terminal-{n}")).spawn(move || run_worker(rx, Pump::new(worker_shared, cols, rows)));
        let backend = match worker {
            Ok(_) => {
                let reader_tx = tx.clone();
                let spawned = thread::Builder::new().name(format!("orcflow-terminal-{n}-read")).spawn(move || read_output(output, reader_tx));
                if spawned.is_err() {
                    tx.send(Msg::End).ok();
                }
                Backend::Worker(tx)
            }
            Err(_) => {
                // No thread to run on: an ended terminal.
                let mut pump = Pump::new(shared.clone(), cols, rows);
                pump.end();
                pump.publish();
                Backend::Sync(Box::new(Mutex::new(pump)))
            }
        };
        Terminal { shared, backend, size: Mutex::new((cols, rows)) }
    }

    /// A terminal with no process and no thread: it parses `bytes` now, on this thread, so
    /// [`snapshot`](Terminal::snapshot) is ready at once. For scenes, goldens and tests. Its
    /// writes go nowhere.
    pub fn canned(bytes: &[u8], cols: u16, rows: u16) -> Terminal {
        Terminal::canned_with_control(bytes, cols, rows, Box::new(Sink))
    }

    /// [`canned`](Terminal::canned) with a `control` that sees the terminal's input, replies and
    /// resizes (a test's fake source).
    pub fn canned_with_control(bytes: &[u8], cols: u16, rows: u16, control: Box<dyn Control + Send>) -> Terminal {
        let (cols, rows) = clamp_size(cols, rows);
        let shared = Arc::new(Shared {
            snapshot: Mutex::new(Arc::new(Snapshot::blank(cols, rows))),
            events: Mutex::new(Vec::new()),
            control: Mutex::new(control),
            waker: None,
        });
        let mut pump = Pump::new(shared.clone(), cols, rows);
        pump.feed(bytes);
        pump.publish();
        Terminal { shared, backend: Backend::Sync(Box::new(Mutex::new(pump))), size: Mutex::new((cols, rows)) }
    }

    /// The latest picture. Cheap: an `Arc` clone.
    pub fn snapshot(&self) -> Arc<Snapshot> {
        lock(&self.shared.snapshot).clone()
    }

    /// Sends `bytes` to the program (key presses, paste).
    pub fn write(&self, bytes: &[u8]) -> io::Result<()> {
        lock(&self.shared.control).write(bytes)
    }

    /// Resizes to `cols` by `rows`: the engine reflows its lines and the source is told. Does
    /// nothing when the size is the one already asked for.
    pub fn resize(&self, cols: u16, rows: u16) -> io::Result<()> {
        let (cols, rows) = clamp_size(cols, rows);
        {
            let mut size = lock(&self.size);
            if *size == (cols, rows) {
                return Ok(());
            }
            *size = (cols, rows);
        }
        let told = lock(&self.shared.control).resize(cols, rows);
        self.send(Msg::Resize(cols, rows));
        told
    }

    /// Shows or hides the terminal. A hidden one keeps parsing its output but builds no
    /// snapshot and never wakes the UI; showing it builds one at once.
    pub fn set_visible(&self, visible: bool) {
        self.send(Msg::Visible(visible));
    }

    /// Sends the worker a [`Command`].
    pub fn command(&self, command: Command) {
        self.send(Msg::Command(command));
    }

    /// The text from `start` to `end` (either order, both cells included) anywhere in the
    /// screen and its scrollback: a line break between rows but none inside a wrapped line, and
    /// no blanks trailing a line. Asks the worker, so it waits for it (up to a second, then
    /// answers with nothing); meant for a copy, not for every frame.
    pub fn text_between(&self, start: Pos, end: Pos) -> String {
        let (start, end) = if start <= end { (start, end) } else { (end, start) };
        match &self.backend {
            Backend::Sync(pump) => lock(pump).core.text_between(start, end),
            Backend::Worker(tx) => {
                let (reply, answer) = mpsc::sync_channel(1);
                if tx.send(Msg::Text(start, end, reply)).is_err() {
                    return String::new();
                }
                answer.recv_timeout(TEXT_WAIT).unwrap_or_default()
            }
        }
    }

    /// The events since the last call: titles, bells, the end of the output.
    pub fn take_events(&self) -> Vec<TermEvent> {
        std::mem::take(&mut *lock(&self.shared.events))
    }

    fn send(&self, msg: Msg) {
        match &self.backend {
            Backend::Worker(tx) => {
                // A worker that is gone has nothing left to tell.
                tx.send(msg).ok();
            }
            Backend::Sync(pump) => {
                let mut pump = lock(pump);
                apply(&mut pump, msg);
                pump.publish();
            }
        }
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        if let Backend::Worker(tx) = &self.backend {
            tx.send(Msg::Shutdown).ok();
        }
    }
}

/// Applies a message that is not output to the pump; false for the one that ends the worker.
fn apply(pump: &mut Pump, msg: Msg) -> bool {
    match msg {
        Msg::Output(bytes) => pump.feed(&bytes),
        Msg::End => pump.end(),
        Msg::Resize(cols, rows) => pump.resize(cols, rows),
        Msg::Visible(visible) => pump.set_visible(visible),
        Msg::Command(command) => pump.command(command),
        Msg::Text(start, end, reply) => {
            reply.send(pump.core.text_between(start, end)).ok();
        }
        Msg::Shutdown => return false,
    }
    true
}

/// The reader thread: blocks on the source's output and hands chunks to the worker.
fn read_output(mut output: Box<dyn io::Read + Send>, tx: SyncSender<Msg>) {
    let mut buf = vec![0u8; READ_CHUNK];
    loop {
        match output.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                if tx.send(Msg::Output(buf[..n].to_vec())).is_err() {
                    return;
                }
            }
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(_) => break,
        }
    }
    tx.send(Msg::End).ok();
}

/// The worker: feeds output to the engine at once, and shows the screen after 2 ms or 256 KiB
/// of it. It ends when the terminal is dropped.
fn run_worker(rx: Receiver<Msg>, mut pump: Pump) {
    // When the oldest output not yet shown arrived, and how much there is.
    let mut batch: Option<(Instant, usize)> = None;
    loop {
        let deadline = [batch.map(|(since, _)| since + BATCH_BUDGET), pump.core.sync_deadline()].into_iter().flatten().min();
        let msg = match deadline {
            None => match rx.recv() {
                Ok(msg) => Some(msg),
                Err(_) => break,
            },
            Some(at) => match rx.recv_timeout(at.saturating_duration_since(Instant::now())) {
                Ok(msg) => Some(msg),
                Err(mpsc::RecvTimeoutError::Timeout) => None,
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            },
        };
        match msg {
            Some(Msg::Output(bytes)) => {
                let (since, total) = batch.unwrap_or((Instant::now(), 0));
                batch = Some((since, total + bytes.len()));
                pump.feed(&bytes);
            }
            Some(msg) => {
                if !apply(&mut pump, msg) {
                    break;
                }
                // The UI asked for this, or the output is over: show it now.
                batch = None;
                pump.publish();
            }
            None => {}
        }
        pump.expire_sync();
        if let Some((since, total)) = batch
            && (total >= BATCH_MAX_BYTES || since.elapsed() >= BATCH_BUDGET)
        {
            batch = None;
            pump.publish();
        }
        if pump.core.sync_deadline().is_none() && batch.is_none() {
            // A synchronized update that just ended shows now.
            pump.publish();
        }
    }
}
