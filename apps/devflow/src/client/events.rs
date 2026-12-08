//! The event stream, `GET /api/event`: one blocking reader that reconnects after a drop.

use std::io::Read;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde_json::Value;

use super::Client;
use super::sse::{MAX_EVENT, Message, Parser};

/// How long the stream may stay silent before it counts as dropped: opencode sends a heartbeat
/// well inside it, so a longer silence is a dead connection.
const IDLE: Duration = Duration::from_secs(45);

/// How long a reconnect waits for the server to accept and answer.
const CONNECT: Duration = Duration::from_secs(5);

/// The pause between a drop and the next try is cut into slices this long, so a stop flag is
/// seen quickly.
const STOP_POLL: Duration = Duration::from_millis(50);

/// One server event: its `type` and its `data`. The server also sends `server.connected` at the
/// start of every connection, including each reconnect: an app that tracks state from events
/// reads it as the cue to fetch what it missed.
#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    /// The event's `type`, e.g. `session.created`.
    pub kind: String,
    /// The event's `data` (`Null` when it had none).
    pub data: Value,
}

/// How one connection ended.
enum Ended {
    /// The callback said stop, or the stop flag was set.
    Stopped,
    /// The connection failed or closed; `reached` says whether the server answered it.
    Dropped { reached: bool },
}

impl Client {
    /// Reads the event stream, calling `on_event` for each event, until it returns `false` or
    /// `stop` is set. When the stream fails or the server closes it, waits (the reconnect
    /// backoff, 250 ms doubling to 5 s, back to 250 ms after a connection the server answered)
    /// and connects again. Blocking: run it on a worker thread. `stop` is read between reads, so
    /// a stop takes effect at the next event or heartbeat, or at the next reconnect; on a silent
    /// connection that is within the 45 s read timeout at the latest.
    ///
    /// A status other than 200 (a 401 for a wrong password, say) is not reported: it counts as a
    /// connection that failed, and is retried with the same backoff, for as long as `stop` is
    /// not set. A caller that must tell a wrong password from a server that is down asks
    /// [`Client::info`] itself. (Phase 1 does not use the stream yet.)
    pub fn events(&self, stop: &AtomicBool, mut on_event: impl FnMut(Event) -> bool) {
        let (initial, max) = self.backoff;
        let mut wait = initial;
        while !stop.load(Ordering::Relaxed) {
            match self.read_stream(stop, &mut on_event) {
                Ended::Stopped => return,
                Ended::Dropped { reached } => {
                    if reached {
                        wait = initial;
                    }
                }
            }
            sleep_unless_stopped(stop, wait);
            wait = (wait * 2).min(max);
        }
    }

    /// One connection, read to its end.
    fn read_stream(&self, stop: &AtomicBool, on_event: &mut impl FnMut(Event) -> bool) -> Ended {
        let agent = ureq::Agent::new_with_config(
            ureq::Agent::config_builder()
                .timeout_connect(Some(CONNECT))
                .timeout_recv_response(Some(CONNECT))
                .timeout_per_read(Some(IDLE))
                .http_status_as_error(false)
                .max_redirects(0)
                .proxy(None)
                .build(),
        );
        let sent =
            agent.get(format!("{}/api/event", self.base)).header("Accept", "text/event-stream").header("Authorization", self.auth.as_str()).call();
        let Ok(response) = sent else { return Ended::Dropped { reached: false } };
        if response.status().as_u16() != 200 {
            return Ended::Dropped { reached: false };
        }
        let mut reader = response.into_body().into_reader();
        let mut parser = Parser::new(MAX_EVENT);
        let mut buf = [0u8; 8192];
        let mut messages = Vec::new();
        loop {
            if stop.load(Ordering::Relaxed) {
                return Ended::Stopped;
            }
            let read = match reader.read(&mut buf) {
                Ok(0) | Err(_) => return Ended::Dropped { reached: true },
                Ok(n) => n,
            };
            messages.clear();
            if parser.feed(&buf[..read], &mut messages).is_err() {
                return Ended::Dropped { reached: true };
            }
            for message in messages.drain(..) {
                // An event that is not JSON means the stream is not what we think: start over.
                let Ok(event) = decode(message) else { return Ended::Dropped { reached: true } };
                if let Some(event) = event
                    && !on_event(event)
                {
                    return Ended::Stopped;
                }
            }
        }
    }
}

/// `{ "type": …, "data": … }` from one SSE message. Heartbeats and untyped frames are `None`.
fn decode(message: Message) -> Result<Option<Event>, serde_json::Error> {
    let mut value: Value = serde_json::from_str(&message.data)?;
    let kind = value["type"].as_str().map(str::to_owned).or(message.event).unwrap_or_default();
    if kind.is_empty() || kind == "server.heartbeat" {
        return Ok(None);
    }
    Ok(Some(Event { kind, data: value["data"].take() }))
}

fn sleep_unless_stopped(stop: &AtomicBool, total: Duration) {
    let mut left = total;
    while !left.is_zero() && !stop.load(Ordering::Relaxed) {
        let slice = left.min(STOP_POLL);
        std::thread::sleep(slice);
        left -= slice;
    }
}
