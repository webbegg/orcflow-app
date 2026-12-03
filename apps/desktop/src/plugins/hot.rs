//! Hot reload: a thread checks plugin folders for changed files and tells the app which plugin
//! changed; the app's poll reads that folder again ([`super::Plugins::refresh`]) and reloads the
//! plugin if its code is different.
//!
//! The thread compares [`orcflow_plugin::fingerprint`]s (paths, sizes and times of the files a
//! plugin keeps), so it reads no plugin code and needs no file-watching dependency. An installed
//! plugin that changes is held for approval again, like at launch: approval is of exact code.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::time::Duration;

/// How often the folders are checked.
pub const INTERVAL: Duration = Duration::from_millis(500);

/// Where changed plugins' ids go.
#[derive(Clone)]
pub struct Sender(mpsc::Sender<String>);

impl Sender {
    pub fn new(tx: mpsc::Sender<String>) -> Self {
        Self(tx)
    }

    /// Reports plugin `id` changed. False once nobody listens.
    pub fn send(&self, id: &str) -> bool {
        self.0.send(id.to_owned()).is_ok()
    }
}

/// The app's end: a sender to hand out and what it received.
pub struct Channel {
    tx: Sender,
    rx: mpsc::Receiver<String>,
}

impl Default for Channel {
    fn default() -> Self {
        let (tx, rx) = mpsc::channel();
        Self { tx: Sender(tx), rx }
    }
}

impl Channel {
    pub fn sender(&self) -> Sender {
        self.tx.clone()
    }

    /// The plugins reported since the last call, each once, in order.
    pub fn take(&self) -> Vec<String> {
        let mut ids: Vec<String> = Vec::new();
        for id in self.rx.try_iter() {
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
        ids
    }
}

/// The watching thread; it stops when this is dropped.
pub struct Watch {
    stop: Arc<AtomicBool>,
}

impl Drop for Watch {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// Checks each `(id, folder)` every `interval`, sending the id and waking the window when its
/// fingerprint changes.
pub fn watch(dirs: Vec<(String, PathBuf)>, interval: Duration, tx: Sender, waker: rune::Waker) -> Watch {
    let stop = Arc::new(AtomicBool::new(false));
    let stopped = stop.clone();
    let mut last: Vec<Option<u64>> = dirs.iter().map(|(_, d)| orcflow_plugin::fingerprint(d)).collect();
    let spawned = std::thread::Builder::new().name("orcflow-plugin-watch".into()).spawn(move || {
        while !stopped.load(Ordering::Relaxed) {
            std::thread::sleep(interval);
            let mut any = false;
            for ((id, dir), seen) in dirs.iter().zip(&mut last) {
                let now = orcflow_plugin::fingerprint(dir);
                if now != *seen {
                    *seen = now;
                    if !tx.send(id) {
                        return;
                    }
                    any = true;
                }
            }
            if any {
                waker();
            }
        }
    });
    if let Err(e) = spawned {
        eprintln!("orcflow: plugins won't reload on change: {e}");
    }
    Watch { stop }
}
