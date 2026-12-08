//! A worker's messages reach the inbox in order, and each wakes the window. Named
//! `supervisor_*` so `scripts/check supervisor` runs it with the supervisor's tests.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::worker::{Inbox, Worker};

#[test]
fn supervisor_worker_messages_drain_in_order_and_wake() {
    let wakes = Arc::new(AtomicUsize::new(0));
    let counted = wakes.clone();
    let inbox: Inbox<u32> = Inbox::new(Arc::new(move || {
        counted.fetch_add(1, Ordering::SeqCst);
    }));
    let worker = Worker::spawn("test-worker", inbox.outbox(), |out| {
        for i in 0..100 {
            assert!(out.send(i));
        }
        assert_eq!(std::thread::current().name(), Some("test-worker"));
    })
    .unwrap();
    assert_eq!(worker.name(), "test-worker");
    assert!(worker.join(), "it didn't panic");
    assert_eq!(inbox.drain(), (0..100).collect::<Vec<_>>());
    assert_eq!(wakes.load(Ordering::SeqCst), 100, "each send wakes the window");
    assert!(inbox.drain().is_empty(), "drained once");
}

#[test]
fn supervisor_worker_send_fails_once_the_inbox_is_gone() {
    let inbox: Inbox<u32> = Inbox::new(Arc::new(|| {}));
    let out = inbox.outbox();
    drop(inbox);
    assert!(!out.send(1));
}
