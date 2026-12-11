//! A long output shown as its tail.
//!
//! A console only draws what its reader can see, and the end of a log is what they came for. So
//! [`tail`] keeps the last lines of an output within a line cap and a byte cap, says how many
//! lines it left off ([`Shown::cut`], worded by [`cut_text`]), and breaks any line longer than a
//! cap so a single minified line never reaches the text shaper whole. Pure: no theme, no element.
//!
//! Ported from opencode-rune's session-view `tools/log.rs` (MIT, Copyright (c) 2026 Anomaly; see
//! `NOTICE`), which kept the whole output (to 2 MiB) in a virtual list of 1 KiB chunks and
//! showed the two ends of a larger one. A chat cannot hold that list (the card is stateless over
//! the app's text), so it keeps the end of the log instead.
//!
//! ```
//! use sleipnir_chat::card::log::{Caps, tail_with};
//! let shown = tail_with("a\nb\nc\nd\n", Caps { bytes: 1000, lines: 2, line: 80 });
//! assert_eq!((shown.text.as_ref(), shown.cut), ("c\nd", 2));
//! ```
//!
//! - **Lines**: the last [`Caps::lines`] lines. A line break that ends the output opens no empty
//!   line, as in a `pre`.
//! - **Bytes**: past [`Caps::bytes`] the start moves to the next line start, so the first line
//!   shown is whole. When the only line left is itself over the cap, its end is shown, cut at a
//!   character, and it counts as one line cut.
//! - **Long lines**: a line over [`Caps::line`] bytes gets a break every `line` bytes (at a
//!   character boundary). Text that needs none is borrowed.
//! - **Head**: [`head`] is the same bound for a text whose *start* is what it means, a command: at
//!   most [`Caps::bytes`], its long lines broken, a `…` after what was cut.
//! - Count lines as the text has them: run the output through [`clean`](super::plain::clean)
//!   first, so a carriage return is the line break it stands for.

use std::borrow::Cow;

use sleipnir_i18n::t;

use sleipnir_i18n::one_or_other;

/// How much of an output shows: the caps [`tail_with`] holds it to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Caps {
    /// The most bytes shown.
    pub bytes: usize,
    /// The most lines shown.
    pub lines: usize,
    /// The longest run of bytes without a line break handed on.
    pub line: usize,
}

/// What [`tail`] uses: a console is 240 pt tall, so 200 lines is a long way past what it shows at
/// once, and 32 KiB is a page of dense log. A line past 1 KiB breaks.
pub const CAPS: Caps = Caps { bytes: 32 * 1024, lines: 200, line: 1024 };
/// The least a cap can be: below it a character no longer fits.
const LEAST_LINE: usize = 4;

/// What [`tail_with`] shows of an output and how much it left off.
#[derive(Debug, PartialEq)]
pub struct Shown<'a> {
    /// The tail, with its long lines broken.
    pub text: Cow<'a, str>,
    /// How many lines before it are not shown. A line cut short counts as one.
    pub cut: usize,
}

/// The tail of `text` within [`CAPS`].
pub fn tail(text: &str) -> Shown<'_> {
    tail_with(text, CAPS)
}

/// The tail of `text` within `caps` (see the module).
pub fn tail_with(text: &str, caps: Caps) -> Shown<'_> {
    let text = text.strip_suffix('\n').unwrap_or(text);
    if text.is_empty() {
        return Shown { text: Cow::Borrowed(""), cut: 0 };
    }
    let (lines, bytes, line) = (caps.lines.max(1), caps.bytes.max(1), caps.line.max(LEAST_LINE));
    let mut start = start_of_last(text, lines);
    let mut partial = false;
    if text.len() - start > bytes {
        let mut at = text.ceil_char_boundary(text.len() - bytes);
        if at > 0 && text.as_bytes()[at - 1] != b'\n' {
            // Inside a line: the next line is the first whole one.
            match text[at..].find('\n') {
                Some(n) => at += n + 1,
                None => partial = true,
            }
        }
        start = at;
    }
    let before = text[..start].bytes().filter(|&b| b == b'\n').count();
    Shown { text: break_long_lines(&text[start..], line), cut: before + usize::from(partial) }
}

/// Where the last `lines` lines of `text` start.
fn start_of_last(text: &str, lines: usize) -> usize {
    let mut seen = 1;
    for (i, b) in text.bytes().enumerate().rev() {
        if b == b'\n' {
            if seen == lines {
                return i + 1;
            }
            seen += 1;
        }
    }
    0
}

/// `text` with a line break after every `max` bytes of a line longer than that, at a character.
fn break_long_lines(text: &str, max: usize) -> Cow<'_, str> {
    if !text.split('\n').any(|l| l.len() > max) {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len() + text.len() / max + 1);
    for (i, line) in text.split('\n').enumerate() {
        if i > 0 {
            out.push('\n');
        }
        let mut rest = line;
        while rest.len() > max {
            let at = rest.floor_char_boundary(max);
            out.push_str(&rest[..at]);
            out.push('\n');
            rest = &rest[at..];
        }
        out.push_str(rest);
    }
    Cow::Owned(out)
}

