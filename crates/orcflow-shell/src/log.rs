//! The process log: the shell's errors and warnings, and panics, as lines of
//! `<unix seconds>.<millis> <LEVEL> <message>` on stderr and, once [`setup`] has run (a windowed
//! launch: not headless runs or tests), in `<app data dir>/logs/process.log`.
//!
//! Lines carry no settings values or plugin data, only what went wrong; a plugin's `console`
//! messages are its author's output and are kept, tagged with its id. A panic is logged as it
//! reads (what it prints to stderr anyway): its message is what makes the log worth having.

use std::any::Any;
use std::fmt::Display;
use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The log's folder in the app's data dir.
pub const DIR: &str = "logs";
/// The log file in [`DIR`].
pub const FILE: &str = "process.log";
/// What [`FILE`] is renamed to when [`setup`] finds it over [`MAX_BYTES`] (replacing an older one).
pub const OLD_FILE: &str = "process.log.1";
/// The size over which [`setup`] starts a new log: 10 MiB.
pub const MAX_BYTES: u64 = 10 * 1024 * 1024;

/// The open log file, once [`setup`] has run.
static SINK: OnceLock<Mutex<File>> = OnceLock::new();

/// How much a line matters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Info,
    Warn,
    Error,
}

impl Level {
    fn as_str(self) -> &'static str {
        match self {
            Level::Info => "INFO",
            Level::Warn => "WARN",
            Level::Error => "ERROR",
        }
    }
}

/// One line, `since_epoch` after the unix epoch: `<seconds>.<millis> <LEVEL> <message>`.
/// Control characters in `message` (line breaks and terminal escapes among them) become
/// U+FFFD, so an entry is one line; tabs stay.
pub fn line(since_epoch: Duration, level: Level, message: impl Display) -> String {
    let message: String =
        message.to_string().chars().map(|c| if c.is_control() && c != '\t' { '\u{fffd}' } else { c }).collect();
    format!("{}.{:03} {} {message}", since_epoch.as_secs(), since_epoch.subsec_millis(), level.as_str())
}

/// Logs `message` at `level`: to the file once [`setup`] has run, and to stderr. A stderr
/// that fails (a reader gone: `app 2>&1 | head`) is ignored rather than taking the app down.
pub fn write(level: Level, message: impl Display) {
    let line = line(now(), level, message);
    to_file(&line);
    let _ = writeln!(io::stderr().lock(), "{line}");
}

/// Logs an error: something failed that the user may lose work or a feature over.
pub fn error(message: impl Display) {
    write(Level::Error, message);
}

/// Logs a warning: something went wrong that the app carries on past.
pub fn warn(message: impl Display) {
    write(Level::Warn, message);
}

fn now() -> Duration {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default()
}

fn to_file(line: &str) {
    if let Some(sink) = SINK.get() {
        let mut file = sink.lock().unwrap_or_else(|e| e.into_inner());
        // Unbuffered: a line is on disk however the process ends. A failed write has nowhere
        // else to go; stderr already has the line.
        let _ = writeln!(file, "{line}");
    }
}

/// Opens `<data_dir>/logs/process.log` for appending (the folder 0700 and the file 0600 on
/// Unix, tightened when they exist), first renaming a log over [`MAX_BYTES`] to [`OLD_FILE`].
///
/// # Errors
///
/// When the folder or file can't be made or opened, or either is a symlink (the log goes
/// where the app's data is, nowhere else).
pub fn open(data_dir: &Path) -> io::Result<File> {
    let dir = data_dir.join(DIR);
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(&dir)?;
    let path = dir.join(FILE);
    for p in [&dir, &path] {
        if std::fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_symlink()) {
            return Err(io::Error::other(format!("{} is a symlink", p.display())));
        }
    }
    #[cfg(unix)]
    std::fs::set_permissions(&dir, std::os::unix::fs::PermissionsExt::from_mode(0o700))?;
    if std::fs::symlink_metadata(&path).is_ok_and(|m| m.len() > MAX_BYTES) {
        std::fs::rename(&path, dir.join(OLD_FILE))?;
    }
    let mut options = OpenOptions::new();
    options.append(true).create(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let file = options.open(path)?;
    #[cfg(unix)]
    file.set_permissions(std::os::unix::fs::PermissionsExt::from_mode(0o600))?;
    Ok(file)
}

/// Starts logging to `<data_dir>/logs/process.log` ([`open`]) and logs panics there: the
/// hook writes [`panic_message`] to the file, then runs the hook before it (which prints the
/// panic to stderr). Once per process; a later call does nothing.
///
/// Returns the log's path, or why it couldn't be opened (then lines go to stderr only, and
/// panics aren't logged twice).
pub fn setup(data_dir: &Path) -> io::Result<PathBuf> {
    let path = data_dir.join(DIR).join(FILE);
    if SINK.get().is_some() {
        return Ok(path);
    }
    let file = open(data_dir)?;
    if SINK.set(Mutex::new(file)).is_ok() {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let thread = std::thread::current();
            let at = info.location().map(|l| (l.file(), l.line()));
            to_file(&line(now(), Level::Error, panic_message(thread.name(), at, info.payload())));
            previous(info);
        }));
    }
    Ok(path)
}

/// `panic in thread '<name>' at <file>:<line>: <message>`; a thread without a name is
/// `<unnamed>`, a payload that isn't a string `Box<dyn Any>` (as Rust's own hook says).
pub fn panic_message(thread: Option<&str>, at: Option<(&str, u32)>, payload: &(dyn Any + Send)) -> String {
    let message = payload
        .downcast_ref::<&str>()
        .copied()
        .or_else(|| payload.downcast_ref::<String>().map(String::as_str))
        .unwrap_or("Box<dyn Any>");
    let thread = thread.unwrap_or("<unnamed>");
    match at {
        Some((file, line)) => format!("panic in thread '{thread}' at {file}:{line}: {message}"),
        None => format!("panic in thread '{thread}': {message}"),
    }
}
