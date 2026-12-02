//! Window-level keys: whatever the focused control didn't take.

use std::sync::LazyLock;

use rune::{KeyEvent, Keybind, Tx};

use crate::App;

static TOGGLE_SIDEBAR: LazyLock<Keybind> = LazyLock::new(|| Keybind::new("mod+b"));

pub fn on_key(s: &mut App, ev: &KeyEvent, _tx: &mut Tx) -> bool {
    if TOGGLE_SIDEBAR.matches(ev) {
        super::toggle_sidebar(s);
        return true;
    }
    false
}
