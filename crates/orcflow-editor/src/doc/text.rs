//! A file's text as numbered lines: where each starts, how many digits the numbers need, how
//! wide the widest line is in columns, and what a line is called for assistive technology.
//!
//! Ported from opencode-rune's `opencode-code-view` (`SourceLines`, `visual_columns`,
//! `expand_tabs`, MIT, see `NOTICE`), with the text held in one `Rc` so a [`CodeDoc`](super::CodeDoc)
//! clones in constant time, and with the line after a final newline always a line of its own
//! (an empty text is one empty line, as an editor counts).

use std::rc::Rc;

use rune::Span;
use unicode_segmentation::UnicodeSegmentation;

/// The tab stop, in columns: a tab draws as spaces up to the next multiple of it.
pub const TAB: usize = 4;
/// The fewest digits a line number is given room for.
pub const MIN_DIGITS: u32 = 3;
/// The most letters (grapheme clusters: `é`, `👍🏽`) of a line a row's name carries; a longer
/// line is cut and ends in "…".
pub const NAME_MAX: usize = 120;
/// The most bytes of a line a row draws, colours and is measured by: a longer line (a minified
/// file's one line) is cut after a whole letter and drawn ending in "…", so no row shapes, lays
/// out or highlights megabytes. The doc keeps, copies and finds in the whole line.
pub const DRAW_MAX: usize = 8 * 1024;

/// What of `line` a row draws: all of it, or as many whole letters (grapheme clusters, so never
/// an `e` without its accent) as fit [`DRAW_MAX`] bytes; and whether it was cut.
pub fn drawn(line: &str) -> (&str, bool) {
    if line.len() <= DRAW_MAX {
        return (line, false);
    }
    // The letter that crosses DRAW_MAX starts where the cut goes. Only the bytes around it are
    // looked at: a letter is a few bytes, and a cluster longer than this one is cut inside.
    let mut from = DRAW_MAX.saturating_sub(LETTER_MAX);
    while !line.is_char_boundary(from) {
        from -= 1;
    }
    let mut end = from;
    for (at, letter) in line[from..].grapheme_indices(true) {
        if from + at + letter.len() > DRAW_MAX {
            break;
        }
        end = from + at + letter.len();
    }
    (&line[..end], true)
}

/// The bytes before [`DRAW_MAX`] that [`drawn`] reads for the letter it cuts before: more than
/// any letter written in practice (a family emoji is 25).
const LETTER_MAX: usize = 64;

/// A text split into lines, 1-based.
///
/// A line ends at `\n` or `\r\n` (the `\r` is not part of it); the text after the last newline is
/// a line, empty when the text ends with one.
#[derive(Clone, Debug)]
pub struct Lines {
    text: Rc<str>,
    /// Each line's byte range in `text`, without its line ending.
    spans: Rc<[(usize, usize)]>,
    columns: usize,
}

impl Lines {
    pub fn new(text: &str) -> Lines {
        let mut spans = Vec::new();
        let mut columns = 0;
        let mut start = 0;
        let mut push = |start: usize, end: usize| {
            let end = if text[start..end].ends_with('\r') { end - 1 } else { end };
            columns = columns.max(visual_columns(drawn(&text[start..end]).0));
            spans.push((start, end));
        };
        for (i, _) in text.match_indices('\n') {
            push(start, i);
            start = i + 1;
        }
        push(start, text.len());
        Lines { text: Rc::from(text), spans: spans.into(), columns }
    }

    /// How many lines: at least one.
    pub fn len(&self) -> usize {
        self.spans.len()
    }

    /// Never: an empty text is one empty line. For the `len` convention.
    pub fn is_empty(&self) -> bool {
        self.spans.is_empty()
    }

    /// The whole text.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The widest line as drawn ([`drawn`]), in columns, with tabs expanded.
    pub fn columns(&self) -> usize {
        self.columns
    }

    /// Line `n`'s byte range in the text, without its line ending.
    pub fn range(&self, n: usize) -> Option<(usize, usize)> {
        self.spans.get(n.checked_sub(1)?).copied()
    }

    /// Line `n` without its line ending.
    pub fn line(&self, n: usize) -> Option<&str> {
        let (a, b) = self.range(n)?;
        Some(&self.text[a..b])
    }

    /// The line (1-based) byte `byte` of the text is on: a line ending belongs to the line it
    /// ends, and a byte past the end is on the last line. What a find match's start is turned
    /// into to scroll the view to it.
    pub fn line_of(&self, byte: usize) -> u32 {
        let after = self.spans.partition_point(|&(start, _)| start <= byte);
        after.max(1) as u32
    }
}

/// How many digits the numbers of a file of `lines` lines need: its last number's, and at least
/// [`MIN_DIGITS`].
pub fn digits(lines: usize) -> u32 {
    (lines.max(1).ilog10() + 1).max(MIN_DIGITS)
}

/// `line`'s width in columns, a tab counting up to the next [`TAB`] stop.
pub fn visual_columns(line: &str) -> usize {
    line.chars().fold(0, |col, ch| if ch == '\t' { col + TAB - col % TAB } else { col + 1 })
}

/// `line` with each tab drawn as spaces to the next [`TAB`] stop, and `spans` moved to match.
pub fn expand_tabs(line: &str, spans: Vec<Span>) -> (String, Vec<Span>) {
    if !line.contains('\t') {
        return (line.to_owned(), spans);
    }
    let mut out = String::with_capacity(line.len() + TAB * 2);
    let mut map = vec![0usize; line.len() + 1];
    let mut col = 0;
    for (at, ch) in line.char_indices() {
        map[at] = out.len();
        if ch == '\t' {
            let n = TAB - col % TAB;
            out.extend(std::iter::repeat_n(' ', n));
            col += n;
        } else {
            out.push(ch);
            col += 1;
        }
    }
    map[line.len()] = out.len();
    let moved = spans
        .into_iter()
        .filter_map(|mut sp| {
            let (a, b) = (*map.get(sp.start as usize)?, *map.get(sp.end as usize)?);
            (a < b).then(|| {
                sp.start = a as u32;
                sp.end = b as u32;
                sp
            })
        })
        .collect();
    (out, moved)
}

/// The code of a row's name: the line trimmed, and cut to [`NAME_MAX`] letters with a "…".
pub fn name_code(line: &str) -> String {
    let line = line.trim();
    match line.grapheme_indices(true).nth(NAME_MAX) {
        Some((at, _)) => format!("{}…", &line[..at]),
        None => line.to_owned(),
    }
}

#[cfg(test)]
mod tests;
