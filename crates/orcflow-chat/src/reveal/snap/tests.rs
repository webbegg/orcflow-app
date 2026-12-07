use super::*;

/// The text `snap` leaves of `text` when the drip has let `n` bytes through.
fn cut(text: &str, n: usize) -> &str {
    &text[..snap(text, n)]
}

/// Every cut of `text`, one byte at a time.
fn cuts(text: &str) -> Vec<usize> {
    (0..=text.len() + 2).map(|n| snap(text, n)).collect()
}

#[test]
fn chat_reveal_snap_cuts_at_a_char_boundary_that_never_runs_ahead() {
    for text in ["héllo wörld", "日本語のテキストです。", "ok 😀😀 x 👨‍👩‍👧 end", "naïve café — déjà vu"] {
        for n in 0..=text.len() + 3 {
            let at = snap(text, n);
            assert!(text.is_char_boundary(at), "{text:?} at {n}: {at} is inside a char");
            assert!(at <= n.min(text.len()), "{text:?} at {n}: {at} runs ahead of what arrived");
        }
    }
}

#[test]
fn chat_reveal_snap_gives_all_of_a_whole_document() {
    let text =
        "# Title\n\nSome **bold** words, then a list:\n\n1. one\n2. two\n- a\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\n```rust\nlet x = 1;\n```\nend";
    assert_eq!(snap(text, text.len()), text.len(), "all of it once all of it has come");
    let all = cuts(text);
    assert!(all.iter().enumerate().all(|(n, at)| *at <= n), "{all:?}");
}

#[test]
fn chat_reveal_snap_gives_the_whole_text_when_nothing_dangles() {
    assert_eq!(cut("Hello there.", 99), "Hello there.");
    assert_eq!(cut("Hello there.\n", 99), "Hello there.\n");
    assert_eq!(cut("", 5), "");
}

#[test]
fn chat_reveal_snap_pulls_a_cut_in_a_word_back_to_the_word_start() {
    let text = "hello world again";
    assert_eq!(cut(text, 9), "hello ", "wor|ld goes back to the space");
    assert_eq!(cut(text, 11), "hello world", "a word that is whole stays");
    assert_eq!(cut(text, 5), "hello");
    let long = "a".repeat(40);
    assert_eq!(snap(&long, 20), 20, "a word too long to hold back is cut where it is");
}

#[test]
fn chat_reveal_snap_cuts_at_multi_byte_boundaries() {
    let text = "日本語のテキスト";
    assert_eq!(snap(text, 1), 0);
    assert_eq!(snap(text, 2), 0);
    assert_eq!(snap(text, 4), 3);
    assert_eq!(snap(text, 5), 3);
    let mixed = "café au lait";
    assert_eq!(snap(mixed, 4), 3, "inside `é` is not a boundary: back to its start (a text's first word is not held)");
    assert_eq!(cut("x café au lait", 6), "x ", "a later word goes back to its start");
    assert_eq!(cut(mixed, 5), "café");
}

#[test]
fn chat_reveal_snap_holds_back_a_bare_block_marker() {
    for marker in ["1.", "1. ", "12.", "3)", "-", "- ", "*", "* ", "+", "+ ", ">", "> ", "#", "###", "### ", "###### ", "---", "***", "___"] {
        let text = format!("Intro\n\n{marker}");
        assert_eq!(cut(&text, text.len()), "Intro", "{marker:?} waits for its text");
        let with_text = format!("{text}item");
        assert_eq!(cut(&with_text, with_text.len()), with_text, "{marker:?} shows once something follows it");
    }
}

#[test]
fn chat_reveal_snap_holds_back_a_marker_that_opens_the_text() {
    for marker in ["- ", "1. ", "### ", "> ", "```", "|"] {
        assert_eq!(snap(marker, marker.len()), 0, "{marker:?} alone shows nothing");
    }
}

#[test]
fn chat_reveal_snap_does_not_take_text_for_a_marker() {
    for text in ["Intro\n\n-5 degrees", "Intro\n\n#hashtag", "Intro\n\n1.5 is a number", "Intro\n\n**bold", "Intro\n\n12345"] {
        assert_eq!(cut(text, text.len()), text, "{text:?} is text");
    }
}

#[test]
fn chat_reveal_snap_drops_trailing_blank_lines_that_only_precede_a_marker() {
    assert_eq!(cut("Intro\n\n\n- ", 99), "Intro");
    assert_eq!(cut("Intro\n- one\n- ", 99), "Intro\n- one");
}

#[test]
fn chat_reveal_snap_holds_back_a_fence_line() {
    assert_eq!(cut("Text\n\n```", 99), "Text");
    assert_eq!(cut("Text\n\n```rust", 99), "Text", "the opening fence waits for its first line of code");
    assert_eq!(cut("Text\n\n~~~", 99), "Text");
    let open = "Text\n\n```rust\nfn main() {";
    assert_eq!(cut(open, 99), open, "code inside a fence shows as it comes");
    let closing = "```\ncode\n```";
    assert_eq!(cut(closing, 99), "```\ncode", "the closing fence waits for its line to end");
    assert_eq!(cut("```\ncode\n```\nafter", 99), "```\ncode\n```\nafter");
}

#[test]
fn chat_reveal_snap_leaves_a_marker_inside_a_fence_as_code() {
    let text = "```\n- not a list\n1. nor this\n| nor a table\n";
    assert_eq!(cut(text, 99), text);
    let partial = "```\nlet a = 1;\n- ";
    assert_eq!(cut(partial, 99), partial);
}

#[test]
fn chat_reveal_snap_holds_back_a_half_table_row() {
    let head = "| a | b |\n|---|---|\n";
    assert_eq!(cut(head, 99), "", "a header and its rule are not a table until a row follows");
    let half = format!("{head}| 1 | 2");
    assert_eq!(cut(&half, 99), "", "the first row waits for its end, and the table with it");
    let whole = format!("{head}| 1 | 2 |\n");
    assert_eq!(cut(&whole, 99), whole);
    let rows = format!("{whole}| 3 |");
    assert_eq!(cut(&rows, 99), "| a | b |\n|---|---|\n| 1 | 2 |", "earlier rows stay");
}

#[test]
fn chat_reveal_snap_holds_back_a_header_with_no_rule_yet() {
    assert_eq!(cut("para\n\n| a | b |\n", 99), "para");
    assert_eq!(cut("para\n\n| a | b |", 99), "para");
    assert_eq!(cut("para\n\n| a | b |\n|--", 99), "para");
    assert_eq!(snap("| a | b |\n", 99), 0);
}

#[test]
fn chat_reveal_snap_shows_a_very_long_pipe_line_whole() {
    let long = format!("| {} ", "x".repeat(300));
    assert_eq!(cut(&long, long.len()), long, "too long to be a table row still arriving");
    let after = format!("intro\n{long}");
    assert_eq!(cut(&after, after.len()), after);
}
