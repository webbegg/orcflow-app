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

#[test]
fn chat_reveal_snap_cuts_before_a_bare_marker_after_a_crlf_line_break() {
    assert_eq!(cut("- a\r\n- ", 99), "- a", "the cut is before the break, never inside \\r\\n");
    assert_eq!(cut("- a\r\n-", 99), "- a");
    assert_eq!(cut("Intro\r\n\r\n1. ", 99), "Intro");
    let text = "- a\r\n- b\r\n- ";
    for n in 0..=text.len() + 1 {
        let at = snap(text, n);
        assert!(!text[..at].ends_with('\r') || at == text.len(), "{n}: {at} is inside a \\r\\n");
    }
    assert_eq!(cut("```\r\ncode\r\n```\r\n- ", 99), "```\r\ncode", "a fence line ends with \\r\\n too: its closer is held with the marker");
    assert_eq!(cut("```\r\n- code\r\n- ", 99), "```\r\n- code\r\n- ");
}

#[test]
fn chat_reveal_snap_is_linear_in_a_long_run_of_bare_marker_lines() {
    let prose = "A line of prose that goes on for a good while, as a reply does.\n".repeat(16_000);
    assert!(prose.len() >= 1_000_000, "{}", prose.len());
    let text = format!("{prose}{}", "-\n".repeat(10_000));
    let started = std::time::Instant::now();
    let at = snap(&text, text.len());
    let took = started.elapsed();
    assert_eq!(at, prose.trim_end().len(), "every bare marker line is held back");
    assert!(took < std::time::Duration::from_millis(200), "{took:?} for 10,000 held lines in 1 MB: not linear");
    // The same inside code is code: nothing is held, and it is as fast.
    let code = format!("```\n{prose}{}", "-\n".repeat(10_000));
    let started = std::time::Instant::now();
    assert_eq!(snap(&code, code.len()), code.len());
    assert!(started.elapsed() < std::time::Duration::from_millis(200), "{:?}", started.elapsed());
}

#[test]
fn chat_reveal_snap_counts_a_fence_whose_info_string_has_a_space() {
    for open in ["``` rust", "```rust title=x", "~~~ python"] {
        let waiting = format!("Text\n\n{open}");
        assert_eq!(cut(&waiting, 99), "Text", "{open:?} waits for its first line of code");
        let inside = format!("Text\n\n{open}\n- code\n1. ");
        assert_eq!(cut(&inside, 99), inside, "{open:?}: a marker inside is code");
    }
}

#[test]
fn chat_reveal_snap_still_holds_a_bare_marker_after_a_closed_fence_with_a_spaced_info_string() {
    let text = "``` rust\nlet x = 1;\n```\n- ";
    assert_eq!(cut(text, 99), "``` rust\nlet x = 1;", "the closing line waits with it");
    let text = "```rust title=x\nlet x = 1;\n```\n\n1. ";
    assert_eq!(cut(text, 99), "```rust title=x\nlet x = 1;");
}

#[test]
fn chat_reveal_snap_reads_a_fence_opened_in_a_list_item_or_a_quote() {
    for text in ["1. ```bash\n   echo -\n   ```\n- ", "- ```sh\n  ls\n  ```\n- ", "> ```py\n> x\n> ```\n- "] {
        let shown = cut(text, 99);
        assert!(shown.len() < text.len() && !shown.ends_with("- "), "{text:?}: the closer closes, so the bare marker after it is held: {shown:?}");
    }
    let open = "1. ```bash\n- ";
    assert_eq!(cut(open, 99), open, "inside the item's fence a `- ` is code");
}

#[test]
fn chat_reveal_snap_keeps_a_shorter_run_inside_a_longer_fence_as_code() {
    let inside = "````md\n```\n- ";
    assert_eq!(cut(inside, 99), inside, "a 3-backtick line in a 4-backtick fence is content");
    let shorter = "````\ncode\n```";
    assert_eq!(cut(shorter, 99), shorter, "and does not close it");
    let closed = "````md\n```\ncode\n```\n````\n- ";
    assert_eq!(cut(closed, 99), "````md\n```\ncode\n```", "the 4-run closes it (and waits), then a bare marker waits");
    assert_eq!(cut("````md\n```\ncode\n```\n````\nafter", 99), "````md\n```\ncode\n```\n````\nafter");
    assert_eq!(cut("````\ncode\n````", 99), "````\ncode", "the closing line waits for its end");
    assert_eq!(cut("```\ncode\n`````\n- ", 99), "```\ncode", "a longer run closes");
}

#[test]
fn chat_reveal_snap_keeps_a_run_of_the_other_character_inside_a_fence_as_code() {
    let text = "```\n~~~\n- ";
    assert_eq!(cut(text, 99), text, "a tilde line does not close a backtick fence");
    let text = "~~~\n```\n- ";
    assert_eq!(cut(text, 99), text, "a backtick line does not close a tilde fence");
    assert_eq!(cut("~~~\ncode\n~~~\n- ", 99), "~~~\ncode");
}

#[test]
fn chat_reveal_snap_closes_a_fence_only_with_spaces_after_it() {
    let text = "```\ncode\n``` more\n- ";
    assert_eq!(cut(text, 99), text, "a closing run with words after it is code");
    let text = "```\ncode\n```   \n- ";
    assert_eq!(cut(text, 99), "```\ncode", "spaces after it are fine");
}

#[test]
fn chat_reveal_snap_reads_a_fence_with_up_to_three_spaces_of_indent() {
    let text = "   ```\ncode\n- ";
    assert_eq!(cut(text, 99), text, "three spaces open a fence");
    assert_eq!(cut("```\ncode\n   ```\n- ", 99), "```\ncode", "and close one");
    assert_eq!(cut("    ```\ncode\n- ", 99), "    ```\ncode", "four spaces are an indented code block, not a fence");
}

#[test]
fn chat_reveal_snap_does_not_open_a_backtick_fence_with_a_backtick_in_its_info() {
    let text = "```code``` and then\n- ";
    assert_eq!(cut(text, 99), "```code``` and then", "inline code is not a fence");
    let text = "~~~a`b\n- ";
    assert_eq!(cut(text, 99), text, "a tilde fence may have backticks in its info");
}
