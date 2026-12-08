//! Tests of the terminal: canned bytes for the cells, a fake source for the worker.

use std::io;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::engine::Core;
use crate::snapshot::{CellFlags, CellWidth, Color, CursorShape};
use crate::{Command, Control, Source, TermEvent, Terminal};

const WAIT: Duration = Duration::from_secs(10);

/// What a fake control saw.
#[derive(Debug, PartialEq, Eq)]
enum Seen {
    /// The bytes, and the name of the thread that wrote them.
    Write(Vec<u8>, String),
    Resize(u16, u16),
    Dropped,
}

/// A control that reports on a channel and keeps a log for the tests that stay on one thread.
struct Fake {
    tx: Sender<Seen>,
    log: Arc<Mutex<Log>>,
}

#[derive(Default)]
struct Log {
    written: Vec<u8>,
    resizes: Vec<(u16, u16)>,
}

impl Control for Fake {
    fn write(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.log.lock().unwrap().written.extend_from_slice(bytes);
        let name = std::thread::current().name().unwrap_or_default().to_owned();
        self.tx.send(Seen::Write(bytes.to_vec(), name)).ok();
        Ok(())
    }

    fn resize(&mut self, cols: u16, rows: u16) -> io::Result<()> {
        self.log.lock().unwrap().resizes.push((cols, rows));
        self.tx.send(Seen::Resize(cols, rows)).ok();
        Ok(())
    }
}

impl Drop for Fake {
    fn drop(&mut self) {
        self.tx.send(Seen::Dropped).ok();
    }
}

fn fake() -> (Fake, Receiver<Seen>, Arc<Mutex<Log>>) {
    let (tx, rx) = mpsc::channel();
    let log = Arc::new(Mutex::new(Log::default()));
    (Fake { tx, log: log.clone() }, rx, log)
}

/// Output fed from a channel: a read blocks until bytes arrive, and ends when the sender is dropped.
struct ChannelOutput(Receiver<Vec<u8>>);

