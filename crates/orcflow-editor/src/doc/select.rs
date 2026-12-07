//! The selected lines of a [`CodeDoc`]: a press on a line's number selects it, Shift+press
//! extends from the end of the selection it keeps, a drag over the numbers selects the lines it
//! crosses, a release keeps them and a cancel puts back what was selected before the press. A
//! click on the code selects nothing: text selection in code stays the text's own.
//!
//! The gesture is rune-kit's shared `line_selection` machine (Pierre's own, as opencode's view
//! uses it); this module is its use on a doc: clamped to the file's lines, the cursor following
//! the press, and a drag found from the pointer's offset by the rows' laid-out heights.

use rune_kit::line_selection::{Column, LineEvent, Lines as Picked};

use super::CodeDoc;
use crate::look::LINE_H;

/// Selected lines, 1-based, from where the gesture began to where it is: either way round.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LineRange {
    pub start: u32,
    pub end: u32,
}

impl LineRange {
    /// One line.
    pub fn line(n: u32) -> LineRange {
        LineRange { start: n, end: n }
    }

    /// The first and the last line, whichever way it was dragged.
    pub fn ordered(self) -> (u32, u32) {
        (self.start.min(self.end), self.start.max(self.end))
    }

    pub fn contains(self, line: u32) -> bool {
        let (a, b) = self.ordered();
        (a..=b).contains(&line)
    }

    /// How many lines.
    pub fn len(self) -> usize {
        let (a, b) = self.ordered();
        (b - a + 1) as usize
    }

    /// Never: a range holds at least its first line. For the `len` convention.
    pub fn is_empty(self) -> bool {
        false
    }
}

impl From<Picked<u32>> for LineRange {
    fn from(l: Picked<u32>) -> LineRange {
        LineRange { start: l.start, end: l.end }
    }
}

impl From<LineRange> for Picked<u32> {
    fn from(r: LineRange) -> Picked<u32> {
        Picked { start: r.start, end: r.end }
    }
}

/// The line under a pointer `dy` points below the top of line `from`'s row (negative: above it),
/// among `last` lines whose rows stand `height(n)` tall. Clamped to the file; a `dy` that is
/// not a finite number of points stays on line `from`.
pub fn line_at(from: u32, mut dy: f32, last: u32, height: impl Fn(u32) -> f32) -> u32 {
    let mut at = from.clamp(1, last.max(1));
    if !dy.is_finite() {
        return at;
    }
    while dy < 0.0 && at > 1 {
        at -= 1;
        dy += height(at);
    }
    while at < last {
        let h = height(at);
        if dy < h {
            break;
        }
        dy -= h;
        at += 1;
    }
    at
}

impl CodeDoc {
    /// The selected lines, while a press on the numbers is held too.
    pub fn selection(&self) -> Option<LineRange> {
        self.sel.selected().map(LineRange::from)
    }

    /// Selects `selection` (clamped to the file's lines), ending any press.
    pub fn set_selection(&mut self, selection: Option<LineRange>) {
        let last = self.line_count() as u32;
        let to = selection.filter(|_| last > 0).map(|r| LineRange { start: r.start.clamp(1, last), end: r.end.clamp(1, last) });
        self.step(LineEvent::Set(to.map(Picked::from)));
    }

    /// Selects nothing.
    pub fn clear_selection(&mut self) {
        self.set_selection(None);
    }

    /// Whether a press on the numbers is held: moves of the pointer change the selection.
    pub fn tracking(&self) -> bool {
        self.sel.tracking()
    }

    /// The primary button went down on line `line`'s number, with Shift held or not. The line
    /// becomes the cursor's.
    pub fn press(&mut self, line: u32, shift: bool) {
        let Some(at) = self.clamped(line) else { return };
        self.cursor = at;
        self.step(LineEvent::Press { at, column: Column::Numbers, shift });
    }

    /// The held pointer is over line `line`.
    pub fn drag_to(&mut self, line: u32) {
        if let Some(at) = self.clamped(line) {
            self.step(LineEvent::Move { at });
        }
    }

    /// The held pointer is `dy` points below the top of line `from`'s row (a drag's own
    /// coordinates): the line under it, by the rows' laid-out heights (a wrapped line is taller
    /// than the rest, one not laid out yet is a [`LINE_H`]).
    pub fn drag_by(&mut self, from: u32, dy: f32) {
        let heights = self.heights.clone();
        let at = line_at(from, dy, self.line_count() as u32, |n| heights.borrow().get(&n).copied().unwrap_or(LINE_H));
        self.drag_to(at);
    }

    /// The button came up: the lines it crossed stay selected, and a press on the one selected
    /// line, held without moving, clears it.
    pub fn release(&mut self) {
        self.step(LineEvent::Release);
    }

    /// The press ended without a release (Escape, the pointer lost): the selection from before
    /// it is put back.
    pub fn cancel(&mut self) {
        self.step(LineEvent::Cancel);
    }

    /// The selected lines' text, joined by newlines (a CRLF file's too), without a closing one.
    pub fn selected_text(&self) -> Option<String> {
        let (a, b) = self.selection()?.ordered();
        let lines: Vec<&str> = (a..=b).map(|n| self.line(n)).collect::<Option<_>>()?;
        Some(lines.join("\n"))
    }

    /// `line` inside the file, when it has lines.
    fn clamped(&self, line: u32) -> Option<u32> {
        let last = self.line_count() as u32;
        (last > 0).then(|| line.clamp(1, last))
    }

    fn step(&mut self, event: LineEvent<u32>) {
        let _ = self.sel.step(event, |&n| Some(n));
    }
}

#[cfg(test)]
mod tests;
