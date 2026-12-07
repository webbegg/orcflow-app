//! Bands: a file's lines in groups of [`BAND_LINES`], the unit the view virtualises by and the
//! unit syntax highlighting is done in, so a 100,000-line file colours only what is on screen.
//!
//! Ported from opencode-rune's `opencode-code-view` (`BAND_LINES`, `HighlightChunk`, MIT, see
//! `NOTICE`): a band is coloured after some of the lines before it, so a string or comment
//! opened just above it keeps its colour, and the result is kept per band by the
//! [`CodeDoc`](super::CodeDoc) until its text changes.

use std::ops::Range;

use rune_kit::syntax::{Highlight, highlight};

use super::text::{Lines, drawn};

/// Lines in a band.
pub const BAND_LINES: usize = 128;
/// The most bytes of the lines before a band that its colouring reads (rune-kit colours at most
/// 128 KiB of a source). A comment opened further above than this draws plain in the band.
pub const CONTEXT_BYTES: usize = 32 * 1024;
/// The most bands a document keeps coloured; past it the cache starts again.
pub const KEPT_BANDS: usize = 64;

/// How many bands `lines` lines make.
pub fn band_count(lines: usize) -> usize {
    lines.div_ceil(BAND_LINES)
}

/// The band line `n` (1-based) is in.
pub fn band_of(n: usize) -> usize {
    n.saturating_sub(1) / BAND_LINES
}

/// The lines (1-based, end excluded) band `band` holds in a file of `lines` lines: none past
/// its end.
pub fn band_lines(band: usize, lines: usize) -> Range<usize> {
    let first = (band * BAND_LINES + 1).min(lines + 1);
    first..((band + 1) * BAND_LINES).min(lines) + 1
}

/// One band's colouring: for each of its lines, the highlights as byte ranges of that line.
#[derive(Debug)]
pub struct Band {
    first: usize,
    lines: Vec<Vec<Highlight>>,
}

impl Band {
    /// Band `band` of `lines`, coloured as `lang`; plain when it has none.
    pub fn new(lang: Option<&str>, lines: &Lines, band: usize) -> Band {
        let range = band_lines(band, lines.len());
        let first = range.start;
        let Some(lang) = lang else { return Band { first, lines: vec![Vec::new(); range.len()] } };
        // The lines before the band, as many as fit the context's bytes.
        let mut from = first;
        let mut context = 0;
        // Each line as a row draws it ([`drawn`]): colour past that is never seen, and a huge line
        // would cost its whole length per band.
        let line = |n: usize| drawn(lines.line(n).unwrap_or("")).0;
        while from > 1 {
            let len = line(from - 1).len() + 1;
            if context + len > CONTEXT_BYTES {
                break;
            }
            context += len;
            from -= 1;
        }
        let mut code = String::with_capacity(context);
        for n in from..first {
            code.push_str(line(n));
            code.push('\n');
        }
        let mut starts = Vec::with_capacity(range.len() + 1);
        for n in range.clone() {
            starts.push(code.len());
            code.push_str(line(n));
            code.push('\n');
        }
        starts.push(code.len());
        let found = highlight(Some(lang), &code);
        Band { first, lines: split(&found, &starts) }
    }

    /// The highlights of line `n` (1-based) as byte ranges of that line: none outside the band.
    pub fn line(&self, n: usize) -> &[Highlight] {
        n.checked_sub(self.first).and_then(|i| self.lines.get(i)).map_or(&[], Vec::as_slice)
    }
}

/// `found` (byte ranges of a text) cut at the lines `starts` gives (each line's start, then the
/// text's end after the last), each line's pieces moved to start at its own 0. Text before the
/// first line (context) has no line to take its ranges; one across a line break is cut at it.
fn split(found: &[Highlight], starts: &[usize]) -> Vec<Vec<Highlight>> {
    let lines = starts.len().saturating_sub(1);
    let mut out = Vec::with_capacity(lines);
    for i in 0..lines {
        let (a, end) = (starts[i], starts[i + 1]);
        // A line's own bytes stop before its newline.
        let b = end.saturating_sub(1).max(a);
        let mut line = Vec::new();
        if a < b {
            let at = found.partition_point(|(r, _)| r.end <= a);
            for (r, paint) in &found[at..] {
                if r.start >= b {
                    break;
                }
                let (s, e) = (r.start.max(a) - a, r.end.min(b) - a);
                if s < e {
                    line.push((s..e, *paint));
                }
            }
        }
        out.push(line);
    }
    out
}

#[cfg(test)]
mod tests;
