//! Keys pressed in turn ("Ctrl+K Ctrl+S"): the keys so far, and a card where
//! `settings.key_hints` puts it (the bottom-trailing corner by default) with the keys so far and each key that goes on, with the command it runs or "…" when more
//! keys follow. [`crate::keymap::step`] decides; this keeps its state and draws it.

use orcflow_kernel::Slot;
use orcflow_settings::KeyHints;
use orcflow_ui::palette::{Elevate as _, pal};
use orcflow_ui::style::UI;
use orcflow_ui::widgets::keycaps;
use rune::{Chord, Cx, El, KeyEvent, Tx, col, el, row, text};

use crate::App;
use crate::keymap::{self, Outcome};

pub const ID: &str = "key-sequence";
/// From the window's edges, as the toasts sit.
const INSET: f32 = 20.0;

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
    let held = &s.kernel.slots.get(&HELD).0;
    if held.is_empty() {
        return Vec::new();
    }
    let p = pal(crate::settings::dark(s, cx));
    let next = keymap::continuations(held, &keymap::bound(s));
    let mut keys = col().key("key-sequence-keys").gap(6.0);
    let mut names = col().key("key-sequence-names").gap(6.0).grow(1.0).shrink().min_w(0.0);
    for (n, (chord, title)) in next.into_iter().enumerate() {
        keys = keys.child(row().key(format!("key-sequence-key-{n}")).h(16.0).center_y().child(keycaps(p, &chord.keycaps_on(rune::KeyPlatform::current()))));
        let (name, ink) = title.map_or_else(|| ("…".to_owned(), p.muted), |t| (t, p.text));
        names = names.child(text(name).key(format!("key-sequence-name-{n}")).font(UI).color(ink).truncate());
    }
    let platform = rune::KeyPlatform::current();
    let so_far = held.iter().fold(row().key("key-sequence-held").gap(6.0), |r, c| r.child(keycaps(p, &c.keycaps_on(platform))));
    let card = col()
        .key("key-sequence-card")
        .role("status")
        .min_w(240.0)
        .max_w(420.0)
        .padding(12.0)
        .gap(10.0)
        .radius(10.0)
        .fill(p.bg_base)
        .elevate(p.overlay)
        .child(so_far)
        .child(row().gap(16.0).child(keys).child(names));
    let layer = col().key(ID).absolute(0.0, 0.0).w_full().h_full().padding(INSET).inert();
    let layer = match s.settings.key_hints {
        KeyHints::TopLeft | KeyHints::TopRight => layer.justify_start(),
        _ => layer.justify_end(),
    };
    let layer = match s.settings.key_hints {
        KeyHints::BottomLeft | KeyHints::TopLeft => layer.items_start(),
        KeyHints::BottomCenter => layer.items_center(),
        KeyHints::BottomRight | KeyHints::TopRight => layer.items_end(),
    };
    // A press anywhere ends the keys so far: whatever it focuses or closes, the next key is its
    // own. (The layer is inert so the card takes no clicks; the watcher only observes them.)
    let watch = el().key("key-sequence-watch").absolute(0.0, 0.0).size(0.0, 0.0).on_any_press(|s: &mut App, _, _, tx: &mut Tx| {
        tx.instant();
        end(s);
    });
    vec![layer.child(card), watch]
}
