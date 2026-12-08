use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use super::group;
use super::serve::serve_args;
use super::stale::{self, PidFile, Stale, end_stale, end_stale_with, is_our_server, pid_path, read_pid, write_pid};
use super::testutil::{Tmp, script};

#[test]
fn devflow_opencode_stale_match_is_exact_about_serve_host_and_port() {
    let ours = "/opt/bin/opencode serve --hostname 127.0.0.1 --port 4096";
    for (command, port, want) in [
        (ours, 4096, true),
        ("/bin/sh /tmp/x/opencode serve --hostname 127.0.0.1 --port 4096", 4096, true),
        ("opencode --print-logs serve --port 4096 --hostname 127.0.0.1", 4096, true),
        ("opencode serve --hostname 127.0.0.1 --port 4096 --cors x", 4096, true),
        (ours, 4097, false),
        // The program must be `opencode`: another tool's `serve` on our host and port is not ours.
        ("/usr/bin/othertool serve --hostname 127.0.0.1 --port 4096", 4096, false),
        ("/Users/x/.opencode/bin/opencode serve --hostname 127.0.0.1 --port 4096", 4096, true),
        ("/Users/x y/.opencode/bin/opencode serve --hostname 127.0.0.1 --port 4096", 4096, true),
        ("/bin/sh /tmp/x/other serve --hostname 127.0.0.1 --port 4096", 4096, false),
        ("/bin/sh -e /tmp/x/opencode serve --hostname 127.0.0.1 --port 4096", 4096, true),
        ("/usr/bin/opencode-fake serve --hostname 127.0.0.1 --port 4096", 4096, false),
        ("serve --hostname 127.0.0.1 --port 4096", 4096, false),
        ("opencode serve --hostname 127.0.0.1 --port 40960", 4096, false),
        ("opencode serve --hostname 127.0.0.1 --port 4096", 409, false),
        ("opencode serve --hostname 0.0.0.0 --port 4096", 4096, false),
        ("opencode serve --hostname 127.0.0.10 --port 4096", 4096, false),
        ("opencode serve --port 4096", 4096, false),
        ("opencode --hostname 127.0.0.1 --port 4096", 4096, false),
        ("opencode server --hostname 127.0.0.1 --port 4096", 4096, false),
        ("opencode serve --hostname --port 127.0.0.1 4096", 4096, false),
        ("vim serve.txt", 4096, false),
        ("", 4096, false),
    ] {
        assert_eq!(is_our_server(command, port), want, "{command:?} on {port}");
    }
}

#[test]
fn devflow_opencode_stale_outcomes_are_noted_without_the_command_line() {
    let record = PidFile { pgid: 4321, port: 4096 };
    let secret = "/usr/bin/tool --password hunter2";
    assert_eq!(stale::note(&Stale::NoRecord), None);
    assert_eq!(stale::note(&Stale::Ended(record)), None);
    let left = stale::note(&Stale::LeftAlone(record, Some(secret.into()))).unwrap();
    let stuck = stale::note(&Stale::Stuck(record)).unwrap();
    assert!(left.contains("4321") && left.contains("left alone"), "{left}");
    assert!(stuck.contains("4321") && stuck.contains("new port"), "{stuck}");
    assert!(!left.contains("hunter2") && !left.contains("/usr/bin"), "the command line is not logged: {left}");
}

#[test]
fn devflow_opencode_stale_pid_file_round_trips_and_refuses_group_0_and_1() {
    let tmp = Tmp::new();
    assert_eq!(read_pid(tmp.path()), None);
    write_pid(tmp.path(), PidFile { pgid: 4321, port: 4096 }).unwrap();
    assert_eq!(pid_path(tmp.path()), tmp.path().join("run").join("opencode.pid"));
    assert_eq!(read_pid(tmp.path()), Some(PidFile { pgid: 4321, port: 4096 }));
    write_pid(tmp.path(), PidFile { pgid: 77, port: 5000 }).unwrap();
    assert_eq!(read_pid(tmp.path()), Some(PidFile { pgid: 77, port: 5000 }), "replaced");
    for body in ["{\"pgid\":0,\"port\":1}", "{\"pgid\":1,\"port\":1}", "garbage", "{\"pgid\":-5,\"port\":1}"] {
        std::fs::write(pid_path(tmp.path()), body).unwrap();
        assert_eq!(read_pid(tmp.path()), None, "{body}");
    }
}

