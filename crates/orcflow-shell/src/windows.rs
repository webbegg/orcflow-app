//! An app's settings in a window of their own, beside the main one
//! ([`AppConfig::settings_window`](crate::config::AppConfig::settings_window)).
//!
//! Both windows draw and change the one [`App`] (Rune's shared windows): the main window its
//! layout, the settings window the settings screen alone ([`crate::shell::settings_view`]). The
//! screen stays open for the app's life, as in a `"settings"` layout; `settings.open` (`mod+,`),
//! a tray item opening it by label, and a setting picked in the palette open this window
//! ([`open_settings`]) instead of drawing settings over the panel. The palette and the toasts
//! show in the window focused last ([`App::front`]), and follow the focus while open; settings'
//! search keys and shortcut recording work only there, and an open list or a recording ends
//! when the settings window loses the focus.
//!
//! The kernel ticks from either window's frames, on one clock ([`crate::tick::Clocks`]).
//! Background work (plugins, file watches) wakes the main window; while it is closed or was
//! never opened, it is taken in on the settings window's next frame.

use rune::{SharedWindowSpec, Tx};

use crate::App;
use crate::config::Layout;

/// Whether the settings are drawn over the main window's panel: open, with no window of their
/// own.
pub fn over_panel(s: &App) -> bool {
    crate::settings::is_open(s) && !crate::settings::fills_window(s)
}

/// The settings window of `s`'s app, as `run` and [`open_settings`] open it: the settings
/// screen alone, the shell's keys, and the kernel ticking from its frames too ([`poll_settings`]).
/// `None` without one.
pub fn spec(s_settings: &orcflow_settings::Settings, def: &'static crate::AppDef) -> Option<SharedWindowSpec<App>> {
    let w = def.config.get().settings_window()?;
    let spec = SharedWindowSpec::new(w.label.as_str(), w.title.as_str(), w.size(), crate::shell::settings_view)
        .min_size(w.min_size())
        .poll(poll_settings)
        .on_key(crate::shell::keys::on_key)
        .on_key_capture(crate::shell::keys::on_key_capture)
        .on_focus(on_focus_settings)
        .on_close(on_close_settings)
        .color_scheme(crate::settings::color_scheme(s_settings.scheme));
    Some(match crate::shell::chrome::launch_titlebar(s_settings) {
        Some(bar) => spec.titlebar(bar).chrome(crate::shell::chrome::LAUNCH_CHROME),
        None => spec,
    })
}

/// Opens the settings window, or brings it to the front when it is open. Nothing without one.
pub fn open_settings(s: &mut App, tx: &mut Tx) {
    if let Some(window) = &s.settings_window {
        window.open();
        return;
    }
    if let Some(spec) = spec(&s.settings, s.def) {
        let window = tx.open_shared_window(spec);
        // Activates it once it starts, also in an app without a Dock icon (opened from its tray).
        window.open();
        s.settings_window = Some(window);
    }
}

/// The main window's focus: focused, it shows the palette and toasts.
pub fn on_focus_main(s: &mut App, focused: bool, _: &mut Tx) {
    if focused {
        *s.front = s.def.window().layout;
    }
}

/// The settings window's focus: focused, it shows the palette and toasts; unfocused, its open
/// list or shortcut recording ends ([`crate::settings::leave_window`]).
pub fn on_focus_settings(s: &mut App, focused: bool, _: &mut Tx) {
    if focused {
        *s.front = Layout::Settings;
    } else {
        crate::settings::leave_window(s);
    }
}

/// The settings window closed: the next `settings.open` opens a new one, and the main window
/// shows the palette and toasts. The screen's state stays.
pub fn on_close_settings(s: &mut App, _: &mut Tx) {
    crate::settings::leave_window(s);
    s.settings_window = None;
    *s.front = s.def.window().layout;
}

/// The settings window's `poll`: the kernel's tick on the app's clock, then the tray brought up
/// to date (Rune runs `turn_scope` for the main window only).
pub fn poll_settings(s: &mut App, now: f64, tx: &mut Tx) -> bool {
    let changed = crate::tick::tick(s, crate::tick::Window::Settings, now, tx);
    crate::tray::sync(s);
    changed
}
