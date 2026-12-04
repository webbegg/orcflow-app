use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use crate::log::*;

/// A fresh temp folder for `name`, removed first.
fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("orcflow-log-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    dir
}

#[test]
fn logfile_a_line_is_time_level_message() {
    let at = Duration::from_millis(1_764_860_000_042);
    assert_eq!(line(at, Level::Error, "couldn't save"), "1764860000.042 ERROR couldn't save");
    assert_eq!(line(Duration::from_secs(7), Level::Warn, format_args!("{} {}", "a", 1)), "7.000 WARN a 1");
    assert_eq!(line(Duration::ZERO, Level::Info, ""), "0.000 INFO ");
}

#[test]
fn logfile_open_makes_a_private_folder_and_file_and_appends() {
    let data = temp("open");
    let mut f = open(&data).unwrap();
    std::io::Write::write_all(&mut f, b"one\n").unwrap();
    drop(f);
    let mut f = open(&data).unwrap();
    std::io::Write::write_all(&mut f, b"two\n").unwrap();
    let path = data.join(DIR).join(FILE);
    assert_eq!(fs::read_to_string(&path).unwrap(), "one\ntwo\n");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(fs::metadata(data.join(DIR)).unwrap().permissions().mode() & 0o777, 0o700);
        assert_eq!(fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
    }
    fs::remove_dir_all(&data).unwrap();
}

#[test]
fn logfile_a_log_over_10_mib_is_renamed_and_a_new_one_started() {
    let data = temp("rotate");
    let dir = data.join(DIR);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join(OLD_FILE), "older").unwrap();
    fs::File::create(dir.join(FILE)).unwrap().set_len(MAX_BYTES + 1).unwrap();
    drop(open(&data).unwrap());
    assert_eq!(fs::metadata(dir.join(OLD_FILE)).unwrap().len(), MAX_BYTES + 1, "replaces the older one");
    assert_eq!(fs::metadata(dir.join(FILE)).unwrap().len(), 0);
    fs::remove_dir_all(&data).unwrap();
}

#[test]
fn logfile_a_log_of_exactly_10_mib_is_kept() {
    let data = temp("keep");
    let dir = data.join(DIR);
    fs::create_dir_all(&dir).unwrap();
    fs::File::create(dir.join(FILE)).unwrap().set_len(MAX_BYTES).unwrap();
    drop(open(&data).unwrap());
    assert_eq!(fs::metadata(dir.join(FILE)).unwrap().len(), MAX_BYTES);
    assert!(!dir.join(OLD_FILE).exists());
    fs::remove_dir_all(&data).unwrap();
}

#[test]
fn logfile_a_panic_message_names_thread_place_and_payload() {
    let at = Some(("src/app.rs", 12));
    let s: &str = "boom";
    assert_eq!(panic_message(Some("main"), at, &s), "panic in thread 'main' at src/app.rs:12: boom");
    assert_eq!(panic_message(None, at, &String::from("bang")), "panic in thread '<unnamed>' at src/app.rs:12: bang");
    assert_eq!(panic_message(Some("w"), None, &42_u8), "panic in thread 'w': Box<dyn Any>");
}
