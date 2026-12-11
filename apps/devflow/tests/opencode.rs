//! The opencode connection (S4), Unix only: the live gate, what a headless run never does, each
//! startup state, and the sidecar's start, stop and stale-server handling against fake
//! `opencode` scripts on a temp `PATH`. Nothing here sets a process env var.

#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use sleipnir_devflow::config::Settings;
use sleipnir_devflow::live::{self, is_live};
use sleipnir_devflow::sidecar::checks::Problem;
use sleipnir_devflow::sidecar::env::ProbeCmd;
use sleipnir_devflow::sidecar::group;
use sleipnir_devflow::sidecar::policy::State as PolicyState;
use sleipnir_devflow::sidecar::stale::{self, PidFile};
use sleipnir_devflow::{Conn, STATE};
use sleipnir_shell::testing::{has_text, shown, texts};
use support::*;

/// The gate is the app's handle and a run that is not headless: `handle` alone is also set
/// under `--snap`, and `!headless` alone is also true under `cargo test`.
#[test]
fn devflow_opencode_live_gate_is_handle_and_not_headless() {
    for (handle, headless, live) in [(true, false, true), (true, true, false), (false, false, false), (false, true, false)] {
        assert_eq!(is_live(handle, headless), live, "handle {handle}, headless {headless}");
    }
}

/// A test runtime is never live: its ticks never call the start function, nothing is spawned,
/// no data folder is computed, and the home shows the fixture.
#[test]
fn devflow_opencode_test_runtime_spawns_nothing() {
    let mut rt = devflow();
    for _ in 0..5 {
        rt.frame(0.02);
    }
    let st = state(&rt);
    assert!(!st.started, "the start function was not called");
    assert!(st.live.is_none(), "no supervisor, inbox or password");
    assert!(st.data_dir.is_none() && st.waker.is_none(), "no data folder, no waker");
    assert_eq!(st.conn, None);
    assert!(rt.state.handle.is_none());
    assert!(has_text(&rt, "opencode 2.4.3") && has_text(&rt, "Connected on 127.0.0.1:4096"), "{:?}", texts(&rt));
}

/// Each startup check that fails shows its state page, names what was found, starts nothing and
/// leaves no pid file; "Open settings" is its way out.
#[test]
fn devflow_opencode_each_startup_problem_shows_its_state_page_and_starts_nothing() {
    struct Case {
        name: &'static str,
        /// The fake binary's `--version` output; none writes no binary.
        version: Option<&'static str>,
        skills: bool,
        page: &'static str,
        texts: &'static [&'static str],
    }
    for case in [
        Case {
            name: "missing binary",
            version: None,
            skills: true,
            page: "devflow-no-binary",
            texts: &["opencode not found", "Looked for “opencode” on PATH"],
        },
        Case {
            name: "unsupported version",
            version: Some("2.3.0"),
            skills: true,
            page: "devflow-unsupported-version",
            texts: &["This opencode version is not supported", "Found 2.3.0.", "supports 2.4.x"],
        },
        Case {
            name: "missing skills folder",
            version: Some("2.4.3"),
            skills: false,
            page: "devflow-missing-skills",
            texts: &["Skills folder not found", "no folder at"],
        },
    ] {
        let tmp = Tmp::new();
        let (data, home, bin, skills) = (tmp.join("data"), tmp.join("home"), tmp.join("bin"), tmp.join("home/skills"));
        std::fs::create_dir_all(&bin).unwrap();
        if let Some(version) = case.version {
            // A server that would start, were it not for the check.
            fake_opencode(&bin, version, "exec sleep 60");
        }
        if case.skills {
            std::fs::create_dir_all(&skills).unwrap();
        }
        Settings { skills_dir: "~/skills".into(), ..Settings::default() }.save(&data).unwrap();

        let mut rt = devflow();
        start(&mut rt, inputs(&data, &home, &bin));
        wait_for(&mut rt, case.name, |rt| matches!(state(rt).conn, Some(Conn::Problem(_))));

        let conn = state(&rt).conn.clone();
        match (&conn, case.name) {
            (Some(Conn::Problem(Problem::NoBinary { looked_for })), "missing binary") => assert_eq!(looked_for, "opencode"),
            (Some(Conn::Problem(Problem::UnsupportedVersion { found })), "unsupported version") => assert_eq!(found, "2.3.0"),
            (Some(Conn::Problem(Problem::MissingSkills { path })), "missing skills folder") => assert_eq!(path, &skills),
            other => panic!("{}: {other:?}", case.name),
        }
        assert!(shown(&rt, case.page), "{}: {:?}", case.name, texts(&rt));
        for want in case.texts {
            assert!(texts(&rt).iter().any(|t| t.contains(want)), "{}: wanted {want:?} in {:?}", case.name, texts(&rt));
        }
        assert!(shown(&rt, &format!("{}-action", case.page)), "{}: the way out", case.name);
        let live = state(&rt).live.as_ref().expect("the live parts exist after the gate");
        assert!(live.pid().is_none() && live.policy_state().is_none() && live.port().is_none(), "{}: nothing spawned", case.name);
        assert_eq!(stale::read_pid(&data), None, "{}: no pid file", case.name);
        assert!(!data.join("run").exists(), "{}: no run folder", case.name);
    }
}

