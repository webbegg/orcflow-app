//! Window-level keys: whatever the focused control didn't take. Commands' shortcuts first.

use rune::{KeyEvent, Tx};

use crate::App;

pub fn on_key(s: &mut App, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if let Some(cmd) = s.kernel.commands.find_key(s, ev, tx) {
        (cmd.run)(s, tx);
        return true;
    }
    false
}
