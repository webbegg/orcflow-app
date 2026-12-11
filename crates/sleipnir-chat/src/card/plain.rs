//! A tool's text as the chat shows it: no ANSI escapes, `\n` line ends, one line where a title
//! needs one. Pure functions, no theme.
//!
//! Ported from opencode-rune's session-view `tools/plain.rs` (MIT, Copyright (c) 2026 Anomaly; see
//! `NOTICE`): [`strip_ansi`] follows the `ansi-regex` pattern Desktop's `stripAnsi` is, [`clean`]
//! and [`one_line`] as they were (the tool rows use it too). Cut: the URL scanner and linked text (the console draws plain
//! text), and `one_line_owned`.
//!
//! ```
//! use sleipnir_chat::card::plain::{clean, one_line, strip_ansi};
//! assert_eq!(strip_ansi("\u{1b}[32mok\u{1b}[0m"), "ok");
//! assert_eq!(clean("50%\r100%\r\n"), "50%\n100%\n");
//! assert_eq!(one_line("cargo   test\n -q"), "cargo test -q");
//! ```
//!
//! Where this differs from the source, on purpose, because output arrives in chunks:
//!
//! - An OSC (`ESC ]`) whose terminator (BEL, `ESC \`, 0x9c) has not arrived yet hides its payload
//!   to the end of its line, or to the next escape, and the text after it stays. The source kept
//!   the payload up to a character that looked like a final byte.
//! - A sequence the text ends in the middle of (`ESC`, `ESC [`, `ESC [ 38 ; 5`) is dropped whole,
//!   so a half-streamed colour never shows as a stray bracket. A lone `ESC` that no sequence
//!   follows is dropped too, rather than drawn.

use std::borrow::Cow;

/// The escape introducers: `ESC` and the 8-bit CSI.
const ESC: char = '\u{1b}';
const CSI8: char = '\u{9b}';
/// What ends an OSC: BEL, the 8-bit ST, or `ESC \`.
const BEL: char = '\u{7}';
const ST8: char = '\u{9c}';
/// The longest run of digits `ansi-regex` reads as one parameter.
const PARAM_DIGITS: usize = 4;

/// `text` without ANSI escapes, as Desktop's `stripAnsi` (ansi-regex 6.3) removes them: an OSC
/// sequence through its BEL, `ESC \` or 0x9c terminator, and CSI and related escapes. Borrowed
/// when there is nothing to strip. See the module for how it treats a sequence the text cuts off.
pub fn strip_ansi(text: &str) -> Cow<'_, str> {
    if !text.contains([ESC, CSI8]) {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find([ESC, CSI8]) {
        out.push_str(&rest[..at]);
        let tail = &rest[at..];
        // An introducer that starts no sequence is dropped on its own.
        let n = escape_len(tail).unwrap_or_else(|| tail.chars().next().map_or(1, char::len_utf8));
        rest = &tail[n..];
    }
    out.push_str(rest);
    Cow::Owned(out)
}

/// The byte length of the escape `s` (which starts with an introducer) opens, if it opens one.
fn escape_len(s: &str) -> Option<usize> {
    if let Some(payload) = s.strip_prefix("\u{1b}]") {
        return Some(ESC.len_utf8() + 1 + osc_payload_len(payload));
    }
    let lead = s.chars().next()?.len_utf8();
    let b = &s.as_bytes()[lead..];
    let mut i = b.iter().take_while(|c| b"[]()#;?".contains(c)).count();
    let start = i;
    // Parameters: up to four digits, then `;` or `:` and up to four digits, repeated.
    let digits = |from: usize| b[from..].iter().take(PARAM_DIGITS).take_while(|c| c.is_ascii_digit()).count();
    let n = digits(i);
    if n > 0 {
        i += n;
        while i < b.len() && (b[i] == b';' || b[i] == b':') {
            i += 1;
            i += digits(i);
        }
    }
    let fin = |c: u8| {
        c.is_ascii_digit() || matches!(c, b'A'..=b'P' | b'R'..=b'T' | b'Z' | b'c' | b'f'..=b'n' | b'q'..=b'u' | b'y' | b'=' | b'>' | b'<' | b'~')
    };
    if b.get(i).is_some_and(|&c| fin(c)) {
        return Some(lead + i + 1);
    }
    // The pattern backtracks: a parameter's last digit can be the final byte.
    if i > start && b[i - 1].is_ascii_digit() {
        return Some(lead + i);
    }
    // The text ends inside the sequence: it is still arriving.
    (i == b.len()).then_some(lead + i)
}

