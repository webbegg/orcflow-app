//! A worker terminal never makes the UI thread wait on its program: not behind a flood of
//! output, not on a program that stops reading its input. And what program output queues for
//! the UI stays small.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::snapshot::Pos;
use crate::{Command, Control, Source, TermEvent, Terminal};

const WAIT: Duration = Duration::from_secs(10);

/// How long a UI call may take: it only queues work (generous, for a loaded machine).
const QUICK: Duration = Duration::from_millis(250);

/// Output that never ends until `stop` is set: coloured lines, as fast as they are read.
struct Flood {
    stop: Arc<AtomicBool>,
    line: Vec<u8>,
    at: usize,
}

impl io::Read for Flood {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.stop.load(Ordering::SeqCst) {
            return Ok(0);
        }
        for b in buf.iter_mut() {
            *b = self.line[self.at];
            self.at = (self.at + 1) % self.line.len();
        }
        Ok(buf.len())
    }
}

/// Output that waits for bytes on a channel, and ends when its sender is dropped.
struct Idle(Receiver<Vec<u8>>);

impl io::Read for Idle {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match self.0.recv() {
            Ok(bytes) => {
                let n = bytes.len().min(buf.len());
                buf[..n].copy_from_slice(&bytes[..n]);
                Ok(n)
            }
            Err(_) => Ok(0),
        }
    }
}

/// A control that takes everything at once.
struct Open;

impl Control for Open {
    fn write(&mut self, _: &[u8]) -> io::Result<()> {
        Ok(())
    }

    fn resize(&mut self, _: u16, _: u16) -> io::Result<()> {
        Ok(())
    }
}

/// A program that stopped reading its input: every write and resize blocks until `release`
/// is dropped.
struct Stuck(Receiver<()>);

impl Control for Stuck {
    fn write(&mut self, _: &[u8]) -> io::Result<()> {
        let _ = self.0.recv();
        Ok(())
    }

    fn resize(&mut self, _: u16, _: u16) -> io::Result<()> {
        let _ = self.0.recv();
        Ok(())
    }
}

fn quick<T>(what: &str, f: impl FnOnce() -> T) -> T {
    let t = Instant::now();
    let out = f();
    assert!(t.elapsed() < QUICK, "{what} took {:?}", t.elapsed());
    out
}

fn waker() -> (rune::Waker, Receiver<()>) {
    let (tx, rx) = mpsc::channel();
    let tx = Mutex::new(tx);
    (
        Arc::new(move || {
            let _ = tx.lock().unwrap().send(());
        }),
        rx,
    )
}

fn flood(stop: &Arc<AtomicBool>) -> Flood {
    Flood { stop: stop.clone(), line: b"\x1b[32mok\x1b[0m a line of output from a busy program\r\n".to_vec(), at: 0 }
}

/// The UI's calls return at once even while the worker is stuck and the queue from the reader
/// is full: the worker is held inside its waker, so this needs no timing luck.
#[test]
fn terminal_ui_requests_do_not_wait_behind_a_flooding_source() {
    let stop = Arc::new(AtomicBool::new(false));
    let hold = Arc::new(AtomicBool::new(false));
    let (held_tx, held) = mpsc::channel::<()>();
    let (release, gate) = mpsc::channel::<()>();
    let (held_tx, gate) = (Mutex::new(held_tx), Mutex::new(gate));
    let holding = hold.clone();
    let waker: rune::Waker = Arc::new(move || {
        if holding.load(Ordering::SeqCst) {
            let _ = held_tx.lock().unwrap().send(());
            let _ = gate.lock().unwrap().recv();
        }
    });
    let term = Terminal::new(Source { output: Box::new(flood(&stop)), control: Box::new(Open) }, 80, 24, waker);
    hold.store(true, Ordering::SeqCst);
    held.recv_timeout(WAIT).expect("the worker reached its waker");
    // The reader fills the queue meanwhile.
    std::thread::sleep(Duration::from_millis(200));
    let (done_tx, done) = mpsc::channel();
    let ui = std::thread::spawn(move || {
        term.set_visible(false);
        term.set_visible(true);
        term.command(Command::Scroll(1));
        term.resize(81, 24).unwrap();
        term.write(b"x").unwrap();
        drop(term);
        done_tx.send(()).unwrap();
    });
    let returned = done.recv_timeout(Duration::from_secs(2));
    hold.store(false, Ordering::SeqCst);
    drop(release);
    stop.store(true, Ordering::SeqCst);
    ui.join().unwrap();
    assert!(returned.is_ok(), "a UI call waited for the stuck worker");
}