impl io::Read for ChannelOutput {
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

/// A worker terminal on a fake source: the sender of its output, what its control saw, and how
/// often it woke the UI.
struct Rig {
    term: Terminal,
    output: Sender<Vec<u8>>,
    seen: Receiver<Seen>,
    woke: Receiver<()>,
}

fn rig(cols: u16, rows: u16) -> Rig {
    let (control, seen, _log) = fake();
    let (output, out_rx) = mpsc::channel();
    let (woke_tx, woke) = mpsc::channel();
    let woke_tx = Mutex::new(woke_tx);
    let waker: rune::Waker = Arc::new(move || {
        woke_tx.lock().unwrap().send(()).ok();
    });
    let source = Source { output: Box::new(ChannelOutput(out_rx)), control: Box::new(control) };
    Rig { term: Terminal::new(source, cols, rows, waker), output, seen, woke }
}

#[test]
fn terminal_canned_ansi_gives_cells() {
    let t = Terminal::canned("\x1b[31mred\x1b[0m \x1b[1mbold\x1b[0m 世\r\n\x1b[38;2;1;2;3mrgb\x1b[0m\x1b[48;5;200m.".as_bytes(), 20, 4);
    let s = t.snapshot();
    assert_eq!((s.cols, s.rows), (20, 4));
    assert_eq!(s.lines.len(), 4);
    assert!(s.lines.iter().all(|r| r.cells.len() == 20));

    let r = s.cell(0, 0).unwrap();
    assert_eq!((r.ch, r.fg, r.flags), ('r', Color::Indexed(1), CellFlags::EMPTY));
    assert_eq!(s.cell(3, 0).unwrap().fg, Color::Default);
    let b = s.cell(4, 0).unwrap();
    assert_eq!(b.ch, 'b');
    assert!(b.flags.contains(CellFlags::BOLD));
    assert!(!s.cell(9 - 1, 0).unwrap().flags.contains(CellFlags::BOLD));

    let lead = s.cell(9, 0).unwrap();
    let spacer = s.cell(10, 0).unwrap();
    assert_eq!((lead.ch, lead.width), ('世', CellWidth::WideLead));
    assert_eq!(spacer.width, CellWidth::WideSpacer);
    assert_eq!(s.row_text(0), "red bold 世");

    assert_eq!(s.cell(0, 1).unwrap().fg, Color::Rgb(1, 2, 3));
    assert_eq!(s.cell(3, 1).unwrap().bg, Color::Indexed(200));
}

#[test]
fn terminal_cursor_and_emoji_cells() {
    let t = Terminal::canned("ab😀c".as_bytes(), 10, 3);
    let s = t.snapshot();
    let lead = s.cell(2, 0).unwrap();
    assert_eq!((lead.ch, lead.width), ('😀', CellWidth::WideLead));
    assert_eq!(s.cell(3, 0).unwrap().width, CellWidth::WideSpacer);
    assert_eq!(s.cell(4, 0).unwrap().ch, 'c');
    assert_eq!((s.cursor.col, s.cursor.row), (5, 0));
    assert!(s.cursor.visible);
    assert_eq!(s.cursor.shape, CursorShape::Block);

    let t = Terminal::canned(b"ab\r\nxy\x1b[?25l", 10, 3);
    let s = t.snapshot();
    assert_eq!((s.cursor.col, s.cursor.row), (2, 1));
    assert!(!s.cursor.visible, "the program hid it");
}

#[test]
fn terminal_combining_characters_stay_with_their_cell() {
    let t = Terminal::canned("e\u{301}x".as_bytes(), 10, 2);
    let s = t.snapshot();
    let e = s.cell(0, 0).unwrap();
    assert_eq!((e.ch, e.zerowidth.as_slice()), ('e', ['\u{301}'].as_slice()));
    assert_eq!(s.cell(1, 0).unwrap().ch, 'x');
    assert_eq!(s.row_text(0), "e\u{301}x");
}

#[test]
fn terminal_resize_reflows_and_reaches_the_source() {
    let (control, _seen, log) = fake();
    let t = Terminal::canned_with_control(b"0123456789abcde", 10, 5, Box::new(control));
    let s = t.snapshot();
    assert_eq!((s.row_text(0), s.row_text(1)), ("0123456789".into(), "abcde".into()));
    assert!(s.lines[0].wrapped);

    t.resize(5, 5).unwrap();
    let s = t.snapshot();
    assert_eq!((s.cols, s.rows), (5, 5));
    // The engine keeps the reflowed line's first row in the history.
    assert_eq!((s.history, s.row_text(0), s.row_text(1)), (1, "56789".into(), "abcde".into()));
    t.command(Command::ScrollToTop);
    let s = t.snapshot();
    let rows: Vec<String> = (0..3).map(|r| s.row_text(r)).collect();
    assert_eq!(rows, ["01234", "56789", "abcde"]);
    assert!(s.lines[0].wrapped && s.lines[1].wrapped && !s.lines[2].wrapped);
    assert_eq!(log.lock().unwrap().resizes, [(5, 5)]);

    t.resize(5, 5).unwrap();
    assert_eq!(log.lock().unwrap().resizes.len(), 1, "the same size is not sent twice");
    t.resize(8, 3).unwrap();
    assert_eq!(log.lock().unwrap().resizes, [(5, 5), (8, 3)]);
}

#[test]
fn terminal_title_and_bell_events() {
    let t = Terminal::canned(b"\x1b]0;hello\x07\x07\x1b]2;two\x1b\\", 10, 2);
    assert_eq!(t.take_events(), [TermEvent::Title("hello".into()), TermEvent::Bell, TermEvent::Title("two".into())]);
    assert!(t.take_events().is_empty());
    assert_eq!(t.snapshot().title, "two");
}

#[test]
fn terminal_replies_are_written_back() {
    let (control, _seen, log) = fake();
    let t = Terminal::canned_with_control(b"\x1b[c", 10, 2, Box::new(control));
    {
        let written = log.lock().unwrap().written.clone();
        assert!(written.starts_with(b"\x1b[?") && written.ends_with(b"c"), "{written:?}");
    }

    // UI input goes through the same control.
    log.lock().unwrap().written.clear();
    t.write(b"ls\r").unwrap();
    assert_eq!(log.lock().unwrap().written, b"ls\r");

    let (control, _seen, log) = fake();
    let _t = Terminal::canned_with_control(b"ab\r\n\x1b[6n", 10, 4, Box::new(control));
    assert_eq!(log.lock().unwrap().written, b"\x1b[2;1R", "the cursor position report");
}

#[test]
fn terminal_worker_replies_on_its_named_thread() {
    let rig = rig(10, 2);
    rig.output.send(b"\x1b[c".to_vec()).unwrap();
    match rig.seen.recv_timeout(WAIT).unwrap() {
        Seen::Write(bytes, thread) => {
            assert!(bytes.starts_with(b"\x1b[?"));
            assert!(thread.starts_with("orcflow-terminal-"), "{thread}");
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn terminal_worker_shows_output_and_wakes() {
    let rig = rig(10, 2);
    assert_eq!(rig.term.snapshot().generation, 0);
    rig.output.send(b"hi".to_vec()).unwrap();
    rig.woke.recv_timeout(WAIT).unwrap();
    let s = rig.term.snapshot();
    assert_eq!(s.text(), "hi");
    assert!(s.generation > 0);
    assert_eq!((s.cursor.col, s.cursor.row), (2, 0));
}

#[test]
fn terminal_worker_resize_reaches_the_source_and_the_grid() {
    let rig = rig(10, 3);
    rig.output.send(b"0123456789abcde".to_vec()).unwrap();
    rig.woke.recv_timeout(WAIT).unwrap();
    rig.term.resize(5, 4).unwrap();
    assert_eq!(rig.seen.recv_timeout(WAIT).unwrap(), Seen::Resize(5, 4));
    rig.woke.recv_timeout(WAIT).unwrap();
    let s = rig.term.snapshot();
    assert_eq!((s.cols, s.rows), (5, 4));
    assert_eq!((s.history, s.row_text(1)), (1, "abcde".to_owned()));
}

#[test]
fn terminal_hidden_terminal_builds_no_snapshot() {
    let rig = rig(10, 3);
    let before = rig.term.snapshot().generation;
    rig.term.set_visible(false);
    rig.output.send(b"hello".to_vec()).unwrap();
    // The engine's reply to this comes after `hello` was parsed: proof the worker kept parsing.
    rig.output.send(b"\x1b[c".to_vec()).unwrap();
    assert!(matches!(rig.seen.recv_timeout(WAIT).unwrap(), Seen::Write(..)));
    let s = rig.term.snapshot();
    assert_eq!(s.generation, before, "no snapshot was built");
    assert_eq!(s.text(), "");
    assert!(rig.woke.try_recv().is_err(), "the UI was not woken");

    rig.term.set_visible(true);
    rig.woke.recv_timeout(WAIT).unwrap();
    let s = rig.term.snapshot();
    assert!(s.generation > before);
    assert_eq!(s.text(), "hello");
}

#[test]
fn terminal_unchanged_rows_are_reused() {
    let mut core = Core::new(10, 4);
    core.feed(b"one\r\ntwo\r\nthree");
    let first = core.snapshot();
    core.feed(b"\x1b[1;1HX");
    let second = core.snapshot();
    assert_eq!(second.row_text(0), "Xne");
    assert!(!Arc::ptr_eq(&first.lines[0], &second.lines[0]));
    for row in 1..4 {
        assert!(Arc::ptr_eq(&first.lines[row], &second.lines[row]), "row {row}");
    }
    assert!(second.generation > first.generation);
}

#[test]
fn terminal_output_end_is_an_exited_event() {
    let Rig { term, output, seen, woke } = rig(10, 2);
    output.send(b"bye".to_vec()).unwrap();
    drop(output);
    // Woken for the output and for the end.
    let mut events = Vec::new();
    while !events.contains(&TermEvent::Exited) {
        woke.recv_timeout(WAIT).unwrap();
        events.extend(term.take_events());
    }
    assert_eq!(events, [TermEvent::Exited]);
    assert_eq!(term.snapshot().text(), "bye");

    // The worker ends with the terminal: the control it held is dropped.
    drop(term);
    loop {
        match seen.recv_timeout(WAIT).unwrap() {
            Seen::Dropped => break,
            other => assert!(matches!(other, Seen::Write(..) | Seen::Resize(..)), "{other:?}"),
        }
    }
}

#[test]
fn terminal_worker_ends_when_the_terminal_is_dropped_before_the_output() {
    let Rig { term, output, seen, .. } = rig(10, 2);
    drop(term);
    // The control is released although the output has not ended.
    assert_eq!(seen.recv_timeout(WAIT).unwrap(), Seen::Dropped);
    drop(output);
}

#[test]
fn terminal_scroll_command_moves_the_view() {
    let lines: String = (1..=10).map(|n| format!("line{n}\r\n")).collect();
    let t = Terminal::canned(lines.as_bytes(), 10, 3);
    let s = t.snapshot();
    assert_eq!((s.display_offset, s.history), (0, 8));
    assert_eq!(s.row_text(0), "line9");

    t.command(Command::Scroll(2));
    let s = t.snapshot();
    assert_eq!(s.display_offset, 2);
    assert_eq!(s.row_text(0), "line7");
    assert!(!s.cursor.visible, "the cursor's row is out of view");

    t.command(Command::ScrollToTop);
    assert_eq!(t.snapshot().display_offset, 8);
    t.command(Command::ScrollToBottom);
    let s = t.snapshot();
    assert_eq!((s.display_offset, s.row_text(0)), (0, "line9".to_owned()));
    assert!(s.cursor.visible);
}

#[test]
fn terminal_modes_follow_the_program() {
    let t = Terminal::canned(b"\x1b[?2004h\x1b[?1000h\x1b[?1006h\x1b[?1h", 10, 2);
    let m = t.snapshot().modes;
    assert!(m.bracketed_paste && m.mouse_click && m.mouse_sgr && m.app_cursor);
    assert!(m.mouse_reporting() && !m.mouse_drag && !m.mouse_motion && !m.alt_screen);

    let t = Terminal::canned(b"\x1b[?2004h\x1b[?2004l\x1b[?1049h\x1b[?1003h", 10, 2);
    let m = t.snapshot().modes;
    assert!(!m.bracketed_paste && m.alt_screen && m.mouse_motion && !m.mouse_click);
}
