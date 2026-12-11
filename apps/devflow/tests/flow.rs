//! A flow's files (S6, T8): `FLOW.md` read and written line by line, a write that keeps what
//! someone else wrote in between, and the poll that sees a change on disk.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::SystemTime;

use sleipnir_devflow::flow::doc::{FlowDoc, LogEntry, RouteRow, Status};
use sleipnir_devflow::flow::store::{self, SaveError};
use sleipnir_devflow::flow::watch::Poller;

const FIXTURE: &str = include_str!("fixtures/flow/FLOW.md");

/// A fresh folder under the system temp folder, removed on drop.
struct Tmp(PathBuf);

impl Tmp {
    fn new() -> Self {
        static N: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!("devflow-flow-test-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The lines of `after` that are not in `before` at the same place, and the reverse: what an
/// edit changed, as `(removed, added)`.
fn diff(before: &str, after: &str) -> (Vec<String>, Vec<String>) {
    let (b, a): (Vec<&str>, Vec<&str>) = (before.lines().collect(), after.lines().collect());
    let removed = b.iter().filter(|l| !a.contains(l)).map(|l| (*l).to_owned()).collect();
    let added = a.iter().filter(|l| !b.contains(l)).map(|l| (*l).to_owned()).collect();
    (removed, added)
}

#[test]
fn devflow_flow_fixture_round_trips_byte_identical() {
    let doc = FlowDoc::parse(FIXTURE);
    assert_eq!(doc.to_text(), FIXTURE);
    for text in ["", "no newline at the end", "# Flow: x\r\n\r\nStatus: done\r\n", "\n\n| 1 | a |\n"] {
        assert_eq!(FlowDoc::parse(text).to_text(), text, "{text:?}");
    }
}

#[test]
fn devflow_flow_reads_the_fixture() {
    let doc = FlowDoc::parse(FIXTURE);
    assert_eq!(doc.slug(), Some("export-csv"));
    assert_eq!(doc.status(), Some(Status::InProgress));
    assert_eq!(doc.request().as_deref(), Some("Let users export the report table as CSV, with the filters they set | kept."));
    let route = doc.route();
    assert_eq!(route.len(), 12);
    assert_eq!(
        route[4],
        RouteRow {
            number: 4,
            phase: "Research".into(),
            decision: "run".into(),
            reason: "CSV quoting rules (RFC 4180)".into(),
            state: "done".into(),
            pointer: ".scratch/export-csv/research.md".into(),
        }
    );
    assert_eq!(doc.row(9).map(|r| r.state), Some("pending".to_owned()));
    assert!(doc.row(12).is_none());
    let log = doc.log();
    assert_eq!(log.len(), 3);
    assert_eq!(log[2], LogEntry { number: 3, label: "grill".into(), text: "the user chose \"keep the filters\" over \"export everything\".".into() });
}

#[test]
fn devflow_flow_status_table() {
    for (text, want) in [
        ("routing", Some(Status::Routing)),
        ("approved", Some(Status::Approved)),
        ("in progress", Some(Status::InProgress)),
        ("done", Some(Status::Done)),
        ("Approved", Some(Status::Approved)),
        ("routing | approved | in progress | done", None),
        ("later", None),
    ] {
        let doc = FlowDoc::parse(&format!("# Flow: x\n\nStatus: {text}\n"));
        assert_eq!(doc.status(), want, "{text:?}");
    }
    assert_eq!(FlowDoc::parse("# Flow: x\n").status(), None);
}

#[test]
fn devflow_flow_edit_changes_only_its_own_lines() {
    let mut doc = FlowDoc::parse(FIXTURE);
    assert!(doc.set_state(9, "done", Some(".scratch/export-csv/integration")));
    let (removed, added) = diff(FIXTURE, &doc.to_text());
    assert_eq!(removed, ["| 9 | Build | run | always | pending | |"]);
    assert_eq!(added, ["| 9 | Build | run | always | done | .scratch/export-csv/integration |"]);

    let mut doc = FlowDoc::parse(FIXTURE);
    assert_eq!(doc.append_log("build", "t01 merged"), 4);
    let text = doc.to_text();
    let (removed, added) = diff(FIXTURE, &text);
    assert!(removed.is_empty(), "{removed:?}");
    assert_eq!(added, ["- L4 (build): t01 merged"]);
    assert!(text.ends_with("- L3 (grill): the user chose \"keep the filters\" over \"export everything\".\n- L4 (build): t01 merged\n"), "{text}");

    let mut doc = FlowDoc::parse(FIXTURE);
    doc.set_status(Status::Done);
    assert_eq!(diff(FIXTURE, &doc.to_text()), (vec!["Status: in progress".to_owned()], vec!["Status: done".to_owned()]));

    let mut doc = FlowDoc::parse(FIXTURE);
    assert!(!doc.set_state(12, "done", None), "no row 12");
    assert_eq!(doc.to_text(), FIXTURE);
}

#[test]
fn devflow_flow_edits_keep_line_endings() {
    let crlf = FIXTURE.replace('\n', "\r\n");
    let mut doc = FlowDoc::parse(&crlf);
    assert!(doc.set_state(9, "done", None));
    doc.append_log("build", "t01 merged");
    let text = doc.to_text();
    assert!(!text.replace("\r\n", "").contains('\n'), "a bare newline: {text:?}");
    assert!(text.contains("| 9 | Build | run | always | done | |\r\n"));
    assert!(text.ends_with("- L4 (build): t01 merged\r\n"));
}

#[test]
fn devflow_flow_unknown_sections_are_preserved() {
    let text =
        FIXTURE.replace("## Log\n", "## Notes from the team\n\nSome *free* text | with a pipe.\n\n| a | b |\n| --- | --- |\n| x | y |\n\n## Log\n");
    let mut doc = FlowDoc::parse(&text);
    assert_eq!(doc.to_text(), text);
    assert_eq!(doc.route().len(), 12, "the unknown table is not the route");
    assert!(doc.set_state(11, "done", None));
    doc.append_log("retro", "done");
    let after = doc.to_text();
    assert!(after.contains("## Notes from the team\n\nSome *free* text | with a pipe.\n\n| a | b |\n| --- | --- |\n| x | y |\n\n## Log\n"));
    let (removed, added) = diff(&text, &after);
    assert_eq!(removed, ["| 11 | Retro | run | always | pending | |"]);
    assert_eq!(added, ["| 11 | Retro | run | always | done | |", "- L4 (retro): done"]);
}

#[test]
fn devflow_flow_log_appends_where_the_log_is() {
    // No entry yet: right after the heading's blank line.
    let mut doc = FlowDoc::parse("# Flow: x\n\n## Log\n\n## After\n");
    assert_eq!(doc.append_log("request", "\"hi\""), 1);
    assert_eq!(doc.to_text(), "# Flow: x\n\n## Log\n\n- L1 (request): \"hi\"\n\n## After\n");
    // No Log section: one is added at the end, and a missing last newline is supplied.
    let mut doc = FlowDoc::parse("# Flow: x");
    assert_eq!(doc.append_log("request", "a"), 1);
    assert_eq!(doc.to_text(), "# Flow: x\n\n## Log\n\n- L1 (request): a\n");
    // Numbers continue from the highest, even out of order.
    let mut doc = FlowDoc::parse("## Log\n\n- L7 (a): x\n- L2 (b): y\n");
    assert_eq!(doc.append_log("c", "z"), 8);
}

#[test]
fn devflow_flow_new_doc_follows_the_template() {
    let doc = FlowDoc::new("export-csv", "Export \"the\" table");
    let text = doc.to_text();
    assert!(text.starts_with("# Flow: export-csv\n\nStatus: routing\nRequest: \"Export \\\"the\\\" table\"\n\n## Route\n\n| # | Phase | Decision | Reason | State | Pointer |\n| --- | --- | --- | --- | --- | --- |\n"), "{text}");
    assert_eq!(doc.status(), Some(Status::Routing));
    assert_eq!(doc.request().as_deref(), Some("Export \"the\" table"));
    assert!(doc.route().is_empty());
    assert_eq!(doc.log(), [LogEntry { number: 1, label: "request".into(), text: "\"Export \\\"the\\\" table\"".into() }]);
    assert_eq!(FlowDoc::parse(&text).to_text(), text);
}

/// Sets `path`'s modification time to `at`.
fn set_mtime(path: &Path, at: SystemTime) {
    std::fs::File::options().write(true).open(path).unwrap().set_modified(at).unwrap();
}

#[test]
fn devflow_flow_save_writes_the_edit() {
    let tmp = Tmp::new();
    let path = tmp.path().join("FLOW.md");
    std::fs::write(&path, FIXTURE).unwrap();
    let read = store::read(&path).unwrap();
    assert_eq!(read.doc.to_text(), FIXTURE);
    let saved = store::save(&path, &read, |doc| doc.set_status(Status::Done)).unwrap();
    let on_disk = std::fs::read_to_string(&path).unwrap();
    assert_eq!(on_disk, FIXTURE.replace("Status: in progress", "Status: done"));
    assert_eq!(saved.doc.to_text(), on_disk);
    assert_ne!(saved.hash, read.hash);
}

#[test]
fn devflow_flow_save_keeps_a_line_written_in_between() {
    let tmp = Tmp::new();
    let path = tmp.path().join("FLOW.md");
    std::fs::write(&path, FIXTURE).unwrap();
    let mtime = std::fs::metadata(&path).unwrap().modified().unwrap();
    let read = store::read(&path).unwrap();
    // Someone else (the planning session) appends a line, within the same tick.
    let theirs = format!("{FIXTURE}- L4 (spec): the user approved the spec\n");
    std::fs::write(&path, &theirs).unwrap();
    set_mtime(&path, mtime);
    let saved = store::save(&path, &read, |doc| {
        doc.set_state(9, "in progress", None);
        doc.append_log("build", "started");
    })
    .unwrap();
    let on_disk = std::fs::read_to_string(&path).unwrap();
    assert!(on_disk.contains("- L4 (spec): the user approved the spec\n- L5 (build): started\n"), "{on_disk}");
    assert!(on_disk.contains("| 9 | Build | run | always | in progress | |"));
    assert_eq!(saved.doc.to_text(), on_disk);
}

#[test]
fn devflow_flow_save_reports_a_file_that_keeps_changing() {
    let tmp = Tmp::new();
    let path = tmp.path().join("FLOW.md");
    std::fs::write(&path, FIXTURE).unwrap();
    let read = store::read(&path).unwrap();
    let mut n = 0;
    let got = store::save_with(
        &path,
        &read,
        |doc| doc.set_status(Status::Done),
        || {
            n += 1;
            std::fs::write(&path, format!("{FIXTURE}- L{} (other): x\n", n + 3)).unwrap();
        },
    );
    assert!(matches!(got, Err(SaveError::Changed)), "{got:?}");
    assert!(!std::fs::read_to_string(&path).unwrap().contains("Status: done"), "nothing of devflow's was written");
}

#[test]
fn devflow_flow_poll_sees_a_change_at_the_next_poll() {
    let tmp = Tmp::new();
    let dir = tmp.path();
    std::fs::create_dir_all(dir.join("issues")).unwrap();
    std::fs::write(dir.join("FLOW.md"), FIXTURE).unwrap();
    std::fs::write(dir.join("research.md"), "# research\n").unwrap();
    let mtime = std::fs::metadata(dir.join("FLOW.md")).unwrap().modified().unwrap();
    let mut poller = Poller::start(dir);
    assert!(poller.poll().is_empty(), "nothing changed yet");

    // Same length, same mtime: only the bytes differ.
    std::fs::write(dir.join("FLOW.md"), FIXTURE.replace("Status: in progress", "Status: in progres_")).unwrap();
    set_mtime(&dir.join("FLOW.md"), mtime);
    assert_eq!(poller.poll(), [dir.join("FLOW.md")]);
    assert!(poller.poll().is_empty(), "a change is reported once");

    std::fs::write(dir.join("issues/01-parse.md"), "# t01\n").unwrap();
    std::fs::remove_file(dir.join("research.md")).unwrap();
    std::fs::write(dir.join("notes.txt"), "not watched").unwrap();
    assert_eq!(poller.poll(), [dir.join("issues/01-parse.md"), dir.join("research.md")]);
    assert_eq!(poller.hash(&dir.join("issues/01-parse.md")), Some(store::hash(b"# t01\n")));
    assert_eq!(poller.hash(&dir.join("research.md")), None);
}

#[test]
fn devflow_flow_watch_worker_sends_changes_and_stops() {
    use std::sync::Arc;
    use std::sync::atomic::AtomicBool;
    use std::time::{Duration, Instant};

    let tmp = Tmp::new();
    let dir = tmp.path().to_owned();
    let inbox: sleipnir_shell::Inbox<Vec<PathBuf>> = sleipnir_shell::Inbox::new(Arc::new(|| {}));
    let stop = Arc::new(AtomicBool::new(false));
    let worker = sleipnir_devflow::flow::watch::spawn(Poller::start(&dir), Duration::from_millis(20), stop.clone(), inbox.outbox()).unwrap();
    std::fs::write(dir.join("FLOW.md"), FIXTURE).unwrap();
    let until = Instant::now() + Duration::from_secs(5);
    let got = loop {
        let got = inbox.drain();
        if !got.is_empty() || Instant::now() > until {
            break got;
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    assert_eq!(got, [vec![dir.join("FLOW.md")]]);
    stop.store(true, Ordering::Relaxed);
    assert!(worker.join(), "the worker panicked");
}

#[test]
fn devflow_flow_poll_watches_an_extra_file() {
    let tmp = Tmp::new();
    let spec = tmp.path().join("docs/spec.md");
    std::fs::create_dir_all(spec.parent().unwrap()).unwrap();
    let dir = tmp.path().join(".scratch/x");
    std::fs::create_dir_all(&dir).unwrap();
    let mut poller = Poller::start(&dir);
    poller.add(&spec);
    std::fs::write(&spec, "spec").unwrap();
    assert_eq!(poller.poll(), [spec]);
}