/// The bytes of an OSC's payload and terminator, `payload` being what follows `ESC ]`: through
/// the terminator when there is one; else up to the next escape or the end of the line.
fn osc_payload_len(payload: &str) -> usize {
    let Some(i) = payload.find([BEL, ESC, ST8, '\n']) else { return payload.len() };
    let ends = &payload[i..];
    match ends.chars().next() {
        Some(BEL) => i + BEL.len_utf8(),
        Some(ST8) => i + ST8.len_utf8(),
        Some(ESC) if ends.starts_with("\u{1b}\\") => i + ESC.len_utf8() + 1,
        _ => i,
    }
}

/// A shell's output as the chat shows it: no ANSI escapes, `\n` line ends. Borrowed when there is
/// nothing to change.
pub fn clean(out: &str) -> Cow<'_, str> {
    let stripped = strip_ansi(out);
    if !stripped.contains('\r') {
        return stripped;
    }
    Cow::Owned(stripped.replace("\r\n", "\n").replace('\r', "\n"))
}

/// The most characters a one-line subject, argument, command name or error gist keeps
/// ([`one_line_max`], [`ellipsize`]): far past what a row shows before it fades, and a bound on
/// what reaches the text shaper from an app's unbounded string.
pub const LINE_MAX: usize = 512;

/// [`one_line`] cut to `max` characters (at least one), the cut marked by a trailing `…` that
/// counts in them. It reads no further than it needs: a megabyte of text costs `max` characters
/// of work. The text a row is named by is cut the same way.
pub fn one_line_max(s: &str, max: usize) -> String {
    let max = max.max(1);
    let mut out = String::new();
    let mut chars = 0;
    // One character past `max` tells the text goes on.
    'words: for word in s.split_whitespace() {
        let sep = (!out.is_empty()).then_some(' ');
        for c in sep.into_iter().chain(word.chars()) {
            if chars > max {
                break 'words;
            }
            out.push(c);
            chars += 1;
        }
    }
    if chars > max {
        out.truncate(out.char_indices().nth(max - 1).map_or(out.len(), |(at, _)| at));
        out.truncate(out.trim_end().len());
        out.push('…');
    }
    out
}

/// `s` cut to `max` characters (at least one) at a character boundary, the cut marked by a
/// trailing `…` that counts in them. Borrowed when it fits.
pub fn ellipsize(s: &str, max: usize) -> Cow<'_, str> {
    let max = max.max(1);
    if s.char_indices().nth(max).is_none() {
        return Cow::Borrowed(s);
    }
    let at = s.char_indices().nth(max - 1).map_or(s.len(), |(at, _)| at);
    Cow::Owned(format!("{}…", s[..at].trim_end()))
}

