use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

use crate::Settings;

/// How long after the first unsaved change the file is written.
pub const DEBOUNCE_SECS: f64 = 0.25;

/// Where app `id`'s settings live: `$XDG_CONFIG_HOME/<id>/settings.json` (or `~/.config`),
/// `~/Library/Application Support/<id>` on macOS, `%APPDATA%\<id>` on Windows.
pub fn default_path(id: &str) -> Option<PathBuf> {
    path_in(config_dir(), id)
}

/// The folder apps keep their settings folders in, as the platform has it.
pub fn config_dir() -> Option<PathBuf> {
    let env = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    if cfg!(windows) {
        env("APPDATA")
    } else if cfg!(target_os = "macos") {
        env("HOME").map(|h| h.join("Library/Application Support"))
    } else {
        env("XDG_CONFIG_HOME").or_else(|| env("HOME").map(|h| h.join(".config")))
    }
}

/// App `id`'s settings file in config folder `base`; none without one.
pub fn path_in(base: Option<PathBuf>, id: &str) -> Option<PathBuf> {
    Some(base?.join(id).join("settings.json"))
}

/// The settings file: loads tolerantly, writes on a fixed debounce after the first change,
/// writes only when the JSON differs from what is on disk, and keeps keys it doesn't know.
#[derive(Debug, Default)]
pub struct Store {
    path: Option<PathBuf>,
    /// The file's object as last read or written, unknown keys included.
    on_disk: Map<String, Value>,
    due: Option<f64>,
}

impl Store {
    /// A store that never reads or writes: tests and headless snapshots.
    pub fn memory() -> Self {
        Self::default()
    }

    /// Opens `path` and loads its settings. A missing file loads defaults; an unreadable one
    /// is copied aside to `*.corrupt` first so the next save can't destroy it.
    pub fn open(path: &Path) -> (Self, Settings) {
        let on_disk = match fs::read_to_string(path) {
            Ok(text) => match serde_json::from_str::<Value>(&text) {
                Ok(Value::Object(m)) => m,
                _ => {
                    let mut backup = path.as_os_str().to_owned();
                    backup.push(".corrupt");
                    let _ = fs::write(PathBuf::from(backup), text);
                    Map::new()
                }
            },
            Err(_) => Map::new(),
        };
        let settings = Settings::from_json(&Value::Object(on_disk.clone()));
        (Self { path: Some(path.to_owned()), on_disk, due: None }, settings)
    }

    /// Notes a change at `now`. The deadline is set by the first change and not pushed back.
    pub fn touch(&mut self, now: f64) {
        if self.path.is_some() && self.due.is_none() {
            self.due = Some(now + DEBOUNCE_SECS);
        }
    }

    /// When the pending save is due, if one is.
    pub fn due(&self) -> Option<f64> {
        self.due
    }

    /// Saves if a save is due at `now`. Returns whether the file was written.
    pub fn poll(&mut self, settings: &Settings, now: f64) -> io::Result<bool> {
        match self.due {
            Some(due) if now >= due => self.flush(settings),
            _ => Ok(false),
        }
    }

    /// Saves now if anything is pending (on close or quit). Returns whether the file was written.
    pub fn flush(&mut self, settings: &Settings) -> io::Result<bool> {
        let (Some(path), Some(_)) = (&self.path, self.due.take()) else { return Ok(false) };
        let mut next = self.on_disk.clone();
        if let Value::Object(ours) = settings.to_json() {
            next.extend(ours);
        }
        if next == self.on_disk && path.exists() {
            return Ok(false);
        }
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let text = serde_json::to_string_pretty(&Value::Object(next.clone())).map_err(io::Error::other)?;
        // Write then rename, so a crash mid-write leaves the old file whole.
        let mut tmp = path.as_os_str().to_owned();
        tmp.push(".tmp");
        let tmp = PathBuf::from(tmp);
        fs::write(&tmp, text + "\n")?;
        fs::rename(&tmp, path)?;
        self.on_disk = next;
        Ok(true)
    }
}