#[test]
fn devflow_opencode_stale_step_asks_about_the_recorded_group_and_clears_the_record() {
    let tmp = Tmp::new();
    assert_eq!(end_stale_with(tmp.path(), |_| panic!("no record, nothing to ask")), Stale::NoRecord);

    let record = PidFile { pgid: 4321, port: 4096 };
    write_pid(tmp.path(), record).unwrap();
    let outcome = end_stale_with(tmp.path(), |pgid| {
        assert_eq!(pgid, 4321);
        None
    });
    assert_eq!(outcome, Stale::LeftAlone(record, None));
    assert_eq!(read_pid(tmp.path()), None, "the record is replaced, not kept");

    write_pid(tmp.path(), record).unwrap();
    let outcome = end_stale_with(tmp.path(), |_| Some("opencode serve --hostname 127.0.0.1 --port 5000".into()));
    assert!(matches!(outcome, Stale::LeftAlone(_, Some(_))), "another port: {outcome:?}");
}

/// Starts `script` (a fake `opencode`) as the leader of a group of its own, the way the
/// `Supervisor` starts the real one, and reaps it in the background so an ended group is gone
/// and not a zombie.
fn start_fake_server(dir: &Path, hostname: &str, port: u16) -> u32 {
    let fake = script(dir, "opencode", "sleep 30");
    let mut args = serve_args(port);
    args[2] = hostname.to_owned();
    let child = Command::new(fake).args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).process_group(0).spawn().unwrap();
    let pgid = child.id();
    let mut child = child;
    std::thread::spawn(move || child.wait());
    pgid
}

/// Waits until `ps` shows the fake's own argv: right after the spawn it may still show the
/// forking test process.
fn wait_for_command(pgid: u32) -> String {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if let Some(c) = stale::command_of(pgid).filter(|c| c.contains("/opencode serve")) {
            return c;
        }
        assert!(Instant::now() < deadline, "no command line for {pgid}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn devflow_opencode_stale_group_that_matches_is_really_ended() {
    let tmp = Tmp::new();
    let port = 41876;
    let pgid = start_fake_server(&tmp.path().join("bin"), "127.0.0.1", port);
    assert!(is_our_server(&wait_for_command(pgid), port));
    assert!(group::alive(pgid));
    write_pid(tmp.path(), PidFile { pgid, port }).unwrap();

    assert_eq!(end_stale(tmp.path()), Stale::Ended(PidFile { pgid, port }));
    assert!(!group::alive(pgid), "the group is gone");
    assert_eq!(read_pid(tmp.path()), None);
}

#[test]
fn devflow_opencode_stale_group_that_does_not_match_is_left_alone() {
    for (name, hostname, recorded_port) in [("another port", "127.0.0.1", 41878), ("another host", "0.0.0.0", 41877)] {
        let tmp = Tmp::new();
        let pgid = start_fake_server(&tmp.path().join("bin"), hostname, 41877);
        wait_for_command(pgid);
        write_pid(tmp.path(), PidFile { pgid, port: recorded_port }).unwrap();

        let outcome = end_stale(tmp.path());
        let alive = group::alive(pgid);
        // End it ourselves before asserting, so a failure leaves nothing behind.
        group::end(pgid);
        assert!(matches!(outcome, Stale::LeftAlone(PidFile { .. }, Some(_))), "{name}: {outcome:?}");
        assert!(alive, "{name}: it was ended");
        assert_eq!(read_pid(tmp.path()), None, "{name}");
    }
}

#[test]
fn devflow_opencode_stale_group_that_ignores_term_is_ended_by_kill() {
    let tmp = Tmp::new();
    let port = 41879;
    let fake = script(&tmp.path().join("bin"), "opencode", "trap '' TERM; while :; do sleep 1; done");
    let mut child =
        Command::new(fake).args(serve_args(port)).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).process_group(0).spawn().unwrap();
    let pgid = child.id();
    std::thread::spawn(move || child.wait());
    wait_for_command(pgid);
    write_pid(tmp.path(), PidFile { pgid, port }).unwrap();

    assert_eq!(end_stale(tmp.path()), Stale::Ended(PidFile { pgid, port }));
    assert!(!group::alive(pgid));
}
