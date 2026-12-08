//! Server-sent events framing (WHATWG EventSource): `data:` lines joined with `\n`, `event:` and
//! `id:`, comments, a blank line to dispatch, and `\n`, `\r\n` or `\r` line ends. The parser is
//! fed whatever each read returned, so an event may arrive in any number of pieces.

/// The most one event (its lines together) may hold: a stream past it is dropped and reconnected
/// rather than buffered without end. Matches opencode-kit's frame limit.
pub const MAX_EVENT: usize = 32 << 20;

/// One dispatched event.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Message {
    /// The `event:` field, if the block had one.
    pub event: Option<String>,
    /// The `id:` field, if the block had one.
    pub id: Option<String>,
    /// The `data:` lines, joined with `\n`.
    pub data: String,
}

/// One event grew past the parser's limit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TooLarge;

/// Incremental SSE parser.
#[derive(Debug)]
pub struct Parser {
    limit: usize,
    line: Vec<u8>,
    /// `data:` lines of the block so far, and whether the block had any (an empty `data:` counts).
    data: String,
    has_data: bool,
    event: Option<String>,
    id: Option<String>,
    /// The last byte was `\r`: a `\n` right after it is the same line end.
    after_cr: bool,
}

impl Parser {
    /// A parser that refuses an event larger than `limit` bytes.
    pub fn new(limit: usize) -> Parser {
        Parser { limit, line: Vec::new(), data: String::new(), has_data: false, event: None, id: None, after_cr: false }
    }

    /// Takes the next `chunk` of the stream; every event it completes is pushed on `out`. After
    /// an error the parser is spent: a new connection gets a new one.
    pub fn feed(&mut self, chunk: &[u8], out: &mut Vec<Message>) -> Result<(), TooLarge> {
        for &byte in chunk {
            match byte {
                b'\n' if self.after_cr => self.after_cr = false,
                b'\n' | b'\r' => {
                    self.after_cr = byte == b'\r';
                    if let Some(message) = self.end_line() {
                        out.push(message);
                    }
                }
                _ => {
                    self.after_cr = false;
                    self.line.push(byte);
                    if self.line.len() + self.data.len() > self.limit {
                        return Err(TooLarge);
                    }
                }
            }
        }
        Ok(())
    }

    fn end_line(&mut self) -> Option<Message> {
        let bytes = std::mem::take(&mut self.line);
        let line = String::from_utf8_lossy(&bytes);
        if line.is_empty() {
            return self.dispatch();
        }
        // A comment (often a keep-alive).
        if line.starts_with(':') {
            return None;
        }
        let (field, value) = line.split_once(':').unwrap_or((&line, ""));
        // At most one space after the colon is framing, not data.
        let value = value.strip_prefix(' ').unwrap_or(value);
        match field {
            "data" => {
                if self.has_data {
                    self.data.push('\n');
                }
                self.data.push_str(value);
                self.has_data = true;
            }
            "event" => self.event = Some(value.to_owned()),
            // An id with a NUL is ignored, as the spec says.
            "id" if !value.contains('\0') => self.id = Some(value.to_owned()),
            _ => {}
        }
        None
    }

    /// A blank line: the block is an event if it had a `data:` line, and either way starts over.
    fn dispatch(&mut self) -> Option<Message> {
        let event = self.event.take();
        let id = self.id.take();
        let has_data = std::mem::take(&mut self.has_data);
        let data = std::mem::take(&mut self.data);
        has_data.then_some(Message { event, id, data })
    }
}
