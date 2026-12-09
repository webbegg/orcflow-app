//! What the view's pointer and keys do to the app's doc: the handlers its rows carry, as plain
//! functions on the doc and the transaction (the view wires them to the app's state).

use rune::{Drag, KeyEvent, Phase, Tx};

use super::{band_key, row_key};
use std::ops::Range;

use crate::doc::band::{band_lines, band_of};
use crate::doc::{CodeDoc, Outcome};

/// The gesture on line `n`'s number: press (Shift extends), drag over the numbers, release, and
/// cancel (Escape, the pointer lost) which puts back what was selected before.
pub fn gutter_drag(doc: &mut CodeDoc, n: u32, d: &Drag, tx: &mut Tx) {
    tx.instant();
    match d.phase {
        Phase::Down => doc.press(n, tx.mods().shift),
        Phase::Move => doc.drag_by(n, d.y),
        Phase::Up if d.cancelled() => doc.cancel(),
        Phase::Up => doc.release(),
    }
}

/// Keeps the cursor line, the view's one Tab stop, on a band on screen (`bands`, the visible
/// band indices Rune reports): scrolled away from it, the cursor moves to a line in sight, so Tab
/// still reaches the view (a row that is not built takes no focus). With two bands or more in
/// sight that is the second's first line, whose top is then inside the view (the band above it
/// ends in sight); with one, its first line, which may sit above the view: Tab then reaches the
/// first line in sight instead ([`line_focus`]), or in a wrapped view scrolls up to it (less than
/// a band). The selected lines stay. Whether the cursor moved (the view then runs
/// again).
pub fn keep_cursor_in(doc: &mut CodeDoc, bands: Range<usize>) -> bool {
    if bands.is_empty() || bands.contains(&band_of(doc.cursor() as usize)) {
        return false;
    }
    let band = if bands.len() > 1 { bands.start + 1 } else { bands.start };
    let first = band_lines(band, doc.line_count()).start;
    let moved = first as u32 != doc.cursor() && first <= doc.line_count();
    if moved {
        doc.set_cursor(first as u32);
    }
    moved
}

/// Line `n`'s row took the focus (`gained`). Reached from the keyboard from outside the list
/// (Tab, Shift+Tab: the line keys move it with the cursor already there) while out of sight, which
/// happens when the reader scrolls within a band after [`keep_cursor_in`] put the cursor on its
/// first line: the cursor moves to the first line in sight and that row takes the focus, so the
/// view stays where the reader left it. Wrapped rows keep the band's line: their heights vary.
pub fn line_focus(doc: &mut CodeDoc, view: &str, n: u32, gained: bool, tx: &mut Tx) {
    if !gained || !tx.focus_visible() || doc.cursor() != n || doc.in_sight(n) {
        return;
    }
    // A view shorter than a line has none wholly in sight: the one partly in sight may be this.
    let Some(first) = doc.first_in_sight().filter(|&first| first != n) else { return };
    doc.set_cursor(first);
    // Rune skips its reveal of the row Tab reached when focus moves on from here
    // (anomalyco/rune#4548), and the row it moves to is in sight.
    tx.focus(row_key(view, first), true);
}

/// A key on line `n`'s row, which has the focus: the doc's line keys. A move brings the new
/// line's row into view (its band first, so it is built) and gives it the focus; Escape clears
/// the selected lines; the primary modifier with C copies them. Whether the key was taken.
pub fn line_key(doc: &mut CodeDoc, view: &str, n: u32, ev: &KeyEvent, tx: &mut Tx) -> bool {
    // The focus is on this row, so it is where the keys start from.
    doc.set_cursor(n);
    match doc.key(ev) {
        None => false,
        Some(Outcome::Moved(to)) => {
            tx.instant();
            tx.scroll_into_view(band_key(view, band_of(to as usize)));
            tx.scroll_into_view(row_key(view, to));
            tx.focus_when_shown(row_key(view, to), false);
            true
        }
        Some(Outcome::Cleared) => {
            tx.instant();
            true
        }
        Some(Outcome::Copy(text)) => {
            tx.copy(text);
            true
        }
    }
}
