//! The tray icon's colour: outside macOS a template icon is drawn white on a dark panel or
//! taskbar and black on a light one ([`Panel`], [`recolour`]); macOS tints a template itself.
//!
//! Where the panel's theme comes from: Linux follows the desktop's colour scheme live
//! ([`follow`]); Windows has no hook for a taskbar theme change, so it is read again on each tray
//! click and when an app window gains the focus ([`refresh`]).

use rune::AppHandle;

use crate::{App, AppDef};

/// The panel or taskbar the icon sits on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Panel {
    /// Until the desktop says otherwise: most panels and taskbars are dark.
    #[default]
    Dark,
    Light,
}

/// Whether this platform needs [`recolour`]: macOS tints a template image itself.
pub const RECOLOURS: bool = !cfg!(target_os = "macos");

/// Gives every pixel of `rgba` white RGB on a dark panel and black on a light one, keeping its
/// alpha, so the shape and its anti-aliased edges stay.
pub fn recolour(rgba: &mut [u8], panel: Panel) {
    let v = match panel {
        Panel::Dark => 255,
        Panel::Light => 0,
    };
    for px in rgba.as_chunks_mut::<4>().0 {
        px[..3].fill(v);
    }
}

/// Linux: the panel from the portal's `org.freedesktop.appearance` `color-scheme`. Light only for
/// `2` (prefer light): GNOME says `0` (no preference) under its dark top bar.
pub fn linux_panel(color_scheme: Option<i64>) -> Panel {
    if color_scheme == Some(2) { Panel::Light } else { Panel::Dark }
}

/// Windows: the taskbar from `SystemUsesLightTheme` under `Themes\Personalize`; dark when unset.
pub fn windows_panel(system_uses_light_theme: Option<u32>) -> Panel {
    if system_uses_light_theme.is_some_and(|v| v != 0) { Panel::Light } else { Panel::Dark }
}

/// The PNG `png` of `def`'s tray decoded, recoloured for `panel` when the icon is a template and
/// the platform `recolours` ([`RECOLOURS`]); none when it doesn't decode.
pub fn pixels(def: &AppDef, png: &[u8], panel: Panel, recolours: bool) -> Option<(u32, u32, Vec<u8>)> {
    let (w, h, mut px) = rune::image::png_rgba_bytes(png)?;
    let template = def.config.get().tray.as_ref().is_some_and(|t| t.icon_is_template);
    if recolours && template {
        recolour(&mut px, panel);
    }
    Some((w, h, px))
}

/// Reads the panel again where it is read on demand (Windows); the tray's sync after this turn
/// re-sends the icon when it changed.
pub fn refresh(s: &mut App) {
    if let Some(panel) = read() {
        s.panel = panel;
    }
}

/// The taskbar's theme, from the registry.
#[cfg(windows)]
fn read() -> Option<Panel> {
    const PERSONALIZE: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
    let light = windows_registry::CURRENT_USER.open(PERSONALIZE).and_then(|k| k.get_u32("SystemUsesLightTheme"));
    Some(windows_panel(light.ok()))
}

/// Nothing to read: Linux follows the desktop ([`follow`]), macOS tints a template itself.
#[cfg(not(windows))]
fn read() -> Option<Panel> {
    None
}

/// Linux: follows the desktop's colour scheme into [`App::panel`] while the returned watch lives
/// (Rune calls it once the portal answers, then on each change). Elsewhere it never calls.
pub fn follow(app: AppHandle<App>) -> rune::DesktopSettingWatch {
    rune::desktop_setting("org.freedesktop.appearance", "color-scheme", move |v| {
        let panel = linux_panel(v.as_i64());
        app.update(move |s, _| s.panel = panel);
    })
}
