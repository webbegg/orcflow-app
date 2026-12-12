//! The build's file writes (S10): `FLOW.md` at Start build and when every ticket is done, and a
//! merged ticket's `**Status:** done`, through S6's safe write and without touching any other
//! line.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use sleipnir_devflow::flow::build_files::{self, Error};
use sleipnir_devflow::flow::doc::{FlowDoc, Status};
use sleipnir_devflow::flow::tickets::{Tickets, parse};

const FLOW: &str = include_str!("fixtures/flow/FLOW.md");

/// A fresh folder under the system temp folder, removed on drop.
struct Tmp(PathBuf);

impl Tmp {
    fn new() -> Self {
        static N: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!("devflow-board-files-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
        std::fs::create_dir_all(dir.join("issues")).unwrap();
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }

    fn write(&self, name: &str, text: &str) -> PathBuf {
        let path = self.0.join(name);
        std::fs::write(&path, text).unwrap();
        path
    }
}

impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The lines of `a` and `b` that differ, as `(a's, b's)`, for two texts of the same line count.
fn changed(a: &str, b: &str) -> Vec<(String, String)> {
    assert_eq!(a.lines().count(), b.lines().count(), "no line was added or removed");
    a.lines().zip(b.lines()).filter(|(x, y)| x != y).map(|(x, y)| (x.to_owned(), y.to_owned())).collect()
}

/// The fixture `FLOW.md` as Start build finds it: tickets done, status approved, Build pending.
fn before() -> String {
    FLOW.replace("Status: in progress", "Status: approved")
}

// --- FLOW.md ---

#[test]
fn devflow_board_start_build_sets_status_and_the_build_row_with_the_integration_pointer() {
    let tmp = Tmp::new();
    let path = tmp.write("FLOW.md", &before());
    build_files::start_build(tmp.path(), "export-csv").unwrap();
    let after = std::fs::read_to_string(&path).unwrap();
    assert_eq!(
        changed(&before(), &after),
        [
            ("Status: approved".to_owned(), "Status: in progress".to_owned()),
            (
                "| 9 | Build | run | always | pending | |".to_owned(),
                "| 9 | Build | run | always | in progress | devflow/export-csv/integration |".to_owned()
            ),
        ],
        "only those two lines"
    );
    let doc = FlowDoc::parse(&after);
    assert_eq!(doc.status(), Some(Status::InProgress));
    let row = doc.row(9).unwrap();
    assert_eq!((row.state.as_str(), row.pointer.as_str()), ("in progress", "devflow/export-csv/integration"));
    assert_eq!(doc.log().len(), 3, "the log is as it was");
}

#[test]
fn devflow_board_when_every_ticket_is_done_the_build_row_is_done() {
    let tmp = Tmp::new();
    let path = tmp.write("FLOW.md", &before());
    build_files::start_build(tmp.path(), "export-csv").unwrap();
    let started = std::fs::read_to_string(&path).unwrap();
    build_files::build_done(tmp.path()).unwrap();
    let after = std::fs::read_to_string(&path).unwrap();
    assert_eq!(
        changed(&started, &after),
        [(
            "| 9 | Build | run | always | in progress | devflow/export-csv/integration |".to_owned(),
            "| 9 | Build | run | always | done | devflow/export-csv/integration |".to_owned()
        )],
        "the pointer stays"
    );
    assert_eq!(FlowDoc::parse(&after).status(), Some(Status::InProgress), "the flow is not done: review and retro follow");
}

#[test]
fn devflow_board_a_flow_md_without_a_build_row_still_gets_its_status() {
    let tmp = Tmp::new();
    let text = before().replace("| 9 | Build | run | always | pending | |\n", "");
    let path = tmp.write("FLOW.md", &text);
    build_files::start_build(tmp.path(), "export-csv").unwrap();
    let doc = FlowDoc::parse(&std::fs::read_to_string(&path).unwrap());
    assert_eq!((doc.status(), doc.row(9)), (Some(Status::InProgress), None));
}

#[test]
fn devflow_board_a_missing_flow_md_is_an_error_and_nothing_is_made() {
    let tmp = Tmp::new();
    assert!(matches!(build_files::start_build(tmp.path(), "export-csv"), Err(Error::Io(_))));
    assert!(!tmp.path().join("FLOW.md").exists());
}

// --- the ticket file ---

const TICKET: &str = "# 01: Write the report table as CSV\n\n**What to build:** the end-to-end behaviour.\n\n**Blocked by:** None (can start immediately)\n\n**Status:** ready-for-agent\n\n- [ ] Acceptance criterion 1\n- [ ] Acceptance criterion 2\n";

fn ticket_done(text: &str) -> bool {
    parse("01-write.md", text).unwrap().is_done()
}

#[test]
fn devflow_board_a_merged_tickets_status_line_becomes_done_and_nothing_else_changes() {
    let tmp = Tmp::new();
    let path = tmp.write("issues/01-write.md", TICKET);
    build_files::mark_ticket_done(tmp.path(), "01-write.md").unwrap();
    let after = std::fs::read_to_string(&path).unwrap();
    assert_eq!(changed(TICKET, &after), [("**Status:** ready-for-agent".to_owned(), "**Status:** done".to_owned())]);
    assert!(ticket_done(&after));
    let set = Tickets::read(&tmp.path().join("issues"));
    assert!(set.get(1).unwrap().is_done(), "the board's own reader sees it");
    // Done already: the bytes are not even rewritten.
    let mtime = std::fs::metadata(&path).unwrap().modified().unwrap();
    build_files::mark_ticket_done(tmp.path(), "01-write.md").unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), after);
    assert_eq!(std::fs::metadata(&path).unwrap().modified().unwrap(), mtime);
}

