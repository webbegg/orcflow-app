//! The line keys of a code view, as pure functions on the doc.
//!
//! On the focused line: Up and Down move the cursor line, Page Up and Page Down move it
//! [`PAGE_LINES`], Home and End go to the first and the last; with Shift the selected lines run
//! from where the move began to where it ends. Escape clears the selected lines, and the primary
//! modifier (`Mods::cmd`: Cmd on macOS, Ctrl elsewhere) with C copies them. Any other key, and
//! any chord with Alt, Ctrl (off the primary one) or the primary modifier but C, is not the
//! view's: the doc says `None` and the key goes on.
//!
//! Ported from opencode-rune's `opencode-code-view` (`CodeDocState::line_key` and
//! `handle_key`, MIT, see `NOTICE`), with Shift extending and Escape and copy kept on the doc
//! rather than a host's key table.

use rune::{Key, KeyEvent};

use super::CodeDoc;
use super::select::LineRange;

/// How many lines Page Up and Page Down move.
pub const PAGE_LINES: u32 = 20;

/// What a key did to the doc, for the view to carry out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The cursor is on this line now: bring it into view and focus its row.
    Moved(u32),
    /// The selected lines were cleared.
    Cleared,
    /// Put this text (the selected lines) on the clipboard.
    Copy(String),
}

/// The line `key` moves the cursor from line `at` to among `last` lines, or `None` when the key
/// moves nothing.
pub fn target(key: &Key, at: u32, last: u32) -> Option<u32> {
    let at = at.clamp(1, last.max(1));
    Some(match key {
        Key::Down => (at + 1).min(last),
        Key::Up => at.saturating_sub(1).max(1),
        Key::Home => 1,
        Key::End => last,
        Key::PageDown => (at + PAGE_LINES).min(last),
        Key::PageUp => at.saturating_sub(PAGE_LINES).max(1),
        _ => return None,
    })
}

impl CodeDoc {
    /// Carries out `ev` on the doc: the cursor moves (the selected lines extend with Shift), the
    /// selection clears or is copied. `None` when the key is not the view's, or the doc holds no
    /// lines or a press on the numbers is held.
    pub fn key(&mut self, ev: &KeyEvent) -> Option<Outcome> {
        let last = self.line_count() as u32;
        if last == 0 || self.tracking() {
            return None;
        }
        let m = ev.mods;
        if ev.is_command('c') {
            if m.alt || m.shift {
                return None;
            }
            return self.selected_text().map(Outcome::Copy);
        }
        if m.cmd || m.ctrl || m.alt || m.logo {
            return None;
        }
        if ev.key == Key::Escape {
            self.selection()?;
            self.clear_selection();
            return Some(Outcome::Cleared);
        }
        let from = self.cursor.clamp(1, last);
        let to = target(&ev.key, from, last)?;
        if m.shift {
            let anchor = self.selection().map_or(from, |s| s.start);
            self.set_selection(Some(LineRange { start: anchor, end: to }));
        }
        self.cursor = to;
        Some(Outcome::Moved(to))
    }

    /// The line the keys move, 1-based: the one row that is the view's Tab stop.
    pub fn cursor(&self) -> u32 {
        self.cursor
    }

    /// Puts the cursor on `line` (clamped to the file).
    pub fn set_cursor(&mut self, line: u32) {
        self.cursor = line.clamp(1, (self.line_count() as u32).max(1));
    }
}

#[cfg(test)]
mod tests;
