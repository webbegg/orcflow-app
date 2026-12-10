use std::ffi::{OsStr, OsString};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use super::env::{self, PROBE_TIMEOUT, ProbeCmd, live_env, lookup, parse_env, probe_env};
use super::testutil::{Tmp, env as pairs, script};

/// What a probe may run past its timeout: ending what it started.
const OVERRUN: Duration = Duration::from_secs(1);
/// An answer that ends what holds its pipe still comes "at once": ten times its usual cost.
const AT_ONCE: Duration = Duration::from_secs(5);

fn probe_of(script: PathBuf) -> ProbeCmd {
    ProbeCmd::new(script, Vec::<OsString>::new())
}

#[test]
fn devflow_opencode_lookup_searches_the_given_path_in_order() {
    let tmp = Tmp::new();
    let (a, b, c) = (tmp.path().join("a"), tmp.path().join("b"), tmp.path().join("c"));
    let in_b = script(&b, "oc", "echo b");
    let in_c = script(&c, "oc", "echo c");
    std::fs::create_dir_all(&a).unwrap();
    // A file that is not executable, and a folder with the program's name, are skipped.
    std::fs::write(a.join("oc"), "not executable").unwrap();
    std::fs::create_dir_all(a.join("dir-oc")).unwrap();
    let path = std::env::join_paths([&a, &b, &c]).unwrap();

    assert_eq!(lookup("oc", &path), Some(in_b.clone()));
    assert_eq!(lookup("dir-oc", &path), None);
    assert_eq!(lookup("nope", &path), None);
    assert_eq!(lookup("", &path), None);
    assert_eq!(lookup("oc", OsStr::new("")), None);
    let only_c = std::env::join_paths([&c]).unwrap();
    assert_eq!(lookup("oc", &only_c), Some(in_c));
}

#[test]
fn devflow_opencode_lookup_takes_a_path_with_a_slash_as_it_is() {
    let tmp = Tmp::new();
    let exe = script(tmp.path(), "oc", "echo hi");
    let plain = tmp.path().join("plain");
    std::fs::write(&plain, "x").unwrap();
    // The PATH is not consulted for these.
    let elsewhere = OsStr::new("/nonexistent");
    assert_eq!(lookup(exe.to_str().unwrap(), elsewhere), Some(exe.clone()));
    assert_eq!(lookup(plain.to_str().unwrap(), elsewhere), None);
    assert_eq!(lookup(tmp.path().join("missing").to_str().unwrap(), elsewhere), None);
    assert_eq!(lookup(tmp.path().to_str().unwrap(), elsewhere), None, "a folder is not a program");
}

#[test]
fn devflow_opencode_env_parses_nul_and_newline_output() {
    let want = pairs(&[("A", "1"), ("B", "x=y"), ("C", "")]);
    assert_eq!(parse_env(b"A=1\0B=x=y\0C=\0"), want);
    assert_eq!(parse_env(b"A=1\nB=x=y\nC=\n"), want);
    // A value with a newline survives in NUL mode; junk lines and empty names are dropped.
    assert_eq!(parse_env(b"A=1\nx\0B=2\0=3\0no equals\0"), pairs(&[("A", "1\nx"), ("B", "2")]));
    assert!(parse_env(b"").is_empty());
    assert!(parse_env(b"just a banner\n").is_empty());
}

/// An interactive shell's rc file may print before `env -0` runs (a greeting, a version
/// manager's notice): that text sticks to the first entry, which must still count.
#[test]
fn devflow_opencode_env_keeps_the_first_entry_after_a_shell_banner() {
    let want = pairs(&[("PATH", "/rc/bin:/usr/bin"), ("B", "2")]);
    assert_eq!(parse_env(b"Welcome back\nnvm: using node 22\nPATH=/rc/bin:/usr/bin\0B=2\0"), want);
    // A banner line with an `=` of its own is no name either.
    assert_eq!(parse_env(b"a = b\nPATH=/rc/bin:/usr/bin\0B=2\0"), want);
    // A first value with a newline of its own is kept whole.
    assert_eq!(parse_env(b"A=1\nx\0B=2\0"), pairs(&[("A", "1\nx"), ("B", "2")]));
}