/// A fake opencode that starts and listens (nothing here binds the port: the test's fake server
/// does) is Connected once `/api/info` answers, the pid file names its group and port, and the
/// close hook ends the group and clears the file.
#[test]
fn devflow_opencode_close_stops_the_server_and_clears_its_record() {
    let tmp = Tmp::new();
    let (data, home, bin) = (tmp.join("data"), tmp.join("home"), tmp.join("bin"));
    std::fs::create_dir_all(home.join("skills")).unwrap();
    Settings { skills_dir: "~/skills".into(), ..Settings::default() }.save(&data).unwrap();
    // `sleep` in the background too, so the group has a member beside its leader.
    fake_opencode(&bin, "2.4.3", "sleep 60 & wait");

    let mut rt = devflow();
    start(&mut rt, inputs(&data, &home, &bin));
    wait_for(&mut rt, "the server to be spawned", |rt| state(rt).live.as_ref().is_some_and(|l| l.pid().is_some()));
    let live = state(&rt).live.as_ref().unwrap();
    let (pgid, port) = (live.pid().unwrap(), live.port().unwrap());
    assert_eq!(live.policy_state(), Some(PolicyState::Starting { attempt: 1 }));
    assert_eq!(state(&rt).conn, Some(Conn::Starting));
    assert!(group::alive(pgid), "its group runs");
    assert_eq!(stale::read_pid(&data), Some(PidFile { pgid, port }), "its group and port are recorded");

    let server = FakeServer::on(port, "2.4.3");
    wait_for(&mut rt, "the server to answer", |rt| matches!(state(rt).conn, Some(Conn::Connected { .. })));
    assert_eq!(state(&rt).conn, Some(Conn::Connected { version: "2.4.3".into(), address: format!("127.0.0.1:{port}") }));
    assert!(has_text(&rt, "opencode 2.4.3") && has_text(&rt, &format!("Connected on 127.0.0.1:{port}")), "{:?}", texts(&rt));
    assert!(server.authorised.load(std::sync::atomic::Ordering::SeqCst) > 0, "the probe sent its Basic auth");
    assert_eq!(state(&rt).live.as_ref().unwrap().policy_state(), Some(PolicyState::Up));

    close(&mut rt);
    assert!(!group::alive(pgid), "the server's group is gone once the close hook returns");
    assert_eq!(stale::read_pid(&data), None, "its record is cleared");
    rt.frame(0.02);
    assert!(matches!(state(&rt).conn, Some(Conn::Stopped { .. })), "the home says so, and nothing restarts it");
    assert!(state(&rt).live.as_ref().unwrap().pid().is_none());
}

