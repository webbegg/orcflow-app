//! `log::setup` in a process of its own (it sets a process-wide sink and panic hook): this
//! test runs itself again as that process, with `CHILD` naming its data dir.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use sleipnir_shell::log;

const CHILD: &str = "SLEIPNIR_LOGFILE_CHILD";
const NAME: &str = "logfile_setup_logs_lines_and_panics_even_with_stderr_closed";

/// What the child does once `run` would have set the log up.
fn child(dir: &Path) {
    let path = log::setup(dir).expect("setup");
    assert_eq!(log::setup(dir).expect("again"), path, "a second setup changes nothing");
    for i in 0..200 {
        log::warn(format_args!("line {i}"));
    }
    let worker = std::thread::Builder::new().name("worker".into()).spawn(|| panic!("boom")).unwrap();
    assert!(worker.join().is_err());
    log::error("two\nlines");
}

#[test]
fn logfile_setup_logs_lines_and_panics_even_with_stderr_closed() {
    if let Some(dir) = std::env::var_os(CHILD) {
        return child(Path::new(&dir));
    }
    let dir: PathBuf = std::env::temp_dir().join(format!("sleipnir-logfile-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut run = Command::new(std::env::current_exe().unwrap())
        .args([NAME, "--exact", "--nocapture", "--test-threads=1"])
        .env(CHILD, &dir)
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // A reader that went away (`app 2>&1 | head`): every write to stderr fails.
    drop(run.stderr.take());
    assert!(run.wait().unwrap().success(), "a closed stderr took the process down");

    let log = std::fs::read_to_string(dir.join(log::DIR).join(log::FILE)).unwrap();
    let lines: Vec<&str> = log.lines().collect();
    assert_eq!(lines.len(), 202, "{log}");
    for line in &lines {
        let mut words = line.splitn(3, ' ');
        let (at, level) = (words.next().unwrap(), words.next().unwrap());
        assert!(at.split_once('.').is_some_and(|(s, ms)| s.parse::<u64>().is_ok() && ms.len() == 3), "{line}");
        assert!(["INFO", "WARN", "ERROR"].contains(&level), "{line}");
    }
    assert!(lines[0].ends_with(" WARN line 0") && lines[199].ends_with(" WARN line 199"), "{log}");
    let panic = format!(" ERROR panic in thread 'worker' at {}:", file!());
    assert!(lines[200].contains(&panic) && lines[200].ends_with(": boom"), "{log}");
    assert!(lines[201].ends_with(" ERROR two\u{fffd}lines"), "one entry, one line: {log}");
    std::fs::remove_dir_all(&dir).unwrap();
}
