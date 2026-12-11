use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

use crate::Settings;

/// How long after the first unsaved change the file is written.
pub const DEBOUNCE_SECS: f64 = 0.25;

/// The variable that, when set and not empty, replaces the platform's config folder.
pub const DATA_DIR_ENV: &str = "SLEIPNIR_DATA_DIR";

/// Where app `id`'s settings live: `settings.json` in its data dir ([`app_dir`]).
pub fn default_path(id: &str) -> Option<PathBuf> {
    path_in(config_dir(), id)
}

/// App `id`'s data dir, holding its settings, plugins and plugin data:
/// `<config_dir>/<app_dir_name>`. On macOS `~/Library/Application Support/<id>`, on Windows
/// `%APPDATA%\<id>`, elsewhere `$XDG_CONFIG_HOME/<id>` (or `~/.config`); `$SLEIPNIR_DATA_DIR/<id>`
/// when that is set; `<id>-dev` instead of `<id>` in debug builds.
pub fn app_dir(id: &str) -> Option<PathBuf> {
    Some(config_dir()?.join(app_dir_name(id, cfg!(debug_assertions))))
}

/// The name of app `id`'s data folder: its id, plus `-dev` in a debug build, so `cargo run`
/// never reads or writes the installed app's data.
pub fn app_dir_name(id: &str, debug: bool) -> String {
    if debug { format!("{id}-dev") } else { id.to_owned() }
}

/// The folder apps keep their data folders in: `$SLEIPNIR_DATA_DIR` if set, else the
/// platform's.
pub fn config_dir() -> Option<PathBuf> {
    config_dir_with(|k: &str| std::env::var_os(k))
}

