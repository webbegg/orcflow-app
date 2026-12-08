use rune_kit::diff::FileDiff;

use super::*;

/// Two files: `a.rs` with one line changed between unchanged ones (and a stretch far below that
/// folds away), then an added `b.rs`.
fn diff() -> DiffState {
    let mut old: Vec<String> = vec!["fn alpha() {}".into(), "let port = 1;".into(), "fn omega() {}".into()];
    old.extend((1..=20).map(|i| format!("// filler {i}")));
    old.push("// a port far below".into());
    let mut new = old.clone();
    new[1] = "let port = 2; // port".into();
    let (old, new) = (old.join("\n") + "\n", new.join("\n") + "\n");
    DiffState::new(vec![FileDiff::from_texts("a.rs", &old, &new), FileDiff::between(None, Some("b.rs".into()), "", "const PORT: u16 = 80;\n")])
}

fn new_line(n: u32) -> LineRef {
    LineRef::new(Side::New, n)
}

fn old_line(n: u32) -> LineRef {
    LineRef::new(Side::Old, n)
}

#[test]
fn editor_diff_find_searches_the_hunks_lines_file_after_file_folding_case() {
    let d = diff();
    let mut f = DiffFind::default();
    f.set_query("PORT", &d);
    // a.rs: the removed line (1), the added one (2), then b.rs (1). The fillers far below the
    // change are folded away and not searched.
    assert_eq!(f.find().total(), 4);
    assert_eq!(f.active_line(), Some((0, old_line(2))), "the first match is on the removed line");
    assert_eq!(f.on_line(0, old_line(2)), vec![(4..8, true)]);
    assert_eq!(f.on_line(0, new_line(2)), vec![(4..8, false), (17..21, false)]);
    assert_eq!(f.on_line(1, new_line(1)), vec![(6..10, false)]);
    assert!(f.on_line(0, new_line(1)).is_empty(), "an unchanged line without the query has none");
    assert!(f.on_line(0, new_line(24)).is_empty(), "a folded line is not searched");
}

#[test]
fn editor_diff_find_steps_with_wrap_and_names_the_file_and_line() {
    let d = diff();
    let mut f = DiffFind::default();
    f.set_query("port", &d);
    assert_eq!(f.step(true), Some((0, new_line(2))));
    assert_eq!(f.on_line(0, new_line(2)), vec![(4..8, true), (17..21, false)]);
    assert_eq!(f.step(true), Some((0, new_line(2))), "the second match on the same line");
    assert_eq!(f.on_line(0, new_line(2)), vec![(4..8, false), (17..21, true)]);
    assert_eq!(f.step(true), Some((1, new_line(1))), "then the next file");
    assert_eq!(f.step(true), Some((0, old_line(2))), "and back to the first, wrapping");
    assert_eq!(f.step(false), Some((1, new_line(1))), "and back again");
}

#[test]
fn editor_diff_find_an_unchanged_line_answers_to_both_its_numbers() {
    let d = diff();
    let mut f = DiffFind::default();
    f.set_query("omega", &d);
    assert_eq!(f.find().total(), 1, "searched once, though split view shows it twice");
    assert_eq!(f.active_line(), Some((0, new_line(3))), "the view goes to its new side");
    assert_eq!(f.on_line(0, old_line(3)), vec![(3..8, true)]);
    assert_eq!(f.on_line(0, new_line(3)), vec![(3..8, true)]);
}

#[test]
fn editor_diff_find_near_starts_from_a_file_and_no_query_finds_nothing() {
    let d = diff();
    let mut f = DiffFind::default();
    f.set_query("port", &d);
    f.near(1);
    assert_eq!(f.active_line(), Some((1, new_line(1))), "the first match in the file in sight");
    f.near(5);
    assert_eq!(f.active_line(), Some((1, new_line(1))), "past the last file: the last match");
    f.set_query("", &d);
    assert_eq!((f.find().total(), f.active_line(), f.step(true)), (0, None, None));
    assert!(f.on_line(0, new_line(2)).is_empty());
}

#[test]
fn editor_diff_find_a_query_stops_at_its_first_line_break_so_no_match_spans_two_lines() {
    let d = diff();
    let mut f = DiffFind::default();
    f.set_query("alpha() {}\nlet", &d);
    assert_eq!(f.query(), "alpha() {}", "what a field would show of a pasted query");
    assert_eq!(f.find().total(), 1);
    assert_eq!(f.on_line(0, new_line(1)), vec![(3..13, true)]);
    assert!(f.on_line(0, old_line(2)).is_empty() && f.on_line(0, new_line(2)).is_empty());
    f.set_query("\r\nport", &d);
    assert_eq!((f.query(), f.find().total()), ("", 0));
}

#[test]
fn editor_diff_find_ranges_hold_past_empty_lines_folded_letters_and_the_last_line() {
    // `Straße` folds to `strasse`: its match's bytes are the line's, `ß` two of them.
    let old = "x\n\nStraße ok\nend\n";
    let new = "x\n\nStraße ok\nend\nlast strasse\n";
    let d = DiffState::new(vec![FileDiff::from_texts("s.txt", old, new), FileDiff::between(None, Some("empty.txt".into()), "", "")]);
    let mut f = DiffFind::default();
    f.set_query("STRASSE", &d);
    assert_eq!(f.find().total(), 2);
    assert_eq!(f.on_line(0, new_line(3)), vec![(0..7, true)], "`Straße` is 7 bytes");
    assert_eq!(f.on_line(0, new_line(5)), vec![(5..12, false)], "the last line, to its end");
    assert!(f.on_line(0, new_line(2)).is_empty(), "an empty line has none");
    f.near(1);
    assert_eq!(f.active_line(), Some((0, new_line(5))), "a file with no lines: the last match");
    f.set_query("", &d);
    f.set_query("e", &d);
    assert!(f.on_line(0, new_line(2)).is_empty());
}

#[test]
fn editor_diff_find_keeps_at_most_find_max_matches_and_says_so() {
    let many: String = (0..crate::find::FIND_MAX + 1).map(|_| "a\n").collect();
    let d = DiffState::new(vec![FileDiff::between(None, Some("a.txt".into()), "", &many)]);
    let mut f = DiffFind::default();
    f.set_query("a", &d);
    assert_eq!(f.find().total(), crate::find::FIND_MAX);
    assert!(f.find().capped());
    let last = u32::try_from(crate::find::FIND_MAX).expect("fits");
    assert_eq!(f.on_line(0, new_line(last)), vec![(0..1, false)]);
    assert!(f.on_line(0, new_line(last + 1)).is_empty(), "past the cap, not washed");
}

#[test]
fn editor_diff_find_a_new_diff_is_searched_again_near_where_it_was() {
    let mut d = diff();
    let mut f = DiffFind::default();
    f.set_query("port", &d);
    f.near(1);
    d.set_files(vec![d.files()[1].clone()]);
    f.set_diff(&d);
    assert_eq!(f.find().total(), 1);
    assert_eq!(f.active_line(), Some((0, new_line(1))));
    assert_eq!(f.query(), "port");
}
