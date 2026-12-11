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

use rune::{CloseResponse, SharedWindowSpec, Tx};

use crate::App;
use crate::config::Layout;

/// Whether the settings are drawn over the main window's panel: open, with no window of their
/// own.
pub fn over_panel(s: &App) -> bool {
    crate::settings::is_open(s) && !crate::settings::fills_window(s)
}

/// The settings window of `s`'s app, as `run` and [`open_settings`] open it: the settings
/// screen alone, the shell's keys, and the kernel ticking from its frames too ([`poll_settings`]),
/// at the frame it had when it last closed (`saved`, [`crate::placement`]). `None` without one.
pub fn spec(
    s_settings: &sleipnir_settings::Settings,
    def: &'static crate::AppDef,
    saved: Option<crate::placement::Saved>,
) -> Option<SharedWindowSpec<App>> {
    let w = def.config.get().settings_window()?;
    let mut spec = SharedWindowSpec::new(w.label.as_str(), w.title.as_str(), w.size(), crate::shell::settings_view);
    // First: `options` resets what the chrome sets on the platform options.
    if let Some(saved) = saved {
        spec = spec.options(saved.options_on(&rune::displays()));
    }
    let spec = spec
        .min_size(w.min_size())
        .poll(poll_settings)
        .on_key(crate::shell::keys::on_key)
        .on_key_capture(crate::shell::keys::on_key_capture)
        .on_focus(on_focus_settings)
        .on_close_request(on_close_request_settings)
        .on_close(on_close_settings);
    Some(crate::shell::chrome::opening(spec, s_settings))
}

/// Opens the settings window, or brings it to the front when it is open. Nothing without one.
/// An app without a Dock icon shows it first ([`crate::dock`]).
pub fn open_settings(s: &mut App, tx: &mut Tx) {
    let saved = s.def.config.get().settings_window().and_then(|w| s.placements.get(&w.label));
    if s.settings_window.is_none()
        && let Some(spec) = spec(&s.settings, s.def, saved)
    {
        s.settings_window = Some(tx.open_shared_window(spec));
    }
    crate::dock::apply(s);
    // Activates it once it starts, also in an app without a Dock icon (opened from its tray).
    if let Some(window) = &s.settings_window {
        window.open();
    }
}

/// Opens the main window and brings it to the front, with the Wayland activation `token` a tray
/// host handed over when there is one. An app without a Dock icon shows it first
/// ([`crate::dock`]).
pub fn open_main(s: &mut App, token: Option<String>) {
    s.main_open = true;
    crate::dock::apply(s);
    match (&s.handle, token) {
        (Some(app), Some(token)) => app.activate(token),
        (Some(app), None) => app.open(),
        (None, _) => {}
    }
}

/// The app was launched again while it runs (macOS: its Dock icon, Finder, Spotlight, `open`;
/// Windows and Linux: a second launch): with no window showing, an app with a tray opens the
/// window its tray click opens, which Rune's default doesn't do in an app without a Dock icon.
/// Anything else is left to Rune's default (false): a window that shows, or an app without a
/// working tray, whose minimized or hidden window it brings back.
pub fn on_reopen(s: &mut App, has_visible_windows: bool, _: &mut Tx) -> bool {
    let trayed = s.def.config.get().tray.is_some() && !crate::tray::quits_on_close(s);
    if has_visible_windows || !trayed {
        return false;
    }
    open_main(s, None);
    true
}

/// The main window closed: its preferences saved, the Dock icon gone with the last window, and
/// the app quit when it lost its tray, so it is never left unreachable.
pub fn on_close_main(s: &mut App, tx: &mut Tx) {
    crate::prefs::on_close(s);
    s.main_open = false;
    crate::dock::apply(s);
    if crate::tray::quits_on_close(s) {
        tx.quit();
    }
}

/// The main window's focus: focused, it shows the palette and toasts, and counts as open for
/// the Dock icon however it opened (a link, a single-instance handover, Rune's own reopen). On
/// Windows the taskbar's theme is read again for the tray icon ([`crate::tray_icon::refresh`]).
pub fn on_focus_main(s: &mut App, focused: bool, _: &mut Tx) {
    if focused {
        *s.front = s.def.window().layout;
        crate::tray_icon::refresh(s);
        if !s.main_open {
            s.main_open = true;
            crate::dock::apply(s);
        }
    }
}

/// The settings window's focus: focused, it shows the palette and toasts; unfocused, its open
/// list or shortcut recording ends ([`crate::settings::leave_window`]). Focused on Windows, the
/// taskbar's theme is read again for the tray icon ([`crate::tray_icon::refresh`]).
pub fn on_focus_settings(s: &mut App, focused: bool, _: &mut Tx) {
    if focused {
        *s.front = Layout::Settings;
        crate::tray_icon::refresh(s);
    } else {
        crate::settings::leave_window(s);
    }
}

/// The user closes the settings window: where it is, kept while it is still on screen
/// ([`crate::placement`]), and written at once, as no window may be left to write it later.
pub fn on_close_request_settings(s: &mut App, _: &mut Tx) -> CloseResponse {
    crate::placement::flush(s);
    CloseResponse::Close
}

/// The settings window closed: the next `settings.open` opens a new one, and the main window
/// shows the palette and toasts. The screen's state stays.
pub fn on_close_settings(s: &mut App, _: &mut Tx) {
    crate::settings::leave_window(s);
    s.settings_window = None;
    *s.front = s.def.window().layout;
    crate::dock::apply(s);
}

/// The settings window's `poll`: the kernel's tick on the app's clock, then the tray brought up
/// to date (Rune runs `turn_scope` for the main window only).
pub fn poll_settings(s: &mut App, now: f64, tx: &mut Tx) -> bool {
    let changed = crate::tick::tick(s, crate::tick::Window::Settings, now, tx);
    crate::tray::sync(s);
    changed
}
