//! Window-level keys: whatever the focused control didn't take.
//!
//! Order: overlays' key bands, then shortcuts (keys pressed in turn included, so Escape or
//! Backspace in the middle of one is the shortcut's), then Escape against the overlay stack.

use orcflow_kernel::OverlayEvent;
use rune::{Key, KeyEvent, Tx};

use super::sequence;
use crate::App;
use crate::kernel::band;
use crate::keymap::Outcome;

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
