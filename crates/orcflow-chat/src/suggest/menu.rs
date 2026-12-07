//! Menu: what an app keeps for its suggestion list between frames, and the keys that steer it.
//!
//! The list is open while the text has a trigger at the caret ([`Trigger::of`]) and Escape has
//! not closed it; the app filters its own items for that trigger and hands them in. `Menu`
//! holds the rest: the highlighted row and whether the list was closed by hand. A keystroke
//! that changes the text opens a closed list again and moves the highlight back to the first
//! row, as opencode's composer does. Only keys reopen it: a paste, an undo or an input method's
//! commit changes the text without one, so a list closed by hand stays closed until the next
//! keystroke.
//!
//! ```ignore
//! fn keys(s: &mut App, ev: &KeyEvent, _: &mut Tx) -> bool {
//!     let kept = s.items_for(s.menu.open(&s.draft));   // the app's own filter
//!     s.menu.key(ev, &mut s.draft, &kept)
//! }
//! ```
//!
//! Plain data, no view: [`Suggestions`](super::Suggestions) draws the list from
//! [`open`](Menu::open) and [`active`](Menu::active).

use rune::{Key, KeyEvent, TextEdit};

use super::{Item, Nav, Trigger, apply_edit, route, step};

/// The app's suggestion state: `Menu::default()` for a list that opens on the first trigger.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Menu {
    active: usize,
    closed: bool,
}

impl Menu {
    /// The trigger the list is open for: the one at `edit`'s caret, unless Escape closed it.
    pub fn open(&self, edit: &TextEdit) -> Option<Trigger> {
        if self.closed { None } else { Trigger::of(edit) }
    }

    /// The highlighted row of a list of `len`: the highlight held to the rows there are, or
    /// none for an empty list.
    pub fn active(&self, len: usize) -> Option<usize> {
        len.checked_sub(1).map(|last| self.active.min(last))
    }

    /// Highlights row `at` (the pointer is over it).
    pub fn set_active(&mut self, at: usize) {
        self.active = at;
    }

    /// Closes the list until the text changes (a press outside it).
    pub fn close(&mut self) {
        self.closed = true;
    }

    /// Back to the start: no highlight kept, the list free to open (after a send).
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Writes `kept[i]` for the item `id` into `edit` at the open trigger, as a press on its row
    /// does. Nothing when the list is not open or holds no such item.
    pub fn pick(&mut self, edit: &mut TextEdit, kept: &[Item], id: &str) {
        let Some(trigger) = self.open(edit) else { return };
        if let Some(item) = kept.iter().find(|item| item.id == id) {
            apply_edit(edit, &trigger, item);
            self.active = 0;
        }
    }

    /// The field's key `ev` while `kept` are the open list's rows (empty when none is open):
    /// the arrows move the highlight (looping), Enter and Tab write the highlighted row into
    /// `edit`, Escape closes the list. Returns whether it took the key; a key it leaves goes to
    /// the field (and Enter, with no row to pick, submits).
    pub fn key(&mut self, ev: &KeyEvent, edit: &mut TextEdit, kept: &[Item]) -> bool {
        let Some(trigger) = self.open(edit) else {
            if edits(ev) {
                self.reset();
            }
            return false;
        };
        match route(ev, edit.is_composing()) {
            Some(Nav::Move(delta)) => {
                self.active = step(self.active(kept.len()), kept.len(), delta).unwrap_or(0);
                !kept.is_empty()
            }
            Some(Nav::Pick) => match self.active(kept.len()) {
                Some(at) => {
                    apply_edit(edit, &trigger, &kept[at]);
                    self.active = 0;
                    true
                }
                None => false,
            },
            Some(Nav::Close) => {
                self.closed = true;
                true
            }
            None => {
                if edits(ev) {
                    self.active = 0;
                }
                false
            }
        }
    }
}

/// Whether `ev` changes the text (typing or deleting): a shortcut on a letter (Control,
/// Command or the logo key held) does not; Shift and Option (which types a character on a Mac)
/// do.
fn edits(ev: &KeyEvent) -> bool {
    let shortcut = ev.mods.ctrl || ev.mods.cmd || ev.mods.logo;
    !shortcut && matches!(ev.key, Key::Text(_) | Key::Backspace | Key::Delete)
}

#[cfg(test)]
mod tests;