#[test]
fn devflow_opencode_live_env_uses_the_probed_path_for_lookup_and_the_sidecar() {
    let tmp = Tmp::new();
    let bin = tmp.path().join("shellbin");
    let fake_opencode = script(&bin, "opencode", "echo 2.4.3");
    // The fake probe prints what a login shell with an rc file would: a PATH the app never had.
    let probe = script(tmp.path(), "probe", &format!("printf 'PATH={}\\0EXTRA=from-shell\\0'", bin.display()));
    let process = pairs(&[("PATH", "/usr/bin:/bin"), ("HOME", "/home/ada")]);

    let probed = probe_env(&probe_of(probe), Duration::from_secs(5));
    assert!(probed.is_some());
    let live = live_env(probed, process.clone());

    let path = env::get(&live, "PATH").unwrap();
    assert_eq!(path, bin.as_os_str());
    assert_eq!(lookup("opencode", path), Some(fake_opencode));
    assert_eq!(env::get(&live, "EXTRA"), Some(OsStr::new("from-shell")));
    // What the shell did not set stays from the process.
    assert_eq!(env::get(&live, "HOME"), Some(OsStr::new("/home/ada")));
    assert_eq!(live.iter().filter(|(k, _)| k == "PATH").count(), 1);
}

#[test]
fn devflow_opencode_live_env_falls_back_to_the_process_env_when_the_probe_fails() {
    let tmp = Tmp::new();
    let process = pairs(&[("PATH", "/usr/bin"), ("HOME", "/h")]);
    let failing = script(tmp.path(), "fails", "echo PATH=/never; exit 3");
    let silent = script(tmp.path(), "silent", "exit 0");
    let missing = tmp.path().join("no-such-shell");
    for (name, probe) in [("exit 3", probe_of(failing)), ("no output", probe_of(silent)), ("no program", probe_of(missing))] {
        let probed = probe_env(&probe, Duration::from_secs(5));
        assert_eq!(probed, None, "{name}");
        assert_eq!(live_env(probed, process.clone()), process, "{name}");
    }
}

#[test]
fn devflow_opencode_live_env_falls_back_when_the_probe_outlasts_its_timeout() {
    let tmp = Tmp::new();
    let process = pairs(&[("PATH", "/usr/bin")]);
    // It would print a PATH, but only after 30 s: the probe must not wait for it. The bound sits
    // far from both the timeout and the print, so a busy machine doesn't decide it.
    let slow = script(tmp.path(), "slow", "sleep 30; echo PATH=/late");
    let started = Instant::now();
    let probed = probe_env(&probe_of(slow), Duration::from_millis(300));
    assert!(started.elapsed() < Duration::from_secs(10), "waited {:?}", started.elapsed());
    assert_eq!(probed, None);
    assert_eq!(live_env(probed, process.clone()), process);
}

#[test]
fn devflow_opencode_login_shell_probe_runs_the_shell_as_a_login_shell_printing_env() {
    let probe = ProbeCmd::login_shell(Some(OsStr::new("/bin/zsh")));
    assert_eq!(probe.program, OsString::from("/bin/zsh"));
    assert_eq!(probe.args, ["-il", "-c", "env -0"].map(OsString::from));
    let fallback = probe.fallback.as_deref().unwrap();
    assert_eq!((&fallback.program, &fallback.args), (&OsString::from("/bin/zsh"), &["-l", "-c", "env -0"].map(OsString::from).to_vec()));
    assert_eq!(fallback.fallback, None);
    assert_eq!(ProbeCmd::login_shell(None).program, OsString::from("/bin/sh"));
    assert_eq!(ProbeCmd::login_shell(Some(OsStr::new(""))).program, OsString::from("/bin/sh"));
    // The real thing, with /bin/sh: it answers, and has a PATH.
    let live = probe_env(&ProbeCmd::login_shell(None), Duration::from_secs(5));
    assert!(live.is_some_and(|e| env::get(&e, "PATH").is_some()));
}

fn path_of(env: &Option<env::Env>) -> Option<&OsStr> {
    env.as_ref().and_then(|e| env::get(e, "PATH"))
}