/// [`config_dir`] with the environment read through `env`.
pub fn config_dir_with(env: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let env = |k: &str| env(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    if let Some(dir) = env(DATA_DIR_ENV) {
        Some(dir)
    } else if cfg!(windows) {
        env("APPDATA")
    } else if cfg!(target_os = "macos") {
        env("HOME").map(|h| h.join("Library/Application Support"))
    } else {
        env("XDG_CONFIG_HOME").or_else(|| env("HOME").map(|h| h.join(".config")))
    }
}

/// App `id`'s settings file in config folder `base`; none without one.
pub fn path_in(base: Option<PathBuf>, id: &str) -> Option<PathBuf> {
    Some(base?.join(app_dir_name(id, cfg!(debug_assertions))).join("settings.json"))
}

/// The settings file: loads tolerantly, writes on a fixed debounce after the first change,
/// writes only when the JSON differs from what is on disk, and keeps keys it doesn't know.
///
/// A file that didn't load cleanly ([`Store::load_issue`]) is never overwritten without a
/// backup: the first save first writes its original bytes to
/// `settings.json.unreadable-<hash>` beside it, and when that can't be done, every save is
/// refused until the app restarts.
#[derive(Debug, Default)]
pub struct Store {
    path: Option<PathBuf>,
    /// The file's object as last read or written, unknown keys included.
    on_disk: Map<String, Value>,
    due: Option<f64>,
    /// Why the file didn't load cleanly, if it didn't.
    issue: Option<String>,
    /// The original bytes of a file with a load issue, until their backup is written.
    backup: Option<Vec<u8>>,
    /// The bytes of a file that loaded cleanly, kept until the first save in case the app
    /// adjusts a value of it ([`Store::adjusted`]) and they need a backup after all.
    clean: Option<Vec<u8>>,
    /// Why saves are refused: set when the original couldn't be read or backed up.
    refused: Option<String>,
}

impl Store {
    /// A store that never reads or writes: tests and headless snapshots.
    pub fn memory() -> Self {
        Self::default()
    }

    /// Opens `path` and loads its settings; opening never writes. A missing file loads
    /// defaults. A file that can't be read, isn't a UTF-8 JSON object, or has a known key whose
    /// value doesn't survive reading as written loads what it can, and records a load issue.
    pub fn open(path: &Path) -> (Self, Settings) {
        let mut store = Self { path: Some(path.to_owned()), ..Self::default() };
        match fs::read(path) {
            Ok(bytes) => {
                match parse(&bytes) {
                    Ok(map) => store.on_disk = map,
                    Err(why) => store.issue = Some(why),
                }
                let settings = Settings::from_json(&Value::Object(store.on_disk.clone()));
                if store.issue.is_none() {
                    store.issue = changed_keys(&store.on_disk, &settings);
                }
                if store.issue.is_some() {
                    store.backup = Some(bytes);
                } else {
                    store.clean = Some(bytes);
                }
                (store, settings)
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => (store, Settings::default()),
            Err(e) => {
                let why = format!("couldn't read {}: {e}", path.display());
                store.refused = Some(format!("{why}; not saving over it"));
                store.issue = Some(why);
                (store, Settings::default())
            }
        }
    }

    /// Why the file didn't load cleanly, if it didn't: the app tells the user once.
    pub fn load_issue(&self) -> Option<&str> {
        self.issue.as_deref()
    }

    /// Notes that the app replaced the value of `key` it loaded (one it reads but can't use),
    /// right after [`Store::open`]: a load issue like any other, so the user is told and the
    /// first save keeps the original file beside it. Names the key, never the value.
    pub fn adjusted(&mut self, key: &str) {
        let note = format!("adjusted by the app: {key}");
        self.issue = Some(match self.issue.take() {
            Some(why) if why.split("; ").any(|part| part == note) => why,
            Some(why) => format!("{why}; {note}"),
            None => note,
        });
        if let Some(bytes) = self.clean.take() {
            self.backup = Some(bytes);
        }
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
        if next == self.on_disk && path.exists() && self.backup.is_none() {
            return Ok(false);
        }
        if let Some(why) = &self.refused {
            return Err(io::Error::other(why.clone()));
        }
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        if let Some(bytes) = &self.backup {
            if let Err(e) = write_backup(path, bytes) {
                let why = format!("couldn't keep a copy of the unreadable settings file ({e}); not saving over it");
                self.refused = Some(why.clone());
                return Err(io::Error::other(why));
            }
            self.backup = None;
        }
        let text = serde_json::to_string_pretty(&Value::Object(next.clone())).map_err(io::Error::other)?;
        crate::durable::write(path, (text + "\n").as_bytes())?;
        self.on_disk = next;
        self.clean = None;
        Ok(true)
    }
}

/// The file's JSON object, or why it isn't one.
fn parse(bytes: &[u8]) -> Result<Map<String, Value>, String> {
    let text = std::str::from_utf8(bytes).map_err(|_| "the file isn't UTF-8 text".to_owned())?;
    match serde_json::from_str::<Value>(text) {
        Ok(Value::Object(map)) => Ok(map),
        Ok(_) => Err("the file isn't a JSON object".to_owned()),
        Err(e) => Err(format!("the file isn't valid JSON: {e}")),
    }
}

/// The known keys of `file` whose value `settings` (read from it) doesn't write back the same:
/// a wrong type, or a value clamped or normalized. Numbers compare by value, so `1` is `1.0`.
fn changed_keys(file: &Map<String, Value>, settings: &Settings) -> Option<String> {
    let Value::Object(ours) = settings.to_json() else { return None };
    let same = |a: &Value, b: &Value| match (a.as_f64(), b.as_f64()) {
        (Some(x), Some(y)) => x == y,
        _ => a == b,
    };
    let changed: Vec<&str> =
        ours.iter().filter(|(key, value)| file.get(*key).is_some_and(|theirs| !same(theirs, value))).map(|(key, _)| key.as_str()).collect();
    (!changed.is_empty()).then(|| format!("reset or adjusted: {}", changed.join(", ")))
}

/// Writes `bytes`, the original of the settings file at `path`, beside it as
/// `<name>.unreadable-<FNV-1a 64 of the bytes>`, readable by the owner only, written whole or
/// not at all ([`crate::durable::write_private`]). A regular file already there under that name
/// (or a link to one) is the same backup, kept from an earlier launch; anything else there is a
/// failure.
fn write_backup(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut name = path.file_name().unwrap_or_default().to_owned();
    name.push(format!(".unreadable-{:016x}", fnv1a64(bytes)));
    let backup = path.with_file_name(name);
    match fs::symlink_metadata(&backup) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => crate::durable::write_private(&backup, bytes),
        Err(e) => Err(e),
        Ok(_) if fs::metadata(&backup).is_ok_and(|m| m.is_file()) => Ok(()),
        Ok(_) => Err(io::Error::other(format!("{} is taken by something that isn't a file", backup.display()))),
    }
}

/// FNV-1a, 64-bit: names backups, secures nothing.
fn fnv1a64(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, &b| (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3))
}