/// A server that exits before it answers (a bind failure) is spawned again on a new port, three
/// times in all, and then the "server stopped" page shows its stderr tail.
#[test]
fn devflow_opencode_bind_failures_retry_then_show_the_server_stopped_page() {
    let tmp = Tmp::new();
    let (data, home, bin) = (tmp.join("data"), tmp.join("home"), tmp.join("bin"));
    std::fs::create_dir_all(home.join("skills")).unwrap();
    Settings { skills_dir: "~/skills".into(), ..Settings::default() }.save(&data).unwrap();
    let counter = tmp.join("spawns");
    fake_opencode(&bin, "2.4.3", &format!("echo \"$@\" >> {}; echo 'bind failed: port in use' >&2; exit 1", counter.display()));

    let mut rt = devflow();
    start(&mut rt, inputs(&data, &home, &bin));
    wait_for(&mut rt, "the stopped page", |rt| matches!(state(rt).conn, Some(Conn::Stopped { .. })));

    let spawns = std::fs::read_to_string(&counter).unwrap();
    let ports: Vec<&str> = spawns.lines().map(|l| l.rsplit(' ').next().unwrap()).collect();
    assert_eq!(ports.len(), 3, "three spawns: {spawns}");
    assert!(spawns.lines().all(|l| l.starts_with("serve --hostname 127.0.0.1 --port ")), "{spawns}");
    let Some(Conn::Stopped { tail }) = &state(&rt).conn else { unreachable!() };
    assert_eq!(tail.lines().collect::<Vec<_>>(), ["bind failed: port in use"; 3]);
    assert!(shown(&rt, "devflow-stopped") && shown(&rt, "devflow-stopped-action"), "{:?}", texts(&rt));
    assert!(texts(&rt).iter().any(|t| t.contains("bind failed: port in use")), "{:?}", texts(&rt));
    assert_eq!(stale::read_pid(&data), None, "a server that is gone leaves no record");
}

/// "Restart" on the stopped page starts a fresh run: a new policy, a new spawn.
#[test]
fn devflow_opencode_restart_on_the_stopped_page_starts_a_fresh_run() {
    let tmp = Tmp::new();
    let (data, home, bin) = (tmp.join("data"), tmp.join("home"), tmp.join("bin"));
    std::fs::create_dir_all(home.join("skills")).unwrap();
    Settings { skills_dir: "~/skills".into(), ..Settings::default() }.save(&data).unwrap();
    let counter = tmp.join("spawns");
    fake_opencode(&bin, "2.4.3", &format!("echo x >> {}; exit 1", counter.display()));

    let mut rt = devflow();
    start(&mut rt, inputs(&data, &home, &bin));
    wait_for(&mut rt, "the stopped page", |rt| matches!(state(rt).conn, Some(Conn::Stopped { .. })));
    assert_eq!(std::fs::read_to_string(&counter).unwrap().lines().count(), 3);

    sleipnir_shell::testing::click(&mut rt, "devflow-stopped-action");
    wait_for(&mut rt, "the second run to stop", |_| std::fs::read_to_string(&counter).is_ok_and(|c| c.lines().count() == 6));
    wait_for(&mut rt, "the stopped page again", |rt| matches!(state(rt).conn, Some(Conn::Stopped { .. })));
    close(&mut rt);
}