/// A zsh login shell reads `~/.zshrc` only when it is interactive too, and opencode's `PATH`
/// entry lives there: the probe asks `-il` first, with no terminal and `/dev/null` as stdin.
#[test]
fn devflow_opencode_probe_asks_an_interactive_login_shell_first() {
    let tmp = Tmp::new();
    // The rc file's PATH shows only when the flags hold an `i`; it also checks `-c env -0`.
    let shell = script(
        tmp.path(),
        "fakesh",
        "[ \"$2\" = -c ] && [ \"$3\" = 'env -0' ] || exit 9\ncase \"$1\" in *i*) printf 'PATH=/rc/bin\\0';; *) printf 'PATH=/bin\\0';; esac",
    );
    let probed = probe_env(&ProbeCmd::login_shell(Some(shell.as_os_str())), Duration::from_secs(5));
    assert_eq!(path_of(&probed), Some(OsStr::new("/rc/bin")));
}

#[test]
fn devflow_opencode_probe_falls_back_to_a_plain_login_shell() {
    let tmp = Tmp::new();
    let login = |body: &str| ProbeCmd::login_shell(Some(script(tmp.path(), "fakesh", body).as_os_str()));
    let timeout = Duration::from_secs(5);
    let want = Some(OsStr::new("/login/bin"));
    for (name, body) in [
        ("-il fails", "case \"$1\" in -il) echo PATH=/never; exit 3;; *) printf 'PATH=/login/bin\\0';; esac"),
        ("-il prints no env", "case \"$1\" in -il) echo 'welcome';; *) printf 'PATH=/login/bin\\0';; esac"),
    ] {
        assert_eq!(path_of(&probe_env(&login(body), timeout)), want, "{name}");
    }
    // Neither answers: no env, so the process's own is used.
    assert_eq!(probe_env(&login("exit 3"), timeout), None);
}

#[test]
fn devflow_opencode_probe_gives_a_hung_interactive_shell_only_part_of_the_time() {
    let tmp = Tmp::new();
    // `-il` hangs (an rc file that waits for input); `-l` answers.
    let shell = script(tmp.path(), "fakesh", "case \"$1\" in -il) sleep 30;; *) printf 'PATH=/login/bin\\0';; esac");
    let started = Instant::now();
    // The app's own timeout: the answer only comes if the hung `-il` is cut early enough to
    // leave `-l` its share, which a busy machine needs (a 2 s budget left it 0.8 s, too little
    // under load).
    let probed = probe_env(&ProbeCmd::login_shell(Some(shell.as_os_str())), PROBE_TIMEOUT);
    assert_eq!(path_of(&probed), Some(OsStr::new("/login/bin")));
    assert!(started.elapsed() < PROBE_TIMEOUT + OVERRUN, "waited {:?}", started.elapsed());
}

fn is_running(pid: &str) -> bool {
    std::process::Command::new("/bin/kill").args(["-0", pid]).stderr(std::process::Stdio::null()).status().is_ok_and(|s| s.success())
}

/// A shell that left a background process holding stdout (an rc file's daemon) must not leak
/// the reader thread or the process: the answer comes at once and the sleeper is ended.
#[test]
fn devflow_opencode_probe_ends_a_background_process_that_holds_the_pipe() {
    let tmp = Tmp::new();
    let pidfile = tmp.path().join("sleeper.pid");
    let probe = script(tmp.path(), "probe", &format!("printf 'PATH=/rc/bin\\0'\nsleep 30 &\necho $! > {}", pidfile.display()));
    let started = Instant::now();
    // A long timeout, so "at once" (about two output tails, half a second) has a bound ten times
    // that, which a busy machine doesn't overrun, and still far from the timeout or the sleeper.
    let timeout = Duration::from_secs(20);
    let probed = probe_env(&probe_of(probe), timeout);
    assert!(started.elapsed() < AT_ONCE, "waited {:?}", started.elapsed());
    assert_eq!(path_of(&probed), Some(OsStr::new("/rc/bin")));

    let pid = std::fs::read_to_string(&pidfile).unwrap().trim().to_owned();
    let until = Instant::now() + Duration::from_secs(3);
    while is_running(&pid) && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(!is_running(&pid), "the sleeper (pid {pid}) is still there");
}

/// An env past the 1 MiB cap is cut, so it is not trusted: the probe fails.
#[test]
fn devflow_opencode_probe_fails_when_the_output_is_cut_at_the_cap() {
    let tmp = Tmp::new();
    let probe = script(tmp.path(), "probe", "echo PATH=/x; yes JUNK=1 | head -c 2000000");
    assert_eq!(probe_env(&probe_of(probe), Duration::from_secs(5)), None);
}