/// `s` on one line, its runs of whitespace one space each: a one-line title or subject must not
/// hold a hard line break, which a truncating text keeps.
pub fn one_line(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for word in s.split_whitespace() {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(word);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chat_cards_plain_text_without_escapes_is_borrowed_as_it_is() {
        for text in ["", "plain", "two\nlines", "é日本 ✓"] {
            assert!(matches!(strip_ansi(text), Cow::Borrowed(t) if t == text), "{text:?}");
            assert!(matches!(clean(text), Cow::Borrowed(t) if t == text), "{text:?}");
        }
    }

    #[test]
    fn chat_cards_plain_strips_colours_and_cursor_moves() {
        let cases = [
            ("\u{1b}[31mred\u{1b}[0m", "red"),
            ("\u{1b}[1;32m   Compiling\u{1b}[0m sleipnir-chat", "   Compiling sleipnir-chat"),
            ("\u{1b}[38;5;208morange\u{1b}[m", "orange"),
            ("\u{1b}[38;2;1;2;3mtrue colour\u{1b}[39m", "true colour"),
            ("a\u{1b}[2K\u{1b}[1Gb", "ab"),
            ("\u{1b}[?25lhidden cursor\u{1b}[?25h", "hidden cursor"),
            ("\u{9b}31m8-bit\u{9b}0m", "8-bit"),
            ("\u{1b}[31mé日本\u{1b}[0m", "é日本"),
        ];
        for (raw, want) in cases {
            assert_eq!(strip_ansi(raw), want, "{raw:?}");
        }
    }

    #[test]
    fn chat_cards_plain_strips_a_terminated_os_command() {
        let cases = [
            ("\u{1b}]0;window title\u{7}after", "after"),
            ("\u{1b}]8;;https://example.com\u{1b}\\a link\u{1b}]8;;\u{1b}\\!", "a link!"),
            ("\u{1b}]2;title\u{9c}after", "after"),
        ];
        for (raw, want) in cases {
            assert_eq!(strip_ansi(raw), want, "{raw:?}");
        }
    }

    #[test]
    fn chat_cards_plain_an_unterminated_os_command_hides_its_payload_and_keeps_the_text_after() {
        let cases = [
            // Still streaming: the terminator has not arrived.
            ("before \u{1b}]0;window ti", "before "),
            // Its payload ends with its line.
            ("\u{1b}]0;title\nnext line", "\nnext line"),
            // Another escape begins before a terminator.
            ("\u{1b}]0;t\u{1b}[31mred", "red"),
        ];
        for (raw, want) in cases {
            assert_eq!(strip_ansi(raw), want, "{raw:?}");
        }
    }

    #[test]
    fn chat_cards_plain_an_unterminated_sequence_at_the_end_is_dropped() {
        let cases = [("done\u{1b}[3", "done"), ("done\u{1b}[", "done"), ("done\u{1b}[38;5", "done"), ("done\u{1b}", "done"), ("done\u{9b}", "done")];
        for (raw, want) in cases {
            assert_eq!(strip_ansi(raw), want, "{raw:?}");
        }
    }

    #[test]
    fn chat_cards_plain_clean_turns_carriage_returns_into_line_breaks() {
        assert_eq!(clean("a\r\nb\r\n"), "a\nb\n");
        assert_eq!(clean("50%\r100%"), "50%\n100%");
        assert_eq!(clean("\r\r\n"), "\n\n");
        assert_eq!(clean("\u{1b}[32mok\u{1b}[0m\r\nnext"), "ok\nnext");
    }

    #[test]
    fn chat_cards_plain_one_line_collapses_whitespace_runs() {
        assert_eq!(one_line("  cargo   test\n\t-q  "), "cargo test -q");
        assert_eq!(one_line("a\r\nb"), "a b");
        assert_eq!(one_line("   \n "), "");
        assert_eq!(one_line("single"), "single");
        assert_eq!(one_line("日本\u{3000}語"), "日本 語", "an ideographic space is whitespace");
    }

    #[test]
    fn chat_cards_plain_one_line_joins_the_trimmed_lines_with_a_space() {
        assert_eq!(one_line("ls -la"), "ls -la");
        assert_eq!(one_line("  ls -la  "), "ls -la");
        assert_eq!(one_line("cargo test\n  --lib\n\n  -q"), "cargo test --lib -q");
        assert_eq!(one_line("a\r\nb"), "a b");
        assert_eq!(one_line("\n \n"), "");
        assert_eq!(one_line(""), "");
        assert_eq!(one_line("echo  two  spaces"), "echo two spaces", "runs of spaces inside a line are one space too");
    }

    #[test]
    fn chat_cards_plain_one_line_max_is_one_line_until_the_cap() {
        assert_eq!(one_line_max("cargo   test\n -q", 100), "cargo test -q");
        assert_eq!(one_line_max("abcde", 5), "abcde", "exactly the cap fits");
        assert_eq!(one_line_max("abcdef", 5), "abcd…", "past it the cap holds, the ellipsis counted");
        assert_eq!(one_line_max("ab cd ef", 5), "ab c…");
        assert_eq!(one_line_max("ab cd ef", 4), "ab…", "no space is left before the ellipsis");
        assert_eq!(one_line_max("   ", 5), "");
        assert_eq!(one_line_max("abc", 0), "…", "a cap of nothing is clamped to one");
    }

    #[test]
    fn chat_cards_plain_one_line_max_cuts_on_a_character_and_stops_reading_at_the_cap() {
        let long = format!("{}\n{}", "日".repeat(3_000_000), "x");
        let line = one_line_max(&long, 10);
        assert_eq!(line.chars().count(), 10);
        assert_eq!(line, format!("{}…", "日".repeat(9)));
        let words = (0..1_000_000).map(|i| i.to_string()).collect::<Vec<_>>().join(" ");
        assert!(one_line_max(&words, 40).chars().count() <= 40);
    }

    #[test]
    fn chat_cards_plain_ellipsize_keeps_what_fits_and_cuts_the_rest_on_a_character() {
        assert!(matches!(ellipsize("short", 10), Cow::Borrowed("short")), "nothing to cut, nothing copied");
        assert_eq!(ellipsize("short", 5), "short");
        assert_eq!(ellipsize("shorter", 5), "shor…");
        assert_eq!(ellipsize("日本語です", 3), "日本…");
        assert_eq!(ellipsize("abc  def", 5), "abc…", "a space before the cut goes too");
        assert_eq!(ellipsize("", 3), "");
    }
}
