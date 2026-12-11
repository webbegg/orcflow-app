//! What the tool pieces' tests share: stepping a window to rest, Tab, and a pointer over a part.

use rune::{Key, KeyEvent, Mods, Runtime};
use sleipnir_ui::elements::testing::info;

/// Frames of 1/60 s until nothing moves; how many it took.
pub fn settle<S>(rt: &mut Runtime<S>) -> usize {
    (0..600).position(|_| !rt.frame(1.0 / 60.0)).expect("it comes to rest")
}

/// Whether an element keyed `key` is on screen (not leaving).
pub fn has<S>(rt: &Runtime<S>, key: &str) -> bool {
    rt.elements().iter().any(|e| e.key.as_deref() == Some(key) && !e.exiting)
}

/// One press of `key`, then a frame.
pub fn press<S>(rt: &mut Runtime<S>, key: Key) {
    rt.key(KeyEvent { key, mods: Mods::default() });
    rt.frame(0.0);
}

pub fn tab<S>(rt: &mut Runtime<S>) {
    press(rt, Key::Tab);
}

/// The pointer in the middle of the element keyed `key`, and the window at rest: how many
/// frames that took.
pub fn over<S>(rt: &mut Runtime<S>, key: &str) -> usize {
    let r = info(rt, key).rect;
    rt.pointer_move(r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
    settle(rt)
}

/// The pointer far from everything, and the window at rest.
pub fn away<S>(rt: &mut Runtime<S>) {
    rt.pointer_move(470.0, 350.0);
    settle(rt);
}