#[test]
fn terminal_text_is_answered_while_output_floods() {
    let stop = Arc::new(AtomicBool::new(false));
    let (waker, _woke) = waker();
    let term = Terminal::new(Source { output: Box::new(flood(&stop)), control: Box::new(Open) }, 80, 24, waker);
    std::thread::sleep(Duration::from_millis(200));
    for _ in 0..5 {
        quick("command", || term.command(Command::Scroll(1)));
        let text = term.text_between(Pos { line: 0, col: 0 }, Pos { line: 0, col: 1 });
        assert!(!text.is_empty(), "answered within its second");
    }
    quick("drop", || drop(term));
    stop.store(true, Ordering::SeqCst);
}

#[test]
fn terminal_input_never_waits_on_a_program_that_stops_reading() {
    let (release, stuck) = mpsc::channel::<()>();
    let (feed, idle) = mpsc::channel();
    let (waker, _woke) = waker();
    let term = Terminal::new(Source { output: Box::new(Idle(idle)), control: Box::new(Stuck(stuck)) }, 20, 5, waker);
    for _ in 0..100 {
        quick("write", || term.write(b"typed while the program reads nothing")).unwrap();
    }
    quick("resize", || term.resize(30, 6)).unwrap();
    // The engine's reply to a query goes the same way, and doesn't stop the worker either.
    feed.send(b"\x1b[c then text".to_vec()).unwrap();
    let t = Instant::now();
    while !term.snapshot().text().contains("then text") {
        assert!(t.elapsed() < WAIT, "the worker went on showing output");
        std::thread::sleep(Duration::from_millis(10));
    }
    quick("drop", || drop(term));
    drop(release);
    drop(feed);
}

#[test]
fn terminal_input_for_a_program_that_stops_reading_is_bounded() {
    let (release, stuck) = mpsc::channel::<()>();
    let (feed, idle) = mpsc::channel();
    let (waker, _woke) = waker();
    let term = Terminal::new(Source { output: Box::new(Idle(idle)), control: Box::new(Stuck(stuck)) }, 20, 5, waker);
    let chunk = vec![b'x'; 64 * 1024];
    let taken = (0..64).take_while(|_| term.write(&chunk).is_ok()).count();
    assert!(taken * chunk.len() <= crate::MAX_QUEUED_INPUT + chunk.len(), "{taken} chunks queued");
    let refused = term.write(b"more").unwrap_err();
    assert_eq!(refused.kind(), io::ErrorKind::WouldBlock);
    drop(term);
    drop(release);
    drop(feed);
}

#[test]
fn terminal_events_stay_small_whatever_the_program_sends() {
    let mut bytes = Vec::new();
    for i in 0..1000 {
        bytes.extend_from_slice(b"\x07");
        bytes.extend_from_slice(format!("\x1b]0;title {i}\x07").as_bytes());
    }
    let t = Terminal::canned(&bytes, 20, 5);
    let events = t.take_events();
    assert!(events.len() <= 256, "{} events", events.len());
    assert_eq!(events.last(), Some(&TermEvent::Title("title 999".into())));
    let long = format!("\x1b]2;{}\x07\x07\x07\x07", "a".repeat(5000));
    let t = Terminal::canned(long.as_bytes(), 20, 5);
    match t.take_events().as_slice() {
        [TermEvent::Title(title), TermEvent::Bell] => assert_eq!(title.chars().count(), 256),
        other => panic!("{other:?}"),
    }
}

#[test]
fn terminal_hidden_exit_wakes_the_ui() {
    let (feed, idle): (Sender<Vec<u8>>, _) = mpsc::channel();
    let (waker, woke) = waker();
    let term = Terminal::new(Source { output: Box::new(Idle(idle)), control: Box::new(Open) }, 20, 5, waker);
    term.set_visible(false);
    // A round trip through the worker: it has taken the hide.
    term.text_between(Pos { line: 0, col: 0 }, Pos { line: 0, col: 1 });
    while woke.try_recv().is_ok() {}
    feed.send(b"hidden output".to_vec()).unwrap();
    assert!(woke.recv_timeout(Duration::from_millis(300)).is_err(), "output while hidden doesn't wake");
    drop(feed);
    assert!(woke.recv_timeout(WAIT).is_ok(), "the end of the program does");
    assert_eq!(term.take_events(), [TermEvent::Exited]);
}
