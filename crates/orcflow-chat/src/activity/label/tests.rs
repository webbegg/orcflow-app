use super::*;

fn steps(of: &[(Kind, usize)]) -> Vec<Step> {
    of.iter().flat_map(|&(kind, n)| std::iter::repeat_n(Step::new(kind), n)).collect()
}

#[test]
fn chat_activity_label_the_main_kind_leads_then_the_rest_are_counts() {
    let mut group = steps(&[(Kind::Read, 3), (Kind::Command, 1)]);
    group.push(Step::new(Kind::Edit).files(2));
    assert_eq!(label(&group), "Edited 2 files · 3 reads, 1 command");
}

#[test]
fn chat_activity_label_a_group_of_one_kind_is_its_lead_alone() {
    assert_eq!(label(&steps(&[(Kind::Command, 1)])), "Ran 1 command");
    assert_eq!(label(&steps(&[(Kind::Command, 2)])), "Ran 2 commands");
    assert_eq!(label(&[Step::new(Kind::Edit)]), "Edited 1 file");
    assert_eq!(label(&steps(&[(Kind::Read, 4)])), "Read 4 files");
    assert_eq!(label(&steps(&[(Kind::Search, 1)])), "Ran 1 search");
    assert_eq!(label(&steps(&[(Kind::Search, 3)])), "Ran 3 searches");
    assert_eq!(label(&steps(&[(Kind::Web, 1)])), "Fetched 1 page");
    assert_eq!(label(&steps(&[(Kind::Web, 2)])), "Fetched 2 pages");
    assert_eq!(label(&steps(&[(Kind::Other, 1)])), "1 step");
    assert_eq!(label(&steps(&[(Kind::Other, 5)])), "5 steps");
}

#[test]
fn chat_activity_label_looking_around_leads_only_when_nothing_else_was_done() {
    assert_eq!(label(&steps(&[(Kind::Read, 4), (Kind::Search, 2)])), "Read 4 files · 2 searches");
    assert_eq!(label(&steps(&[(Kind::Read, 1), (Kind::Web, 1)])), "Fetched 1 page · 1 read");
}

#[test]
fn chat_activity_label_commands_lead_over_reads_and_other_tools() {
    assert_eq!(
        label(&steps(&[(Kind::Command, 2), (Kind::Read, 1), (Kind::Other, 1), (Kind::Search, 1)])),
        "Ran 2 commands · 1 read, 1 search, 1 step"
    );
}

#[test]
fn chat_activity_label_the_rest_reads_in_a_fixed_order_whatever_the_steps_order() {
    let a = steps(&[(Kind::Search, 1), (Kind::Web, 2), (Kind::Read, 1), (Kind::Command, 1)]);
    let mut b = a.clone();
    b.reverse();
    assert_eq!(label(&a), "Ran 1 command · 1 read, 1 search, 2 fetches");
    assert_eq!(label(&a), label(&b));
}

#[test]
fn chat_activity_label_edits_count_the_files_they_touched() {
    let group = [Step::new(Kind::Edit).files(2), Step::new(Kind::Edit), Step::new(Kind::Edit).files(4)];
    assert_eq!(label(&group), "Edited 7 files");
    assert_eq!(tally(&group)[Kind::Edit.index()], 7);
}

#[test]
fn chat_activity_label_an_edit_with_no_file_yet_does_not_lead_as_edited_nothing() {
    assert_eq!(label(&[Step::new(Kind::Edit).files(0)]), "1 step");
    assert_eq!(label(&[Step::new(Kind::Edit).files(0), Step::new(Kind::Read)]), "1 step · 1 read");
}

#[test]
fn chat_activity_label_failures_are_counted_last() {
    let group = [Step::new(Kind::Command).failed(true), Step::new(Kind::Command)];
    assert_eq!(label(&group), "Ran 2 commands · 1 failed");
    let mixed = [Step::new(Kind::Edit).files(2).failed(true), Step::new(Kind::Read), Step::new(Kind::Command).failed(true)];
    assert_eq!(label(&mixed), "Edited 2 files · 1 read, 1 command, 2 failed");
    assert_eq!(failures(&mixed), 2);
}

#[test]
fn chat_activity_label_running_does_not_change_the_words() {
    let still = [Step::new(Kind::Read), Step::new(Kind::Command)];
    let live = [Step::new(Kind::Read), Step::new(Kind::Command).running(true)];
    assert_eq!(label(&still), label(&live));
    assert!(!running(&still) && running(&live));
    assert!(!running(&[]));
}

#[test]
fn chat_activity_label_no_steps_is_no_words() {
    assert_eq!(label(&[]), "");
    assert_eq!(lead(&[]), None);
    assert_eq!(tally(&[]), [0; 6]);
}

#[test]
fn chat_activity_label_lead_is_the_first_kind_present_in_priority() {
    assert_eq!(lead(&steps(&[(Kind::Read, 3), (Kind::Web, 1)])), Some(Kind::Web));
    assert_eq!(lead(&steps(&[(Kind::Read, 3), (Kind::Other, 1)])), Some(Kind::Other));
    assert_eq!(lead(&steps(&[(Kind::Read, 3), (Kind::Command, 1), (Kind::Edit, 1)])), Some(Kind::Edit));
}

#[test]
fn chat_activity_label_every_kind_has_words_for_one_and_many() {
    for kind in Kind::ALL {
        for n in [1, 2] {
            let (lead, count) = (lead_text(kind, n), count_text(kind, n));
            assert!(lead.contains(&n.to_string()) && count.contains(&n.to_string()), "{kind:?} {n}: {lead:?} / {count:?}");
            assert!(!lead.contains("{{") && !count.contains("{{"), "{kind:?}: a placeholder is left unfilled");
        }
        assert_ne!(lead_text(kind, 1), lead_text(kind, 2), "{kind:?}: one and many read apart");
        assert_ne!(count_text(kind, 1), count_text(kind, 2));
    }
}
