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
//! - never inside a `\r\n` line break;
//! - never after a bare block marker: a last line that is only `1. `, `- `, `* `, `> `,
//!   `### ` (or the same without its space, or a rule `---`) or a fence line (opening or
//!   closing, see below) is cut away with the line break before it, so a new block does not
//!   mount empty;
//! - never in a half table row: a last `| ...` line that has not ended is cut away, and so is a
//!   header whose rule line has not come yet (a table is shown when its header and rule are
//!   whole). Lines of [`ROW_MAX`] bytes or more are not held.
//!
//! Fences follow CommonMark as far as their parity goes. An opener is up to 3 spaces of indent,
//! then 3 or more backticks or tildes, then any info string (for backticks, one with no backtick
//! in it); a closer is the same character, at least as long as the opener, with only spaces
//! after it. Inside a fence only the closing line waits: code is code, and a shorter run, a run
//! of the other character or a closer with words after it is part of it. Inline markup left open
//! at the cut is not this function's: [`Reply::streaming`](crate::message::Reply::streaming)
//! draws it.
//!
//! The cost is linear in the text: one pass finds where fences open and close, and the cut steps
//! back over held lines without looking at the text before them again.

/// A word shorter than this is never cut in the middle: the cut goes back to its start.
const WORD_MAX: usize = 16;
/// A table row is held back only while it is shorter than this: a line this long is prose that
/// happens to start with a pipe, or a row that will not finish soon.
const ROW_MAX: usize = 280;
/// The most digits a list number has.
const NUMBER_MAX: usize = 4;
/// The most a stray run of backticks or tildes can be before it is a fence.
const FENCE_MIN: usize = 3;
/// The most spaces a fence line is indented by: one more is an indented code block.
const INDENT_MAX: usize = 3;

/// How much of `text` shows when `n` bytes of it have been let through (see the module docs).
pub fn snap(text: &str, n: usize) -> usize {
    let mut n = n.min(text.len());
    while !text.is_char_boundary(n) {
        n -= 1;
    }
    if text.as_bytes()[..n].ends_with(b"\r") && text.as_bytes().get(n) == Some(&b'\n') {
        n -= 1;
    }
    if n < text.len() {
        n = word_start(text, n);
    }
    let fences = Fences::scan(&text[..n]);
    // `idx` is the number of line breaks in `text[..seen]`: the index of its last line.
    let (mut idx, mut seen) = (fences.last, n);
    // A last line that has not ended: a table row waits for its end.
    let line = text[..n].rfind('\n').map_or(0, |i| i + 1);
    let last = text[line..n].trim_start();
    if last.starts_with('|') && n - line < ROW_MAX && fences.before(idx).is_none() {
        n = trimmed(text, line);
    }
    loop {
        let head = text[..n].trim_end();
        if head.is_empty() {
            return 0;
        }
        idx -= text.as_bytes()[head.len()..seen].iter().filter(|&&b| b == b'\n').count();
        seen = head.len();
        let line = head.rfind('\n').map_or(0, |i| i + 1);
        let (raw, last) = (&head[line..], head[line..].trim_start());
        let open = fences.before(idx);
        let cut = match open {
            Some(_) => edge(open, raw) == Edge::Close,
            None => matches!(edge(None, raw), Edge::Open(_)) || is_bare_block_prefix(last) || lone_header(head, line, last),
        };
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

/// An open code fence: what closes it is the same `mark`, `len` times or more.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Fence {
    mark: u8,
    len: usize,
}

/// What a line does to the fence state.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Edge {
    Open(Fence),
    Close,
    /// Not a fence line here: text, or code when a fence is open.
    Content,
}

/// `line` past the container markers it starts with: quote markers (`>`) and list markers
/// (`-`, `*`, `+`, `1.`, `1)`), each after at most [`INDENT_MAX`] spaces and followed by a
/// space, so a fence opened in a list item or a quote (`1. ```bash`) is seen as one.
fn in_container(mut line: &str) -> &str {
    loop {
        let indent = line.bytes().take_while(|&b| b == b' ').count();
        if indent > INDENT_MAX {
            return line;
        }
        let rest = &line[indent..];
        let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
        let marker = match rest.as_bytes().first() {
            Some(b'>') => 1,
            Some(b'-' | b'*' | b'+') => 1,
            _ if (1..=ORDINAL_MAX).contains(&digits) && matches!(rest.as_bytes().get(digits), Some(b'.' | b')')) => digits + 1,
            _ => return line,
        };
        let after = &rest[marker..];
        match after.strip_prefix(' ') {
            Some(inner) => line = inner,
            None if rest.starts_with('>') => line = after,
            None => return line,
        }
    }
}

/// The most digits a list item's number has (CommonMark's limit).
const ORDINAL_MAX: usize = 9;

/// What `line` is when `open` is the fence open before it (see the module docs).
fn edge(open: Option<Fence>, line: &str) -> Edge {
    let line = line.strip_suffix('\r').unwrap_or(line);
    let line = in_container(line);
    let indent = line.bytes().take_while(|&b| b == b' ').count();
    let rest = &line[indent..];
    let Some(&mark) = rest.as_bytes().first() else { return Edge::Content };
    if indent > INDENT_MAX || !matches!(mark, b'`' | b'~') {
        return Edge::Content;
    }
    let len = rest.bytes().take_while(|&b| b == mark).count();
    if len < FENCE_MIN {
        return Edge::Content;
    }
    let info = &rest[len..];
    match open {
        None if mark == b'`' && info.contains('`') => Edge::Content,
        None => Edge::Open(Fence { mark, len }),
        Some(f) if f.mark == mark && len >= f.len && info.trim_matches([' ', '\t']).is_empty() => Edge::Close,
        Some(_) => Edge::Content,
    }
}

/// Where the fences of a text open and close, found in one pass.
struct Fences {
    /// `(line, open)`: from `line` on, until the next entry, `open` is the fence open before it.
    /// Nothing open before the first entry.
    changes: Vec<(usize, Option<Fence>)>,
    /// The index of the text's last line.
    last: usize,
}

impl Fences {
    fn scan(text: &str) -> Self {
        let (mut changes, mut open, mut last) = (Vec::new(), None, 0);
        for (i, line) in text.split('\n').enumerate() {
            last = i;
            let next = match edge(open, line) {
                Edge::Open(fence) => Some(fence),
                Edge::Close => None,
                Edge::Content => open,
            };
            if next != open {
                changes.push((i + 1, next));
                open = next;
            }
        }
        Self { changes, last }
    }

    /// The fence open before line `idx`.
    fn before(&self, idx: usize) -> Option<Fence> {
        let at = self.changes.partition_point(|&(from, _)| from <= idx);
        at.checked_sub(1).and_then(|i| self.changes.get(i)).and_then(|&(_, open)| open)
    }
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
    if line.is_empty() {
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
