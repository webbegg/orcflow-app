use super::*;

#[test]
fn chat_activity_rules_kind_of_each_tool_name() {
    let table = [
        ("edit", Kind::Edit),
        ("write", Kind::Edit),
        ("patch", Kind::Edit),
        ("apply_patch", Kind::Edit),
        ("multiedit", Kind::Edit),
        ("read", Kind::Read),
        ("glob", Kind::Search),
        ("grep", Kind::Search),
        ("list", Kind::Search),
        ("bash", Kind::Command),
        ("shell", Kind::Command),
        ("execute", Kind::Command),
        ("webfetch", Kind::Web),
        ("websearch", Kind::Web),
        ("todowrite", Kind::Other),
        ("skill", Kind::Other),
        ("some_mcp__tool", Kind::Other),
        ("", Kind::Other),
    ];
    for (name, want) in table {
        assert_eq!(kind(name), want, "{name:?}");
    }
}

#[test]
fn chat_activity_rules_kind_ignores_case_and_edges() {
    assert_eq!(kind("  Read "), Kind::Read);
    assert_eq!(kind("BASH"), Kind::Command);
    assert_eq!(kind("ReadFile"), Kind::Other, "a name is matched whole");
}

#[test]
fn chat_activity_rules_the_orders_hold_every_kind_once_and_index_matches() {
    for order in [Kind::ALL, Kind::LEAD] {
        let mut seen = order.to_vec();
        seen.sort_by_key(|k| k.index());
        assert_eq!(seen, Kind::ALL.to_vec(), "every kind, once");
    }
    for (i, k) in Kind::ALL.into_iter().enumerate() {
        assert_eq!(k.index(), i);
    }
    assert_eq!(Kind::LEAD[0], Kind::Edit, "changing files leads");
    assert!(Kind::LEAD.iter().position(|k| *k == Kind::Command) < Kind::LEAD.iter().position(|k| *k == Kind::Read), "commands over reads");
}

#[test]
fn chat_activity_rules_a_step_counts_as_its_kind_and_its_files() {
    assert_eq!(Step::new(Kind::Command).counts(), (Kind::Command, 1));
    assert_eq!(Step::new(Kind::Edit).counts(), (Kind::Edit, 1), "no count is one file");
    assert_eq!(Step::new(Kind::Edit).files(3).counts(), (Kind::Edit, 3));
    assert_eq!(Step::new(Kind::Read).files(2).counts(), (Kind::Read, 2));
    assert_eq!(Step::new(Kind::Search).files(5).counts(), (Kind::Search, 1), "files only count for edits and reads");
}

#[test]
fn chat_activity_rules_an_edit_with_no_file_landed_is_a_plain_step() {
    assert_eq!(Step::new(Kind::Edit).files(0).counts(), (Kind::Other, 1));
    assert_eq!(Step::new(Kind::Read).files(0).counts(), (Kind::Other, 1));
}

#[test]
fn chat_activity_rules_stopped_is_a_cancelled_command_or_an_aborted_turn() {
    assert!(stopped(true, CANCELLED));
    for message in STOPS {
        assert!(stopped(true, message), "{message:?}");
        assert!(!stopped(false, message), "{message:?}: a step that did not error was not stopped");
    }
    assert!(stopped(true, "The operation was aborted"));
    assert!(stopped(true, "AbortError"));
    assert!(!stopped(true, "exit code 1"));
    assert!(!stopped(true, ""));
}

#[test]
fn chat_activity_rules_a_stop_is_the_whole_message_trimmed_and_in_any_case() {
    assert!(stopped(true, "  command CANCELLED \n"));
    assert!(stopped(true, "ABORTERROR"));
    assert!(stopped(true, "\tthe operation was ABORTED "));
}

#[test]
fn chat_activity_rules_a_failure_that_merely_mentions_a_stop_is_still_a_failure() {
    for message in [
        "Connection aborted",
        "ECONNABORTED",
        "Interrupted system call",
        "read ECONNRESET: connection aborted by peer",
        "Command cancelled by policy: rm -rf is not allowed",
        "The operation was aborted: timeout after 30s",
    ] {
        assert!(!stopped(true, message), "{message:?}");
        assert!(failed(true, message), "{message:?} is a failure");
        assert!(Step::of_tool("bash", true, message).failed, "{message:?}");
    }
}

#[test]
fn chat_activity_rules_the_app_can_say_a_step_was_stopped() {
    let step = Step::new(Kind::Command).failed(true).running(true).stopped();
    assert_eq!((step.failed, step.running), (false, false), "a stop is neither a failure nor still under way");
    assert_eq!(step.kind, Kind::Command);
    assert_eq!(crate::activity::label::failures(&[step]), 0);
}

#[test]
fn chat_activity_rules_failed_is_an_error_the_user_did_not_cause() {
    assert!(failed(true, "exit code 1"));
    assert!(failed(true, ""));
    assert!(!failed(true, CANCELLED), "a stopped step did not fail");
    assert!(!failed(true, "aborted"));
    assert!(!failed(false, "exit code 1"));
}

#[test]
fn chat_activity_rules_a_step_from_a_tool_takes_its_kind_and_failure() {
    let ok = Step::of_tool("bash", false, "");
    assert_eq!((ok.kind, ok.failed, ok.running), (Kind::Command, false, false));
    assert!(Step::of_tool("edit", true, "no match").failed);
    assert!(!Step::of_tool("bash", true, CANCELLED).failed);
    assert!(Step::new(Kind::Read).running(true).running);
    assert!(Step::new(Kind::Read).failed(true).failed);
}
