//! Keys pressed in turn ("Ctrl+K Ctrl+S"): the keys so far, and a card where
//! `settings.key_hints` puts it (the bottom-trailing corner by default) with the keys so far and
//! each key that goes on, with the command it runs or "…" when more keys follow: the library's
//! [`KeySequenceHint`]. [`crate::keymap::step`] decides; this keeps its state and places it.

use rune::{Chord, Cx, El, KeyEvent, Tx, el};
use sleipnir_kernel::Slot;
use sleipnir_ui::foundations::Theme;
use sleipnir_ui::navigation::key_hint::KeySequenceHint;
use sleipnir_ui::palette::pal;

use crate::App;
use crate::keymap::{self, Outcome};

pub const ID: &str = "key-sequence";

/// The keys of a shortcut pressed so far, each as the chord it matched.
#[derive(Default)]
pub struct Held(pub Vec<Chord>);

pub static HELD: Slot<Held> = Slot::new();

/// `ev` against the shortcuts; changes the keys so far only when they change, so a key that
/// passes doesn't redraw.
pub fn key(s: &mut App, ev: &KeyEvent, tx: &mut Tx) -> Outcome {
    let mut held = s.kernel.slots.untracked(&HELD).0.clone();
    let outcome = keymap::step(&mut held, &keymap::bound(s), ev, tx);
    if s.kernel.slots.untracked(&HELD).0 != held {
        tx.instant();
        s.kernel.slots.get_mut(&HELD).0 = held;
    }
    outcome
}

/// Forgets the keys so far: something else took a key.
pub fn end(s: &mut App) {
    if !s.kernel.slots.untracked(&HELD).0.is_empty() {
        s.kernel.slots.get_mut(&HELD).0.clear();
    }
}

pub fn render(s: &App, cx: &mut Cx<App>) -> Vec<El> {
    if s.kernel.slots.get(&HELD).0.is_empty() {
        return Vec::new();
    }
    // A press anywhere ends the keys so far: whatever it focuses or closes, the next key is its
    // own. (The card takes no clicks; the watcher only observes them.)
    let watch = el().key("key-sequence-watch").absolute(0.0, 0.0).size(0.0, 0.0).on_any_press(|s: &mut App, _, _, tx: &mut Tx| {
        tx.instant();
        end(s);
    });
    // Toasts in its corner draw it in their stack, so neither covers the other.
    if super::toast::shares_corner_with_hint(s) {
        return vec![watch];
    }
    let Some(card) = card(s, Theme::of(pal(crate::settings::dark(s, cx)), cx)) else { return vec![watch] };
    let layer = super::floating_layer(ID, s.settings.key_hints, s.zoom()).inert();
    vec![layer.child(card), watch]
}

/// The card listing the keys held and each key that goes on; none while no keys are held.
pub fn card(s: &App, t: Theme) -> Option<El> {
    let held = &s.kernel.slots.get(&HELD).0;
    let platform = rune::KeyPlatform::current();
    let next = keymap::continuations(held, &keymap::bound(s));
    KeySequenceHint::new(ID)
        .held(held.iter().map(|c| c.keycaps_on(platform)))
        .next(next.into_iter().map(|(chord, title)| (chord.keycaps_on(platform), title)))
        .build(t)
}
