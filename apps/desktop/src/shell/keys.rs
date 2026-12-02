//! Window-level keys: whatever the focused control didn't take.
//!
//! Order: overlays' key bands, then Escape against the overlay stack, then commands' shortcuts.

use orcflow_kernel::OverlayEvent;
use rune::{Key, KeyEvent, Tx};

use crate::App;
use crate::kernel::band;

pub fn on_key(s: &mut App, ev: &KeyEvent, tx: &mut Tx) -> bool {
    // The dispatcher is shared (`Arc`), so cloning it frees `s` for the handlers.
    let overlays = s.kernel.overlay_dispatcher.clone();
    if band::ALL.iter().any(|b| overlays.handle_key_band(*b, s, ev, tx)) {
        return true;
    }
    if ev.key == Key::Escape {
        let effects = s.kernel.step_overlay(OverlayEvent::Escape);
        if overlays.apply_effects(&effects, s, tx) || overlays.handle_escape(s, ev, tx) {
            return true;
        }
    }
    if let Some(id) = crate::keymap::find(s, ev, tx) {
        crate::commands::run(s, id, tx);
        return true;
    }
    false
}
