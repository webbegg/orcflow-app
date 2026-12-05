//! The macOS Dock icon of an app that launched without one ([`Launch::accessory`]): shown while
//! one of its windows is open, so the window is in the Dock and ⌘Tab and can't drop behind
//! other apps for good, and gone again once its last window closes. An app that launched with
//! a Dock icon keeps it. Elsewhere `set_dock_icon` does nothing.
//!
//! [`Launch::accessory`]: crate::launch::Launch::accessory

use crate::App;

/// Whether the Dock icon shows with `open_windows` of the app's windows open: always, unless the
/// app launched without one (`accessory`); then only while a window is open.
pub fn wanted(accessory: bool, open_windows: usize) -> bool {
    !accessory || open_windows > 0
}

/// The Dock icon as the shell last set it ([`App::dock`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dock {
    /// The app launched without a Dock icon.
    pub accessory: bool,
    /// It shows now.
    pub shown: bool,
}

impl Default for Dock {
    /// An app with a Dock icon: nothing to change.
    fn default() -> Self {
        Self::launched(false)
    }
}

impl Dock {
    /// As an app launched with (`accessory` false) or without a Dock icon.
    pub fn launched(accessory: bool) -> Self {
        Self { accessory, shown: !accessory }
    }

    /// The Dock icon to set with `open_windows` open, remembered as shown; `None` when it
    /// already shows as it should.
    pub fn step(&mut self, open_windows: usize) -> Option<bool> {
        let wanted = wanted(self.accessory, open_windows);
        (wanted != self.shown).then(|| {
            self.shown = wanted;
            wanted
        })
    }
}

/// How many of `s`'s windows are open: the main window and the settings window beside it.
pub fn open_windows(s: &App) -> usize {
    usize::from(s.main_open) + usize::from(s.settings_window.is_some())
}

/// Brings the Dock icon to what `s`'s open windows want, telling the OS only of a change. Call it
/// before a window opens (so it activates as a regular app) and after one closes.
pub fn apply(s: &mut App) {
    let open = open_windows(s);
    if let Some(visible) = s.dock.step(open)
        && let Some(app) = &s.handle
    {
        app.set_dock_icon(visible);
    }
}
