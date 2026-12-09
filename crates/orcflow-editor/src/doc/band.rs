//! Bands: a file's lines in groups of [`BAND_LINES`], the unit the view virtualises by and the
//! unit syntax highlighting is done in, so a 100,000-line file colours only what is on screen.
//!
//! Ported from opencode-rune's `opencode-code-view` (`BAND_LINES`, `HighlightChunk`, MIT, see
//! `NOTICE`): a band is coloured after some of the lines before it, so a string or comment
//! opened just above it keeps its colour, and the result is kept per band by the
//! [`CodeDoc`](super::CodeDoc) until its text changes.

use std::ops::Range;
use std::rc::Rc;

use rune_kit::syntax::{Highlight, Highlighter};

use super::text::{Lines, drawn};

/// Lines in a band.
pub const BAND_LINES: usize = 128;
/// The most bytes of the lines before a band that its colouring reads (rune-kit colours at most
/// [`HIGHLIGHT_MAX`] of a source). A comment opened further above than this draws plain in the
/// band.
pub const CONTEXT_BYTES: usize = 32 * 1024;
/// The most bytes of a source rune-kit's `Highlighter` colours (its `MAX_SOURCE`): it colours up
/// to the last line end within them and leaves the rest plain. A band longer than fits beside
/// its context is coloured in parts.
pub const HIGHLIGHT_MAX: usize = 128 * 1024;
/// The most bytes of a band's own lines coloured in one call, so they and their context fit.
const PART_BYTES: usize = HIGHLIGHT_MAX - CONTEXT_BYTES;
/// The most ranges rune-kit's `Highlighter` gives a source (its `MAX_TOKENS`); past them the
/// rest of the source is plain. A part that reaches it is coloured again in halves.
pub const HIGHLIGHT_RANGES: usize = 32 * 1024;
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
    ///
    /// Its lines are coloured in parts that fit rune-kit's `Highlighter` limits, each after the
    /// lines before it (the band's own, for a part after the first): most bands are one part;
    /// one of long lines (up to [`DRAW_MAX`](super::text::DRAW_MAX) each) is several, so it is
    /// coloured to its last line. As across bands, a comment or string opened more than [`CONTEXT_BYTES`]
    /// before a part draws plain in it.
    pub fn new(lang: Option<&str>, lines: &Lines, band: usize) -> Band {
        let range = band_lines(band, lines.len());
        let first = range.start;
        let Some(lang) = lang else { return Band { first, lines: vec![Vec::new(); range.len()] } };
        let mut coloured = Vec::with_capacity(range.len());
        let mut at = first;
        while at < range.end {
            // At least one line: drawn, a line is far shorter than a part.
            let mut to = at + 1;
            let mut bytes = line(lines, at).len() + 1;
            while to < range.end && bytes + line(lines, to).len() < PART_BYTES {
                bytes += line(lines, to).len() + 1;
                to += 1;
            }
            coloured.extend(colour(lang, lines, at..to, CONTEXT_BYTES));
            at = to;
        }
        Band { first, lines: coloured }
    }

    /// The highlights of line `n` (1-based) as byte ranges of that line: none outside the band.
    pub fn line(&self, n: usize) -> &[Highlight] {
        n.checked_sub(self.first).and_then(|i| self.lines.get(i)).map_or(&[], Vec::as_slice)
    }
}

/// Line `n` as a row draws it ([`drawn`]): colour past that is never seen, and a huge line would
/// cost its whole length per band.
fn line(lines: &Lines, n: usize) -> &str {
    drawn(lines.line(n).unwrap_or("")).0
}

/// The highlights of `range` of `lines` (1-based), one list per line, coloured after as many of
/// the lines before as fit `context` bytes.
///
/// Code dense enough to reach [`HIGHLIGHT_RANGES`] (a minified file: a range every byte or two)
/// is coloured again in halves, each with half the context, since the context's ranges count
/// too: down to a line after no context, which a drawn line's bytes cannot cap. Each level reads
/// at most the part's own bytes and the context, which halves, so a band costs a few times its
/// bytes at worst.
fn colour(lang: &str, lines: &Lines, range: Range<usize>, context: usize) -> Vec<Vec<Highlight>> {
    let (found, starts) = colour_once(lang, lines, range.clone(), context);
    if found.len() >= HIGHLIGHT_RANGES && (range.len() > 1 || context > 0) {
        let context = context / 2;
        if range.len() == 1 {
            return colour(lang, lines, range, context);
        }
        let half = range.start + range.len() / 2;
        let mut out = colour(lang, lines, range.start..half, context);
        out.extend(colour(lang, lines, half..range.end, context));
        return out;
    }
    split(&found, &starts)
}

/// One `highlight` call for `range` after up to `budget` bytes of the lines before it: the
/// highlights, and where each line of the range starts in the code coloured (then where it ends).
fn colour_once(lang: &str, lines: &Lines, range: Range<usize>, budget: usize) -> (Rc<[Highlight]>, Vec<usize>) {
    let first = range.start;
    let mut from = first;
    let mut context = 0;
    while from > 1 {
        let len = line(lines, from - 1).len() + 1;
        if context + len > budget {
            break;
        }
        context += len;
        from -= 1;
    }
    let mut code = String::with_capacity(context);
    for n in from..first {
        code.push_str(line(lines, n));
        code.push('\n');
    }
    let mut starts = Vec::with_capacity(range.len() + 1);
    for n in range {
        starts.push(code.len());
        code.push_str(line(lines, n));
        code.push('\n');
    }
    starts.push(code.len());
    (Highlighter::builtin().highlight(Some(lang), &code), starts)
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
