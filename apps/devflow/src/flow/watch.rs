//! Seeing a flow's files change (S6, D21): every second a [`Worker`] reads them and compares a
//! hash of their bytes with the last one. The files are small; the mtime is not used, since a
//! write of the same length within the clock's resolution would slip past it.
//!
//! Watched: every `*.md` in the flow's folder (`FLOW.md`, `research.md`, a spec kept there) and in
//! its `issues/`, and any file [`Poller::add`] names (a spec kept elsewhere).

use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use sleipnir_shell::{Outbox, Worker};

use super::store::hash;

/// How often [`spawn`]'s worker polls.
pub const EVERY: Duration = Duration::from_secs(1);

/// A flow folder's files and the hash each had at the last poll.
pub struct Poller {
    dir: PathBuf,
    extra: Vec<PathBuf>,
    seen: BTreeMap<PathBuf, u64>,
}

impl Poller {
    /// Watches `dir`, taking what is there now as seen.
    pub fn start(dir: &Path) -> Poller {
        let mut poller = Poller { dir: dir.to_owned(), extra: Vec::new(), seen: BTreeMap::new() };
        poller.seen = poller.scan();
        poller
    }

    /// Watches `path` too, taking it as seen now.
    pub fn add(&mut self, path: &Path) {
        if !self.extra.iter().any(|p| p == path) {
            self.extra.push(path.to_owned());
            if let Ok(bytes) = std::fs::read(path) {
                self.seen.insert(path.to_owned(), hash(&bytes));
            }
        }
    }

    /// The files that changed, appeared or went away since the last poll, sorted.
    pub fn poll(&mut self) -> Vec<PathBuf> {
        let now = self.scan();
        let keys: BTreeSet<&PathBuf> = now.keys().chain(self.seen.keys()).collect();
        let changed = keys.into_iter().filter(|k| now.get(*k) != self.seen.get(*k)).cloned().collect();
        self.seen = now;
        changed
    }

    /// The hash `path` had at the last poll; `None` if it was not there.
    pub fn hash(&self, path: &Path) -> Option<u64> {
        self.seen.get(path).copied()
    }

    fn scan(&self) -> BTreeMap<PathBuf, u64> {
        let mut out = BTreeMap::new();
        let markdown = |dir: &Path| -> Vec<PathBuf> {
            let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
            entries.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "md") && p.is_file()).collect()
        };
        let files = markdown(&self.dir).into_iter().chain(markdown(&self.dir.join("issues"))).chain(self.extra.iter().cloned());
        for path in files {
            if let Ok(bytes) = std::fs::read(&path) {
                out.insert(path, hash(&bytes));
            }
        }
        out
    }
}

/// Polls with `poller` every `every` on a worker thread, sending each non-empty batch of changed
/// files to `outbox`, until `stop` is set or the inbox is gone.
pub fn spawn(mut poller: Poller, every: Duration, stop: Arc<AtomicBool>, outbox: Outbox<Vec<PathBuf>>) -> io::Result<Worker> {
    let step = every.min(Duration::from_millis(100));
    Worker::spawn("devflow.flow-watch", outbox, move |outbox| {
        loop {
            let mut waited = Duration::ZERO;
            while waited < every {
                if stop.load(Ordering::Relaxed) {
                    return;
                }
                std::thread::sleep(step);
                waited += step;
            }
            let changed = poller.poll();
            if !changed.is_empty() && !outbox.send(changed) {
                return;
            }
        }
    })
}
