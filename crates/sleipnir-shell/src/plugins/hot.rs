//! Hot reload: a thread checks the plugins folders (`<config>/plugins`, `--plugin-dir`) and
//! tells the app which plugin folder changed, appeared, or went; the app's poll acts on it
//! ([`super::Plugins::folder_changed`]): it reloads a plugin whose code is different, adds one
//! from a new folder, and drops one whose folder is gone.
//!
//! The thread compares [`sleipnir_plugin::fingerprint`]s (paths, sizes and times of the files a
//! plugin keeps), so it reads no plugin code and needs no file-watching dependency. An installed
//! plugin that changes or appears is held for approval, like at launch: approval is of exact
//! code.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::time::Duration;

/// How often the folders are checked.
pub const INTERVAL: Duration = Duration::from_millis(500);

/// Where changed plugin folders go.
#[derive(Clone)]
pub struct Sender(mpsc::Sender<PathBuf>);

impl Sender {
    pub fn new(tx: mpsc::Sender<PathBuf>) -> Self {
        Self(tx)
    }

    /// Reports plugin folder `dir` changed, appeared, or went. False once nobody listens.
    pub fn send(&self, dir: &Path) -> bool {
        self.0.send(dir.to_owned()).is_ok()
    }
}

/// The app's end: a sender to hand out and what it received.
pub struct Channel {
    tx: Sender,
    rx: mpsc::Receiver<PathBuf>,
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

    /// The folders reported since the last call, each once, in order.
    pub fn take(&self) -> Vec<PathBuf> {
        let mut dirs: Vec<PathBuf> = Vec::new();
        for dir in self.rx.try_iter() {
            if !dirs.contains(&dir) {
                dirs.push(dir);
            }
        }
        dirs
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

/// The plugin folders in `roots` (not starting with a dot), each with its fingerprint. Links
/// are listed too, with none: a plugin folder swapped for one, or the link then removed, is a
/// change the app must hear of. (The app loads no plugin from a link, as at launch.)
fn scan(roots: &[PathBuf]) -> BTreeMap<PathBuf, Option<u64>> {
    let mut seen = BTreeMap::new();
    for root in roots {
        let Ok(entries) = fs::read_dir(root) else { continue };
        for entry in entries.flatten() {
            let kind = entry.file_type().is_ok_and(|t| t.is_dir() || t.is_symlink());
            if kind && !entry.file_name().to_string_lossy().starts_with('.') {
                let dir = entry.path();
                let print = sleipnir_plugin::fingerprint(&dir);
                seen.insert(dir, print);
            }
        }
    }
    seen
}

/// The watcher's thread, named for app `app_id`.
pub fn thread_name(app_id: &str) -> String {
    format!("{app_id}-plugin-watch")
}

/// Checks the plugin folders in `roots` every `interval`, sending each folder whose fingerprint
/// changed, that appeared, or that went, and waking the window. `app_id` names its thread and
/// its log line.
pub fn watch(app_id: &str, roots: Vec<PathBuf>, interval: Duration, tx: Sender, waker: rune::Waker) -> Watch {
    let stop = Arc::new(AtomicBool::new(false));
    let stopped = stop.clone();
    let spawned = std::thread::Builder::new().name(thread_name(app_id)).spawn(move || {
        // Off the window's thread: a plugins folder can hold many folders.
        let mut last = scan(&roots);
        while !stopped.load(Ordering::Relaxed) {
            std::thread::sleep(interval);
            let now = scan(&roots);
            let changed = now.iter().filter(|(dir, print)| last.get(*dir) != Some(print)).map(|(dir, _)| dir);
            let gone = last.keys().filter(|dir| !now.contains_key(*dir));
            let mut any = false;
            for dir in changed.chain(gone) {
                if !tx.send(dir) {
                    return;
                }
                any = true;
            }
            last = now;
            if any {
                waker();
            }
        }
    });
    if let Err(e) = spawned {
        crate::log::warn(format_args!("{app_id}: plugins won't reload on change: {e}"));
    }
    Watch { stop }
}
