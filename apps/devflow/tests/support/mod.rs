//! Helpers for the opencode tests: temp folders, fake `opencode` scripts, a fake `/api/info`
//! server, and a runtime driven until something happens. Nothing here touches the process's env.

#![allow(dead_code, clippy::unwrap_used, clippy::expect_used)]

use std::ffi::OsString;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use orcflow_devflow::live::{self, StartInputs};
use orcflow_devflow::sidecar::env::ProbeCmd;
use orcflow_devflow::{DEF, STATE, State};
use orcflow_shell::App;
use orcflow_shell::testing::{runtime_for, texts};
use rune::Runtime;

/// A fresh folder under the system temp folder, removed on drop.
pub struct Tmp(pub PathBuf);

impl Tmp {
    pub fn new() -> Self {
        static N: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!("devflow-opencode-test-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    pub fn join(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Writes an executable `#!/bin/sh` script `name` in `dir` with `body`.
pub fn script(dir: &Path, name: &str, body: &str) -> PathBuf {
    std::fs::create_dir_all(dir).unwrap();
    let path = dir.join(name);
    std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path
}

/// A fake `opencode`: `--version` prints `version`; anything else is `serve`, run as `serve_body`.
pub fn fake_opencode(dir: &Path, version: &str, serve_body: &str) -> PathBuf {
    script(dir, "opencode", &format!("case \"$1\" in\n--version) echo {version};;\n*) {serve_body};;\nesac"))
}

/// An env of `(name, value)` text pairs.
pub fn env(pairs: &[(&str, &str)]) -> Vec<(OsString, OsString)> {
    pairs.iter().map(|(k, v)| ((*k).into(), (*v).into())).collect()
}

/// The inputs of a start: `data_dir`, a `home`, and a process env whose `PATH` is `bin` then the
/// system's. The login-shell probe is replaced by a command that fails, so that env is used.
pub fn inputs(data_dir: &Path, home: &Path, bin: &Path) -> StartInputs {
    let path = format!("{}:/usr/bin:/bin", bin.display());
    StartInputs {
        data_dir: data_dir.to_owned(),
        home: home.to_owned(),
        process_env: env(&[("PATH", &path)]),
        probe: ProbeCmd { program: "/bin/sh".into(), args: vec!["-c".into(), "exit 1".into()] },
    }
}

/// The test runtime Devflow runs in: never live.
pub fn devflow() -> Runtime<App> {
    runtime_for(App::new(&DEF), true)
}

/// Devflow's state in `rt`.
pub fn state(rt: &Runtime<App>) -> &State {
    rt.state.kernel.slots.get(&STATE)
}

/// Calls the start function on `rt`, as the INGEST tick does once the gate passes.
pub fn start(rt: &mut Runtime<App>, inputs: StartInputs) {
    rt.update(move |s, _| live::start(s.kernel.slots.get_mut(&STATE), Arc::new(|| {}), inputs));
    rt.frame(0.0);
}

/// Runs frames until `done` holds, or fails after 20 s with what the window says.
pub fn wait_for(rt: &mut Runtime<App>, what: &str, done: impl Fn(&Runtime<App>) -> bool) {
    let until = Instant::now() + Duration::from_secs(20);
    loop {
        rt.frame(0.02);
        if done(rt) {
            return;
        }
        assert!(Instant::now() < until, "timed out waiting for {what}; conn {:?}; texts {:?}", state(rt).conn, texts(rt));
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Runs the app's close hooks, as the shell does when its window closes.
pub fn close(rt: &mut Runtime<App>) {
    let scheduler = rt.state.kernel.scheduler.clone();
    scheduler.run_close(&mut rt.state);
}

/// A fake opencode server on `port` that answers every request with `/api/info`'s JSON, and
/// counts the ones that carried a Basic `Authorization`. Stops when dropped.
pub struct FakeServer {
    stop: Arc<std::sync::atomic::AtomicBool>,
    pub authorised: Arc<AtomicU32>,
}

impl FakeServer {
    pub fn on(port: u16, version: &str) -> Self {
        let listener = TcpListener::bind(("127.0.0.1", port)).unwrap();
        listener.set_nonblocking(true).unwrap();
        let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let authorised = Arc::new(AtomicU32::new(0));
        let (flag, count, version) = (stop.clone(), authorised.clone(), version.to_owned());
        std::thread::spawn(move || {
            while !flag.load(Ordering::SeqCst) {
                let Ok((stream, _)) = listener.accept() else {
                    std::thread::sleep(Duration::from_millis(10));
                    continue;
                };
                stream.set_nonblocking(false).unwrap();
                let mut reader = BufReader::new(&stream);
                let mut line = String::new();
                let mut basic = false;
                while reader.read_line(&mut line).is_ok_and(|n| n > 0) {
                    if line.to_ascii_lowercase().starts_with("authorization: basic ") {
                        basic = true;
                    }
                    if line.trim_end().is_empty() {
                        break;
                    }
                    line.clear();
                }
                if basic {
                    count.fetch_add(1, Ordering::SeqCst);
                }
                let body = format!("{{\"version\":\"{version}\",\"hostname\":\"127.0.0.1\"}}");
                let reply =
                    format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
                let _ = (&stream).write_all(reply.as_bytes());
            }
        });
        Self { stop, authorised }
    }
}

impl Drop for FakeServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}