/// The start of `text` within [`CAPS`]: see [`head_with`].
pub fn head(text: &str) -> Cow<'_, str> {
    head_with(text, CAPS)
}

/// The start of `text` within `caps`, for a text whose start is what it means (a command): at
/// most [`Caps::bytes`] of it, cut at a character with a `…` after it when there is more, and
/// any line over [`Caps::line`] bytes broken as [`tail_with`] breaks them. [`Caps::lines`] does
/// not apply: a command's lines are its own. Text that needs none of it is borrowed. The `…`
/// and the breaks come on top of the byte cap.
pub fn head_with(text: &str, caps: Caps) -> Cow<'_, str> {
    let (bytes, line) = (caps.bytes.max(1), caps.line.max(LEAST_LINE));
    if text.len() <= bytes {
        return break_long_lines(text, line);
    }
    let mut cut = break_long_lines(&text[..text.floor_char_boundary(bytes)], line).into_owned();
    cut.push('…');
    Cow::Owned(cut)
}

/// "7 earlier lines not shown" for [`Shown::cut`], or `None` when nothing was cut.
///
/// The plural form is picked by the crate's `one_or_other`: sleipnir-i18n has no plural rules yet.
pub fn cut_text(cut: usize) -> Option<String> {
    (cut > 0).then(|| one_or_other(cut, || t!("chat.card.cut.one", n = cut), || t!("chat.card.cut.other", n = cut)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SMALL: Caps = Caps { bytes: 1000, lines: 3, line: 50 };

    fn lines(n: usize) -> String {
        (1..=n).map(|i| format!("line {i}")).collect::<Vec<_>>().join("\n")
    }

    #[test]
    fn chat_cards_log_a_short_output_is_shown_whole_with_nothing_cut() {
        let shown = tail_with("one\ntwo\nthree", SMALL);
        assert_eq!((shown.text.as_ref(), shown.cut), ("one\ntwo\nthree", 0));
        assert!(matches!(shown.text, Cow::Borrowed(_)), "nothing to change, nothing copied");
    }

    #[test]
    fn chat_cards_log_a_line_break_that_ends_the_output_opens_no_empty_line() {
        assert_eq!(tail_with("one\ntwo\n", SMALL).text, "one\ntwo");
        assert_eq!(tail_with("\n", SMALL), Shown { text: Cow::Borrowed(""), cut: 0 });
        assert_eq!(tail_with("", SMALL), Shown { text: Cow::Borrowed(""), cut: 0 });
        assert_eq!(tail_with("a\n\n", SMALL).text, "a\n", "only one: the blank line before it is a line");
    }

    #[test]
    fn chat_cards_log_a_long_output_shows_its_last_lines_and_counts_the_rest() {
        let text = lines(10);
        let shown = tail_with(&text, SMALL);
        assert_eq!((shown.text.as_ref(), shown.cut), ("line 8\nline 9\nline 10", 7));
        let ended = format!("{text}\n");
        let shown = tail_with(&ended, SMALL);
        assert_eq!((shown.text.as_ref(), shown.cut), ("line 8\nline 9\nline 10", 7), "a final break changes nothing");
        assert_eq!(tail_with(&lines(3), SMALL).cut, 0, "exactly the cap is not cut");
        assert_eq!(tail_with(&lines(4), SMALL).cut, 1);
    }

    #[test]
    fn chat_cards_log_the_byte_cap_cuts_on_a_line_start() {
        // Five lines of nine bytes: 49 bytes with their breaks.
        let text = ["aaaaaaaaa", "bbbbbbbbb", "ccccccccc", "ddddddddd", "eeeeeeeee"].join("\n");
        let caps = Caps { bytes: 25, lines: 100, line: 50 };
        let shown = tail_with(&text, caps);
        assert_eq!((shown.text.as_ref(), shown.cut), ("ddddddddd\neeeeeeeee", 3), "the line the cap cut through is not shown");
        let caps = Caps { bytes: 19, ..caps };
        assert_eq!(tail_with(&text, caps).text, "ddddddddd\neeeeeeeee", "a cap that lands on a line start keeps that line");
        let caps = Caps { bytes: 49, ..caps };
        assert_eq!(tail_with(&text, caps).cut, 0, "the whole thing fits");
    }

    #[test]
    fn chat_cards_log_one_huge_line_shows_its_end_and_counts_as_cut() {
        let text = "x".repeat(10_000);
        let caps = Caps { bytes: 100, lines: 10, line: 1024 };
        let shown = tail_with(&text, caps);
        assert_eq!((shown.text.len(), shown.cut), (100, 1));
        assert!(shown.text.bytes().all(|b| b == b'x'));
    }

    #[test]
    fn chat_cards_log_a_cut_never_lands_inside_a_character() {
        let text = "é".repeat(500);
        for bytes in [1, 2, 3, 7, 100, 101] {
            let shown = tail_with(&text, Caps { bytes, lines: 10, line: 1024 });
            assert!(shown.text.len() <= bytes, "{bytes}: {}", shown.text.len());
            assert!(shown.text.chars().all(|c| c == 'é'), "{bytes}: whole characters");
        }
        let text = format!("{}\n{}", "日".repeat(50), "本".repeat(50));
        let shown = tail_with(&text, Caps { bytes: 160, lines: 10, line: 1024 });
        assert_eq!(shown.text, "本".repeat(50), "the line the cap cut through goes");
        assert_eq!(shown.cut, 1);
    }

    #[test]
    fn chat_cards_log_a_long_line_is_broken_so_no_shaper_gets_it_whole() {
        let caps = Caps { bytes: 100_000, lines: 100, line: 40 };
        let text = format!("short\n{}\nend", "a".repeat(100));
        let shown = tail_with(&text, caps);
        assert!(shown.text.split('\n').all(|l| l.len() <= 40), "{:?}", shown.text);
        assert_eq!(shown.text.replace('\n', ""), text.replace('\n', ""), "only breaks were added");
        assert_eq!(shown.text.split('\n').count(), 3 + 2, "the long line made three pieces");
        assert_eq!(shown.cut, 0, "the breaks are not lines cut");
        assert!(matches!(tail_with("short\nend", caps).text, Cow::Borrowed(_)));
    }

    #[test]
    fn chat_cards_log_breaking_a_long_line_keeps_characters_whole() {
        let caps = Caps { bytes: 100_000, lines: 100, line: 10 };
        let text = "日本語".repeat(20);
        let shown = tail_with(&text, caps);
        assert!(shown.text.split('\n').all(|l| l.len() <= 10 && !l.is_empty()));
        assert_eq!(shown.text.replace('\n', ""), text);
    }

    #[test]
    fn chat_cards_log_the_default_caps_hold_a_big_output_to_a_small_tail() {
        let text = (0..50_000).map(|i| format!("row {i} {}", "x".repeat(40))).collect::<Vec<_>>().join("\n");
        let shown = tail(&text);
        assert!(shown.text.len() <= CAPS.bytes + shown.text.len() / CAPS.line + 1);
        assert!(shown.text.lines().count() <= CAPS.lines);
        assert_eq!(shown.cut + shown.text.lines().count(), 50_000, "every line is shown or counted");
        assert!(shown.text.ends_with(&format!("row 49999 {}", "x".repeat(40))));
    }

    #[test]
    fn chat_cards_log_a_head_is_a_short_text_as_it_is_and_a_long_one_cut_with_an_ellipsis() {
        let caps = Caps { bytes: 20, lines: 3, line: 8 };
        assert!(matches!(head_with("ls -la", caps), Cow::Borrowed("ls -la")), "nothing to change, nothing copied");
        let text = "x".repeat(100);
        let cut = head_with(&text, Caps { line: 1000, ..caps });
        assert_eq!(cut, format!("{}…", "x".repeat(20)), "the start is what a command means");
        let text = "é".repeat(50);
        let utf8 = head_with(&text, Caps { line: 1000, ..caps });
        assert_eq!(utf8, format!("{}…", "é".repeat(10)), "a cut never lands inside a character");
    }

    #[test]
    fn chat_cards_log_a_head_breaks_its_long_lines() {
        let caps = Caps { bytes: 1000, lines: 3, line: 8 };
        let text = format!("short\n{}", "a".repeat(20));
        let shown = head_with(&text, caps);
        assert!(shown.split('\n').all(|l| l.len() <= 8), "{shown:?}");
        assert_eq!(shown.replace('\n', ""), format!("short{}", "a".repeat(20)));
    }

    #[test]
    fn chat_cards_log_the_default_head_holds_a_huge_command_to_a_small_text() {
        let text = "y".repeat(5_000_000);
        let shown = head(&text);
        assert!(shown.len() <= CAPS.bytes + CAPS.bytes / CAPS.line + '…'.len_utf8() + 1, "{}", shown.len());
        assert!(shown.split('\n').all(|l| l.len() <= CAPS.line + '…'.len_utf8()));
        assert!(shown.ends_with('…'));
    }

    #[test]
    fn chat_cards_log_says_how_many_lines_were_cut() {
        assert_eq!(cut_text(0), None);
        assert_eq!(cut_text(1).as_deref(), Some("1 earlier line not shown"));
        assert_eq!(cut_text(7).as_deref(), Some("7 earlier lines not shown"));
    }
}