/// A server group a dead app left behind, recorded in `run/opencode.pid` with a command that is
/// ours, is ended at start, and the record is replaced.
#[test]
fn devflow_opencode_a_stale_group_in_the_pid_file_is_ended_at_start() {
    let tmp = Tmp::new();
    let (data, home, bin) = (tmp.join("data"), tmp.join("home"), tmp.join("bin"));
    std::fs::create_dir_all(home.join("skills")).unwrap();
    Settings { skills_dir: "~/skills".into(), ..Settings::default() }.save(&data).unwrap();
    fake_opencode(&bin, "2.4.3", "sleep 60 & wait");

    // The old run's server: `<script> serve --hostname 127.0.0.1 --port 4242`, in a group of its
    // own, reaped in the background so an ended group is gone and not a zombie.
    let old = script(&tmp.join("old"), "opencode", "sleep 60 & wait");
    let mut child = Command::new(old)
        .args(["serve", "--hostname", "127.0.0.1", "--port", "4242"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
        .unwrap();
    let stale_pgid = child.id();
    std::thread::spawn(move || child.wait());
    stale::write_pid(&data, PidFile { pgid: stale_pgid, port: 4242 }).unwrap();
    assert!(group::alive(stale_pgid));

    let mut rt = devflow();
    start(&mut rt, inputs(&data, &home, &bin));
    wait_for(&mut rt, "the new server", |rt| state(rt).live.as_ref().is_some_and(|l| l.pid().is_some()));
    assert!(!group::alive(stale_pgid), "the stale group was ended");
    let live = state(&rt).live.as_ref().unwrap();
    let (pgid, port) = (live.pid().unwrap(), live.port().unwrap());
    assert_ne!(pgid, stale_pgid);
    assert_eq!(stale::read_pid(&data), Some(PidFile { pgid, port }), "the record is the new server's");
    close(&mut rt);
    assert!(!group::alive(pgid));
}

/// The settings file is read at start: a skills folder it names is the one checked, and `~`
/// expands against the home folder the start was given.
#[test]
fn devflow_opencode_start_reads_the_settings_file_and_expands_the_tilde() {
    let tmp = Tmp::new();
    let (data, home, bin) = (tmp.join("data"), tmp.join("home"), tmp.join("bin"));
    std::fs::create_dir_all(&bin).unwrap();
    let mut settings = Settings { opencode_path: "~/tools/oc".into(), skills_dir: "~/s".into(), ..Settings::default() };
    settings.notify.done = true;
    settings.save(&data).unwrap();
    fake_opencode(&home.join("tools"), "2.3.9", "exit 0");
    std::fs::rename(home.join("tools/opencode"), home.join("tools/oc")).unwrap();

    let mut rt = devflow();
    start(&mut rt, inputs(&data, &home, &bin));
    wait_for(&mut rt, "a problem", |rt| matches!(state(rt).conn, Some(Conn::Problem(_))));
    assert_eq!(state(&rt).conn, Some(Conn::Problem(Problem::UnsupportedVersion { found: "2.3.9".into() })), "found through ~/tools/oc");
    assert!(state(&rt).settings.notify.done, "the file's settings are the ones in memory");
    assert_eq!(state(&rt).settings.skills_dir, "~/s", "stored as typed, expanded when used");
    assert_eq!(state(&rt).data_dir.as_deref(), Some(data.as_path()));
}

/// What the prepare worker answers after the window's close hook ran must not start a server
/// nothing ends: the close is final.
#[test]
fn devflow_opencode_a_prepared_message_drained_after_close_spawns_nothing() {
    let tmp = Tmp::new();
    let (data, home, bin) = (tmp.join("data"), tmp.join("home"), tmp.join("bin"));
    std::fs::create_dir_all(home.join("skills")).unwrap();
    Settings { skills_dir: "~/skills".into(), ..Settings::default() }.save(&data).unwrap();
    let counter = tmp.join("spawns");
    fake_opencode(&bin, "2.4.3", &format!("echo x >> {}; sleep 60 & wait", counter.display()));

    let mut rt = devflow();
    let mut slow = inputs(&data, &home, &bin);
    // The login-shell probe takes a second, so the app closes while the worker is still at it.
    slow.probe = ProbeCmd::new("/bin/sh", ["-c", "sleep 1; exit 1"]);
    start(&mut rt, slow);
    close(&mut rt);
    let until = Instant::now() + Duration::from_millis(2500);
    while Instant::now() < until {
        rt.frame(0.02);
        std::thread::sleep(Duration::from_millis(20));
    }
    let live = state(&rt).live.as_ref().unwrap();
    assert!(live.pid().is_none() && live.policy_state().is_none() && live.port().is_none(), "nothing was spawned");
    assert!(!counter.exists(), "the fake server never ran");
    assert_eq!(stale::read_pid(&data), None, "no pid file");
    assert!(matches!(state(&rt).conn, Some(Conn::Stopped { .. })), "{:?}", state(&rt).conn);
}

/// "Restart" on a page left by the close does nothing: the app is going away.
#[test]
fn devflow_opencode_restart_after_close_spawns_nothing() {
    let tmp = Tmp::new();
    let (data, home, bin) = (tmp.join("data"), tmp.join("home"), tmp.join("bin"));
    std::fs::create_dir_all(home.join("skills")).unwrap();
    Settings { skills_dir: "~/skills".into(), ..Settings::default() }.save(&data).unwrap();
    let counter = tmp.join("spawns");
    fake_opencode(&bin, "2.4.3", &format!("echo x >> {}; sleep 60 & wait", counter.display()));

    let mut rt = devflow();
    start(&mut rt, inputs(&data, &home, &bin));
    wait_for(&mut rt, "the server to run", |_| counter.exists());
    close(&mut rt);
    assert!(matches!(state(&rt).conn, Some(Conn::Stopped { .. })));

    rt.update(|s, _| live::restart(s.kernel.slots.get_mut(&STATE), Instant::now()));
    for _ in 0..10 {
        rt.frame(0.02);
        std::thread::sleep(Duration::from_millis(20));
    }
    let live = state(&rt).live.as_ref().unwrap();
    assert!(live.pid().is_none() && live.policy_state().is_none(), "nothing was spawned again");
    assert_eq!(std::fs::read_to_string(&counter).unwrap().lines().count(), 1, "one spawn in all");
    assert_eq!(stale::read_pid(&data), None);
}
