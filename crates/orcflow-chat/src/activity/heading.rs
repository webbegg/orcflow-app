//! The heading of a reasoning as it streams. Pure.
//!
//! Ported from opencode-rune's session-view `working/heading.rs` (`reasoning_heading`; MIT,
//! Copyright (c) 2026 Anomaly; see `NOTICE`), which follows Desktop's `reasoningHeading`. The
//! heading is a slice of the reasoning, so the source's cleaning (inline code, links, stray
//! marks inside the words) and its HTML `<h1>` and setext headings are not ported: the models
//! write a bold line or a `#` line.

/// The widest an ATX heading's indent is.
const MAX_INDENT: usize = 3;
/// The most `#`s an ATX heading opens with.
const MAX_LEVEL: usize = 6;
/// What opens and closes a bold-only line.
const BOLD: [&str; 2] = ["**", "__"];
/// What opens a fenced code block.
const FENCES: [&str; 2] = ["```", "~~~"];

/// The newest heading in the reasoning `src`, for a running thought to show beside "Thinking":
/// the last ATX heading (`## Next`) or bold-only line (`**Checking the build**`, `__…__`) of
/// it, as the words between the marks. A bold line still streaming (`**Check`) is no heading
/// yet, so the one before it stays; lines inside a code fence never are. `None` when it has
/// none.
pub fn heading(src: &str) -> Option<&str> {
    let mut found = None;
    let mut fenced = false;
    for line in src.lines() {
        if FENCES.iter().any(|fence| line.trim_start().starts_with(fence)) {
            fenced = !fenced;
            continue;
        }
        if !fenced && let Some(words) = atx(line).or_else(|| bold(line)) {
            found = Some(words);
        }
    }
    found
}

/// The words of an ATX heading line: one to six `#`s after at most three spaces, a space, the
/// words, and optionally closing `#`s.
fn atx(line: &str) -> Option<&str> {
    let indent = line.len() - line.trim_start_matches(' ').len();
    let rest = line.get(indent..).filter(|_| indent <= MAX_INDENT)?;
    let hashes = rest.bytes().take_while(|&b| b == b'#').count();
    let after = rest.get(hashes..).filter(|_| (1..=MAX_LEVEL).contains(&hashes))?;
    if !after.starts_with([' ', '\t']) {
        return None;
    }
    let words = after.trim();
    let closed = words.trim_end_matches('#');
    let words = if closed.len() < words.len() && closed.ends_with([' ', '\t']) { closed.trim_end() } else { words };
    (!words.is_empty()).then_some(words)
}

/// The words of a line that is bold and nothing else: `**words**` or `__words__`, with no mark
/// inside.
fn bold(line: &str) -> Option<&str> {
    let line = line.trim();
    BOLD.iter().find_map(|mark| {
        let words = line.strip_prefix(mark)?.strip_suffix(mark)?.trim();
        (!words.is_empty() && !words.contains(mark)).then_some(words)
    })
}

#[cfg(test)]
mod tests;
