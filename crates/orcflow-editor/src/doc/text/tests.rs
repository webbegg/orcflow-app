use super::*;

fn all(text: &str) -> Vec<String> {
    let lines = Lines::new(text);
    (1..=lines.len()).map(|n| lines.line(n).unwrap_or("?").to_owned()).collect()
}

#[test]
fn editor_doc_lines_split_at_lf_crlf_and_a_final_line_without_a_newline() {
    for (text, want) in [
        ("", vec![""]),
        ("a", vec!["a"]),
        ("a\n", vec!["a", ""]),
        ("a\nb", vec!["a", "b"]),
        ("a\r\nb\r\n", vec!["a", "b", ""]),
        ("a\r\nb", vec!["a", "b"]),
        ("a\r", vec!["a"]),
        ("\n\n", vec!["", "", ""]),
        ("a\n\nb", vec!["a", "", "b"]),
        ("é\nñü", vec!["é", "ñü"]),
    ] {
        assert_eq!(all(text), want, "{text:?}");
    }
}

#[test]
fn editor_doc_lines_know_their_byte_ranges_in_the_text() {
    let lines = Lines::new("ab\r\ncde\nf");
    assert_eq!(
        (1..=4).map(|n| lines.range(n)).collect::<Vec<_>>(),
        [Some((0, 2)), Some((4, 7)), Some((8, 9)), None],
        "ranges leave out the line ending, and a line past the end has none"
    );
    assert_eq!(lines.range(0), None, "lines count from 1");
    assert_eq!(lines.line(0), None);
    assert_eq!(lines.text(), "ab\r\ncde\nf");
    assert!(!lines.is_empty());
}

#[test]
fn editor_doc_lines_name_the_line_a_byte_is_on_and_clamp_past_the_end() {
    let lines = Lines::new("ab\r\ncd\n\nef");
    // a b \r \n c d \n \n e f
    // 0 1 2  3  4 5 6  7  8 9
    for (byte, line) in [(0, 1), (1, 1), (2, 1), (3, 1), (4, 2), (6, 2), (7, 3), (8, 4), (9, 4), (10, 4), (99, 4)] {
        assert_eq!(lines.line_of(byte), line, "byte {byte}");
    }
    assert_eq!(Lines::new("").line_of(0), 1);
    assert_eq!(Lines::new("x\n").line_of(2), 2, "after a final newline is the empty last line");
}

#[test]
fn editor_doc_a_line_is_drawn_whole_letters_never_a_letter_without_its_accent() {
    // `e` and a combining acute are one letter across DRAW_MAX: the cut goes before both.
    let line = format!("{}e\u{301}tc", "a".repeat(DRAW_MAX - 1));
    let (cut, was) = drawn(&line);
    assert!(was);
    assert_eq!(cut.len(), DRAW_MAX - 1, "{:?}", &cut[cut.len() - 2..]);
    // Flags are pairs of regional indicators (4 bytes each): a run of them across DRAW_MAX is
    // cut between pairs, however long the run.
    let flags = format!("{}{}", "a".repeat(2), "\u{1f1e9}\u{1f1ea}".repeat(DRAW_MAX / 8 + 4));
    let (cut, _) = drawn(&flags);
    assert_eq!((cut.len() - 2) % 8, 0, "whole flags: {} bytes", cut.len());
    assert!(cut.len() > DRAW_MAX - 8);
}

#[test]
fn editor_doc_a_rows_name_is_cut_after_whole_letters() {
    // A thumbs-up with its skin tone is two characters, one letter: the 120th.
    let line = format!("{}\u{1f44d}\u{1f3fd}b", "a".repeat(NAME_MAX - 1));
    assert_eq!(name_code(&line), format!("{}\u{1f44d}\u{1f3fd}…", "a".repeat(NAME_MAX - 1)));
    let exactly = format!("{}\u{1f44d}\u{1f3fd}", "a".repeat(NAME_MAX - 1));
    assert_eq!(name_code(&exactly), exactly, "NAME_MAX letters are not cut");
}

#[test]
fn editor_doc_a_line_is_drawn_up_to_draw_max_bytes_cut_at_a_character() {
    assert_eq!(drawn("short"), ("short", false));
    let long = "é".repeat(DRAW_MAX); // two bytes each
    let (cut, was) = drawn(&long);
    assert!(was && cut.len() <= DRAW_MAX && long.is_char_boundary(cut.len()), "{}", cut.len());
    assert!(cut.len() > DRAW_MAX - 4, "as much as fits");
    let lines = Lines::new(&"x".repeat(DRAW_MAX * 100));
    assert_eq!(lines.columns(), DRAW_MAX, "the widest line is as wide as it is drawn");
}

#[test]
fn editor_doc_digits_hold_the_last_number_and_never_fewer_than_three() {
    for (lines, want) in [(0, 3), (1, 3), (9, 3), (99, 3), (999, 3), (1_000, 4), (9_999, 4), (10_000, 5), (100_000, 6)] {
        assert_eq!(digits(lines), want, "{lines} lines");
    }
}

#[test]
fn editor_doc_columns_count_tabs_to_the_next_stop_and_the_widest_line_wins() {
    for (line, want) in [("", 0), ("abc", 3), ("\t", 4), ("a\t", 4), ("abcd\t", 8), ("\t\ta", 9), ("é\t", 4), ("日本", 2)] {
        assert_eq!(visual_columns(line), want, "{line:?}");
    }
    assert_eq!(Lines::new("ab\n\tx\r\nabcdef").columns(), 6, "the third line is widest");
    assert_eq!(Lines::new("ab\n\t\tx\nabcdef").columns(), 9, "two tabs and a letter are wider");
    assert_eq!(Lines::new("").columns(), 0);
}

#[test]
fn editor_doc_tabs_expand_to_spaces_and_spans_move_with_their_text() {
    let (shown, spans) = expand_tabs("plain", vec![Span::new(0, 5)]);
    assert_eq!((shown.as_str(), spans.len()), ("plain", 1), "no tab, nothing moves");

    let (shown, spans) = expand_tabs("a\tbc", vec![Span::new(0, 1), Span::new(2, 4)]);
    assert_eq!(shown, "a   bc", "the tab fills to column 4");
    assert_eq!(spans.iter().map(|s| (s.start, s.end)).collect::<Vec<_>>(), [(0, 1), (4, 6)], "bc stays on bc");

    let (shown, spans) = expand_tabs("\tx", vec![Span::new(0, 1)]);
    assert_eq!(shown, "    x");
    assert_eq!(spans.iter().map(|s| (s.start, s.end)).collect::<Vec<_>>(), [(0, 4)], "a span over the tab covers its spaces");

    let (_, spans) = expand_tabs("a\tb", vec![Span::new(1, 1), Span::new(0, 9)]);
    assert!(spans.is_empty(), "an empty span and one past the line are dropped");
}

#[test]
fn editor_doc_a_rows_name_carries_the_trimmed_line_cut_to_a_cap() {
    assert_eq!(name_code("  let x = 1;  "), "let x = 1;");
    assert_eq!(name_code(""), "");
    assert_eq!(name_code("   \t"), "");
    let exact = "x".repeat(NAME_MAX);
    assert_eq!(name_code(&exact), exact, "a line at the cap is whole");
    let long = "y".repeat(NAME_MAX + 5);
    assert_eq!(name_code(&long), format!("{}…", "y".repeat(NAME_MAX)));
    let wide = "é".repeat(NAME_MAX + 1);
    assert_eq!(name_code(&wide).chars().count(), NAME_MAX + 1, "cut on a character, not a byte");
}
