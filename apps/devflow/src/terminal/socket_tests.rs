//! The PTY socket against a fake WebSocket server on loopback (a `tungstenite` server for one
//! connection): what the terminal reads, what it writes, the engine's replies, the size, and the
//! addresses it refuses.

use std::io::Read;
use std::net::TcpListener;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Duration;

use sleipnir_terminal::{Source, Terminal};
use tungstenite::Message;

use super::socket::{self, Resize};

/// A server for one connection: it sends `frames` as soon as it is connected, closes the socket
/// after them when `close` says so, and forwards what the client sends. Returns its `ws://` URL.
fn serve(frames: Vec<Message>, close: bool) -> (String, Receiver<Message>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("ws://{}/api/pty/pty_1/connect?location%5Bdirectory%5D=%2Fp&ticket=t", listener.local_addr().unwrap());
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let Ok((stream, _)) = listener.accept() else { return };
        let Ok(mut ws) = tungstenite::accept(stream) else { return };
        for frame in frames {
            ws.send(frame).unwrap();
        }
        if close {
            ws.close(None).ok();
        }
        while let Ok(message) = ws.read() {
            if tx.send(message).is_err() {
                break;
            }
        }
    });
    (url, rx)
}

fn no_resize() -> Resize {
    Box::new(|_, _| Ok(()))
}

fn cursor_note(n: u32) -> Message {
    let mut note = vec![0u8];
    note.extend_from_slice(format!("{{\"cursor\":{n}}}").as_bytes());
    Message::binary(note)
}

fn next(rx: &Receiver<Message>) -> Message {
    loop {
        match rx.recv_timeout(Duration::from_secs(5)).unwrap() {
            Message::Ping(_) | Message::Pong(_) => continue,
            message => return message,
        }
    }
}

#[test]
fn devflow_terminals_socket_output_drops_the_cursor_note_and_ends_with_the_socket() {
    let frames = vec![
        cursor_note(0),
        Message::text("hello\r\n"),
        Message::Ping("p".as_bytes().to_vec().into()),
        Message::binary(b"wor".to_vec()),
        Message::text(""),
        Message::binary(b"ld".to_vec()),
        cursor_note(12),
    ];
    let (url, _rx) = serve(frames, true);
    let Source { mut output, control: _control } = socket::connect(&url, no_resize()).unwrap();
    let mut got = String::new();
    output.read_to_string(&mut got).unwrap();
    assert_eq!(got, "hello\r\nworld", "the data of each frame in order, the notes and the ping left out");
}

#[test]
fn devflow_terminals_socket_input_goes_as_the_bytes_it_is() {
    let (url, rx) = serve(Vec::new(), false);
    let Source { output: _output, mut control } = socket::connect(&url, no_resize()).unwrap();
    // Bytes that are not text (an old mouse report) and an escape sequence both arrive as typed.
    control.write(b"ls\r\x1b[A").unwrap();
    control.write(&[0x1b, b'[', b'M', 0xff, 0x21, 0x21]).unwrap();
    assert_eq!(next(&rx), Message::binary(b"ls\r\x1b[A".to_vec()));
    assert_eq!(next(&rx), Message::binary(vec![0x1b, b'[', b'M', 0xff, 0x21, 0x21]));
}

#[test]
fn devflow_terminals_socket_the_engines_reply_is_written_back() {
    // The program asks "what are you" (primary device attributes); the engine answers on the
    // socket, which the server reads.
    let (url, rx) = serve(vec![Message::text("\x1b[c")], false);
    let source = socket::connect(&url, no_resize()).unwrap();
    let terminal = Terminal::new(source, 80, 24, Arc::new(|| {}));
    let Message::Binary(reply) = next(&rx) else { panic!("a reply") };
    assert!(reply.starts_with(b"\x1b[?") && reply.ends_with(b"c"), "{:?}", String::from_utf8_lossy(&reply));
    drop(terminal);
}

#[test]
fn devflow_terminals_socket_a_resize_goes_through_the_resize_request() {
    let (url, _rx) = serve(Vec::new(), false);
    let (sizes, seen) = mpsc::channel();
    let resize: Resize = Box::new(move |cols, rows| sizes.send((cols, rows)).map_err(std::io::Error::other));
    let Source { output: _output, mut control } = socket::connect(&url, resize).unwrap();
    control.resize(100, 30).unwrap();
    assert_eq!(seen.recv_timeout(Duration::from_secs(5)).unwrap(), (100, 30));
}

#[test]
fn devflow_terminals_socket_refuses_what_is_not_plain_ws_to_loopback() {
    for url in ["ws://example.com/api/pty/p/connect", "wss://127.0.0.1:4096/api/pty/p/connect", "http://127.0.0.1:4096/x", "ws://10.0.0.1:4096/x"] {
        let err = socket::connect(url, no_resize()).err().unwrap();
        assert!(err.contains("loopback"), "{url}: {err}");
    }
    // Nothing listens: an error, not a hang.
    let closed = {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        format!("ws://{}/x", listener.local_addr().unwrap())
    };
    assert!(socket::connect(&closed, no_resize()).is_err());
}

#[test]
fn devflow_terminals_socket_dropping_the_control_ends_the_output() {
    let (url, _rx) = serve(Vec::new(), false);
    let Source { mut output, control } = socket::connect(&url, no_resize()).unwrap();
    let (done, ended) = mpsc::channel();
    thread::spawn(move || {
        let mut buf = [0u8; 8];
        done.send(output.read(&mut buf).unwrap_or(0)).ok();
    });
    assert!(ended.recv_timeout(Duration::from_millis(200)).is_err(), "it waits for output while the control lives");
    drop(control);
    assert_eq!(ended.recv_timeout(Duration::from_secs(5)).unwrap(), 0);
}
