//! Window-level keys.
//!
//! [`on_key_capture`] hears every key before the focused control: the leader, and each key after
//! it, are the shortcut's even in a text field (as tmux's prefix is in a shell). [`on_key`] hears
//! what the focused control didn't take: overlays' key bands, then shortcuts (keys pressed in
//! turn included, so Escape or Backspace in the middle of one is the shortcut's), then Escape
//! against the overlay stack.

use rune::{Key, KeyEvent, KeyPlatform, Tx};
use sleipnir_kernel::OverlayEvent;

use super::sequence;
use crate::App;
use crate::kernel::band;
use crate::keymap::{self, Outcome};

/// The leader, and the keys after it while it is held, before anything focused hears them;
/// any other key goes on. Settings › Shortcuts recording takes every key, the leader included.
pub fn on_key_capture(s: &mut App, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if crate::settings::state(s).capture.recording().is_some() {
        return false;
    }
    let held = !s.kernel.slots.untracked(&sequence::HELD).0.is_empty();
    let leader = keymap::leader(s);
    let lead = keymap::chord_of(ev).is_some_and(|c| c.same_keys(&leader, KeyPlatform::current()));
    if !held && !lead {
        return false;
    }
    match sequence::key(s, ev, tx) {
        Outcome::Held => true,
        Outcome::Run(id) => {
            crate::commands::run(s, id, tx);
            true
        }
        Outcome::Pass => false,
    }
}

pub fn on_key(s: &mut App, ev: &KeyEvent, tx: &mut Tx) -> bool {
    // The dispatcher is shared (`Arc`), so cloning it frees `s` for the handlers.
    let overlays = s.kernel.overlay_dispatcher.clone();
    if band::ALL.iter().any(|b| overlays.handle_key_band(*b, s, ev, tx)) {
        if !matches!(ev.key, Key::Modifier { .. }) {
            sequence::end(s);
        }
        return true;
    }
    match sequence::key(s, ev, tx) {
        Outcome::Held => return true,
        Outcome::Run(id) => {
            crate::commands::run(s, id, tx);
            return true;
        }
        Outcome::Pass => {}
    }
    if ev.key == Key::Escape {
        let effects = s.kernel.step_overlay(OverlayEvent::Escape);
        if overlays.apply_effects(&effects, s, tx) || overlays.handle_escape(s, ev, tx) {
            return true;
        }
    }
    false
}
