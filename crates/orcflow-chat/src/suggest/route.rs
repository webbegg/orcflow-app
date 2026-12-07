//! The keys that steer an open list, and how the highlight moves.
//!
//! Ported from opencode-rune's `features/composer-input/src/suggestions/machine.rs`
//! (`key_down`'s rules; MIT, see `NOTICE`) as behaviour only: the app holds which list is open
//! and the highlight (D22), so this is two pure functions. While a list is open the app's
//! `Composer::on_key` hands each key to [`route`]; a [`Nav`] is the list's to take (return `true`
//! from the handler), and `None` goes on to the text.
//!
//! | key | does |
//! | --- | --- |
//! | Up, Down (Ctrl-P, Ctrl-N) | [`Nav::Move`] one row, looping at the ends ([`step`]) |
//! | Enter, Tab | [`Nav::Pick`] the highlighted row |
//! | Escape | [`Nav::Close`] the list |
//!
//! Only the bare key counts: Shift+Enter breaks the line, Shift+Up extends the selection and
//! Cmd+Up goes to the start, so with any modifier they go to the text. Ctrl-N and Ctrl-P are the
//! combobox's (rune-kit's) alternates for the arrows. While an input method composes no key
//! routes: its Up and Down choose among its candidates, its Enter commits.

use rune::{Key, KeyEvent, Mods};

/// What an open list does with a key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nav {
    /// Move the highlight by this many rows: -1 up, 1 down.
    Move(isize),
    /// Pick the highlighted row.
    Pick,
    /// Close the list.
    Close,
}

/// Whether `ev` is Ctrl and the letter `c`, with no other modifier, however the platform
/// reports a Ctrl letter (as text, or as a command key where Ctrl is the shortcut modifier).
fn ctrl_letter(ev: &KeyEvent, c: char) -> bool {
    let Mods { shift, alt, ctrl, logo, .. } = ev.mods;
    let letter = match &ev.key {
        Key::Text(t) => t.chars().eq(std::iter::once(c)) || t.chars().eq(std::iter::once(c.to_ascii_uppercase())),
        Key::Command(k) => k.eq_ignore_ascii_case(&c),
        _ => false,
    };
    ctrl && !(shift || alt || logo) && letter
}

/// What the open list does with `ev`, or none when the key goes on to the text. `composing`:
/// an input method is composing in the field (`TextEdit::is_composing`), whose keys are its own.
pub fn route(ev: &KeyEvent, composing: bool) -> Option<Nav> {
    if composing {
        return None;
    }
    if ctrl_letter(ev, 'n') {
        return Some(Nav::Move(1));
    }
    if ctrl_letter(ev, 'p') {
        return Some(Nav::Move(-1));
    }
    if ev.mods != Mods::default() {
        return None;
    }
    match ev.key {
        Key::Up => Some(Nav::Move(-1)),
        Key::Down => Some(Nav::Move(1)),
        Key::Enter | Key::Tab => Some(Nav::Pick),
        Key::Escape => Some(Nav::Close),
        _ => None,
    }
}

/// The row the highlight lands on after moving `delta` rows from `active` in a list of `len`
/// rows, looping past either end. With no highlight yet, down lands on the first row and up on
/// the last. An empty list has none; a highlight past the end counts as none.
pub fn step(active: Option<usize>, len: usize, delta: isize) -> Option<usize> {
    if len == 0 {
        return None;
    }
    match active.filter(|&at| at < len) {
        Some(at) => {
            let to = (at as i128 + delta as i128).rem_euclid(len as i128);
            usize::try_from(to).ok()
        }
        None if delta >= 0 => Some(0),
        None => Some(len - 1),
    }
}

#[cfg(test)]
mod tests;
