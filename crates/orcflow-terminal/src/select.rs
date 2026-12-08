//! The text selection: a range of cells in the whole text, scrollback included.
//!
//! A [`Selection`] holds [`Pos`]s, which count lines from the oldest row of the history, so it
//! stays on the same text while the view scrolls and while output pushes lines into the history.
//! It knows which columns of a visible row it washes ([`Selection::span`]); the text itself is
//! the engine's ([`crate::Terminal::text_between`]), which joins rows, leaves a wrapped line in
//! one piece and drops the blanks that trail a line.

use crate::snapshot::{CellWidth, Pos, Row};

/// Where a line is cut into words, as Alacritty's default: these characters, and blanks.
const SEPARATORS: &str = ",│`|:\"' ()[]{}<>\t";

/// The column that stands for "to the end of the line".
pub const LINE_END: u16 = u16::MAX;

/// A range of cells, which grows as the pointer drags.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Selection {
    start: Pos,
    end: Pos,
    /// What the press selected: the cell, a word or a line. A drag grows the selection from it.
    anchor: (Pos, Pos),
}

impl Selection {
    /// A selection of what the press at `from` selected: the cells `from..=to` (one cell for a
    /// plain press, a word or a line for a double or triple one).
    pub fn new(from: Pos, to: Pos) -> Selection {
        let (start, end) = if from <= to { (from, to) } else { (to, from) };
        Selection { start, end, anchor: (start, end) }
    }

    pub fn start(&self) -> Pos {
        self.start
    }

    pub fn end(&self) -> Pos {
        self.end
    }

    /// Grows (or shrinks back) to reach `at`, keeping what the press selected.
    pub fn extend_to(&mut self, at: Pos) {
        let (a, b) = self.anchor;
        (self.start, self.end) = if at < a {
            (at, b)
        } else if at > b {
            (a, at)
        } else {
            (a, b)
        };
    }

    /// The columns `start..end` of visible row `row`, which is line `line`, that the selection
    /// covers; none when it does not reach the row. A wide character is covered whole.
    pub fn span(&self, line: usize, row: &Row) -> Option<(u16, u16)> {
        if line < self.start.line || line > self.end.line || row.cells.is_empty() {
            return None;
        }
        let last = row.cells.len() - 1;
        let from = if line == self.start.line { usize::from(self.start.col).min(last) } else { 0 };
        let to = if line == self.end.line { usize::from(self.end.col).min(last) } else { last };
        let from = if row.cells[from].width == CellWidth::WideSpacer { from.saturating_sub(1) } else { from };
        let to = if row.cells[to].width == CellWidth::WideLead { (to + 1).min(last) } else { to };
        Some((from as u16, to as u16 + 1))
    }
}

/// The columns `first..=last` of the word at `col` in `row`: the run of word characters, or of
/// separators, that holds it.
pub fn word_at(row: &Row, col: u16) -> (u16, u16) {
    let cells = &row.cells;
    if cells.is_empty() {
        return (0, 0);
    }
    let last = cells.len() - 1;
    let mut at = usize::from(col).min(last);
    if cells[at].width == CellWidth::WideSpacer {
        at = at.saturating_sub(1);
    }
    // A wide character's spacer is the lead's.
    let class = |i: usize| {
        let i = if cells[i].width == CellWidth::WideSpacer { i.saturating_sub(1) } else { i };
        SEPARATORS.contains(cells[i].ch) || cells[i].ch == '\0'
    };
    let want = class(at);
    let (mut first, mut end) = (at, at);
    while first > 0 && class(first - 1) == want {
        first -= 1;
    }
    while end < last && class(end + 1) == want {
        end += 1;
    }
    (first as u16, end as u16)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::snapshot::Cell;

    fn row(text: &str) -> Row {
        let mut cells = Vec::new();
        for ch in text.chars() {
            let wide = ch == '漢';
            cells.push(Cell { ch, width: if wide { CellWidth::WideLead } else { CellWidth::Normal }, ..Cell::default() });
            if wide {
                cells.push(Cell { width: CellWidth::WideSpacer, ..Cell::default() });
            }
        }
        Row { cells, wrapped: false }
    }

    fn at(line: usize, col: u16) -> Pos {
        Pos { line, col }
    }

    #[test]
    fn terminal_selection_spans_cover_the_rows_between_in_full() {
        let r = row("0123456789");
        let mut s = Selection::new(at(3, 4), at(3, 4));
        assert_eq!(s.span(3, &r), Some((4, 5)));
        s.extend_to(at(5, 2));
        assert_eq!(s.span(2, &r), None, "above it");
        assert_eq!(s.span(3, &r), Some((4, 10)), "from the start to the line's end");
        assert_eq!(s.span(4, &r), Some((0, 10)), "a row in between is whole");
        assert_eq!(s.span(5, &r), Some((0, 3)), "to the end, included");
        assert_eq!(s.span(6, &r), None, "below it");
        s.extend_to(at(1, 0));
        assert_eq!((s.start(), s.end()), (at(1, 0), at(3, 4)), "dragging back past the start keeps the press's cell");
        s.extend_to(at(3, 4));
        assert_eq!((s.start(), s.end()), (at(3, 4), at(3, 4)), "and back onto it shrinks to it");
    }

    #[test]
    fn terminal_selection_a_wide_character_is_covered_whole() {
        let r = row("a漢b");
        for col in [1, 2] {
            assert_eq!(Selection::new(at(0, col), at(0, col)).span(0, &r), Some((1, 3)), "column {col}");
        }
    }

    #[test]
    fn terminal_selection_words_split_at_separators_and_blanks() {
        let r = row("git commit -m \"fix: it\"");
        assert_eq!(word_at(&r, 0), (0, 2));
        assert_eq!(word_at(&r, 5), (4, 9));
        assert_eq!(word_at(&r, 3), (3, 3), "a blank is its own run");
        assert_eq!(word_at(&r, 11), (11, 12), "a dash is part of a word");
        assert_eq!(word_at(&r, 200), (22, 22), "past the end clamps to the last cell");
        assert_eq!(word_at(&row("a漢b"), 2), (0, 3), "a spacer is its lead's");
    }
}