#[test]
fn devflow_board_status_text_as_table() {
    let rewrite = "# 01: T\n\n**Status:** ready-for-agent\n\n- [ ] one\n";
    let table: Vec<(&str, String, String)> = vec![
        ("rewritten in place", rewrite.to_owned(), "# 01: T\n\n**Status:** done\n\n- [ ] one\n".to_owned()),
        ("indented, keeps its indent", "# 01: T\n\n  **Status:** needs-info\n".to_owned(), "# 01: T\n\n  **Status:** done\n".to_owned()),
        (
            "CRLF kept",
            "# 01: T\r\n\r\n**Status:** ready\r\n\r\n- [ ] one\r\n".to_owned(),
            "# 01: T\r\n\r\n**Status:** done\r\n\r\n- [ ] one\r\n".to_owned(),
        ),
        ("no final newline", "# 01: T\n\n**Status:** ready".to_owned(), "# 01: T\n\n**Status:** done".to_owned()),
        ("a byte order mark kept", "\u{feff}# 01: T\n\n**Status:** ready\n".to_owned(), "\u{feff}# 01: T\n\n**Status:** done\n".to_owned()),
        (
            "an example in a code fence is not the status",
            "# 01: T\n\n```md\n**Status:** ready\n```\n\n**Status:** blocked\n".to_owned(),
            "# 01: T\n\n```md\n**Status:** ready\n```\n\n**Status:** done\n".to_owned(),
        ),
        (
            "missing: added before the first criterion",
            "# 01: T\n\n**What to build:** x\n\n- [ ] one\n- [ ] two\n".to_owned(),
            "# 01: T\n\n**What to build:** x\n\n**Status:** done\n\n- [ ] one\n- [ ] two\n".to_owned(),
        ),
        (
            "missing, no criteria: added at the end",
            "# 01: T\n\n**What to build:** x\n".to_owned(),
            "# 01: T\n\n**What to build:** x\n\n**Status:** done\n".to_owned(),
        ),
        ("missing, no final newline", "# 01: T\n\nx".to_owned(), "# 01: T\n\nx\n\n**Status:** done\n".to_owned()),
        ("missing, CRLF", "# 01: T\r\n\r\n- [ ] one\r\n".to_owned(), "# 01: T\r\n\r\n**Status:** done\r\n\r\n- [ ] one\r\n".to_owned()),
        (
            "missing, a criterion only in a fence",
            "# 01: T\n\n```\n- [ ] x\n```\n".to_owned(),
            "# 01: T\n\n```\n- [ ] x\n```\n\n**Status:** done\n".to_owned(),
        ),
        ("done already", "# 01: T\n\n**Status:** done\n".to_owned(), "# 01: T\n\n**Status:** done\n".to_owned()),
    ];
    for (name, text, want) in table {
        let got = build_files::with_status_done(&text);
        assert_eq!(got, want, "{name}");
        assert!(ticket_done(&got), "{name}: the ticket reader sees done");
        assert_eq!(build_files::with_status_done(&got), got, "{name}: idempotent");
    }
}

#[test]
fn devflow_board_a_ticket_file_that_is_a_symlink_is_never_written_through() {
    let tmp = Tmp::new();
    let outside = tmp.write("elsewhere.md", TICKET);
    std::os::unix::fs::symlink(&outside, tmp.path().join("issues/01-write.md")).unwrap();
    let err = build_files::mark_ticket_done(tmp.path(), "01-write.md").unwrap_err();
    assert!(matches!(err, Error::NotRegular(_)), "{err}");
    assert_eq!(std::fs::read_to_string(&outside).unwrap(), TICKET, "the target is untouched");
    assert!(std::fs::symlink_metadata(tmp.path().join("issues/01-write.md")).unwrap().file_type().is_symlink(), "the link is still a link");
}

#[test]
fn devflow_board_ticket_file_names_that_leave_the_issues_folder_are_refused() {
    let tmp = Tmp::new();
    let outside = tmp.write("secret.md", TICKET);
    for bad in ["../secret.md", "/etc/hosts", "a/../../secret.md", "", ".."] {
        assert!(build_files::mark_ticket_done(tmp.path(), bad).is_err(), "{bad:?}");
    }
    assert!(matches!(build_files::mark_ticket_done(tmp.path(), "09-none.md"), Err(Error::Missing(_))));
    assert_eq!(std::fs::read_to_string(outside).unwrap(), TICKET);
}
