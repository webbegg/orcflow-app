//! Quitting the app from the keyboard and the palette: the `app.quit` command, "Quit {name}" on
//! `mod+q`. An app without a Dock icon or a menu bar of its own has no other Quit while its
//! window shows ([`crate::launch::Launch::accessory`] gives only ⌘W and ⌘M).

use std::sync::Mutex;

use rune::Tx;
use sleipnir_i18n::{key, t};
use sleipnir_kernel::{CommandEntry, CommandTitle};

use crate::{App, AppDef};

/// The command's id.
pub const ID: &str = "app.quit";

/// The command, after the shell's others in the palette.
pub fn command() -> CommandEntry<App> {
    CommandEntry::from_key(ID, key!("command.app.quit"), 90, |_: &mut App, tx: &mut Tx| tx.quit()).keybind("mod+q").titled(title)
}

/// "Quit {name}" in the current locale.
pub fn text(s: &App) -> String {
    t!("command.app.quit", name = s.def.name())
}

/// Whether the settings rail ends with a "Quit {name}" row: on `linux`, for an app with a tray.
/// A GNOME without a tray host shows no icon, and the app keeps running once its window closes,
/// so the window is where it quits. macOS has its menu bar and Dock, Windows its taskbar.
pub fn rail_row(def: &AppDef, linux: bool) -> bool {
    linux && def.config.get().tray.is_some()
}

fn title(s: &App) -> CommandTitle {
    CommandTitle::Static(kept(text(s)))
}

/// `text` as a `&'static str` a command title can hold, made once per distinct text: one per
/// language the app is shown in.
fn kept(text: String) -> &'static str {
    static KEPT: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());
    let mut kept = KEPT.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(&same) = kept.iter().find(|k| **k == text) {
        return same;
    }
    let leaked: &'static str = Box::leak(text.into_boxed_str());
    kept.push(leaked);
    leaked
}
