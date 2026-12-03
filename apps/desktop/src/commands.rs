//! Every command the user can run: the kernel's, in their order, then plugins', by plugin id.
//! The palette, shortcuts and the Shortcuts page all read this list.

use rune::Tx;

use crate::App;

#[derive(Clone, Debug)]
pub struct Cmd {
    pub id: &'static str,
    pub title: String,
    /// The spec of the shortcut it ships with, before the user's override ("mod+b, leader b");
    /// [`crate::keymap`] reads it.
    pub default: Option<String>,
    /// Kept out of the palette (still has its shortcut).
    pub hidden: bool,
    pub enabled: bool,
    /// The plugin that added it: its id and name. `None` for the app's own.
    pub plugin: Option<(String, String)>,
}

pub fn all(s: &App) -> Vec<Cmd> {
    let kernel = s.kernel.commands.iter().map(|c| Cmd {
        id: c.id,
        title: c.title_for(s).to_owned(),
        default: c.keybind.map(str::to_owned),
        hidden: c.hidden,
        enabled: c.is_enabled(s),
        plugin: None,
    });
    kernel.chain(s.plugins.commands()).collect()
}

pub fn get(s: &App, id: &str) -> Option<Cmd> {
    all(s).into_iter().find(|c| c.id == id)
}

/// Runs command `id` if it exists and is enabled.
pub fn run(s: &mut App, id: &str, tx: &mut Tx) -> bool {
    if let Some(entry) = s.kernel.commands.get(id).copied() {
        if !entry.is_enabled(s) {
            return false;
        }
        (entry.run)(s, tx);
        return true;
    }
    crate::plugins::run_command(s, id, tx)
}
