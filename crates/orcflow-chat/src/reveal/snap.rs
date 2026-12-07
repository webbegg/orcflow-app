//! snap: where a growing text may be cut to be drawn.
//!
//! Ported from opencode-rune's session-view `line_reveal.rs` (`snap_stream_slice`,
//! `is_bare_block_prefix`; MIT, Copyright (c) 2026 Anomaly; see `NOTICE`), as a pure function.
//! What it changed: a text that opens with a bare marker shows nothing instead of the marker, a
//! fence open in the text makes its code literal (a `- ` in code is code), a cut leaves no
//! trailing blank lines, and the word step does not pull back a word that is already whole.
//!
//! [`snap()`]`(text, n)` is the length to show of `text` when the drip has let `n` bytes through:
//!
//! - on a char boundary at or before `n`;
//! - at the start of the word `n` is in (when that is within [`WORD_MAX`] bytes: a longer word
//!   is cut where it is), unless `n` is the end of the text;
//! - never after a bare block marker: a last line that is only `1. `, `- `, `* `, `> `,
//!   `### ` (or the same without its space, or a rule `---`) or a fence line (a fence with no
//!   words after it, `` ``` `` or `~~~`, opening or closing) is cut away with the line break
//!   before it, so a new block does not mount empty;
//! - never in a half table row: a last `| ...` line that has not ended is cut away, and so is a
//!   header whose rule line has not come yet (a table is shown when its header and rule are
//!   whole). Lines of [`ROW_MAX`] bytes or more are not held.
//!
//! Inside an open fence only the closing fence waits: code is code. Inline markup left open at
//! the cut is not this function's: [`Reply::streaming`](crate::message::Reply::streaming) draws it.

/// A word shorter than this is never cut in the middle: the cut goes back to its start.
const WORD_MAX: usize = 16;
/// A table row is held back only while it is shorter than this: a line this long is prose that
/// happens to start with a pipe, or a row that will not finish soon.
const ROW_MAX: usize = 280;
/// The most digits a list number has.
const NUMBER_MAX: usize = 4;
/// The most a stray run of backticks or tildes can be before it is a fence.
const FENCE_MIN: usize = 3;

/// How much of `text` shows when `n` bytes of it have been let through (see the module docs).
pub fn snap(text: &str, n: usize) -> usize {
    let mut n = n.min(text.len());
    while !text.is_char_boundary(n) {
        n -= 1;
    }
    if n < text.len() {
        n = word_start(text, n);
    }
    // A last line that has not ended: a table row waits for its end.
    let line = text[..n].rfind('\n').map_or(0, |i| i + 1);
    let last = text[line..n].trim_start();
    if last.starts_with('|') && n - line < ROW_MAX && !fenced(&text[..line]) {
        n = trimmed(text, line);
    }
    loop {
        let head = text[..n].trim_end();
        if head.is_empty() {
            return 0;
        }
        let line = head.rfind('\n').map_or(0, |i| i + 1);
        let last = head[line..].trim_start();
        let cut = if fenced(&head[..line]) { is_fence(last) } else { is_bare_block_prefix(last) || lone_header(head, line, last) };
        if !cut {
            return n;
        }
        n = trimmed(text, line);
    }
}

/// `text` before `end`, without the line breaks and spaces that end it.
fn trimmed(text: &str, end: usize) -> usize {
    text[..end].trim_end().len()
}

/// The start of the word `n` is in, when `n` is inside a short one.
fn word_start(text: &str, n: usize) -> usize {
    let bytes = text.as_bytes();
    if is_break(bytes[n]) {
        return n;
    }
    let mut w = n;
    for _ in 0..WORD_MAX {
        if w == 0 || is_break(bytes[w - 1]) {
            break;
        }
        w -= 1;
    }
    if w > 0 && text.is_char_boundary(w) && n - w < WORD_MAX { w } else { n }
}

/// A byte a word ends or starts at.
fn is_break(b: u8) -> bool {
    b == b' ' || b"\n\t.,!?;:)]".contains(&b)
}

/// Whether `before` leaves a code fence open: an odd number of fence lines.
fn fenced(before: &str) -> bool {
    before.lines().filter(|line| is_fence(line.trim_start())).count() % 2 == 1
}

/// A fence line: ``` or ~~~ (three or more), alone or with an info string (not a word of prose).
fn is_fence(line: &str) -> bool {
    let run = |c: char| line.chars().take_while(|&x| x == c).count();
    (run('`') >= FENCE_MIN || run('~') >= FENCE_MIN) && !line.contains(' ')
}

/// A header row of a table whose rule line has not arrived: the last line is a `|` row and the
/// line before it is not one.
fn lone_header(head: &str, line: usize, last: &str) -> bool {
    if !last.starts_with('|') || last.len() >= ROW_MAX {
        return false;
    }
    let before = head[..line.saturating_sub(1)].trim_end();
    let prev = before.rsplit('\n').next().unwrap_or("").trim_start();
    line == 0 || !prev.starts_with('|')
}

/// A line that is only the start of a block: a marker with nothing after it.
fn is_bare_block_prefix(line: &str) -> bool {
    if line.is_empty() || is_fence(line) {
        return true;
    }
    if line.bytes().all(|b| b == b'#') {
        return true;
    }
    if matches!(line, "-" | "*" | "+" | ">" | "|" | "---" | "***" | "___") {
        return true;
    }
    // One or two backticks or tildes: a fence still arriving.
    if line.len() < FENCE_MIN && (line.bytes().all(|b| b == b'`') || line.bytes().all(|b| b == b'~')) {
        return true;
    }
    let stem = line.strip_suffix(['.', ')']).unwrap_or(line);
    if !stem.is_empty() && stem.len() <= NUMBER_MAX && stem.bytes().all(|b| b.is_ascii_digit()) {
        return true;
    }
    // A table's rule line, or a row of nothing but separators.
    line.starts_with('|') && line.bytes().all(|b| matches!(b, b'|' | b'-' | b':' | b' '))
}

#[cfg(test)]
mod tests;
