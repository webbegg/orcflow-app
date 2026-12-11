//! A PTY's WebSocket as a terminal [`Source`] (S12), adapted from opencode-rune's `terminal`
//! crate (MIT, credited in `NOTICE`): plain `ws://` to the sidecar on loopback over
//! `tungstenite`'s handshake, no TLS.
//!
//! What the server sends: the program's output as text frames, and now and then a binary frame
//! that starts with a zero byte and carries `{"cursor":n}`, which is not output and is dropped.
//! What it takes: the program's input as frames (binary here, so the bytes go as they are).
//!
//! One socket, two halves. `tungstenite` has one object per socket, and the terminal reads on
//! one thread while another writes (its keys, and the engine's replies to the program's
//! queries). So the handshake's `WebSocket` only reads, a second `WebSocket` over a clone of the
//! stream only writes, and each half buffers a frame until its flush, which takes a lock the
//! halves share: two frames never mix on the wire, even when the reader answers a ping.

use std::io::{self, Read, Write};
use std::net::{Shutdown, TcpStream, ToSocketAddrs};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use sleipnir_terminal::{Control, Source};
use tungstenite::protocol::Role;
use tungstenite::{Error as WsError, Message, WebSocket};

/// How long the connection and the handshake may take.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);

/// How long a write may block on a server that stopped reading.
const WRITE_TIMEOUT: Duration = Duration::from_secs(10);

/// Tells the PTY its size is now `cols` by `rows` (the client owns it): a `PUT` to the server.
pub type Resize = Box<dyn FnMut(u16, u16) -> io::Result<()> + Send>;

/// Opens the WebSocket at `url` (`ws://` to loopback only) as a [`Source`]. `resize` is what
/// the terminal's resizes go through.
pub fn connect(url: &str, resize: Resize) -> Result<Source, String> {
    use tungstenite::client::IntoClientRequest;
    let request = url.into_client_request().map_err(|e| e.to_string())?;
    let uri = request.uri();
    let host = uri.host().unwrap_or_default();
    if uri.scheme_str() != Some("ws") || !matches!(host, "127.0.0.1" | "localhost" | "[::1]") {
        return Err(format!("{url} is not a ws:// address on loopback"));
    }
    let port = uri.port_u16().unwrap_or(80);
    let addr = (host.trim_matches(['[', ']']), port).to_socket_addrs().map_err(|e| e.to_string())?.next().ok_or("no address")?;
    let stream = TcpStream::connect_timeout(&addr, CONNECT_TIMEOUT).map_err(|e| e.to_string())?;
    stream.set_nodelay(true).ok();
    stream.set_read_timeout(Some(CONNECT_TIMEOUT)).map_err(|e| e.to_string())?;
    stream.set_write_timeout(Some(WRITE_TIMEOUT)).map_err(|e| e.to_string())?;
    let lock = Arc::new(Mutex::new(()));
    let half = |stream: &TcpStream| -> io::Result<Half> { Ok(Half { stream: stream.try_clone()?, out: Vec::new(), lock: lock.clone() }) };
    let (reader, _) = tungstenite::client::client(request, half(&stream).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    // The handshake is done: a quiet terminal may now wait as long as it likes.
    stream.set_read_timeout(None).map_err(|e| e.to_string())?;
    let writer = WebSocket::from_raw_socket(half(&stream).map_err(|e| e.to_string())?, Role::Client, None);
    Ok(Source { output: Box::new(Output { ws: reader, chunk: Vec::new(), at: 0 }), control: Box::new(Wire { ws: writer, resize, stream }) })
}

/// One side's handle on the stream: reads go straight to it; a write waits in `out` until the
/// flush, which sends it whole under the lock the other side shares.
struct Half {
    stream: TcpStream,
    out: Vec<u8>,
    lock: Arc<Mutex<()>>,
}

impl Read for Half {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.stream.read(buf)
    }
}

impl Write for Half {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.out.extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        if self.out.is_empty() {
            return Ok(());
        }
        let _whole = self.lock.lock().unwrap_or_else(PoisonError::into_inner);
        let sent = self.stream.write_all(&self.out);
        self.out.clear();
        sent?;
        self.stream.flush()
    }
}

/// The program's output: the frames' data, in order, until the socket ends.
struct Output {
    ws: WebSocket<Half>,
    chunk: Vec<u8>,
    at: usize,
}

impl Read for Output {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        while self.at >= self.chunk.len() {
            match self.ws.read() {
                Ok(Message::Text(text)) => self.chunk = text.as_bytes().to_vec(),
                // A frame that starts with a zero byte is the server's cursor note, not output.
                Ok(Message::Binary(bytes)) if bytes.first() != Some(&0) => self.chunk = bytes.to_vec(),
                Ok(Message::Close(_)) | Err(WsError::ConnectionClosed | WsError::AlreadyClosed) => return Ok(0),
                Ok(_) => continue,
                Err(WsError::Io(e)) => return Err(e),
                Err(e) => return Err(io::Error::other(e)),
            }
            self.at = 0;
        }
        let n = buf.len().min(self.chunk.len() - self.at);
        buf[..n].copy_from_slice(&self.chunk[self.at..self.at + n]);
        self.at += n;
        Ok(n)
    }
}

/// The terminal's way out: input and the engine's replies as frames, the size as a request.
struct Wire {
    ws: WebSocket<Half>,
    resize: Resize,
    stream: TcpStream,
}

impl Control for Wire {
    fn write(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.ws.send(Message::binary(bytes.to_vec())).map_err(|e| match e {
            WsError::Io(e) => e,
            e => io::Error::other(e),
        })
    }

    fn resize(&mut self, cols: u16, rows: u16) -> io::Result<()> {
        (self.resize)(cols, rows)
    }
}

impl Drop for Wire {
    /// The terminal is done: say goodbye, and close the stream so the reader ends.
    fn drop(&mut self) {
        self.ws.close(None).ok();
        self.stream.shutdown(Shutdown::Both).ok();
    }
}
