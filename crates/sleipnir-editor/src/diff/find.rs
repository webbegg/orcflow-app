//! [`DiffFind`]: find in a diff, as plain data: a [`Find`] over the diff's lines, and where each
//! match is (which file, which line, which bytes of it).
//!
//! ```ignore
//! st.find.set_query(&st.edit.text, &st.diff);                 // the bar's text changed
//! if let Some((file, at)) = st.find.step(true) { st.diff.scroll_to_line(file, at, tx) }
//! DiffViewer::new("review", ..).find(|s: &App| &s.find)      // the matches, washed
//! ```
//!
//! - **What is searched** is what the diff's hunks hold: each file's changed lines and the
//!   unchanged lines around them, file after file, a hunk's lines in their order (a removed line
//!   before the added one that replaces it, as the unified view shows them). An unchanged line is
//!   searched once, though split view shows it on both sides. Lines folded away between hunks
//!   are not (they are not part of the change), nor are they once expanded; a folded file's are.
//! - **Matching** is [`Find`]'s: rune-kit's case and accent folding, at most
//!   [`FIND_MAX`](crate::find::FIND_MAX) matches, the active one steps with wrap and stays near
//!   where it was when the query or the diff changes. A match never spans two lines: a query is
//!   searched up to its first line break.
//! - **Where a match is**: [`step`](DiffFind::step) and [`active_line`](DiffFind::active_line)
//!   name the active match's file and line (its new side, unless it was removed) for
//!   `DiffState::scroll_to_line`, which opens a folded file; [`on_line`](DiffFind::on_line) lists
//!   the matches in one line as the view asks for them, by either side's number.
//!
//! The diff's text is gathered again by every call handed the diff (`set_query`, `set_diff`):
//! as long as the search itself, which reads all of it anyway.

use std::collections::HashMap;
use std::ops::Range;

use rune_kit::diff::{DiffState, LineKind, LineRef, Side};
use rune_kit::search::Fold;

use crate::find::Find;

/// One searched line: where it starts in the joined text, its file and its numbers.
#[derive(Clone, Copy, Debug)]
struct Line {
    start: usize,
    file: usize,
    old: Option<u32>,
    new: Option<u32>,
}

impl Line {
    /// Where the view goes for this line: its new side, unless it was removed.
    fn at(&self) -> Option<LineRef> {
        match (self.new, self.old) {
            (Some(n), _) => Some(LineRef::new(Side::New, n)),
            (None, Some(n)) => Some(LineRef::new(Side::Old, n)),
            (None, None) => None,
        }
    }
}

/// A query, its matches in a diff's lines and the active one.
#[derive(Clone, Debug, Default)]
pub struct DiffFind {
    find: Find,
    /// Every searched line, `\n` after each.
    text: String,
    lines: Vec<Line>,
    /// The line of `(file, side, number)`: an unchanged line under both of its numbers.
    index: HashMap<(usize, Side, u32), usize>,
}

impl DiffFind {
    /// A find with no query that folds as `fold` says.
    pub fn new(fold: Fold) -> Self {
        Self { find: Find::new(fold), ..Self::default() }
    }

    /// A find that folds for the interface language `tag` ([`Find::for_language`]).
    pub fn for_language(tag: &str) -> Self {
        Self::new(Fold::for_language(tag))
    }

    /// The search itself, for the bar: `FindBar::found(diff_find.find())`.
    pub fn find(&self) -> &Find {
        &self.find
    }

    /// The query as last set.
    pub fn query(&self) -> &str {
        self.find.query()
    }

    /// Searches `diff`'s lines for `query` up to its first line break (a match never spans two
    /// lines). The active match stays nearest where it was.
    pub fn set_query(&mut self, query: &str, diff: &DiffState) {
        let line = query.split(['\n', '\r']).next().unwrap_or_default();
        self.gather(diff);
        self.find.set_query(line, &self.text);
    }

    /// The diff changed (other files, a reload): searches it again for the same query.
    pub fn set_diff(&mut self, diff: &DiffState) {
        self.gather(diff);
        self.find.set_text(&self.text);
    }

    /// Moves the active match to the first in file `file` or after it (the last, when none
    /// follows): where to start when the bar opens over the file in sight.
    pub fn near(&mut self, file: usize) {
        let first = self.lines.partition_point(|l| l.file < file);
        let at = self.lines.get(first).map_or(self.text.len(), |l| l.start);
        self.find.near(at);
    }

    /// The next match (`forward`) or the previous one, wrapping at both ends: its file and line,
    /// or none when there are no matches.
    pub fn step(&mut self, forward: bool) -> Option<(usize, LineRef)> {
        self.find.step(forward);
        self.active_line()
    }

    /// The active match's file and line (its new side, unless it was removed): where the view
    /// scrolls to.
    pub fn active_line(&self) -> Option<(usize, LineRef)> {
        let line = self.line_of(self.find.active_range()?.start)?;
        Some((line.file, line.at()?))
    }

    /// The matches in line `at` of file `file`, as byte ranges of the line, the active one
    /// flagged: what the view washes. An unchanged line answers to either side's number.
    pub fn on_line(&self, file: usize, at: LineRef) -> Vec<(Range<usize>, bool)> {
        let Some(&i) = self.index.get(&(file, at.side, at.line)) else { return Vec::new() };
        let start = self.lines[i].start;
        let end = self.lines.get(i + 1).map_or(self.text.len(), |l| l.start) - 1;
        let matches = self.find.matches();
        let active = self.find.active();
        let first = matches.partition_point(|m| m.end <= start);
        matches[first..]
            .iter()
            .enumerate()
            .take_while(|(_, m)| m.start < end)
            .map(|(k, m)| (m.start.max(start) - start..m.end.min(end) - start, active == Some(first + k)))
            .filter(|(r, _)| !r.is_empty())
            .collect()
    }

    /// The line holding byte `at` of the joined text.
    fn line_of(&self, at: usize) -> Option<&Line> {
        let i = self.lines.partition_point(|l| l.start <= at).checked_sub(1)?;
        self.lines.get(i)
    }

    /// Joins every hunk line of `diff`, `\n` after each, and indexes them.
    fn gather(&mut self, diff: &DiffState) {
        self.text.clear();
        self.lines.clear();
        self.index.clear();
        for (file, f) in diff.files().iter().enumerate() {
            for line in f.hunks.iter().flat_map(|h| &h.lines) {
                let i = self.lines.len();
                self.lines.push(Line { start: self.text.len(), file, old: line.old, new: line.new });
                self.text.push_str(&line.text);
                self.text.push('\n');
                let sides = match line.kind {
                    LineKind::Context => [line.old.map(|n| (Side::Old, n)), line.new.map(|n| (Side::New, n))],
                    LineKind::Removed => [line.old.map(|n| (Side::Old, n)), None],
                    LineKind::Added => [line.new.map(|n| (Side::New, n)), None],
                };
                for (side, n) in sides.into_iter().flatten() {
                    self.index.insert((file, side, n), i);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
